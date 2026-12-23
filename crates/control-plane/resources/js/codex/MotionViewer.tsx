import { Link } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';
import '../../css/motions.css';
import { art, forms, type Chapter, type ClassInfo, type PlayableForm } from './catalog';
import { Glyph } from './Glyph';
import { MotionTimeline } from './MotionTimeline';
import type { Motion, Stage } from './previewScene';
import { rigs } from './rigs.generated';

interface ViewerProps {
    chapter: Chapter;
    info: ClassInfo;
    form: PlayableForm;
    animation: string;
    onSelect: (form: PlayableForm, name?: string) => void;
}

const general = { Idle: 'Idle', Run: 'Run', Hit: 'Hit reaction', Death: 'Death' };
const variants: PlayableForm[] = ['hero', 'evolution'];

export function MotionViewer({ chapter, form, info, animation, onSelect }: ViewerProps) {
    const dialog = useRef<HTMLDialogElement>(null);
    const canvas = useRef<HTMLCanvasElement>(null);
    const drag = useRef<number | null>(null);
    const [stage, setStage] = useState<Stage | null>(null);
    const [loaded, setLoaded] = useState<{ url: string; clips: Motion[] }>();
    const [error, setError] = useState('');
    const [viewerAttempt, setViewerAttempt] = useState(0);
    const [downloadAttempt, setDownloadAttempt] = useState(0);
    const [elevated, setElevated] = useState(false);
    const [effects, setEffects] = useState(true);
    const [speed, setSpeed] = useState(1);
    const url = rigs[chapter.rig][form];
    const current = chapter.forms[form];
    const ready = !error && loaded?.url === url;
    const clips = loaded?.clips ?? [];
    const attacks = Object.entries(chapter.attacks);
    const ranged = 'Attack_Cast' in chapter.attacks;
    const skills = info.abilities.map((ability) => ({
        ...ability,
        clip: clips.find(({ name }) => ability.id.endsWith('_' + name.toLowerCase()))?.name,
    }));
    const selectedSkill = skills.find((a) => a.slot === animation.toLowerCase() || a.clip === animation);
    const selected = selectedSkill?.clip ?? animation;
    const motion = clips.find((clip) => clip.name === selected) ?? clips.find((clip) => clip.name === 'Idle');
    const active = motion?.name;
    const attack = attacks.find(([name]) => name === active)?.[1];
    const title = selectedSkill?.name ?? attack?.name ?? Object.entries(general).find(([name]) => name === active)?.[1];
    const cueLabel = selectedSkill ? 'Skill cue' : active === 'Attack_Cast' ? 'Release' : 'Contact';

    useEffect(() => {
        dialog.current?.showModal();
    }, []);

    useEffect(() => {
        // A form change unmounts the preview controls while its rig loads.
        // Keep V and the four skill shortcuts working if focus went with them.
        const viewer = dialog.current;
        if (viewer?.open && !viewer.contains(document.activeElement)) viewer.focus({ preventScroll: true });
    }, [ready, error]);

    useEffect(() => {
        let disposed = false;
        let instance: Stage | undefined;
        async function start() {
            try {
                const { createStage } = await import('./previewScene');
                if (disposed || !canvas.current) return;
                instance = createStage(canvas.current, chapter.framing, info.abilities);
                setStage(instance);
            } catch {
                if (!disposed)
                    setError('The 3D viewer could not start. Check that WebGL 2 is enabled in your browser.');
            }
        }
        void start();
        return () => {
            disposed = true;
            instance?.dispose();
        };
    }, [viewerAttempt, chapter.framing, info.abilities]);

    useEffect(() => {
        if (!stage) return;
        const controller = new AbortController();
        const { signal } = controller;
        stage.load(url, signal).then(
            (motions) => {
                if (!signal.aborted) setLoaded({ url, clips: motions });
            },
            () => {
                if (!signal.aborted) setError('The model could not load. Check your connection and try again.');
            },
        );
        return () => controller.abort();
    }, [stage, url, downloadAttempt]);

    function swap(next: PlayableForm) {
        if (stage) setError('');
        onSelect(next, active ?? animation);
    }

    function select(name: string) {
        onSelect(form, name);
    }

    function angle(game: boolean) {
        stage?.view(game);
        setElevated(game);
    }

    return (
        <dialog
            className="motion-viewer"
            aria-label={`${current.name} animations`}
            ref={dialog}
            onClose={() => onSelect(form)}
            onKeyDown={(event) => {
                if (event.metaKey || event.altKey || event.ctrlKey || event.repeat) return;
                const key = event.key.toLowerCase();
                if (key === 'v') swap(form === 'hero' ? 'evolution' : 'hero');
                const skill = skills.find((a) => a.slot === key);
                if (skill) select(skill.clip ?? skill.slot);
            }}
        >
            <div className="motion-layout">
                <header className="motion-heading">
                    <div>
                        <span>
                            <Glyph name="play" size={12} /> Animations
                        </span>
                        <h2>{current.name}</h2>
                    </div>
                    <div className="form-switch" role="group" aria-label="Compare forms" title="Switch form (V)">
                        {variants.map((variant) => (
                            <button
                                type="button"
                                aria-pressed={form === variant}
                                key={variant}
                                onClick={() => swap(variant)}
                            >
                                <img src={art(`${chapter.rig}/${variant}-portrait`)} width="42" height="42" alt="" />
                                {forms[variant]}
                            </button>
                        ))}
                    </div>
                    <button
                        type="button"
                        className="motion-close"
                        aria-label="Close animations"
                        onClick={() => dialog.current?.close()}
                    >
                        <Glyph name="close" size={24} />
                    </button>
                </header>
                <div className="motion-stage">
                    <canvas
                        ref={canvas}
                        aria-label={`${current.name} · ${title ?? '3D model'}. Drag or use the arrow keys to rotate.`}
                        tabIndex={ready ? 0 : -1}
                        style={{ opacity: ready ? 1 : 0 }}
                        onPointerDown={(event) => {
                            event.currentTarget.setPointerCapture(event.pointerId);
                            drag.current = event.clientX;
                        }}
                        onPointerMove={(event) => {
                            if (drag.current === null || !event.currentTarget.hasPointerCapture(event.pointerId))
                                return;
                            stage?.rotate((drag.current - event.clientX) * 0.012);
                            drag.current = event.clientX;
                        }}
                        onLostPointerCapture={() => {
                            drag.current = null;
                        }}
                        onKeyDown={(event) => {
                            if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
                                event.preventDefault();
                                stage?.rotate(event.key === 'ArrowLeft' ? 0.2 : -0.2);
                            }
                            if (event.key === 'Home') angle(false);
                        }}
                    />
                    {ready ? (
                        <div className="motion-angle">
                            <span>
                                <Glyph name="rotate" size={17} /> Drag to rotate
                            </span>
                            <div role="group" aria-label="Preview settings">
                                <button type="button" aria-pressed={!elevated} onClick={() => angle(false)}>
                                    Studio
                                </button>
                                <button type="button" aria-pressed={elevated} onClick={() => angle(true)}>
                                    Playground · 44°
                                </button>
                                <button
                                    className="motion-effects"
                                    type="button"
                                    aria-label="Visual effects"
                                    aria-pressed={effects && !!stage?.hasEffects()}
                                    title={
                                        stage?.hasEffects()
                                            ? 'Show or hide skill and weapon effects'
                                            : 'Spell art could not load. Reopen to retry.'
                                    }
                                    disabled={!stage?.hasEffects()}
                                    onClick={() => setEffects((shown) => !shown)}
                                >
                                    VFX
                                </button>
                            </div>
                        </div>
                    ) : (
                        <div className="motion-status" role="status">
                            <img alt="" src={art(`${chapter.rig}/${form}`)} />
                            <p>{error || 'Loading model…'}</p>
                            {error && (
                                <button
                                    type="button"
                                    onClick={() => {
                                        setError('');
                                        if (stage) setDownloadAttempt((n) => n + 1);
                                        else setViewerAttempt((n) => n + 1);
                                    }}
                                >
                                    Try again
                                </button>
                            )}
                        </div>
                    )}
                </div>
                {motion && title && (
                    <MotionTimeline
                        key={motion.name}
                        stage={ready ? stage : null}
                        motion={motion}
                        title={title}
                        cueLabel={cueLabel}
                        speed={speed}
                        effects={effects && !!stage?.hasEffects()}
                        onSpeed={setSpeed}
                    />
                )}
                <aside className="motion-library" aria-label="Animations">
                    <div className="motion-groups">
                        <section>
                            <h3 className="codex-rule">Movement & reactions</h3>
                            <div className="motion-common">
                                {Object.entries(general).map(([name, label]) => (
                                    <button
                                        type="button"
                                        key={name}
                                        aria-pressed={name === active}
                                        onClick={() => select(name)}
                                    >
                                        {label}
                                    </button>
                                ))}
                            </div>
                        </section>
                        <section>
                            <h3 className="codex-rule">{ranged ? 'Weapon' : 'Basic attacks'}</h3>
                            {attacks.map(([name, move], i) => (
                                <button
                                    type="button"
                                    key={name}
                                    aria-pressed={name === active}
                                    onClick={() => select(name)}
                                >
                                    <span className="motion-index">
                                        {ranged ? (name === 'Attack_Cast' ? 'Basic' : 'Alt.') : `0${i + 1}`}
                                    </span>
                                    {move.name}
                                </button>
                            ))}
                        </section>
                        <section>
                            <h3 className="codex-rule">Class abilities</h3>
                            {skills.map((skill) => (
                                <button
                                    type="button"
                                    key={skill.id}
                                    aria-pressed={active !== undefined && skill.clip === active}
                                    onClick={() => select(skill.clip ?? skill.slot)}
                                >
                                    <img alt="" width="32" height="32" src={art(`abilities/${skill.id}`)} />
                                    <span>{skill.name}</span>
                                    <kbd>{skill.slot.toUpperCase()}</kbd>
                                </button>
                            ))}
                        </section>
                    </div>
                    <div className="motion-note">
                        <p>
                            {selectedSkill?.description ??
                                attack?.note ??
                                'Drag the model to turn it. Switch forms with V to compare the same pose.'}
                        </p>
                        <Link href={`/playground?class=${chapter.slug}`}>
                            Try in playground <Glyph name="next" size={14} />
                        </Link>
                    </div>
                </aside>
            </div>
        </dialog>
    );
}
