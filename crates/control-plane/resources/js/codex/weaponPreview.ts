import {
    AdditiveBlending,
    BufferAttribute,
    BufferGeometry,
    Color,
    DoubleSide,
    Group,
    Mesh,
    MeshBasicMaterial,
    OctahedronGeometry,
    Vector3,
    type Object3D,
} from 'three';

interface Trail {
    tip: string;
    color: string;
    start: number;
    end: number;
    lifetime?: number;
}

interface Kit {
    blade_trails?: Record<string, Trail>;
    projectile?: { socket: string; mesh?: string; color: string };
}

const samplesPerSecond = 120;
const z = new Vector3(0, 0, 1);

function swordRibbon() {
    const capacity = 34; // 0.25 s maximum life at 120 Hz, plus the ends
    const vertices = new BufferAttribute(new Float32Array(capacity * 4 * 3), 3);
    const shades = new BufferAttribute(new Float32Array(capacity * 4 * 4), 4);
    const index = [];
    for (let i = 4; i < capacity * 4; i += 4) {
        for (const j of [i, i + 2]) index.push(j - 4, j - 3, j, j - 3, j, j + 1);
    }
    const geo = new BufferGeometry();
    geo.setAttribute('position', vertices);
    geo.setAttribute('color', shades);
    geo.setIndex(index);
    const mesh = new Mesh(
        geo,
        new MeshBasicMaterial({
            blending: AdditiveBlending,
            transparent: true,
            depthWrite: false,
            side: DoubleSide,
            vertexColors: true,
        }),
    );
    mesh.frustumCulled = false;
    const v = new Vector3();
    const cut = new Vector3();
    const edge = new Vector3();
    let count = 0;
    return {
        mesh,
        begin() {
            count = 0;
        },
        point(tip: Vector3, grip: Vector3, prior: Vector3, fade: number, color: Color, hot: Color) {
            const n = count * 4;
            cut.subVectors(tip, prior).normalize();
            edge.subVectors(grip, tip).addScaledVector(cut, -edge.dot(cut));
            if (edge.lengthSq() < 0.025) edge.set(0, 1, 0);
            edge.normalize().multiplyScalar(0.022 * fade);
            v.lerpVectors(tip, grip, 0.68 * fade).toArray(vertices.array, n * 3);
            tip.toArray(vertices.array, (n + 1) * 3);
            v.subVectors(tip, edge).toArray(vertices.array, (n + 2) * 3);
            v.addVectors(tip, edge).toArray(vertices.array, (n + 3) * 3);
            shades.setXYZW(n, color.r, color.g, color.b, 0);
            shades.setXYZW(n + 1, color.r, color.g, color.b, 0.68 * fade);
            for (const i of [2, 3]) shades.setXYZW(n + i, hot.r, hot.g, hot.b, 0.92 * fade);
            count++;
        },
        finish() {
            mesh.visible = count > 1;
            geo.setDrawRange(0, Math.max(0, count - 1) * 12);
            vertices.needsUpdate = shades.needsUpdate = true;
        },
    };
}

