//! Authoritative walkable space of a zone (shared rules for Layer 2 movement).
//!
//! A zone is the square defined by [`ZoneDef::half_extent`] minus its solid scenery from `data/zones.toml`:
//! hand-placed `obstacles` plus deterministic `obstacle_scatter`, both expanded by
//! [`zone_obstacles`] into one explicit list. The game server collides against that list and
//! sends it to clients in `Welcome`, where each obstacle `kind` becomes a prop, so what blocks
//! a hero is exactly what is drawn. Agents are discs of [`AGENT_RADIUS`]; [`NavMap`] answers
//! walkability, pushes points out of obstacles, checks walking segments and line of sight, and
//! finds smoothed A* paths on a [`NAV_CELL_SIZE`] grid. [`PathFollower`] walks those paths.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::monsters::spawn_group_positions;
use crate::protocol::Vec2;
use crate::world::ZoneDef;

/// Zones without an explicit size keep the original 80 m square.
pub const fn default_half_extent() -> f32 {
    40.0
}
/// Collision radius of every walking entity (m).
pub const AGENT_RADIUS: f32 = 0.45;
/// Pathfinding grid resolution (m).
pub const NAV_CELL_SIZE: f32 = 0.5;
/// Scattered obstacles keep at least this walkable gap to every other obstacle (m).
pub const MIN_PASSAGE: f32 = 1.6;
/// Nothing is scattered this close to the zone entrance, where heroes arrive (the origin).
pub const ENTRANCE_CLEARING: f32 = 7.0;
/// A chased goal may drift this far before the remembered path is thrown away.
const REPATH_DISTANCE: f32 = 1.0;
/// Grid steps of A*, as `(dx, dz, cost)`; the index is the bit of [`NavMap::edge_blocked`].
const GRID_STEPS: [(isize, isize, u32); 8] = [
    (1, 0, 10),
    (-1, 0, 10),
    (0, 1, 10),
    (0, -1, 10),
    (1, 1, 14),
    (1, -1, 14),
    (-1, 1, 14),
    (-1, -1, 14),
];
/// Sampling step (m) of [`NavMap::resolve_toward`].
const RESOLVE_TOWARD_STEP: f32 = 0.1;
/// Cells searched around a point for a free cell it can walk straight to.
const ENTRY_SEARCH_RADIUS: isize = 2;
const EPS: f32 = 1e-3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObstacleShape {
    Circle,
    /// Rectangle of `half_x` × `half_z`, turned by `rotation_deg` like a Godot node's `rotation.y`
    /// (its local +X axis points to world `(cos, -sin)`).
    Rect,
}

/// One solid piece of scenery. `kind` only tells clients what to draw (`boulder`, `pillar`,
/// `wall`, `charred_trunk`...); the rules read the shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ObstacleDef {
    pub kind: String,
    pub shape: ObstacleShape,
    pub pos: Vec2,
    #[serde(default)]
    pub radius: f32,
    #[serde(default)]
    pub half_x: f32,
    #[serde(default)]
    pub half_z: f32,
    #[serde(default)]
    pub rotation_deg: f32,
}

impl ObstacleDef {
    pub fn circle(kind: &str, pos: Vec2, radius: f32) -> Self {
        Self {
            kind: kind.to_owned(),
            shape: ObstacleShape::Circle,
            pos,
            radius,
            half_x: 0.0,
            half_z: 0.0,
            rotation_deg: 0.0,
        }
    }

