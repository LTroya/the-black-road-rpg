import { useState } from 'react';
import { art, directions, heroes, pitch, type Edition } from './art';
import { Choices, Heading, Sprite, Still, useArrows } from './Controls';

const facings = {
    south: 'Front',
    southeast: 'Front right',
    east: 'Right',
    northeast: 'Back right',
    north: 'Back',
    northwest: 'Back left',
    west: 'Left',
    southwest: 'Front left',
};
const sizes = { small: 'Small', play: 'Play size', large: 'Full size' };

export function Directions() {
    const [edition, setEdition] = useState<Edition>('after');
    const [facing, setFacing] = useState<keyof typeof facings>('south');
    const [size, setSize] = useState<keyof typeof sizes>('play');
    const index = directions.indexOf(facing);
    useArrows((delta) =>
        setFacing(directions[(index + delta + directions.length) % directions.length] as keyof typeof facings),
    );

    return (
        <>
            <Heading
                title="Eight directions"
                actions={
                    <Choices
                        label="Design"
                        options={{ before: 'Earlier', after: 'Revised' }}
                        value={edition}
                        onChange={setEdition}
                    />
                }
            >
                Turn the party with the arrow keys to see each silhouette from the {pitch}° game camera.
            </Heading>
            <div className="toolbar">
                <Choices label="Facing" options={facings} value={facing} onChange={setFacing} />
            </div>
            <div className={`facings ${size}`}>
                {heroes.map((hero) => (
                    <figure key={hero.visual_rig_id}>
                        <Sprite
                            src={art(`${hero.visual_rig_id}/directions`)}
                            index={index + (edition === 'after' ? directions.length : 0)}
                            alt={`${hero.label}, ${edition === 'after' ? 'revised' : 'earlier'}, ${facings[facing]}`}
                        />
                        <figcaption>{hero.label}</figcaption>
                    </figure>
                ))}
            </div>
            <div className="toolbar">
                <Choices label="Sprite size" options={sizes} value={size} onChange={setSize} />
                <span className="hint" aria-live="polite">
                    {facings[facing]} · Idle · {pitch}° overhead
                </span>
            </div>
            <footer>
                All sprites use the same ground pivot. Full size shows the original 256 × 256 frames where space
                permits.
            </footer>
        </>
    );
}

const pairs = {
    models: [
        ['before-front', 'Previous game model'],
        ['final-front', 'Approved Spartan'],
    ],
    overhead: [
        ['final-overhead', 'Approaching'],
        ['final-rear', 'Moving away'],
    ],
    sword: [
        ['final-raise', 'Wind-up · Frame 5'],
        ['final-slash', 'Strike · Frame 8'],
    ],
    shield: [
        ['final-guard', 'Guard'],
        ['final-bash', 'Shield bash · Frame 13'],
    ],
    movement: [
        ['final-run', 'Forward stride'],
        ['final-fall', 'Kneeling collapse'],
    ],
};
const angles = {
    models: 'Before and after',
    overhead: 'Overhead',
    sword: 'Sword',
    shield: 'Shield',
    movement: 'Run and fall',
};

export function Godot() {
    const [angle, setAngle] = useState<keyof typeof angles>('models');
    const keys = Object.keys(angles) as (keyof typeof angles)[];
    useArrows((delta) => setAngle(keys[(keys.indexOf(angle) + delta + keys.length) % keys.length]));

    return (
        <>
            <Heading title="Spartan in Godot">
                Inspect the imported game model in the Godot character showcase. Select an image for the full 640 × 640
                capture.
            </Heading>
            <div className="toolbar">
                <Choices label="Godot captures" options={angles} value={angle} onChange={setAngle} />
            </div>
            <div className="pairs godot">
                {pairs[angle].map(([file, caption]) => (
                    <Still key={file} size={640} src={art(`godot/${file}`)} alt={`Spartan Warlord, ${caption}`}>
                        <strong>{caption}</strong>
                    </Still>
                ))}
            </div>
        </>
    );
}
