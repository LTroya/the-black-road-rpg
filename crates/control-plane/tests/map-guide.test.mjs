import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url));
const atlas = JSON.parse(read('resources/images/maps/atlas.json'));
const manifest = JSON.parse(read('public/build/manifest.json'));

function asset(slug, name) {
    const path = `resources/images/maps/${slug}/${name}`;
    assert.ok(manifest[path], `Missing from Vite build: ${path}`);
    const data = read(`public/build/${manifest[path].file}`);
    assert.ok(data.equals(read(path)), `Outdated asset: ${path}`);
    return data;
}

test('the map page ships a chart, every landmark, and the full enemy lineup', () => {
    assert.ok(manifest['resources/js/pages/MapGuide.tsx']);
    for (const [slug, { span, gate, landmarks, creatures }] of Object.entries(atlas)) {
        const ids = landmarks.map(({ id }) => id);
        assert.equal(ids.length, new Set(ids).size);
        assert.ok(Math.max(Math.abs(gate.x), Math.abs(gate.z)) < span / 2);
        for (const { id, name, kind, note, label } of landmarks) {
            assert.ok(id && (name || label) && kind && note);
            if (label) assert.ok(Math.max(Math.abs(label.x), Math.abs(label.z)) < span / 2);
        }
        const feature = Object.keys(creatures).length ? 'ground-slam' : 'fountain';
        const plates = ['cover', 'preview', 'overhead', 'game-map', feature, ...ids, ...Object.keys(creatures)];
        for (const name of plates) {
            const image = asset(slug, `${name}.webp`);
            assert.equal(image.toString('ascii', 8, 12), 'WEBP', name);
        }
    }
});

test('the tour and combat footage can start before the whole movie downloads', () => {
    for (const [slug, { creatures }] of Object.entries(atlas)) {
        const movies = Object.keys(creatures).length ? ['tour.mp4', 'choir.mp4', 'dodge.mp4'] : ['tour.mp4'];
        for (const movie of movies) {
            const video = asset(slug, movie);
            assert.equal(video.toString('ascii', 4, 8), 'ftyp');
            assert.ok(video.indexOf('moov') > 0 && video.indexOf('moov') < video.indexOf('mdat'), movie);
        }
    }
});

test('the two later lineups ship as artwork separately from playable chapters', () => {
    const studies = JSON.parse(read('resources/images/maps/concepts.json'));
    const playable = new Set(Object.values(atlas).map((page) => page.chapter));
    for (const { chapter, family, image, lineup, setting } of studies) {
        assert.ok(family && setting && lineup);
        assert.ok(!playable.has(chapter), `Move the published map ${chapter} out of the concept list`);
        assert.equal(asset('concepts', image).toString('ascii', 8, 12), 'WEBP');
    }
});