    pub fn rect(kind: &str, pos: Vec2, half_x: f32, half_z: f32, rotation_deg: f32) -> Self {
        Self {
            kind: kind.to_owned(),
            shape: ObstacleShape::Rect,
            pos,
            radius: 0.0,
            half_x,
            half_z,
            rotation_deg,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.pos.is_finite()
            && match self.shape {
                ObstacleShape::Circle => self.radius.is_finite() && self.radius > 0.0,
                ObstacleShape::Rect => {
                    self.half_x.is_finite()
                        && self.half_z.is_finite()
                        && self.half_x > 0.0
                        && self.half_z > 0.0
                        && self.rotation_deg.is_finite()
                }
            }
    }

    /// Radius of the circle around `pos` that contains the whole obstacle.
    pub fn bounding_radius(&self) -> f32 {
        match self.shape {
            ObstacleShape::Circle => self.radius,
            ObstacleShape::Rect => self.half_x.hypot(self.half_z),
        }
    }

    /// Axis-aligned bounds after rotation, including long walls near an edge.
    pub fn half_extents(&self) -> Vec2 {
        match self.shape {
            ObstacleShape::Circle => Vec2::new(self.radius, self.radius),
            ObstacleShape::Rect => {
                let (s, c) = self.rotation_deg.to_radians().sin_cos();
                Vec2::new(
                    c.abs() * self.half_x + s.abs() * self.half_z,
                    s.abs() * self.half_x + c.abs() * self.half_z,
                )
            }
        }
    }

    fn to_local(&self, p: Vec2) -> Vec2 {
        let d = p - self.pos;
        let (s, c) = self.rotation_deg.to_radians().sin_cos();
        Vec2::new(d.x * c - d.z * s, d.x * s + d.z * c)
    }

    fn to_world(&self, l: Vec2) -> Vec2 {
        let (s, c) = self.rotation_deg.to_radians().sin_cos();
        self.pos + Vec2::new(l.x * c + l.z * s, -l.x * s + l.z * c)
    }

    /// Signed distance from `p` to the obstacle's edge (negative inside).
    pub fn distance(&self, p: Vec2) -> f32 {
        match self.shape {
            ObstacleShape::Circle => p.distance_to(self.pos) - self.radius,
            ObstacleShape::Rect => {
                let l = self.to_local(p);
                let qx = l.x.abs() - self.half_x;
                let qz = l.z.abs() - self.half_z;
                Vec2::new(qx.max(0.0), qz.max(0.0)).length() + qx.max(qz).min(0.0)
            }
        }
    }

    /// Shortest distance from the segment `a`-`b` to the obstacle (0 when they touch).
    pub fn segment_distance(&self, a: Vec2, b: Vec2) -> f32 {
        match self.shape {
            ObstacleShape::Circle => {
                (point_segment_distance(self.pos, a, b) - self.radius).max(0.0)
            }
            ObstacleShape::Rect => {
                let (la, lb) = (self.to_local(a), self.to_local(b));
                let (hx, hz) = (self.half_x, self.half_z);
                if segment_hits_box(la, lb, hx, hz) {
                    return 0.0;
                }
                let corners = [
                    Vec2::new(-hx, -hz),
                    Vec2::new(hx, -hz),
                    Vec2::new(hx, hz),
                    Vec2::new(-hx, hz),
                ];
                corners
                    .iter()
                    .map(|&c| point_segment_distance(c, la, lb))
                    .fold(self.distance(a).min(self.distance(b)), f32::min)
                    .max(0.0)
            }
        }
    }

    /// The nearest point to `p` that is at least `clearance` away from the obstacle.
    pub fn push_out(&self, p: Vec2, clearance: f32) -> Vec2 {
        match self.shape {
            ObstacleShape::Circle => {
                let d = p - self.pos;
                let dir = if d.length() > EPS {
                    d.normalized()
                } else {
                    Vec2::new(1.0, 0.0)
                };
                self.pos + dir.scale(self.radius + clearance)
            }
            ObstacleShape::Rect => {
                let l = self.to_local(p);
                let (hx, hz) = (self.half_x, self.half_z);
                let nearest = Vec2::new(l.x.clamp(-hx, hx), l.z.clamp(-hz, hz));
                let out = l - nearest;
                let local = if out.length() > EPS {
                    nearest + out.normalized().scale(clearance)
                } else if hx - l.x.abs() <= hz - l.z.abs() {
                    Vec2::new((hx + clearance).copysign(l.x), l.z)
                } else {
                    Vec2::new(l.x, (hz + clearance).copysign(l.z))
                };
                self.to_world(local)
            }
        }
    }
}

/// Seeded ring of solid scenery scattered over a zone's free ground (see [`zone_obstacles`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ObstacleScatterDef {
    pub kind: String,
    pub count: u16,
    pub radius_min: f32,
    pub radius_max: f32,
    #[serde(default)]
    pub seed: u64,
}

/// A road or trail that scattered scenery never blocks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClearLaneDef {
    pub from: Vec2,
    pub to: Vec2,
    pub half_width: f32,
}

/// Circles `(center, radius)` kept free of scattered scenery: the entrance, the waypoint stone,
/// every camp, boss and Titan altar.
pub fn zone_keep_out(zone: &ZoneDef) -> Vec<(Vec2, f32)> {
    let mut out = vec![(Vec2::ZERO, ENTRANCE_CLEARING)];
    out.extend(zone.sites.iter().map(|site| (site.pos, 2.0)));
    if zone.has_waypoint {
        out.push((zone.waypoint_pos, 4.5));
    }
    for spawn in &zone.spawns {
        out.push((spawn.pos, spawn.spread + 4.0));
    }
    for boss in &zone.bosses {
        if let Some(pos) = boss.spawn_pos {
            out.push((pos, 11.0));
        }
        if let Some(pos) = boss.altar_pos {
            out.push((pos, 4.5));
        }
    }
    out
}

