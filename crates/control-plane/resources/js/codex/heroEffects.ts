import {
    AdditiveBlending,
    BufferAttribute,
    BufferGeometry,
    DoubleSide,
    Group,
    Mesh,
    ShaderMaterial,
    Vector3,
} from 'three';
import art from '../../../../../client-godot/assets/vfx/hero_effects.json';
export { default as effectUrl } from '../../../../../client-godot/assets/vfx/hero_effects.bin?url';

type Layers = Record<string, number>;
type Recipe = { stage: string; layers: Layers; windup: Layers };
const recipes: Record<string, Recipe> = art.effects;
const forward = new Vector3(0, 0, 1);

// A stale cache or interrupted download can return a successful response
// without enough data for the attribute views. Still allow raw clip playback.
export function completeEffects(buffer: ArrayBuffer) {
    const last = art.meshes[art.meshes.length - 1];
    return art.version === 1 && buffer.byteLength === last.offset + 56 * last.vertices + 4 * last.indices;
}

// Same attribute planes as hero_effects.gd. No per-frame geometry uploads.
function readMesh(buffer: ArrayBuffer, index: number) {
    const { vertices, offset, indices } = art.meshes[index];
    const geometry = new BufferGeometry();
    let cursor = offset;
    for (const [key, size] of [
        ['position', 3],
        ['peak', 2],
        ['birth', 4],
        ['ending', 4],
    ] as const) {
        geometry.setAttribute(key, new BufferAttribute(new Float32Array(buffer, cursor, vertices * size), size));
        cursor += vertices * size * 4;
    }
    geometry.setAttribute('ink', new BufferAttribute(new Uint8Array(buffer, cursor, vertices * 4), 4, true));
    geometry.setIndex(new BufferAttribute(new Uint32Array(buffer, cursor + vertices * 4, indices), 1));
    return geometry;
}

// Keep in step with hero_effect.gdshader. Colors are already in display space.
function paint() {
    return new ShaderMaterial({
        uniforms: { age: { value: 0 } },
        transparent: true,
        depthWrite: false,
        side: DoubleSide,
        forceSinglePass: true,
        blending: AdditiveBlending,
        vertexShader: `
            attribute vec2 peak;
            attribute vec4 birth, ending, ink;
            uniform float age;
            varying vec4 tint;
            void main() {
                float opening = clamp((age - birth.w) / max(0.001, peak.x - birth.w), 0.0, 1.0);
                float closing = clamp((age - peak.y) / max(0.001, ending.w - peak.y), 0.0, 1.0);
                vec3 p = mix(birth.xyz, position, opening * (2.0 - opening));
                p = mix(p, ending.xyz, closing * (2.0 - closing));
                tint = ink;
                tint.a *= smoothstep(0.0, 1.0, opening) * (1.0 - smoothstep(0.0, 1.0, closing));
                gl_Position = projectionMatrix * modelViewMatrix * vec4(p, 1.0);
            }`,
        fragmentShader: `
            varying vec4 tint;
            void main() { gl_FragColor = tint; }`,
    });
}

export function effectStage(id?: string) {
    return id ? recipes[id]?.stage : undefined;
}

export function effectTail(id: string | undefined, cue: number, duration: number) {
    const layers = id && recipes[id]?.layers;
    return layers
        ? Math.max(0, cue + Math.max(...Object.values(layers).map((i) => art.meshes[i].duration)) - duration)
        : 0;
}

export function spellPreview(buffer: ArrayBuffer) {
    const group = new Group();
    const material = paint();
    const meshes = new Map<number, BufferGeometry>();
    const target = new Vector3();
    const end = new Vector3();
    const direction = new Vector3();
    let active: Layers | undefined;
    let ray: Mesh | undefined;

    // This is a small turntable. The same silhouettes fit a sample target in
    // front of the hero, without claiming to represent actual combat distances.
    function assemble({ stage }: Recipe, layers: Layers) {
        active = layers;
        group.clear();
        ray = undefined;
        const reach = stage === 'field' ? 1.15 : stage === 'self' ? 0 : stage === 'aim' ? 2.35 : 1.64;
        target.set(0, 0, reach);
        end.copy(target).y = 1;
        for (const [anchor, index] of Object.entries(layers)) {
            if (anchor === 'ray' && !reach) continue;
            let geo = meshes.get(index);
            if (!geo) {
                geo = readMesh(buffer, index);
                meshes.set(index, geo);
            }
            const layer = new Mesh(geo, material);
            layer.name = anchor;
            layer.frustumCulled = false;
            if (anchor === 'ray') ray = layer;
            if (anchor === 'hit') layer.position.copy(end);
            if (anchor === 'point' || anchor === 'field') layer.position.copy(target);
            if (anchor === 'fan') layer.scale.set(2.08, 1, 2.08);
            if (anchor === 'field') layer.scale.set(1.58, 0.78, 1.58);
            group.add(layer);
        }
    }

    return {
        group,
        show(id: string | undefined, time: number, cue: number, release: Vector3) {
            const recipe = id && recipes[id];
            group.visible = !!recipe;
            if (!recipe) return;
            const charging = time < cue;
            const layers = charging ? recipe.windup : recipe.layers;
            if (active !== layers) assemble(recipe, layers);
            material.uniforms.age.value = charging ? time / cue : time - cue;
            if (ray) {
                ray.position.copy(release);
                direction.subVectors(end, release);
                const distance = direction.length();
                ray.quaternion.setFromUnitVectors(forward, direction.normalize());
                ray.scale.set(1, 1, distance);
            }
        },
        dispose() {
            group.clear();
            for (const geometry of meshes.values()) geometry.dispose();
            material.dispose();
        },
    };
}
