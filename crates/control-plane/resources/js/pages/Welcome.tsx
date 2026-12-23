import { Head, Link } from '@inertiajs/react';
import { art, chapters, chapterUrl, formKeys } from '../codex/catalog';
import { Glyph } from '../codex/Glyph';
import { mapLink, media } from '../maps/guide';

// Bump after re-exporting the clients (scripts/export-*.sh) so no cached copy of a fixed filename is served.
const CLIENT_BUILD = '2026-12-20-sanctuary';
const WINDOWS_CLIENT = `/downloads/BlackRoadRPG-windows-x86_64.zip?v=${CLIENT_BUILD}`;
const LINUX_CLIENT = `/downloads/BlackRoadRPG-linux-x86_64.tar.gz?v=${CLIENT_BUILD}`;

interface CatalogCounts {
    classes: number;
    abilities: number;
    statuses: number;
    items: number;
    sets: number;
    recipes: number;
    zones: number;
}

interface WelcomeClass {
    id: string;
    visualRigId: string;
    displayName: string;
    description: string;
    role: string;
    resourceType: string;
    abilityCount: number;
    strength: number;
    agility: number;
    intelligence: number;
}

interface WelcomeZone {
    id: string;
    displayName: string;
    isSafeTown: boolean;
    hasWaypoint: boolean;
    levelMin: number;
    levelMax: number;
    guide: string | null;
    bosses: { name: string; isTitan: boolean }[];
}

interface WelcomeRecipe {
    id: string;
    displayName: string;
    profession: string;
    requiredLevel: number;
    ingredientCount: number;
    outputItemName: string;
}

interface Props {
    laravelVersion: string;
    counts: CatalogCounts;
    classes: WelcomeClass[];
    zones: WelcomeZone[];
    recipes: WelcomeRecipe[];
}

const roleStyles: Record<string, string> = {
    Tank: 'border-amber-500/40 bg-amber-500/10 text-amber-300',
    Healer: 'border-emerald-500/40 bg-emerald-500/10 text-emerald-300',
    'Physical DPS': 'border-rose-500/40 bg-rose-500/10 text-rose-300',
    'Magic DPS': 'border-sky-500/40 bg-sky-500/10 text-sky-300',
};