/// Points that must stay walkable and reachable from the entrance (registry validation).
pub fn zone_key_points(zone: &ZoneDef) -> Vec<(String, Vec2)> {
    let mut out = vec![("the entrance".to_owned(), Vec2::ZERO)];
    out.extend(
        zone.sites
            .iter()
            .map(|site| (site.display_name.clone(), site.pos)),
    );
    if zone.has_waypoint {
        out.push(("the waypoint".to_owned(), zone.waypoint_pos));
    }
    for spawn in &zone.spawns {
        for p in spawn_group_positions(spawn.pos, spawn.count, spawn.spread) {
            out.push((format!("a {} spawn", spawn.monster_id.as_str()), p));
        }
    }
    for boss in &zone.bosses {
        if let Some(pos) = boss.spawn_pos {
            out.push((boss.id.as_str().to_owned(), pos));
        }
        if let Some(pos) = boss.altar_pos {
            out.push((format!("the {} altar", boss.id.as_str()), pos));
        }
    }
    out
}

/// Every obstacle of a zone: the hand-placed ones, then each `obstacle_scatter` group placed with
/// its own seed on free ground (off the keep-out circles, the clear lanes and the arena edge,
/// at least [`MIN_PASSAGE`] from every other obstacle). Deterministic for a given zone.
pub fn zone_obstacles(zone: &ZoneDef) -> Vec<ObstacleDef> {
    let mut out = zone.obstacles.clone();
    let keep_out = zone_keep_out(zone);
    for (group, scatter) in zone.obstacle_scatter.iter().enumerate() {
        let mut rng =
            SplitMix64(scatter.seed ^ (group as u64 + 1).wrapping_mul(0xA24B_AED4_963E_E407));
        let mut placed = 0u16;
        let mut attempts = 0u32;
        while placed < scatter.count && attempts < u32::from(scatter.count) * 80 {
            attempts += 1;
            let r = scatter.radius_min + (scatter.radius_max - scatter.radius_min) * rng.unit();
            let limit = zone.half_extent - r - 1.5;
            let p = Vec2::new(rng.range(-limit, limit), rng.range(-limit, limit));
            let blocked = keep_out.iter().any(|&(c, kr)| p.distance_to(c) < kr + r)
                || zone
                    .clear_lanes
                    .iter()
                    .any(|l| point_segment_distance(p, l.from, l.to) < l.half_width + r)
                || out
                    .iter()
                    .any(|o| p.distance_to(o.pos) < o.bounding_radius() + r + MIN_PASSAGE);
            if !blocked {
                out.push(ObstacleDef::circle(&scatter.kind, p, r));
                placed += 1;
            }
        }
    }
    out
}

/// Walkable space of one zone: arena bounds, obstacles, and a pathfinding grid.
#[derive(Debug, Clone)]
pub struct NavMap {
    half_extent: f32,
    obstacles: Vec<ObstacleDef>,
    cols: usize,
    blocked: Vec<bool>,
    /// Per cell, one bit per [`GRID_STEPS`] entry: the straight walk to that neighbour clips an
    /// obstacle although both cell centres are free. A* skips those steps so every grid path is
    /// one an agent can really walk; otherwise a follower re-plans onto it every tick and
    /// shuffles back and forth beside a corner.
    edge_blocked: Vec<u8>,
}

impl NavMap {
    pub fn new(half_extent: f32, obstacles: Vec<ObstacleDef>) -> Self {
        let cols = ((2.0 * half_extent) / NAV_CELL_SIZE).ceil().max(1.0) as usize;
        let mut map = Self {
            half_extent,
            obstacles,
            cols,
            blocked: vec![false; cols * cols],
            edge_blocked: vec![0; cols * cols],
        };
        // Rasterize each obstacle over the cells its inflated bounds cover.
        for o in &map.obstacles {
            let margin = AGENT_RADIUS + NAV_CELL_SIZE;
            let reach = o.half_extents() + Vec2::new(margin, margin);
            let lo = map.cell_of(o.pos - reach);
            let hi = map.cell_of(o.pos + reach);
            for iz in lo / cols..=hi / cols {
                for ix in lo % cols..=hi % cols {
                    let cell = iz * cols + ix;
                    if o.distance(map.cell_center(cell)) < AGENT_RADIUS - EPS {
                        map.blocked[cell] = true;
                    }
                }
            }
        }
        for o in &map.obstacles {
            let margin = AGENT_RADIUS + 2.0 * NAV_CELL_SIZE;
            let reach = o.half_extents() + Vec2::new(margin, margin);
            let lo = map.cell_of(o.pos - reach);
            let hi = map.cell_of(o.pos + reach);
            for iz in lo / cols..=hi / cols {
                for ix in lo % cols..=hi % cols {
                    let cell = iz * cols + ix;
                    if map.blocked[cell] {
                        continue;
                    }
                    let from = map.cell_center(cell);
                    for (bit, &(dx, dz, _)) in GRID_STEPS.iter().enumerate() {
                        let Some(next) = map.neighbor(ix as isize + dx, iz as isize + dz) else {
                            continue;
                        };
                        if !map.blocked[next]
                            && o.segment_distance(from, map.cell_center(next)) < AGENT_RADIUS - EPS
                        {
                            map.edge_blocked[cell] |= 1 << bit;
                        }
                    }
                }
            }
        }
        map
    }

