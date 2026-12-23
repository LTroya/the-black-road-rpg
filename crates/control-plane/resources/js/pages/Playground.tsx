import { Head, Link, router, usePage } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';
import { art, chapters, chapterUrl, selection, type Chapter } from '../codex/catalog';
import { Glyph } from '../codex/Glyph';
import { mapLink, media } from '../maps/guide';
import { MapStart, type MapSession } from '../maps/MapStart';

function launchError(code: string) {
    switch (code) {
        case 'unsupported':
            return 'The game needs HTTPS and a browser with WebGL 2 enabled.';
        case 'full':
            return 'All private rooms are busy. Try again in a moment.';
        case 'connection':
            return 'The connection to the map closed. Start a fresh run to reconnect.';
        default:
            return 'The game could not load. Check your connection and try again.';
    }
}

export default function Playground({ map }: { map?: MapSession }) {
    const { url } = usePage();
    const query = new URL(url, 'https://localhost').searchParams;
    if (map && !query.get('class')) return <MapStart map={map} />;
    const { chapter } = selection(url);
    const params = new URLSearchParams({ class: chapter.slug });
    if (map) {
        const level = Number(query.get('level'));
        params.set('map', map.slug);
        params.set(
            'level',
            String(Number.isInteger(level) && level >= map.levelMin && level <= map.levelMax ? level : map.startLevel),
        );
    }
    return <GameFrame key={params.toString()} chapter={chapter} map={map} params={params} />;
}

function GameFrame({ chapter, map, params }: { chapter: Chapter; map?: MapSession; params: URLSearchParams }) {
    const title = map?.title ?? 'Combat playground';
    const starting = map ? 'Entering the map…' : 'Preparing your arena…';
    const returnUrl = map ? mapLink(map.slug) : chapterUrl(chapter);
    const returnLabel = map ? 'Back to map guide' : 'Back to heroes';
    const frame = useRef<HTMLIFrameElement>(null);
    const [progress, setProgress] = useState(0);
    const [running, setRunning] = useState(false);
    const [showHint, setShowHint] = useState(true);
    const [error, setError] = useState('');

    useEffect(() => {
        // Allow a slow download to finish while the engine is still making progress.
        let timeout: number;
        let lastProgress = 0;
        function waitForGame() {
            window.clearTimeout(timeout);
            timeout = window.setTimeout(() => {
                setError('Loading timed out. Check your connection and try again.');
            }, 120_000);
        }
        waitForGame();
        function receive(event: MessageEvent<unknown>) {
            // Only the current same-origin game frame can navigate the parent page.
            if (event.origin !== location.origin || event.source !== frame.current?.contentWindow) return;
            if (typeof event.data !== 'string') return;
            const [app, action, value] = event.data.split(':');
            if (app !== 'black-road') return;
            switch (action) {
                case 'progress': {
                    const percent = Math.min(100, Number(value));
                    if (percent > lastProgress) {
                        lastProgress = percent;
                        setProgress(percent);
                        waitForGame();
                    }
                    break;
                }
                case 'started':
                    // The playground has its own connection screen. Wait for a
                    // server Welcome before showing the map.
                    if (map) break;
                    window.clearTimeout(timeout);
                    timeout = window.setTimeout(() => setRunning(true), 4000);
                    break;
                case 'ready':
                    window.clearTimeout(timeout);
                    setRunning(true);
                    break;
                case 'heroes': {
                    if (map) break;
                    const active = chapters.find((entry) => entry.slug === value);
                    router.visit(chapterUrl(active ?? chapter));
                    break;
                }
                case 'guide':
                    if (map) router.visit(returnUrl);
                    break;
                case 'choose':
                    if (map) router.visit(`${returnUrl}/play`);
                    break;
                case 'error':
                    window.clearTimeout(timeout);
                    setRunning(false);
                    setError(launchError(value));
                    break;
            }
        }
        window.addEventListener('message', receive);
        return () => {
            window.clearTimeout(timeout);
            window.removeEventListener('message', receive);
        };
    }, [chapter, map, returnUrl]);

    return (
        <main className="fixed inset-0 bg-[#0d1014] text-[#fff3db]">
            <Head title={`${title} · Black Road`} />
            <iframe
                ref={frame}
                className="absolute inset-0 size-full border-0"
                src={`/downloads/playground/arena.html?${params}`}
                title={`Black Road · ${title}`}
                allow="fullscreen"
                onLoad={() => {
                    if (!frame.current?.contentDocument?.getElementById('canvas')) {
                        setError('The game build is unavailable. Try again in a moment.');
                    }
                }}
            />
            {!running && (
                <section className="absolute inset-0 flex flex-col items-center justify-center gap-5 overflow-auto bg-[#0d1014] p-6 text-center">
                    <img
                        src={map ? media(map.slug, 'gate.webp') : art('courtyard')}
                        alt=""
                        className="pointer-events-none absolute inset-0 size-full object-cover opacity-20"
                    />
                    <div className="relative flex w-full max-w-md flex-col items-center gap-4">
                        <img
                            src={art(`${chapter.rig}/hero-portrait`)}
                            width="96"
                            height="96"
                            alt=""
                            className="rounded-full border border-[#ecc080]/50 bg-[#191c20]"
                        />
                        <p className="text-xs font-semibold tracking-[0.24em] text-[#ecc080] uppercase">
                            Black Road · {map ? 'Private run' : 'Solo practice'}
                        </p>
                        <h1 className="font-serif text-5xl">{title}</h1>
                        {error ? (
                            <>
                                <p role="alert">{error}</p>
                                <button
                                    type="button"
                                    className="cursor-pointer rounded bg-[#ecc080] px-5 py-2 font-semibold text-zinc-950"
                                    onClick={() => location.reload()}
                                >
                                    Try again
                                </button>
                            </>
                        ) : (
                            <>
                                <progress
                                    value={progress || undefined}
                                    max={100}
                                    className="h-1.5 w-full accent-[#ecc080]"
                                    aria-label="Loading game"
                                />
                                <p role="status" className="text-sm text-[#ecc080] tabular-nums">
                                    {progress >= 100 ? starting : `Loading ${chapter.label} · ${progress}%`}
                                </p>
                                <p className="text-sm leading-relaxed text-zinc-300">
                                    Right-click to move or attack. Aim and press Q, W, E or R to cast.
                                    <br />
                                    {map
                                        ? 'M opens the map. Press T to travel at the blue stone.'
                                        : 'Practice has no effect on your saved characters.'}
                                </p>
                            </>
                        )}
                        <Link
                            href={returnUrl}
                            className="inline-flex items-center gap-2 p-2 text-sm text-[#ecc080] hover:text-white"
                        >
                            <Glyph name="back" size={17} /> {returnLabel}
                        </Link>
                    </div>
                </section>
            )}
            {running && showHint && (
                <aside className="absolute inset-0 hidden flex-col items-center justify-center gap-5 bg-[#0d1014]/95 p-8 text-center portrait:flex">
                    <p>The game works best in landscape with a mouse and keyboard.</p>
                    <button
                        type="button"
                        className="cursor-pointer rounded bg-[#ecc080] px-5 py-2 font-semibold text-zinc-950"
                        onClick={() => {
                            setShowHint(false);
                            frame.current?.contentWindow?.focus();
                        }}
                    >
                        Continue to {map ? 'map' : 'arena'}
                    </button>
                    <Link href={returnUrl} className="text-[#ecc080]">
                        {returnLabel}
                    </Link>
                </aside>
            )}
        </main>
    );
}
