import { useEffect, useRef, useState } from 'react';
import { Glyph } from './Glyph';
import type { Motion, Stage } from './previewScene';

const fps = 30;

interface TimelineProps {
    stage: Stage | null;
    motion: Motion;
    title: string;
    cueLabel: string;
    speed: number;
    effects: boolean;
    onSpeed: (speed: number) => void;
}

export function MotionTimeline({ stage, motion, title, cueLabel, speed, onSpeed, effects }: TimelineProps) {
    const [playing, setPlaying] = useState(() => !window.matchMedia('(prefers-reduced-motion: reduce)').matches);
    const [frame, setFrame] = useState(0);
    const seconds = useRef(0);
    const { duration, name, cue } = motion;
    const end = Math.round(duration * fps);
    const mark = cue === undefined ? null : Math.round(cue * fps);

    useEffect(() => {
        if (!stage) return;
        stage.draw(motion, seconds.current, effects);
        if (!playing) return;
        const rest = name === 'Run' || name === 'Idle' ? 0 : Math.max(0.35, motion.tail);
        let last = performance.now();
        let request: number;
        function tick(now: number) {
            const delta = Math.max(0, Math.min(0.1, (now - last) / 1000));
            last = now;
            seconds.current += delta * speed;
            if (seconds.current >= duration && name === 'Death') {
                seconds.current = duration;
                setPlaying(false);
            } else {
                seconds.current %= duration + rest;
                request = requestAnimationFrame(tick);
            }
            stage?.draw(motion, seconds.current, effects);
            setFrame(Math.round(Math.min(seconds.current, duration) * fps));
        }
        request = requestAnimationFrame(tick);
        return () => cancelAnimationFrame(request);
    }, [duration, name, motion, playing, speed, stage, effects]);

    function seek(value: number, play = false) {
        seconds.current = value / fps;
        stage?.draw(motion, seconds.current, effects);
        setFrame(value);
        setPlaying(play);
    }

    return (
        <section className="motion-timeline" aria-label="Playback controls">
            <div className="motion-caption">
                <h3>{title}</h3>
                {mark !== null && (
                    <button type="button" className="motion-cue" onClick={() => seek(mark)} title="Pause at this frame">
                        {cueLabel} · F{mark}
                    </button>
                )}
            </div>
            <div className="motion-transport">
                <button
                    type="button"
                    className="transport-toggle"
                    aria-label={playing ? 'Pause' : 'Play'}
                    onClick={() => {
                        if (!playing && frame === end) seek(0, true);
                        else setPlaying(!playing);
                    }}
                >
                    <Glyph name={playing ? 'pause' : 'play'} size={17} />
                </button>
                <button type="button" aria-label="Replay" title="Replay" onClick={() => seek(0, true)}>
                    <Glyph name="replay" size={20} />
                </button>
                <div className="motion-track">
                    <div className="motion-line">
                        <i style={{ width: `${(frame / end) * 100}%` }} />
                        {mark !== null && <b style={{ left: `${(mark / end) * 100}%` }} />}
                    </div>
                    <input
                        aria-label="Animation frame"
                        aria-valuetext={`Frame ${frame} of ${end}`}
                        type="range"
                        min="0"
                        max={end}
                        step="1"
                        value={frame}
                        onPointerDown={() => setPlaying(false)}
                        onChange={(event) => seek(event.target.valueAsNumber)}
                    />
                </div>
                <span className="motion-counter">
                    F{frame} / {end}
                </span>
                <select
                    aria-label="Playback speed"
                    value={speed}
                    onChange={(event) => onSpeed(Number(event.target.value))}
                >
                    {[0.25, 0.5, 1, 1.5, 2].map((rate) => (
                        <option key={rate} value={rate}>
                            {rate}×
                        </option>
                    ))}
                </select>
            </div>
        </section>
    );
}
