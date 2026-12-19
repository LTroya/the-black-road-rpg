import { useEffect, useState } from 'react';
import { art, motion } from './art';
import { Choices, Heading, Sprite, useArrows } from './Controls';

const clips = {
    Attack_Slash: 'Sword slash',
    Shield_Bash: 'Shield bash',
    Run: 'Run',
    Hit: 'Hit',
    Death: 'Fall',
    Idle: 'Idle',
};
type Clip = keyof typeof clips;
const moments: Record<Clip, [string, number]> = {
    Attack_Slash: ['Strike', 8],
    Shield_Bash: ['Bash', 13],
    Run: ['Stride', 13],
    Hit: ['Recoil', 5],
    Death: ['Kneel', 24],
    Idle: ['Breathe', 30],
};
const schedules = { full: 'All frames', alternate: 'Every other', selected: 'Key poses' };
const speeds = { '0.25': '¼×', '0.5': '½×', '1': '1×' };

export function Motion() {
    const [clip, setClip] = useState<Clip>('Attack_Slash');
    const [schedule, setSchedule] = useState<keyof typeof schedules>('selected');
    const [speed, setSpeed] = useState<keyof typeof speeds>('0.5');
    const [playing, setPlaying] = useState(false);
    const [frame, setFrame] = useState(moments.Attack_Slash[1]);
    const sequence = motion.clips[clip];
    const [moment, keyFrame] = moments[clip];
    const length = sequence.frames;
    const kept = schedule === 'full' ? undefined : sequence[schedule];
    const baked = kept?.findLast((n) => n <= frame) ?? frame;
    const skipped = sequence.keys.filter((key) => kept && !kept.includes(key));

    function jump(next: number) {
        setPlaying(false);
        setFrame(next);
    }
    useArrows((delta) => jump(((frame - 1 + delta + length) % length) + 1));

    useEffect(() => {
        if (!playing) return;
        let elapsed = 0;
        let request: number;
        let last = performance.now();
        function tick(now: number) {
            elapsed += ((now - last) * Number(speed) * motion.fps) / 1000;
            last = now;
            const steps = Math.floor(elapsed);
            if (steps > 0) {
                setFrame((n) => ((n - 1 + steps) % length) + 1);
                elapsed -= steps;
            }
            request = requestAnimationFrame(tick);
        }
        function onVisibilityChange() {
            if (document.hidden) setPlaying(false);
        }
        document.addEventListener('visibilitychange', onVisibilityChange);
        request = requestAnimationFrame(tick);
        return () => {
            cancelAnimationFrame(request);
            document.removeEventListener('visibilitychange', onVisibilityChange);
        };
    }, [playing, speed, clip, length]);

    return (
        <>
            <Heading
                title="Spartan motion"
                actions={
                    <Choices label="Sprite sampling" options={schedules} value={schedule} onChange={setSchedule} />
                }
            >
                Compare the Godot model and the Blender sprite at {motion.fps} frames per second, facing southeast.
            </Heading>
            <div className="toolbar">
                <Choices
                    label="Animation"
                    options={clips}
                    value={clip}
                    onChange={(key) => {
                        setClip(key);
                        setFrame(playing ? 1 : moments[key][1]);
                    }}
                />
            </div>
            <div className="pairs motion">
                {(['game', 'bake'] as const).map((renderer) => {
                    const current = renderer === 'game' ? frame : baked;
                    const label = renderer === 'game' ? 'Godot · 3D' : 'Blender · 2D';
                    return (
                        <figure key={renderer} className="still">
                            <Sprite
                                src={art(`motion/${renderer}-${clip}`)}
                                index={current - 1}
                                alt={`${clips[clip]} · ${label} · Frame ${current}`}
                            />
                            <figcaption>
                                <strong>{label}</strong>
                                <span>
                                    Frame {current} / {length}
                                </span>
                            </figcaption>
                        </figure>
                    );
                })}
            </div>
            <div className="timeline">
                <input
                    type="range"
                    min={1}
                    max={length}
                    value={frame}
                    aria-label="Animation frame"
                    onChange={(event) => jump(event.target.valueAsNumber)}
                />
                <div aria-hidden="true">
                    {Array.from({ length }, (_, i) => (
                        <span
                            key={i}
                            className={i + 1 === frame ? 'current' : !kept || kept.includes(i + 1) ? 'kept' : ''}
                        />
                    ))}
                </div>
            </div>
            <div className="toolbar playback">
                <div className="pager">
                    <button
                        type="button"
                        aria-label="Previous frame"
                        onClick={() => jump(frame === 1 ? length : frame - 1)}
                    >
                        ←
                    </button>
                    <button type="button" className="play" onClick={() => setPlaying(!playing)}>
                        {playing ? 'Pause' : 'Play'}
                    </button>
                    <button type="button" aria-label="Next frame" onClick={() => jump((frame % length) + 1)}>
                        →
                    </button>
                </div>
                <button type="button" className="moment" onClick={() => jump(keyFrame)}>
                    {moment} · {keyFrame}
                </button>
                <Choices label="Playback speed" options={speeds} value={speed} onChange={setSpeed} />
            </div>
            <footer>
                <strong>
                    {kept?.length ?? length} sprite images for {length} frames.{' '}
                </strong>
                {schedule === 'selected'
                    ? 'Key poses keeps the authored frames and fills in the fastest silhouette changes.'
                    : schedule === 'full'
                      ? 'Both recordings advance on every frame.'
                      : skipped.length
                        ? `Alternating frames skips the keyed pose at ${skipped.join(', ')}.`
                        : 'Every other frame plus the final pose covers all the authored keys in this clip.'}
            </footer>
        </>
    );
}
