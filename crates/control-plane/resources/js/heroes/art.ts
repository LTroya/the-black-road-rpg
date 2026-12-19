import review from '../../images/heroes/review.json';

export const { heroes, directions, pitch, motion, draws, columns } = review;
export type Hero = (typeof heroes)[number];
export type Edition = 'before' | 'after';

export const views = {
    front: 'Front',
    turn: 'Three-quarter',
    rear: 'Rear',
    overhead: 'Overhead',
    away: 'Facing away',
    action: 'Signature',
    battle: 'Combat view',
    run: 'Run',
    fall: 'Fall',
};
export type View = keyof typeof views;

// These are URLs to fingerprinted Vite assets. The browser fetches only the shots on screen.
const files = import.meta.glob<string>('../../images/heroes/**/*.webp', {
    eager: true,
    query: '?url&no-inline',
    import: 'default',
});

export function art(path: string) {
    return files[`../../images/heroes/${path}.webp`];
}

export function portrait(rig: string, edition: Edition = 'after', view: View = 'front') {
    return art(`${rig}/${edition}-${view}`);
}

export const archiveUrl = '/heroes/deprecated';

export function heroUrl(rig: string) {
    return `${archiveUrl}?hero=${encodeURIComponent(rig)}`;
}

export function formatCount(value: number) {
    return value.toLocaleString('en-US');
}