    /// An empty arena (no obstacles).
    pub fn open(half_extent: f32) -> Self {
        Self::new(half_extent, Vec::new())
    }

    pub fn for_zone(zone: &ZoneDef) -> Self {
        Self::new(zone.half_extent, zone_obstacles(zone))
    }

    pub fn half_extent(&self) -> f32 {
        self.half_extent
    }

    pub fn obstacles(&self) -> &[ObstacleDef] {
        &self.obstacles
    }

    fn clamp(&self, p: Vec2) -> Vec2 {
        let h = self.half_extent;
        Vec2::new(p.x.clamp(-h, h), p.z.clamp(-h, h))
    }

    /// Inside the arena and with room for an agent.
    pub fn is_walkable(&self, p: Vec2) -> bool {
        p.is_finite()
            && p.x.abs() <= self.half_extent
            && p.z.abs() <= self.half_extent
            && self
                .obstacles
                .iter()
                .all(|o| o.distance(p) >= AGENT_RADIUS - EPS)
    }

    /// The walkable point nearest to `p` (clamped to the arena, pushed out of obstacles).
    pub fn resolve(&self, p: Vec2) -> Vec2 {
        let mut q = self.clamp(if p.is_finite() { p } else { Vec2::ZERO });
        for _ in 0..6 {
            let mut moved = false;
            for o in &self.obstacles {
                if o.distance(q) < AGENT_RADIUS - EPS {
                    q = self.clamp(o.push_out(q, AGENT_RADIUS + 0.01));
                    moved = true;
                }
            }
            if !moved {
                return q;
            }
        }
        if self.is_walkable(q) {
            return q;
        }
        self.nearest_free_cell(self.cell_of(q))
            .map_or(q, |c| self.cell_center(c))
    }

    /// Where a walk order for `p` issued from `from` should end: `p` itself when walkable,
    /// otherwise the edge of whatever covers `p` on the side facing `from` (a click on a rock
    /// walks up to it). Unlike [`Self::resolve`] the answer never jumps to the far side of a
    /// wall as the point moves inside it, so holding the button on scenery does not make the
    /// hero turn back and forth.
    pub fn resolve_toward(&self, p: Vec2, from: Vec2) -> Vec2 {
        let p = self.clamp(if p.is_finite() { p } else { Vec2::ZERO });
        if self.is_walkable(p) || !from.is_finite() {
            return self.resolve(p);
        }
        let span = p.distance_to(from);
        let steps = (span / RESOLVE_TOWARD_STEP).ceil().min(1024.0) as usize;
        for i in 1..=steps {
            let q = p + (from - p).scale(i as f32 / steps as f32);
            if self.is_walkable(q) {
                return q;
            }
        }
        self.resolve(p)
    }

    /// An agent can walk straight from `a` to `b`.
    pub fn segment_clear(&self, a: Vec2, b: Vec2) -> bool {
        self.obstacles
            .iter()
            .all(|o| o.segment_distance(a, b) >= AGENT_RADIUS - EPS)
    }

    /// No obstacle stands between `a` and `b` (attacks and single-target spells).
    pub fn line_of_sight(&self, a: Vec2, b: Vec2) -> bool {
        self.obstacles
            .iter()
            .all(|o| o.segment_distance(a, b) > 0.0)
    }

    /// Waypoints from `from` to (the walkable point nearest) `to`, excluding `from`. When `to`
    /// cannot be reached the path ends at the closest reachable point; empty if stuck.
    pub fn find_path(&self, from: Vec2, to: Vec2) -> Vec<Vec2> {
        let goal = self.resolve(to);
        if self.segment_clear(from, goal) {
            return vec![goal];
        }
        let (Some(start), Some(end)) = (self.entry_cell(from), self.entry_cell(goal)) else {
            return Vec::new();
        };
        let (cells, reached) = self.astar(start, end);
        let mut points: Vec<Vec2> = cells.into_iter().map(|c| self.cell_center(c)).collect();
        if reached {
            points.push(goal);
        }
        self.smooth(from, points)
    }

