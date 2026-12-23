import { Head, Link } from '@inertiajs/react';
import { useState } from 'react';
import { art, chapters } from '../codex/catalog';
import { Glyph } from '../codex/Glyph';
import { mapLink, media, type Guide } from './guide';

export type MapSession = Pick<Guide, 'slug' | 'title' | 'levelMin' | 'levelMax'> & {
    startLevel: number;
    isSafeTown: boolean;
};

export function MapStart({ map }: { map: MapSession }) {
    const [hero, setHero] = useState(chapters[0]);
    const [level, setLevel] = useState(map.startLevel);
    const path = mapLink(map.slug);
    const params = new URLSearchParams({ class: hero.slug, level: String(level) });

    return (
        <main className="relative isolate flex min-h-svh flex-col justify-center bg-[#0c0f13] text-[#fbf1db]">
            <Head title={`Choose a hero · ${map.title} · Black Road`} />
            <img
                src={media(map.slug, 'gate.webp')}
                alt=""
                className="absolute inset-0 -z-20 size-full object-cover opacity-45"
            />
            <div className="absolute inset-0 -z-10 bg-linear-to-b from-[#0c0f13]/60 via-[#0c0f13]/50 to-[#0c0f13]" />
            <div className="mx-auto w-[90%] max-w-7xl py-6 md:py-10">
                <Link
                    href={path}
                    className="inline-flex items-center gap-2 py-2 text-sm text-[#f1c788] hover:text-white"
                >
                    <Glyph name="back" size={18} /> Back to map guide
                </Link>
                <div className="mt-4 mb-6 flex flex-wrap items-end justify-between gap-4 lg:mt-8 lg:mb-9">
                    <div>
                        <p className="text-xs font-semibold tracking-[0.18em] text-[#f1c788] uppercase">
                            {map.title} · Solo
                        </p>
                        <h1 className="mt-2 font-serif text-5xl md:text-7xl">Choose your hero</h1>
                    </div>
                    <label className="flex items-center gap-4 text-base">
                        Starting level
                        <select
                            className="min-w-20 cursor-pointer rounded-sm border border-[#d7b070]/60 bg-[#101419] px-3 py-2 text-[#f1c788]"
                            value={level}
                            onChange={(e) => setLevel(Number(e.currentTarget.value))}
                        >
                            {Array.from({ length: map.levelMax - map.levelMin + 1 }, (_, i) => (
                                <option key={i} value={i + map.levelMin}>
                                    {i + map.levelMin}
                                </option>
                            ))}
                        </select>
                    </label>
                </div>
                <fieldset className="grid grid-cols-3 gap-2 md:grid-cols-6 md:gap-3">
                    <legend className="sr-only">Hero</legend>
                    {chapters.map((entry) => (
                        <label key={entry.slug} className="group cursor-pointer">
                            <input
                                type="radio"
                                name="hero"
                                className="peer sr-only"
                                value={entry.slug}
                                checked={entry === hero}
                                onChange={() => setHero(entry)}
                            />
                            <span className="flex h-full flex-col items-center justify-end gap-2 border border-[#f1c788]/25 bg-[#0c0f13]/80 px-1 py-3 transition-colors group-hover:border-[#f1c788]/75 peer-checked:border-[#f1c788] peer-checked:bg-[#372619]/85 peer-checked:text-[#ffda98] peer-focus-visible:outline-2 peer-focus-visible:outline-offset-4 peer-focus-visible:outline-white md:gap-5 md:px-3 md:py-6">
                                <img
                                    src={art(`${entry.rig}/hero`)}
                                    alt=""
                                    className="h-[clamp(6.25rem,30vw,12rem)] w-full object-contain object-bottom motion-safe:transition-transform motion-safe:group-hover:-translate-y-1 md:h-[clamp(9rem,31vh,20rem)]"
                                />
                                <span className="font-serif text-2xl md:text-3xl">{entry.label}</span>
                            </span>
                        </label>
                    ))}
                </fieldset>
                <div className="mt-6 flex flex-col justify-between gap-5 md:mt-9 md:flex-row md:items-center">
                    <div className="max-w-2xl">
                        <p className="text-base md:text-lg" aria-live="polite">
                            {hero.forms.hero.summary}
                        </p>
                        <p className="mt-2 text-sm leading-relaxed text-[#c8c2b8]">
                            {map.isSafeTown
                                ? 'Press M to pick a stop and F to interact. Try the dummy or travel to the road. Town services require a saved hero.'
                                : 'Use a mouse and keyboard. Press M to choose where to walk. Your hero and loot last until you leave this private run.'}
                        </p>
                    </div>
                    <Link
                        className="flex min-h-13 shrink-0 items-center justify-center gap-4 rounded-sm bg-[#f1c788] px-7 font-semibold text-[#23190e] hover:bg-[#ffdb9e]"
                        href={`${path}/play?${params}`}
                    >
                        Play as {hero.label} <Glyph name="next" size={17} />
                    </Link>
                </div>
            </div>
        </main>
    );
}
