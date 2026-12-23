import {
    AnimationMixer,
    DirectionalLight,
    HemisphereLight,
    Mesh,
    OrthographicCamera,
    PCFShadowMap,
    PlaneGeometry,
    Scene,
    ShadowMaterial,
    SkinnedMesh,
    Texture,
    WebGLRenderer,
    type AnimationAction,
    type AnimationClip,
    type Group,
    type Material,
} from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import type { Chapter, ClassInfo } from './catalog';
import { completeEffects, effectStage, effectTail, effectUrl, spellPreview } from './heroEffects';
import { weaponPreview } from './weaponPreview';

export interface Motion {
    name: string;
    duration: number;
    cue?: number;
    vfx?: string;
    tail: number;
}

async function download(url: string, signal: AbortSignal) {
    async function request() {
        const response = await fetch(url, { signal });
        if (!response.ok) throw new Error(`Model request failed (${response.status})`);
        return response.arrayBuffer();
    }
    try {
        return await request();
    } catch (error) {
        // A connection can drop even after headers arrive. Retry one interrupted
        // transfer, but never a cancelled form switch, HTTP error or invalid GLB.
        if (!(error instanceof TypeError) || signal.aborted || !navigator.onLine) throw error;
        return request();
    }
}

function release(root: Group) {
    const materials = new Set<Material>();
    const textures = new Set<Texture>();
    root.traverse((object) => {
        if (object instanceof SkinnedMesh) object.skeleton.dispose();
        if (object instanceof Mesh) {
            object.geometry.dispose();
            for (const material of [object.material].flat()) materials.add(material);
        }
    });
    for (const material of materials) {
        for (const value of Object.values(material)) {
            if (value instanceof Texture) textures.add(value);
        }
        material.dispose();
    }
    for (const texture of textures) {
        if (typeof ImageBitmap !== 'undefined' && texture.image instanceof ImageBitmap) texture.image.close();
        texture.dispose();
    }
}

function prepare(root: Group, clips: AnimationClip[], abilities: ClassInfo['abilities']) {
    let kit: Record<string, unknown> = {};
    root.traverse((part) => {
        if (part.userData.impact_seconds) kit = part.userData;
        if (part instanceof Mesh) {
            part.castShadow = true;
            part.frustumCulled = false;
        }
    });
    const mixer = new AnimationMixer(root);
    const actions = new Map(clips.map((clip) => [clip.name, mixer.clipAction(clip)]));
    const cues = (kit.impact_seconds ?? {}) as Record<string, number>;
    const motions = clips.map(({ name, duration }) => {
        const vfx = abilities.find((ability) => ability.id.endsWith('_' + name.toLowerCase()))?.vfx_id;
        const cue = cues[name];
        return { name, duration, cue, vfx, tail: effectTail(vfx, cue, duration) };
    });
    let active: AnimationAction | undefined;
    const weapon = weaponPreview(root, kit, (name, time) => {
        const next = actions.get(name);
        if (!next) return;
        if (active !== next) {
            active?.stop();
            active = next.play();
            // The timeline owns the clock, including reverse scrubbing and the exact final pose.
            active.paused = true;
        }
        active.time = Math.min(time, active.getClip().duration);
        mixer.update(0);
    });
    return {
        root,
        motions,
        weapon,
        dispose() {
            weapon.dispose();
            mixer.stopAllAction();
            mixer.uncacheRoot(root);
            release(root);
        },
    };
}