    /// `to` can be walked to from `from`.
    pub fn is_reachable(&self, from: Vec2, to: Vec2) -> bool {
        let (from, to) = (self.resolve(from), self.resolve(to));
        if self.segment_clear(from, to) {
            return true;
        }
        match (self.entry_cell(from), self.entry_cell(to)) {
            (Some(s), Some(e)) => self.astar(s, e).1,
            _ => false,
        }
    }

    fn cell_of(&self, p: Vec2) -> usize {
        let to_index = |v: f32| {
            (((v + self.half_extent) / NAV_CELL_SIZE).floor().max(0.0) as usize).min(self.cols - 1)
        };
        to_index(p.z) * self.cols + to_index(p.x)
    }

    fn cell_center(&self, cell: usize) -> Vec2 {
        let (ix, iz) = (cell % self.cols, cell / self.cols);
        Vec2::new(
            -self.half_extent + (ix as f32 + 0.5) * NAV_CELL_SIZE,
            -self.half_extent + (iz as f32 + 0.5) * NAV_CELL_SIZE,
        )
    }

    /// The free cell whose centre `p` can walk to in a straight line, nearest first; else the
    /// nearest free cell at all. Starting a path from a centre that cannot be walked to would
    /// send the agent into the obstacle edge and back.
    fn entry_cell(&self, p: Vec2) -> Option<usize> {
        let home = self.cell_of(p);
        let (hx, hz) = ((home % self.cols) as isize, (home / self.cols) as isize);
        let mut best: Option<(f32, usize)> = None;
        for dz in -ENTRY_SEARCH_RADIUS..=ENTRY_SEARCH_RADIUS {
            for dx in -ENTRY_SEARCH_RADIUS..=ENTRY_SEARCH_RADIUS {
                let Some(cell) = self.neighbor(hx + dx, hz + dz) else {
                    continue;
                };
                if self.blocked[cell] {
                    continue;
                }
                let center = self.cell_center(cell);
                let d = p.distance_to(center);
                if best.is_none_or(|(bd, _)| d < bd) && self.segment_clear(p, center) {
                    best = Some((d, cell));
                }
            }
        }
        best.map(|(_, cell)| cell)
            .or_else(|| self.nearest_free_cell(home))
    }

    fn nearest_free_cell(&self, cell: usize) -> Option<usize> {
        if !self.blocked[cell] {
            return Some(cell);
        }
        let mut seen = vec![false; self.blocked.len()];
        let mut queue = VecDeque::from([cell]);
        seen[cell] = true;
        while let Some(c) = queue.pop_front() {
            if !self.blocked[c] {
                return Some(c);
            }
            let (x, z) = ((c % self.cols) as isize, (c / self.cols) as isize);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if let Some(n) = self.neighbor(x + dx, z + dz)
                    && !seen[n]
                {
                    seen[n] = true;
                    queue.push_back(n);
                }
            }
        }
        None
    }

    fn neighbor(&self, x: isize, z: isize) -> Option<usize> {
        let n = self.cols as isize;
        (x >= 0 && z >= 0 && x < n && z < n).then(|| (z * n + x) as usize)
    }

    /// 8-way A* (no corner cutting). Returns the cells from `start` to `end`, or to the explored
    /// cell closest to `end` when it cannot be reached (`false`).
    fn astar(&self, start: usize, end: usize) -> (Vec<usize>, bool) {
        let n = self.blocked.len();
        let (ex, ez) = ((end % self.cols) as i64, (end / self.cols) as i64);
        let heuristic = |c: usize| {
            let dx = ((c % self.cols) as i64 - ex).unsigned_abs() as u32;
            let dz = ((c / self.cols) as i64 - ez).unsigned_abs() as u32;
            10 * (dx + dz) - 6 * dx.min(dz)
        };
        let mut cost = vec![u32::MAX; n];
        let mut came_from = vec![usize::MAX; n];
        let mut closed = vec![false; n];
        let mut open = BinaryHeap::new();
        cost[start] = 0;
        open.push(Reverse((heuristic(start), heuristic(start), start)));
        let mut best = (heuristic(start), start);
        while let Some(Reverse((_, h, cell))) = open.pop() {
            if closed[cell] {
                continue;
            }
            closed[cell] = true;
            if h < best.0 {
                best = (h, cell);
            }
            if cell == end {
                return (self.trace(&came_from, cell), true);
            }
            let (x, z) = ((cell % self.cols) as isize, (cell / self.cols) as isize);
            for (bit, &(dx, dz, step)) in GRID_STEPS.iter().enumerate() {
                let Some(next) = self.neighbor(x + dx, z + dz) else {
                    continue;
                };
                if self.blocked[next] || closed[next] || self.edge_blocked[cell] & (1 << bit) != 0 {
                    continue;
                }
                if dx != 0 && dz != 0 {
                    let side_x = self.neighbor(x + dx, z).is_none_or(|c| self.blocked[c]);
                    let side_z = self.neighbor(x, z + dz).is_none_or(|c| self.blocked[c]);
                    if side_x || side_z {
                        continue;
                    }
                }
                let next_cost = cost[cell] + step;
                if next_cost < cost[next] {
                    cost[next] = next_cost;
                    came_from[next] = cell;
                    let nh = heuristic(next);
                    open.push(Reverse((next_cost + nh, nh, next)));
                }
            }
        }
        (self.trace(&came_from, best.1), false)
    }

    fn trace(&self, came_from: &[usize], mut cell: usize) -> Vec<usize> {
        let mut out = vec![cell];
        while came_from[cell] != usize::MAX {
            cell = came_from[cell];
            out.push(cell);
        }
        out.reverse();
        out
    }

    /// String pulling: from each anchor, jump to the farthest following point still in a straight
    /// walkable line.
    fn smooth(&self, from: Vec2, points: Vec<Vec2>) -> Vec<Vec2> {
        let mut out = Vec::new();
        let mut anchor = from;
        let mut i = 0;
        while i < points.len() {
            let mut j = i;
            if self.segment_clear(anchor, points[i]) {
                while j + 1 < points.len() && self.segment_clear(anchor, points[j + 1]) {
                    j += 1;
                }
            }
            out.push(points[j]);
            anchor = points[j];
            i = j + 1;
        }
        out
    }
}