export function weaponPreview(root: Group, kit: Kit, pose: (name: string, time: number) => void) {
    const group = new Group();
    const blade = swordRibbon();
    const light = new Mesh(
        new OctahedronGeometry(1, 1),
        new MeshBasicMaterial({
            transparent: true,
            blending: AdditiveBlending,
            depthWrite: false,
        }),
    );
    const glow = new Mesh(light.geometry, light.material.clone());
    glow.material.opacity = 0.33;
    light.add(glow);
    glow.scale.setScalar(1.85);
    group.add(blade.mesh, light);
    const launch = kit.projectile;
    const socket = launch && root.getObjectByName(launch.socket);
    let arrow: Mesh | undefined;
    if (launch?.mesh) {
        root.traverse((node) => {
            if (node instanceof Mesh && (node.userData.name === launch.mesh || node.name === launch.mesh)) {
                // The equipped arrow is skinned. Its unskinned geometry points along +Z.
                const geo = node.geometry.clone();
                geo.computeBoundingBox();
                const box = geo.boundingBox!;
                const centre = box.getCenter(new Vector3());
                geo.translate(-centre.x, -centre.y, -box.max.z);
                arrow = new Mesh(geo, node.material);
                arrow.scale.set(1.25, 1.25, 1);
                group.add(arrow);
            }
        });
    }
    const tip = new Vector3();
    const start = new Vector3();
    const end = new Vector3(0, 1, 2.5);
    const launchPoints = new Map<string, Vector3>();
    const paths = new Map<string, { time: number; point: Vector3; grip: Vector3 }[]>();
    function sample(name: string, time: number, node: Object3D) {
        pose(name, time);
        return node.getWorldPosition(new Vector3());
    }
    function drawBlade(name: string, trail: Trail, time: number) {
        const node = root.getObjectByName(trail.tip);
        const life = trail.lifetime ?? 0.115;
        if (!node?.parent || time < trail.start || time > trail.end + life) return;
        // Cache measured poses once. Reverse scrubbing and form swaps have the
        // same ribbon as forward playback, without a second animation clock.
        let path = paths.get(name);
        if (!path) {
            path = [];
            const count = Math.ceil((trail.end - trail.start) * samplesPerSecond);
            for (let i = 0; i <= count; i++) {
                const t = trail.start + ((trail.end - trail.start) * i) / count;
                const point = sample(name, t, node);
                path.push({ time: t, point, grip: node.parent.getWorldPosition(new Vector3()) });
            }
            paths.set(name, path);
        }
        const color = new Color('#' + trail.color);
        const hot = color.clone().lerp(new Color(0xffffff), 0.56);
        blade.begin();
        for (const [i, p] of path.entries()) {
            if (p.time > time || p.time < time - life) continue;
            blade.point(p.point, p.grip, path[Math.max(0, i - 1)].point, 1 - (time - p.time) / life, color, hot);
        }
        blade.finish();
    }
    return {
        group,
        draw(name: string, time: number, cue: number | undefined, effects: boolean) {
            light.visible = blade.mesh.visible = false;
            if (arrow) arrow.visible = false;
            const trail = kit.blade_trails?.[name];
            if (effects && trail) drawBlade(name, trail, time);
            start.set(0, 1.2, 0.25);
            if (effects && cue !== undefined && time >= cue && socket && launch) {
                if (!launchPoints.has(name)) launchPoints.set(name, sample(name, cue, socket));
                start.copy(launchPoints.get(name)!);
                if (name === 'Attack_Cast') {
                    end.y = arrow ? start.y : 1;
                    const travel = arrow ? 0.26 : 0.19;
                    const u = Math.min((time - cue) / travel, 1);
                    const age = time - cue - travel;
                    tip.lerpVectors(start, end, u);
                    if (arrow) {
                        tip.y += 0.4 * u * (1 - u);
                        arrow.visible = age < 0.19;
                        arrow.position.copy(tip);
                        const tangent = end.clone().sub(start);
                        tangent.y += 0.4 * (1 - 2 * u);
                        arrow.quaternion.setFromUnitVectors(z, tangent.normalize());
                    }
                    light.visible = age < 0.16;
                    light.position.copy(tip);
                    light.scale.setScalar(age < 0 ? (arrow ? 0.025 : 0.108) : 0.18 * (1 - age / 0.16));
                    glow.material.color.set('#' + launch.color);
                    light.material.color.copy(glow.material.color).lerp(new Color(0xffffff), 0.51);
                }
            }
            // Restore the desired pose after any socket samples.
            pose(name, time);
            return start;
        },
        dispose() {
            blade.mesh.geometry.dispose();
            blade.mesh.material.dispose();
            arrow?.geometry.dispose();
            light.geometry.dispose();
            light.material.dispose();
            glow.material.dispose();
            group.clear();
        },
    };
}