export function createStage(canvas: HTMLCanvasElement, framing: Chapter['framing'], abilities: ClassInfo['abilities']) {
    const context = canvas.getContext('webgl2', { alpha: true, antialias: true, premultipliedAlpha: true });
    if (!context) throw new Error('WebGL 2 unavailable');
    const renderer = new WebGLRenderer({ canvas, context, alpha: true, antialias: true });
    renderer.shadowMap.enabled = true;
    renderer.shadowMap.type = PCFShadowMap;

    const scene = new Scene();
    const camera = new OrthographicCamera(-2, 2, 2, -2, 0.1, 30);
    const key = new DirectionalLight(0xffedd4, 2.55);
    key.position.set(-3, 5, 4);
    key.castShadow = true;
    key.shadow.mapSize.set(1024, 1024);
    Object.assign(key.shadow.camera, { left: -3, right: 3, top: 3, bottom: -3, far: 16 });
    key.shadow.normalBias = 0.012;
    const edge = new DirectionalLight(0xffdda4, 2.65);
    edge.position.set(3, 4, -3);
    const floor = new Mesh(new PlaneGeometry(16, 16), new ShadowMaterial({ opacity: 0.58 }));
    floor.rotation.x = -Math.PI / 2;
    floor.receiveShadow = true;
    scene.add(key, edge, new HemisphereLight(0xfff7f1, 0xbbb7d3, 1.48), floor);

    // Keep at most the two forms of this chapter, and only load the second when requested.
    const models = new Map<string, ReturnType<typeof prepare>>();
    let current: ReturnType<typeof prepare> | undefined;
    let spells: ReturnType<typeof spellPreview> | undefined;
    let yaw = -0.52;
    let elevated = false;
    let moving = false;
    let stage: string | undefined;

    function frame() {
        const { clientWidth: width, clientHeight: height } = canvas;
        if (!width || !height) return;
        const ratio = width / height;
        const pitch = (elevated ? 44 : 10) * (Math.PI / 180);
        // The same camera envelope covers both forms. Leave space for a raised weapon
        // when viewed from behind, and for the reach of a side-on swing on narrow screens.
        const back = (1 - Math.cos(yaw)) / 2;
        const side = Math.abs(Math.sin(yaw));
        const span = moving ? framing.front + (framing.side - framing.front) * side : 2.1 + 0.86 * side;
        const offset =
            stage === 'aim' ? 1 : stage === 'field' || stage === 'fan' ? 0.65 : stage && stage !== 'self' ? 0.49 : 0;
        // Keep the same view with effects turned off, including the extra
        // headroom for high casting poses and the tips of the unfolding wings.
        const center = elevated ? 0.93 + 0.52 * back : stage ? 1.31 : moving ? 1.12 + 0.08 * back : 0.99;
        const heightUnits = Math.max(
            (moving ? framing.height : 2.44) + (elevated ? 0.63 : 0),
            span / ratio,
            stage ? (elevated ? 4.48 : stage === 'self' ? 3.96 : 3.69) : 0,
            stage ? (stage === 'self' ? 4.22 : 3.56 + offset * side * 1.36) / ratio : 0,
        );
        camera.top = heightUnits / 2;
        camera.bottom = -camera.top;
        camera.right = camera.top * ratio;
        camera.left = -camera.right;
        camera.position.set(
            8 * Math.sin(yaw) * Math.cos(pitch),
            center + 8 * Math.sin(pitch),
            offset + 8 * Math.cos(yaw) * Math.cos(pitch),
        );
        camera.lookAt(0, center, offset);
        camera.updateProjectionMatrix();
        if (current) renderer.render(scene, camera);
    }

    const observer = new ResizeObserver(() => {
        const { clientWidth, clientHeight } = canvas;
        if (!clientWidth || !clientHeight) return;
        renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
        renderer.setSize(clientWidth, clientHeight, false);
        frame();
    });
    observer.observe(canvas);

    return {
        async load(url: string, signal: AbortSignal): Promise<Motion[]> {
            let model = models.get(url);
            // Optional art loads only in the dialog. An interrupted effects
            // download must still leave the raw animation available.
            const art = spells ? undefined : download(effectUrl, signal).catch(() => undefined);
            if (!model) {
                const gltf = await new GLTFLoader().parseAsync(await download(url, signal), '');
                if (signal.aborted) {
                    release(gltf.scene);
                    signal.throwIfAborted();
                }
                model = prepare(gltf.scene, gltf.animations, abilities);
                models.set(url, model);
            }
            const bytes = await art;
            signal.throwIfAborted();
            if (!spells && bytes && completeEffects(bytes)) {
                spells = spellPreview(bytes);
                scene.add(spells.group);
            }
            if (current) scene.remove(current.root, current.weapon.group);
            current = model;
            scene.add(model.root, model.weapon.group);
            return model.motions;
        },
        hasEffects() {
            return !!spells;
        },
        draw(motion: Motion, time: number, effects: boolean) {
            if (!current) return;
            const { name, vfx, cue } = motion;
            const release = current.weapon.draw(name, time, cue, effects);
            spells?.show(effects ? vfx : undefined, time, cue ?? 0, release);
            const extended = name !== 'Idle' && name !== 'Run';
            const next = name === 'Attack_Cast' ? 'aim' : effectStage(vfx);
            if (moving !== extended || stage !== next) {
                moving = extended;
                stage = next;
                frame();
            } else {
                renderer.render(scene, camera);
            }
        },
        rotate(radians: number) {
            yaw += radians;
            frame();
        },
        view(game: boolean) {
            elevated = game;
            yaw = -0.52;
            frame();
        },
        dispose() {
            observer.disconnect();
            spells?.dispose();
            for (const model of models.values()) model.dispose();
            key.shadow.dispose();
            floor.geometry.dispose();
            floor.material.dispose();
            renderer.dispose();
        },
    };
}

export type Stage = ReturnType<typeof createStage>;