/// Remembered route of one walking entity; re-planned only when the goal drifts or the route is
/// obstructed, so chasing a moving target stays cheap.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PathFollower {
    goal: Option<Vec2>,
    waypoints: Vec<Vec2>,
    /// The last plan was walked to its end without reaching the goal (unreachable): wait for a
    /// new goal instead of re-planning every tick.
    exhausted: bool,
}

impl PathFollower {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The last plan ended short of its goal: the rest of the way is blocked.
    pub fn is_stuck(&self) -> bool {
        self.exhausted
    }

    /// Moves from `pos` up to `max_dist` toward `goal`, around obstacles. Returns the new position.
    pub fn advance(&mut self, nav: &NavMap, pos: Vec2, goal: Vec2, max_dist: f32) -> Vec2 {
        if max_dist <= 0.0 {
            return pos;
        }
        if nav.segment_clear(pos, goal) {
            self.goal = Some(goal);
            self.waypoints.clear();
            self.exhausted = false;
            return step_toward(pos, goal, max_dist);
        }
        let same_goal = self
            .goal
            .is_some_and(|g| g.distance_to(goal) <= REPATH_DISTANCE);
        if same_goal && self.exhausted {
            return pos;
        }
        let mut fresh = same_goal
            && self
                .waypoints
                .first()
                .is_some_and(|&w| nav.segment_clear(pos, w));
        if fresh {
            // Follow a goal that drifted a little (a chased target) without re-planning.
            let n = self.waypoints.len();
            let before = if n >= 2 { self.waypoints[n - 2] } else { pos };
            if nav.segment_clear(before, goal) {
                self.waypoints[n - 1] = goal;
            } else {
                fresh = false;
            }
        }
        if !fresh {
            self.waypoints = nav.find_path(pos, goal);
            self.goal = Some(goal);
            self.exhausted = false;
        }
        let mut cur = pos;
        let mut left = max_dist;
        while let Some(&next) = self.waypoints.first() {
            let d = cur.distance_to(next);
            if d > left {
                return step_toward(cur, next, left);
            }
            cur = next;
            left -= d;
            self.waypoints.remove(0);
        }
        self.exhausted = cur.distance_to(goal) > EPS;
        cur
    }
}

fn step_toward(from: Vec2, to: Vec2, max_dist: f32) -> Vec2 {
    let d = from.distance_to(to);
    if d <= max_dist {
        to
    } else {
        from + (to - from).normalized().scale(max_dist)
    }
}

fn point_segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq <= f32::EPSILON {
        return p.distance_to(a);
    }
    let ap = p - a;
    let t = ((ap.x * ab.x + ap.z * ab.z) / len_sq).clamp(0.0, 1.0);
    p.distance_to(a + ab.scale(t))
}