export default function Welcome({ laravelVersion, counts, classes, zones, recipes }: Props) {
    const guides = zones.filter((zone) => zone.guide);
    const combatMaps = zones.filter((zone) => !zone.isSafeTown);
    const stats = [
        { label: 'Core Classes', value: counts.classes },
        { label: 'Abilities', value: counts.abilities },
        { label: 'Statuses', value: counts.statuses },
        { label: 'Items', value: counts.items },
        { label: 'Titan Sets', value: counts.sets },
        { label: 'Recipes', value: counts.recipes },
        { label: 'Zones', value: counts.zones },
    ];

    return (
        <>
            <Head title="Black Road RPG — Control Plane" />

            <div className="min-h-screen bg-[#09090b] text-zinc-100 selection:bg-amber-500/30 selection:text-amber-100">
                <div className="pointer-events-none fixed inset-0 bg-[radial-gradient(ellipse_at_top,rgba(217,119,6,0.14),transparent_55%),radial-gradient(ellipse_at_bottom_right,rgba(159,18,57,0.12),transparent_45%)]" />

                <main className="relative mx-auto flex max-w-6xl flex-col gap-10 px-6 py-12 lg:py-16">
                    {/* Hero Header */}
                    <header className="flex flex-col justify-between gap-6 border-b border-zinc-800/80 pb-8 lg:flex-row lg:items-end">
                        <div className="max-w-2xl space-y-4">
                            <div className="inline-flex items-center gap-2 rounded-full border border-amber-500/30 bg-amber-500/10 px-3 py-1 text-xs font-medium tracking-wide text-amber-300">
                                <span className="h-2 w-2 rounded-full bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.9)]" />
                                CONTROL PLANE ONLINE · LARAVEL RUST v{laravelVersion}
                            </div>

                            <h1 className="text-4xl font-semibold tracking-tight text-zinc-50 sm:text-5xl">
                                The Black Road <span className="text-amber-400">RPG</span>
                            </h1>

                            <p className="text-base leading-relaxed text-zinc-400">
                                Standalone server-authoritative co-op Titan-raiding ARPG inspired by{' '}
                                <span className="text-zinc-200">Warcraft III: The Black Road</span>. Built with a{' '}
                                <span className="text-zinc-200">Laravel Rust</span> control plane, a{' '}
                                <span className="text-zinc-200">Pure Rust 30 Hz</span> game server, and a swappable{' '}
                                <span className="text-zinc-200">Godot 4</span> 3D client.
                            </p>
                        </div>

                        <div className="flex flex-wrap gap-3 text-sm lg:max-w-xs">
                            <Link
                                href="/playground"
                                className="flex w-full items-center justify-between gap-3 rounded-lg bg-amber-300 px-4 py-3 font-semibold text-zinc-950 transition hover:bg-amber-200"
                            >
                                Open playground
                                <span className="text-xs font-medium">Play in browser →</span>
                            </Link>
                            <Link
                                href="/heroes"
                                className="group flex w-full items-center justify-between gap-3 rounded-lg border border-amber-400/50 bg-[#060a10] px-4 py-3 font-semibold text-amber-200 transition hover:border-amber-300 hover:text-white"
                            >
                                <span className="flex -space-x-2">
                                    {chapters.slice(0, 3).map((chapter) => (
                                        <img
                                            key={chapter.rig}
                                            width="48"
                                            height="48"
                                            src={art(`${chapter.rig}/hero-portrait`)}
                                            alt=""
                                            className="size-11 rounded-full border border-amber-300/40 bg-zinc-800 sm:size-12"
                                        />
                                    ))}
                                </span>
                                Character gallery
                                <span aria-hidden="true" className="transition-transform group-hover:translate-x-1">
                                    →
                                </span>
                            </Link>
                            {guides.map(
                                (zone) =>
                                    zone.guide && (
                                        <Link
                                            key={zone.guide}
                                            href={mapLink(zone.guide)}
                                            className="group flex w-full items-center gap-4 overflow-hidden rounded-lg border border-amber-400/40 bg-[#140f10] pr-4 text-amber-100 transition hover:border-amber-300 hover:text-white"
                                        >
                                            <img
                                                src={media(zone.guide, 'preview.webp')}
                                                alt=""
                                                width="120"
                                                height="60"
                                                className="h-16 w-24 object-cover"
                                            />
                                            <span className="flex flex-1 flex-col gap-1">
                                                <span className="text-xs text-amber-300">
                                                    {zone.isSafeTown
                                                        ? 'Town guide · Safe zone'
                                                        : `Map guide · Lv ${zone.levelMin}–${zone.levelMax}`}
                                                </span>
                                                <strong>{zone.displayName}</strong>
                                            </span>
                                            <span
                                                aria-hidden="true"
                                                className="transition-transform group-hover:translate-x-1"
                                            >
                                                →
                                            </span>
                                        </Link>
                                    ),
                            )}
                            <a
                                href="/api/catalog"
                                className="inline-flex items-center gap-2 rounded-lg border border-amber-500/40 bg-amber-500/15 px-4 py-2 font-medium text-amber-200 transition hover:bg-amber-500/25"
                            >
                                Inspect /api/catalog
                            </a>
                            <a
                                href="/up"
                                className="inline-flex items-center gap-2 rounded-lg border border-zinc-700 bg-zinc-900 px-4 py-2 font-medium text-zinc-300 transition hover:border-zinc-500 hover:text-white"
                            >
                                Health /up
                            </a>
                        </div>
                    </header>

                    {/* Desktop clients */}
                    <section
                        id="downloads"
                        aria-label="Desktop downloads"
                        className="flex flex-col justify-between gap-4 rounded-xl border border-emerald-500/30 bg-emerald-950/20 p-5 sm:flex-row sm:items-center"
                    >
                        <div className="min-w-0 space-y-1 wrap-anywhere">
                            <div className="flex items-center gap-2 text-xs font-semibold tracking-widest text-emerald-300 uppercase">
                                <span className="h-2 w-2 rounded-full bg-emerald-400" />
                                Desktop game · Windows x64 · Linux x64
                            </div>
                            <p className="text-sm text-zinc-300">
                                Unzip and run{' '}
                                <code className="rounded bg-zinc-900 px-1.5 py-0.5 text-amber-300">
                                    BlackRoadRPG.exe
                                </code>{' '}
                                (Windows) or extract and run{' '}
                                <code className="rounded bg-zinc-900 px-1.5 py-0.5 text-amber-300">
                                    ./BlackRoadRPG.x86_64
                                </code>{' '}
                                (Linux) — it connects automatically to the live 30 Hz Rust server at{' '}
                                <code className="rounded bg-zinc-900 px-1.5 py-0.5 text-emerald-300">
                                    wss://blackroad.brokenbutfine.xyz/ws
                                </code>
                                .
                            </p>
                            <p className="text-xs text-zinc-400">
                                Pick your hero ({classes.map((c) => c.displayName).join(', ')}) in the top bar.
                                Right-click to move or attack · <span className="text-zinc-200">M</span> map ·{' '}
                                <span className="text-zinc-200">T</span> travel ·{' '}
                                <span className="text-zinc-200">S</span> stop · Left-click select ·{' '}
                                <span className="text-zinc-200">Space</span> center camera ·{' '}
                                <span className="text-zinc-200">Y</span> toggle lock
                            </p>
                        </div>
                        <div className="flex shrink-0 flex-col gap-2">
                            <a
                                href={WINDOWS_CLIENT}
                                download
                                className="inline-flex items-center justify-center rounded-lg border border-emerald-400/50 bg-emerald-500/20 px-4 py-2.5 text-sm font-semibold text-emerald-100 transition hover:bg-emerald-500/35"
                            >
                                Get BlackRoadRPG-windows-x86_64.zip
                            </a>
                            <a
                                href={LINUX_CLIENT}
                                download
                                className="inline-flex items-center justify-center rounded-lg border border-emerald-400/50 bg-emerald-500/20 px-4 py-2.5 text-sm font-semibold text-emerald-100 transition hover:bg-emerald-500/35"
                            >
                                Get BlackRoadRPG-linux-x86_64.tar.gz
                            </a>
                        </div>
                    </section>

                    {/* Live GameRegistry Counts */}
                    <section aria-label="Loaded RPG Registry">
                        <div className="mb-3 flex items-center justify-between">
                            <h2 className="text-xs font-semibold tracking-widest text-zinc-400 uppercase">
                                Live GameRegistry Snapshot (data/*.toml)
                            </h2>
                            <span className="text-xs text-zinc-500">
                                Locked 1–8 player sessions · Max 2 professions
                            </span>
                        </div>
                        <div className="grid grid-cols-2 gap-3 sm:grid-cols-4 lg:grid-cols-7">
                            {stats.map((stat) => (
                                <div
                                    key={stat.label}
                                    className="rounded-xl border border-zinc-800/90 bg-zinc-900/60 p-4 backdrop-blur"
                                >
                                    <div className="text-2xl font-semibold text-zinc-50">{stat.value}</div>
                                    <div className="mt-1 text-xs text-zinc-400">{stat.label}</div>
                                </div>
                            ))}
                        </div>
                    </section>

                    <section aria-label="Character gallery">
                        <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
                            <h2 className="text-lg font-semibold text-zinc-100">Character gallery</h2>
                            <Link href="/heroes/deprecated" className="text-sm text-zinc-400 hover:text-amber-100">
                                Deprecated designs <span aria-hidden="true">→</span>
                            </Link>
                        </div>
                        <div className="flex flex-wrap gap-4">
                            {chapters.map((chapter) => (
                                <Link
                                    key={chapter.rig}
                                    href={chapterUrl(chapter)}
                                    className="group flex min-w-0 flex-[1_1_18rem] items-center justify-between overflow-hidden rounded-xl border border-amber-300/25 bg-linear-to-r from-zinc-900 to-amber-950/40 pl-5 transition hover:border-amber-300/70"
                                >
                                    <div className="shrink-0 py-5">
                                        <h3 className="font-serif text-3xl text-amber-50">{chapter.label}</h3>
                                        <span className="mt-2 block text-xs text-amber-200 group-hover:text-white">
                                            View designs <span aria-hidden="true">→</span>
                                        </span>
                                    </div>
                                    <div className="flex min-w-0 justify-end -space-x-6 self-end overflow-hidden pl-2">
                                        {formKeys.map((key) => (
                                            <img
                                                key={key}
                                                width="116"
                                                height="116"
                                                src={art(`${chapter.rig}/${key}-portrait`)}
                                                alt=""
                                                loading="lazy"
                                                className="w-2/5 max-w-29 mask-l-from-80% object-contain object-bottom transition-transform motion-safe:group-hover:scale-105"
                                            />
                                        ))}
                                    </div>
                                </Link>
                            ))}
                        </div>
                    </section>

                    <section aria-label="Hero roster">
                        <h2 className="mb-4 text-lg font-semibold text-zinc-100">
                            Hero roster · {counts.classes} classes
                        </h2>
                        <div className="grid gap-4 md:grid-cols-2 lg:grid-cols-3">
                            {classes.map((hero) => (
                                <article
                                    key={hero.id}
                                    className="flex flex-col justify-between overflow-hidden rounded-xl border border-zinc-800/90 bg-zinc-900/60 p-5"
                                >
                                    <div>
                                        <div className="flex items-center justify-between gap-2">
                                            <span
                                                className={`rounded-md border px-2 py-0.5 text-[11px] font-medium ${roleStyles[hero.role] ?? 'border-zinc-700 bg-zinc-800 text-zinc-300'}`}
                                            >
                                                {hero.role}
                                            </span>
                                            <span className="text-xs text-zinc-500">{hero.resourceType}</span>
                                        </div>

                                        <h3 className="mt-3 text-base font-semibold text-zinc-100">
                                            {hero.displayName}
                                        </h3>
                                        <p className="mt-1.5 text-xs leading-relaxed text-zinc-400">
                                            {hero.description}
                                        </p>
                                    </div>

                                    <div className="mt-4 flex items-center justify-between border-t border-zinc-800/80 pt-3 text-xs text-zinc-400">
                                        <span>
                                            STR <strong className="text-zinc-200">{hero.strength}</strong> · AGI{' '}
                                            <strong className="text-zinc-200">{hero.agility}</strong> · INT{' '}
                                            <strong className="text-zinc-200">{hero.intelligence}</strong>
                                        </span>
                                        <span className="text-zinc-500">{hero.abilityCount} skills</span>
                                    </div>
                                </article>
                            ))}
                        </div>
                    </section>

                    {/* The Road (Zones) + Crafting Commissions */}
                    <div className="grid gap-6 lg:grid-cols-3">
                        <section className="rounded-xl border border-zinc-800/90 bg-zinc-900/60 p-6 lg:col-span-2">
                            <div className="mb-4 flex items-center justify-between">
                                <h2 className="text-lg font-semibold text-zinc-100">The Road — Interconnected Zones</h2>
                                <span className="text-xs text-zinc-500">Modular Godot scenes &amp; Rust navmeshes</span>
                            </div>
                            <ol className="space-y-3">
                                {zones.map((zone) => (
                                    <li
                                        key={zone.id}
                                        className="flex flex-col justify-between gap-2 rounded-lg border border-zinc-800/80 bg-zinc-950/60 px-4 py-3 sm:flex-row sm:items-center"
                                    >
                                        <div className="flex items-center gap-3">
                                            <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full border border-amber-500/40 bg-amber-500/10 text-xs font-semibold text-amber-300">
                                                {zone.isSafeTown ? (
                                                    <Glyph name="shield" size={15} />
                                                ) : (
                                                    combatMaps.indexOf(zone) + 1
                                                )}
                                            </span>
                                            <div>
                                                {zone.guide ? (
                                                    <Link
                                                        href={mapLink(zone.guide)}
                                                        className="text-sm font-medium text-amber-200 hover:underline"
                                                    >
                                                        {zone.displayName} · Map guide →
                                                    </Link>
                                                ) : (
                                                    <div className="text-sm font-medium text-zinc-100">
                                                        {zone.displayName}
                                                    </div>
                                                )}
                                                <div className="text-xs text-zinc-500">
                                                    {zone.isSafeTown
                                                        ? 'Safe town · Services & training'
                                                        : `Recommended Lvl ${zone.levelMin}–${zone.levelMax}`}
                                                    {zone.hasWaypoint ? ' · Waypoint' : ''}
                                                </div>
                                            </div>
                                        </div>
                                        {zone.bosses.map((boss) => (
                                            <span
                                                key={boss.name}
                                                className="inline-flex items-center rounded-md border border-rose-500/30 bg-rose-500/10 px-2.5 py-1 text-xs font-medium text-rose-300"
                                            >
                                                {boss.isTitan ? 'Titan' : 'Boss'} · {boss.name}
                                            </span>
                                        ))}
                                    </li>
                                ))}
                            </ol>
                        </section>

                        <section className="flex flex-col justify-between rounded-xl border border-zinc-800/90 bg-zinc-900/60 p-6">
                            <div>
                                <h2 className="text-lg font-semibold text-zinc-100">Professions &amp; Escrow Forge</h2>
                                <p className="mt-1 text-xs leading-relaxed text-zinc-400">
                                    Characters choose up to <strong className="text-zinc-200">2 professions</strong>.
                                    Materials escrow atomically in PostgreSQL so Blacksmiths &amp; Armorsmiths craft
                                    geared weapons directly into the requester&apos;s inventory—zero scam risk.
                                </p>

                                <ul className="mt-4 space-y-3">
                                    {recipes.map((recipe) => (
                                        <li
                                            key={recipe.id}
                                            className="rounded-lg border border-zinc-800/80 bg-zinc-950/60 p-3"
                                        >
                                            <div className="text-sm font-medium text-amber-200">
                                                {recipe.outputItemName}
                                            </div>
                                            <div className="mt-1 text-xs text-zinc-400">
                                                {recipe.profession} (Lvl {recipe.requiredLevel}) ·{' '}
                                                {recipe.ingredientCount} materials
                                            </div>
                                        </li>
                                    ))}
                                </ul>
                            </div>

                            <div className="mt-6 border-t border-zinc-800/80 pt-4 text-xs text-zinc-500">
                                ACID Trades · Personal Loot (15m party window) · Stat-Gated Paper-Doll
                            </div>
                        </section>
                    </div>

                    {/* Footer Architecture Strip */}
                    <footer className="flex flex-col justify-between gap-2 border-t border-zinc-800/80 pt-6 text-xs text-zinc-500 sm:flex-row">
                        <span>Layer 1: crates/control-plane (Laravel Rust + PostgreSQL 17)</span>
                        <span>Layer 2: crates/game-server (30 Hz Rust) · Layer 3: Godot 4</span>
                    </footer>
                </main>
            </div>
        </>
    );
}
