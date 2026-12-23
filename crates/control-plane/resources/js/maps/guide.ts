import atlas from '../../images/maps/atlas.json';

export interface Point {
    x: number;
    z: number;
}

interface Area {
    slug: string;
    title: string;
    sideMetres: number;
    neighbours: { slug: string; title: string }[];
    waypoint: Point;
    destinations: string[];
}

export interface Outpost extends Area {
    isSafeTown: true;
    sites: { service: string; display_name: string; pos: Point; hint: string }[];
}

export interface Guide extends Area {
    isSafeTown: false;
    levelMin: number;
    levelMax: number;
    camps: Record<string, { pos: Point; occupants: Record<string, number>; elite: boolean }>;
    enemies: {
        rig: string;
        name: string;
        rank: 'normal' | 'elite' | 'boss';
        level: number;
        count: number;
        hp: number;
    }[];
    bossPosition: Point;
    partyHp: number[];
    phases: {
        name: string;
        hpBelow: number;
        recoverySecs: number;
        skills: string[];
        summons: { name: string; count: number; onEnter: boolean; everySecs: number }[];
    }[];
    quests: {
        name: string;
        level: number;
        objectives: string[];
        requires: string[];
        xp: number;
        gold: number;
        items: string[];
    }[];
}

interface Chapter {
    chapter: string;
    family: string;
    intro: string;
    span: number;
    gate: Point;
    landmarks: { id: string; name?: string; kind: string; note: string; label?: Point }[];
    creatures: Record<string, { name: string; note: string }>;
    tactics: Record<string, string>;
}

export const chapters: Record<string, Chapter> = atlas;

const files = import.meta.glob<string>('../../images/maps/**/*.{webp,mp4}', {
    eager: true,
    import: 'default',
    query: '?url&no-inline',
});

export function media(slug: string, file: string) {
    return files[`../../images/maps/${slug}/${file}`];
}

export function mapLink(slug: string) {
    return `/maps/${slug}`;
}

export type View = { image: string; name: string } | { movie: string; name: string };
