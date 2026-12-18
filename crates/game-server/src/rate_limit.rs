//! Per-connection budget for inbound client frames (intents, pings, junk).
//!
//! A token bucket lets honest bursts through (hold-to-move sends ~9 frames/s, a panicked
//! player mashing hotkeys a few more) and drops anything beyond the sustained rate before it
//! reaches the room's command queue. Dropped frames build up a debt that drains at the same
//! rate; a client that keeps sending at more than twice the budget runs the debt past its
//! limit and is disconnected.

use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Forward the frame to the room.
    Allow,
    /// Over budget: ignore this frame.
    Drop,
    /// Sustained flood: disconnect the client.
    Kick,
}

#[derive(Debug, Clone)]
pub struct FrameBudget {
    capacity: f32,
    refill_per_sec: f32,
    tokens: f32,
    debt: f32,
    max_debt: f32,
    last: Instant,
}

impl FrameBudget {
    /// `burst` frames may arrive at once; `per_sec` is the sustained allowance.
    pub fn new(per_sec: f32, burst: u32, now: Instant) -> Self {
        let capacity = burst.max(1) as f32;
        Self {
            capacity,
            refill_per_sec: per_sec.max(1.0),
            tokens: capacity,
            debt: 0.0,
            max_debt: capacity * 3.0,
            last: now,
        }
    }

    pub fn check(&mut self, now: Instant) -> Verdict {
        let refill = now.saturating_duration_since(self.last).as_secs_f32() * self.refill_per_sec;
        self.last = now;
        self.tokens = (self.tokens + refill).min(self.capacity);
        self.debt = (self.debt - refill).max(0.0);

        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            return Verdict::Allow;
        }
        self.debt += 1.0;
        if self.debt > self.max_debt {
            Verdict::Kick
        } else {
            Verdict::Drop
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// Feeds `count` frames spaced evenly over `secs`, returning (allowed, dropped, kicked_at).
    fn feed(
        budget: &mut FrameBudget,
        start: Instant,
        count: u32,
        secs: f32,
    ) -> (u32, u32, Option<u32>) {
        let (mut allowed, mut dropped) = (0, 0);
        for i in 0..count {
            let at = start + Duration::from_secs_f32(secs * i as f32 / count as f32);
            match budget.check(at) {
                Verdict::Allow => allowed += 1,
                Verdict::Drop => dropped += 1,
                Verdict::Kick => return (allowed, dropped, Some(i)),
            }
        }
        (allowed, dropped, None)
    }

    #[test]
    fn honest_play_is_never_throttled() {
        let start = Instant::now();
        let mut budget = FrameBudget::new(20.0, 40, start);
        // A minute of hold-to-move (9/s) plus hotkey mashing (6/s).
        assert_eq!(feed(&mut budget, start, 15 * 60, 60.0), (900, 0, None));
    }

    #[test]
    fn bursts_pass_then_excess_is_dropped_without_a_kick() {
        let start = Instant::now();
        let mut budget = FrameBudget::new(20.0, 40, start);
        // 100 frames in 100 ms: the burst passes, the rest is dropped, no disconnect yet.
        let (allowed, dropped, kicked) = feed(&mut budget, start, 100, 0.1);
        assert!((40..=43).contains(&allowed), "{allowed}");
        assert_eq!(allowed + dropped, 100);
        assert_eq!(kicked, None);
    }

    #[test]
    fn a_sustained_flood_is_disconnected() {
        let start = Instant::now();
        let mut budget = FrameBudget::new(20.0, 40, start);
        // 200 frames/s, far past twice the budget: kicked within the first couple of seconds.
        let (_, _, kicked) = feed(&mut budget, start, 2000, 10.0);
        assert!(kicked.is_some_and(|i| i < 400), "{kicked:?}");
    }

    #[test]
    fn running_just_over_the_budget_only_drops() {
        let start = Instant::now();
        let mut budget = FrameBudget::new(20.0, 40, start);
        // 30 frames/s for a minute: ~20/s allowed, the debt drains as fast as it grows.
        let (allowed, dropped, kicked) = feed(&mut budget, start, 1800, 60.0);
        assert_eq!(kicked, None);
        assert!(dropped > 0 && allowed >= 1200, "{allowed} {dropped}");
    }
}
