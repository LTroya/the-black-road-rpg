import { Head, Link, router, usePage } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';
import { art, chapters, chapterUrl, selection } from '../codex/catalog';
import { Glyph } from '../codex/Glyph';

export default function Playground() {
    const { chapter } = selection(usePage().url);
    const frame = useRef<HTMLIFrameElement>(null);
    const [progress, setProgress] = useState(0);
    const [running, setRunning] = useState(false);
    const [showHint, setShowHint] = useState(true);
    const [error, setError] = useState('');

    useEffect(() => {
        // Keep the game mounted when a player changes hero in the arena. Only the
        // current, same-origin game frame may request a return to a gallery entry.
        let timeout = window.setTimeout(() => {
            setError('Loading timed out. Check your connection and try again.');
        }, 120_000);
        function receive(event: MessageEvent<unknown>) {
            if (event.origin !== location.origin || event.source !== frame.current?.contentWindow) return;
            if (typeof event.data !== 'string') return;
            const [app, action, value] = event.data.split(':');
            if (app !== 'black-road') return;
            switch (action) {
                case 'progress':
                    if (Number.isFinite(Number(value))) setProgress(Math.min(100, Math.max(0, Number(value))));
                    break;
                case 'started':
                    // The game has its own connection errors and reconnect button.
                    window.clearTimeout(timeout);
                    timeout = window.setTimeout(() => setRunning(true), 4000);
                    break;
                case 'ready':
                    window.clearTimeout(timeout);
                    setRunning(true);
                    break;
                case 'heroes': {
                    const active = chapters.find((entry) => entry.slug === value);
                    router.visit(chapterUrl(active ?? chapter));
                    break;
                }
                case 'error':
                    window.clearTimeout(timeout);
                    setError(
                        value === 'unsupported'
                            ? 'The playground needs HTTPS and a browser with WebGL 2 enabled.'
                            : 'The game could not load. Check your connection and try again.',
                    );
                    break;
            }
        }
        window.addEventListener('message', receive);
        return () => {
            window.clearTimeout(timeout);
            window.removeEventListener('message', receive);
        };
    }, [chapter]);

    return (
        <main className="fixed inset-0 bg-[#0d1014] text-[#fff3db]">
            <Head title="Combat playground · Black Road" />
            <iframe
                ref={frame}
                className="absolute inset-0 size-full border-0"
                src={`/downloads/playground/arena.html?class=${encodeURIComponent(chapter.slug)}`}
                title="Black Road combat playground"
                allow="fullscreen"
                onLoad={() => {
                    if (!frame.current?.contentDocument?.getElementById('canvas')) {
                        setError('The playground build is unavailable. Try again in a moment.');
                    }
                }}
            />
            {!running && (
                <section className="absolute inset-0 flex flex-col items-center justify-center gap-5 overflow-auto bg-[#0d1014] p-6 text-center">
                    <img
                        src={art('courtyard')}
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
                            Black Road · Solo practice
                        </p>
                        <h1 className="font-serif text-5xl">Combat playground</h1>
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
                                    {progress >= 100
                                        ? 'Preparing your arena…'
                                        : `Loading ${chapter.label} · ${progress}%`}
                                </p>
                                <p className="text-sm leading-relaxed text-zinc-300">
                                    Right-click to move or attack. Aim and press Q, W, E or R to cast.
                                    <br />
                                    Practice has no effect on your saved characters.
                                </p>
                            </>
                        )}
                        <Link
                            href={chapterUrl(chapter)}
                            className="inline-flex items-center gap-2 p-2 text-sm text-[#ecc080] hover:text-white"
                        >
                            <Glyph name="back" size={17} /> Back to heroes
                        </Link>
                    </div>
                </section>
            )}
            {running && showHint && (
                <aside className="absolute inset-0 hidden flex-col items-center justify-center gap-5 bg-[#0d1014]/95 p-8 text-center portrait:flex">
                    <p>The arena works best in landscape with a mouse and keyboard.</p>
                    <button
                        type="button"
                        className="cursor-pointer rounded bg-[#ecc080] px-5 py-2 font-semibold text-zinc-950"
                        onClick={() => {
                            setShowHint(false);
                            frame.current?.contentWindow?.focus();
                        }}
                    >
                        Continue to arena
                    </button>
                    <Link href={chapterUrl(chapter)} className="text-[#ecc080]">
                        Back to heroes
                    </Link>
                </aside>
            )}
        </main>
    );
}
