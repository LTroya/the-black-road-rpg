import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import test from 'node:test';

const root = new URL('../', import.meta.url);
const read = (path) => readFileSync(new URL(path, root));
const chapters = JSON.parse(read('resources/images/codex/catalog.json').toString());
const review = JSON.parse(read('resources/images/heroes/review.json').toString());
const manifest = JSON.parse(read('public/build/manifest.json').toString());

function checkImage(path, folder = 'heroes') {
    const source = `resources/images/${folder}/${path}.webp`;
    const entry = manifest[source];
    assert.ok(entry, `Missing from Vite build: ${source}`);
    const image = read(`public/build/${entry.file}`);
    assert.equal(image.toString('ascii', 8, 12), 'WEBP', entry.file);
    assert.ok(image.equals(read(source)), `Outdated asset: ${source}`);
}

test('every gallery entry has a unique link, three complete designs, portraits and a lineup', () => {
    assert.ok(chapters.length);
    const slugs = chapters.flatMap(({ slug, aliases = [] }) => [slug, ...aliases]);
    assert.equal(new Set(slugs).size, slugs.length);
    for (const slug of slugs) assert.match(slug, /^[a-z0-9-]+$/);
    assert.equal(new Set(chapters.map(({ rig }) => rig)).size, chapters.length);
    checkImage('courtyard', 'codex');
    for (const { rig, forms, framing, attacks } of chapters) {
        assert.ok(framing.height > 0 && framing.front > 0 && framing.side >= framing.front, rig);
        assert.ok(
            Object.values(attacks).every(({ name, note }) => name && note),
            rig,
        );
        checkImage(`${rig}/lineup`, 'codex');
        for (const key of ['hero', 'boss', 'evolution']) {
            const { name, summary, subject, detail, focus } = forms[key];
            assert.ok(name && summary && subject && detail, `${rig}/${key}`);
            assert.ok(focus.length === 2 || focus.length === 3);
            const [x, y, zoom = 1.8] = focus;
            assert.ok([x, y].every((n) => Number.isFinite(n) && n >= 0 && n <= 100));
            assert.ok(Number.isFinite(zoom) && zoom > 0);
            checkImage(`${rig}/${key}`, 'codex');
            checkImage(`${rig}/${key}-portrait`, 'codex');
        }
    }
});

test('Vite publishes the ability icons and separate current and deprecated gallery pages', () => {
    const icons = readdirSync(new URL('resources/images/codex/abilities/', root)).filter((f) => f.endsWith('.webp'));
    assert.ok(icons.length);
    for (const icon of icons) checkImage(`abilities/${icon.slice(0, -5)}`, 'codex');

    const gallery = manifest['resources/js/pages/Heroes.tsx'];
    const archive = manifest['resources/js/pages/DeprecatedHeroes.tsx'];
    assert.ok(gallery && archive);
    assert.notEqual(gallery.file, archive.file);
});

test('the current gallery loads the renderer on demand and ships only playable rigs', () => {
    const gallery = manifest['resources/js/pages/Heroes.tsx'];
    assert.ok(gallery.dynamicImports.includes('resources/js/codex/previewScene.ts'));
    const models = Object.keys(manifest).filter(
        (name) => name.endsWith('.glb') && gallery.assets.includes(manifest[name].file),
    );
    const expected = chapters.flatMap(({ rig }) =>
        [rig, `${rig}_evolution`].map((id) => `../../client-godot/assets/models/characters/${id}.glb`),
    );
    assert.deepEqual(models.sort(), expected.sort());
    for (const source of models) {
        const entry = manifest[source];
        assert.ok(read(`public/build/${entry.file}`).equals(read(source)), `Outdated animation export: ${source}`);
    }
});

test('the animation dialog loads one matching spell library for all playable forms', () => {
    const source = '../../client-godot/assets/vfx/hero_effects.bin';
    const binary = read(source);
    const entry = manifest[source].file;
    const catalog = JSON.parse(read('../../client-godot/assets/vfx/hero_effects.json').toString());
    assert.ok(read(`public/build/${entry}`).equals(binary));
    assert.ok(manifest['resources/js/codex/previewScene.ts'].assets.includes(entry));
    assert.ok(!manifest['resources/js/pages/Heroes.tsx'].assets.includes(entry));
    assert.equal(catalog.version, 1);
    assert.equal(Object.keys(catalog.effects).length, chapters.length * 4);
    let cursor = 0;
    for (const { offset, vertices, indices, duration } of catalog.meshes) {
        assert.equal(cursor, offset);
        assert.ok(vertices > 0 && indices > 0 && indices % 3 === 0 && duration > 0);
        cursor += vertices * 56;
        for (let i = 0; i < indices; i++, cursor += 4) assert.ok(binary.readUInt32LE(cursor) < vertices);
    }
    assert.equal(cursor, binary.length);
    for (const { layers, windup } of Object.values(catalog.effects)) {
        assert.ok(Object.keys(layers).length);
        for (const index of [...Object.values(layers), ...Object.values(windup)]) assert.ok(catalog.meshes[index]);
    }
});

test('Vite ships both editions of every hero and their direction sheets', () => {
    assert.ok(review.heroes.length);
    const rigs = review.heroes.flatMap(({ visual_rig_id, aliases = [] }) => [visual_rig_id, ...aliases]);
    assert.equal(new Set(rigs).size, rigs.length);
    for (const { visual_rig_id: rig } of review.heroes) {
        checkImage(`${rig}/directions`);
        for (const pose of ['front', 'turn', 'rear', 'overhead', 'away', 'action', 'battle', 'run', 'fall']) {
            checkImage(`${rig}/before-${pose}`);
            checkImage(`${rig}/after-${pose}`);
        }
    }
});

test('every motion clip has paired captures and retains its key poses', () => {
    for (const [clip, schedule] of Object.entries(review.motion.clips)) {
        checkImage(`motion/bake-${clip}`);
        checkImage(`motion/game-${clip}`);
        assert.ok(
            schedule.keys.every((frame) => schedule.selected.includes(frame)),
            clip,
        );
    }
});

test('the Godot and battlefield comparisons have full-size images', () => {
    checkImage('godot/before-front');
    for (const pose of ['front', 'overhead', 'rear', 'raise', 'slash', 'guard', 'bash', 'run', 'fall']) {
        checkImage(`godot/final-${pose}`);
    }
    for (const scene of Object.keys(review.draws)) checkImage(`encounter/${scene}`);
});
