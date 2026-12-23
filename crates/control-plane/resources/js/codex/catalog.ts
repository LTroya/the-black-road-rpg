import catalog from '../../images/codex/catalog.json';

export const forms = { hero: 'Hero', boss: 'Boss', evolution: 'Evolution' };
export type Form = keyof typeof forms;
export type PlayableForm = Exclude<Form, 'boss'>;
export const formKeys = Object.keys(forms) as Form[];
export type Chapter = (typeof catalog)[number];
export const chapters = catalog;

export interface ClassInfo {
    role: string;
    resource: string;
    abilities: {
        id: string;
        vfx_id: string;
        slot: string;
        name: string;
        description: string;
        cooldown: number;
        cost: number;
    }[];
}

const assets = import.meta.glob<string>('../../images/codex/**/*.webp', {
    eager: true,
    import: 'default',
    query: '?url&no-inline',
});

export function art(path: string) {
    return assets[`../../images/codex/${path}.webp`];
}

export function chapterUrl(chapter: Chapter, form: Form = 'hero') {
    const query = new URLSearchParams({ class: chapter.slug });
    if (form !== 'hero') query.set('form', form);
    return `/heroes?${query}`;
}

export function selection(url: string) {
    const query = new URL(url, 'https://localhost').searchParams;
    const slug = query.get('class') ?? '';
    const chapter = chapters.find((entry) => entry.slug === slug || entry.aliases?.includes(slug)) ?? chapters[0];
    const form = formKeys.find((key) => key === query.get('form')) ?? 'hero';
    return { chapter, form, animation: query.get('animation') };
}