/// Liang–Barsky: does the segment touch the box `[-hx, hx] × [-hz, hz]`?
fn segment_hits_box(a: Vec2, b: Vec2, hx: f32, hz: f32) -> bool {
    let d = b - a;
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    for (p, q) in [
        (-d.x, a.x + hx),
        (d.x, hx - a.x),
        (-d.z, a.z + hz),
        (d.z, hz - a.z),
    ] {
        if p.abs() <= f32::EPSILON {
            if q < 0.0 {
                return false;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
            if t0 > t1 {
                return false;
            }
        }
    }
    true
}

/// Tiny deterministic PRNG for scenery scatter (same layout on every server and test run).
struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pillar_map() -> NavMap {
        NavMap::new(
            20.0,
            vec![
                ObstacleDef::circle("pillar", Vec2::new(0.0, 0.0), 2.0),
                ObstacleDef::rect("wall", Vec2::new(8.0, 0.0), 0.5, 6.0, 0.0),
            ],
        )
    }

    fn path_len(from: Vec2, path: &[Vec2]) -> f32 {
        let mut cur = from;
        let mut total = 0.0;
        for &p in path {
            total += cur.distance_to(p);
            cur = p;
        }
        total
    }

    #[test]
    fn shapes_measure_signed_distance_and_rotated_rects_follow_godot() {
        let c = ObstacleDef::circle("rock", Vec2::new(1.0, 1.0), 1.0);
        assert!((c.distance(Vec2::new(4.0, 1.0)) - 2.0).abs() < 1e-5);
        assert!(c.distance(Vec2::new(1.2, 1.0)) < 0.0);
        let r = ObstacleDef::rect("wall", Vec2::ZERO, 2.0, 0.5, 90.0);
        // Turned 90 deg: the long side now runs along world Z.
        assert!(r.distance(Vec2::new(0.0, 1.9)) < 0.0);
        assert!(r.distance(Vec2::new(1.9, 0.0)) > 1.0);
        assert!((r.distance(Vec2::new(0.0, 3.0)) - 1.0).abs() < 1e-4);
        let out = r.push_out(Vec2::new(0.1, 0.0), 0.5);
        assert!(
            (r.distance(out) - 0.5).abs() < 1e-4,
            "pushed to the clearance"
        );
    }

    #[test]
    fn segments_and_line_of_sight_respect_obstacles() {
        let nav = pillar_map();
        let (west, east) = (Vec2::new(-5.0, 0.0), Vec2::new(5.0, 0.0));
        assert!(!nav.segment_clear(west, east));
        assert!(!nav.line_of_sight(west, east));
        assert!(
            nav.line_of_sight(Vec2::new(-5.0, 2.2), Vec2::new(5.0, 2.2)),
            "grazes past the pillar"
        );
        assert!(
            !nav.segment_clear(Vec2::new(-5.0, 2.2), Vec2::new(5.0, 2.2)),
            "too tight to walk"
        );
        assert!(nav.segment_clear(Vec2::new(-5.0, 4.0), Vec2::new(5.0, 4.0)));
        assert!(
            !nav.line_of_sight(Vec2::new(6.0, 3.0), Vec2::new(10.0, 3.0)),
            "the wall blocks sight"
        );
    }

    #[test]
    fn resolve_pushes_points_out_of_obstacles_and_back_into_the_arena() {
        let nav = pillar_map();
        let p = nav.resolve(Vec2::new(0.3, 0.1));
        assert!(nav.is_walkable(p) && p.distance_to(Vec2::ZERO) < 2.0 + AGENT_RADIUS + 0.05);
        let w = nav.resolve(Vec2::new(8.1, 2.0));
        assert!(nav.is_walkable(w) && (w.x - 8.0).abs() > 0.5);
        assert_eq!(nav.resolve(Vec2::new(99.0, -99.0)), Vec2::new(20.0, -20.0));
    }

    #[test]
    fn paths_walk_around_obstacles_smoothly_and_deterministically() {
        let nav = pillar_map();
        let (from, to) = (Vec2::new(-5.0, 0.0), Vec2::new(5.0, 0.0));
        let path = nav.find_path(from, to);
        assert_eq!(*path.last().unwrap(), to);
        assert!(
            path.len() <= 4,
            "string pulling keeps a few corners: {path:?}"
        );
        let mut cur = from;
        for &p in &path {
            assert!(
                nav.segment_clear(cur, p),
                "{cur:?} -> {p:?} cuts through the pillar"
            );
            cur = p;
        }
        let len = path_len(from, &path);
        assert!(len > 10.0 && len < 14.0, "a short detour ({len:.1} m)");
        assert_eq!(path, nav.find_path(from, to));
        assert_eq!(
            nav.find_path(from, Vec2::new(-5.0, 6.0)),
            vec![Vec2::new(-5.0, 6.0)],
            "clear lines skip A*"
        );
    }

    #[test]
    fn unreachable_goals_end_at_the_closest_reachable_point() {
        // A closed box of walls around (10, 10).
        let walls = vec![
            ObstacleDef::rect("wall", Vec2::new(10.0, 7.0), 3.5, 0.5, 0.0),
            ObstacleDef::rect("wall", Vec2::new(10.0, 13.0), 3.5, 0.5, 0.0),
            ObstacleDef::rect("wall", Vec2::new(7.0, 10.0), 0.5, 3.5, 0.0),
            ObstacleDef::rect("wall", Vec2::new(13.0, 10.0), 0.5, 3.5, 0.0),
        ];
        let nav = NavMap::new(20.0, walls);
        let inside = Vec2::new(10.0, 10.0);
        assert!(!nav.is_reachable(Vec2::ZERO, inside));
        assert!(nav.is_reachable(Vec2::ZERO, Vec2::new(-10.0, 15.0)));
        let path = nav.find_path(Vec2::ZERO, inside);
        let end = *path.last().unwrap();
        assert!(
            end.distance_to(inside) < 4.6 && nav.is_walkable(end),
            "stops against the box: {end:?}"
        );
    }

    #[test]
    fn followers_walk_the_route_and_do_not_replan_for_unreachable_goals() {
        let nav = pillar_map();
        let mut f = PathFollower::default();
        let mut pos = Vec2::new(-5.0, 0.0);
        let goal = Vec2::new(5.0, 0.0);
        for _ in 0..200 {
            let next = f.advance(&nav, pos, goal, 0.2);
            assert!(
                nav.segment_clear(pos, next) && nav.is_walkable(next),
                "{pos:?} -> {next:?}"
            );
            pos = next;
        }
        assert_eq!(pos, goal);

        let boxed = NavMap::new(
            20.0,
            vec![
                ObstacleDef::rect("wall", Vec2::new(10.0, 7.0), 3.5, 0.5, 0.0),
                ObstacleDef::rect("wall", Vec2::new(10.0, 13.0), 3.5, 0.5, 0.0),
                ObstacleDef::rect("wall", Vec2::new(7.0, 10.0), 0.5, 3.5, 0.0),
                ObstacleDef::rect("wall", Vec2::new(13.0, 10.0), 0.5, 3.5, 0.0),
            ],
        );
        let mut f = PathFollower::default();
        let mut pos = Vec2::ZERO;
        for _ in 0..400 {
            pos = f.advance(&boxed, pos, Vec2::new(10.0, 10.0), 0.25);
        }
        assert!(f.exhausted && boxed.is_walkable(pos));
        assert_eq!(
            f.advance(&boxed, pos, Vec2::new(10.0, 10.0), 0.25),
            pos,
            "waits instead of re-planning"
        );
    }

    /// A grid step that clips a corner (the Ashen Road standing stone) used to be planned anew
    /// every tick: the hero shuffled 10 cm back and forth forever instead of walking round.
    #[test]
    fn a_follower_never_shuffles_beside_a_corner_the_grid_would_cut() {
        let nav = NavMap::new(
            40.0,
            vec![ObstacleDef::rect(
                "standing_stone",
                Vec2::new(5.99, 22.76),
                0.45,
                0.35,
                50.4,
            )],
        );
        let goal = Vec2::new(5.09, 23.75);
        let mut f = PathFollower::default();
        let mut pos = Vec2::new(6.68, 23.19);
        let mut last_dir: Option<Vec2> = None;
        for _ in 0..60 {
            let next = f.advance(&nav, pos, goal, 6.5 / 30.0);
            assert!(
                nav.segment_clear(pos, next) && nav.is_walkable(next),
                "{pos:?} -> {next:?}"
            );
            let d = next - pos;
            if d.length() > 1e-3 {
                let dir = d.normalized();
                if let Some(l) = last_dir {
                    assert!(l.x * dir.x + l.z * dir.z > -0.5, "turned back at {pos:?}");
                }
                last_dir = Some(dir);
            }
            pos = next;
        }
        assert_eq!(pos, goal);
    }

    #[test]
    fn walk_orders_on_scenery_stop_on_the_side_facing_the_hero() {
        let nav = NavMap::new(20.0, vec![ObstacleDef::circle("boulder", Vec2::ZERO, 1.5)]);
        // Just past the centre: the nearest edge is the far one, but the hero is south.
        let p = Vec2::new(0.0, 0.2);
        assert!(nav.resolve(p).z > 1.5);
        let near = nav.resolve_toward(p, Vec2::new(0.0, -4.0));
        assert!(
            nav.is_walkable(near) && near.z < -1.5 && near.z > -2.1,
            "{near:?}"
        );
        let open = Vec2::new(3.0, 3.0);
        assert_eq!(nav.resolve_toward(open, Vec2::ZERO), open);
    }
}
