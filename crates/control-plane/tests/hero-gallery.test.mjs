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
    for (const { rig, forms } of chapters) {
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
