import { useEffect, useState } from 'react';
import { art, type ClassInfo } from './catalog';
import { Glyph } from './Glyph';

export function Skills({ info, onPreview }: { info: ClassInfo; onPreview: (slot: string) => void }) {
    const [index, setIndex] = useState(0);
    const ability = info.abilities[index];
    useEffect(() => {
        function handleKey(event: KeyboardEvent) {
            if (
                event.metaKey ||
                event.altKey ||
                event.ctrlKey ||
                event.repeat ||
                document.querySelector('dialog[open]')
            )
                return;
            if (
                event.target instanceof HTMLElement &&
                event.target.closest('input, textarea, select, [contenteditable]')
            )
                return;
            const pressed = info.abilities.findIndex((item) => item.slot === event.key.toLowerCase());
            if (pressed >= 0) setIndex(pressed);
        }
        window.addEventListener('keydown', handleKey);
        return () => window.removeEventListener('keydown', handleKey);
    }, [info]);

    if (!ability) return null;

    return (
        <section className="codex-skills" aria-labelledby="ability-label">
            <h2 className="codex-rule" id="ability-label">
                Class abilities
            </h2>
            <div className="skill-bar" role="group" aria-label="Select ability">
                {info.abilities.map((item, i) => (
                    <button
                        key={item.id}
                        type="button"
                        aria-label={`${item.slot.toUpperCase()} · ${item.name}`}
                        title={item.name}
                        aria-pressed={i === index}
                        onClick={() => setIndex(i)}
                    >
                        {art(`abilities/${item.id}`) && (
                            <img src={art(`abilities/${item.id}`)} width="68" height="68" alt="" />
                        )}
                        <kbd>{item.slot.toUpperCase()}</kbd>
                    </button>
                ))}
            </div>
            <div className="skill-description" aria-live="polite" aria-atomic="true">
                <div className="skill-title">
                    <h3>{ability.name}</h3>
                    <button
                        type="button"
                        className="skill-preview"
                        title={`Play ${ability.name} animation`}
                        aria-label={`Play ${ability.name} animation`}
                        aria-haspopup="dialog"
                        onClick={() => onPreview(ability.slot)}
                    >
                        <Glyph name="play" size={12} />
                    </button>
                    <span>
                        <Glyph name="clock" size={14} />
                        <span className="sr-only">Cooldown </span>
                        {ability.cooldown}s
                    </span>
                    <span>
                        <Glyph name="crystal" size={14} />
                        {ability.cost} {info.resource}
                    </span>
                </div>
                <p>{ability.description}</p>
            </div>
        </section>
    );
}
