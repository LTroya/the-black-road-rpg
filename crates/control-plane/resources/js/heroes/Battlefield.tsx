import { useState } from 'react';
import { art, draws, formatCount } from './art';
import { Choices, Heading, useArrows } from './Controls';

const modes = {
    rig: '3D · Game',
    lit: '3D · Fill light',
    earlier: '2D · Earlier',
    match: '2D · Matched',
    revised: '2D · Revised',
};
type Mode = keyof typeof modes;
const descriptions = {
    rig: 'The approved Spartan and the five existing models use the normal Ashen Road lights.',
    lit: 'Two cool lights bring out the steel and dark cloth on the same models.',
    earlier: 'The sprites show the earlier artwork for all six heroes, including the original Spartan.',
    match: 'The sprites match the 3D game designs. Blender lighting and soft contact shadows replace the character lighting and cast shadows.',
    revised:
        'The sprites combine the approved Spartan and five proposed designs. The enemies, road and attack warning stay in 3D.',
};

export function Battlefield() {
    const [mode, setMode] = useState<Mode>('revised');
    const [count, setCount] = useState<'4' | '8'>('8');
    const [labels, setLabels] = useState(true);
    const [zoom, setZoom] = useState(true);
    const keys = Object.keys(modes) as Mode[];
    useArrows(
        (delta) => setMode(keys[(keys.indexOf(mode) + delta + keys.length) % keys.length]),
        () => setZoom(false),
    );

    const key = (variant: Mode) => `${count}-${variant}-${labels ? 'hud' : 'clear'}` as const;
    const src = art(`encounter/${key(mode)}`);
    const models = draws[key('rig')];
    const sprites = draws[key('match')];
    const max = Math.max(...Object.values(draws));

    return (
        <>
            <Heading
                title="Ashen Road"
                actions={
                    <Choices
                        label="Party size"
                        options={{ '4': '4 heroes', '8': '8 heroes' }}
                        value={count}
                        onChange={setCount}
                    />
                }
            >
                Compare the live rigs with matching sprites, then switch to the revised designs.
            </Heading>
            <div className="toolbar">
                <Choices label="Presentation" options={modes} value={mode} onChange={setMode} />
                <div className="scene-tools">
                    <button type="button" aria-pressed={labels} onClick={() => setLabels(!labels)}>
                        Nameplates
                    </button>
                    <button type="button" aria-pressed={zoom} onClick={() => setZoom(!zoom)}>
                        Zoom
                    </button>
                    <a href={src} target="_blank" rel="noopener">
                        Full size <span aria-hidden="true">→</span>
                    </a>
                </div>
            </div>
            <button
                type="button"
                className="battlefield"
                aria-label={zoom ? 'Show entire battlefield' : 'Zoom in on the party'}
                aria-pressed={zoom}
                onClick={() => setZoom(!zoom)}
            >
                <img
                    src={src}
                    alt={`${count} heroes facing the Mossback Golem · ${modes[mode]} · ${labels ? 'with' : 'without'} nameplates`}
                    width="1280"
                    height="720"
                />
            </button>
            <p className="scene-caption">{descriptions[mode]}</p>
            <section className="draws" aria-labelledby="draw-title">
                <div>
                    <h2 id="draw-title">Draw calls per frame</h2>
                    <p>
                        Matching designs · {count} heroes · {labels ? 'With' : 'Without'} nameplates
                    </p>
                </div>
                <div className="bars">
                    <div>
                        3D rigs
                        <span>
                            <i style={{ width: `${(100 * models) / max}%` }} />
                        </span>
                        <strong>{formatCount(models)}</strong>
                    </div>
                    <div>
                        2D sprites
                        <span>
                            <i style={{ width: `${(100 * sprites) / max}%` }} />
                        </span>
                        <strong>{formatCount(sprites)}</strong>
                    </div>
                </div>
            </section>
            <footer>
                These counts cover one staged Godot frame at 1280 × 720 on a software renderer. Frame rate on gaming
                hardware still needs testing.
            </footer>
        </>
    );
}
