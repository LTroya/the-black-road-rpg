import { useEffect, useRef, useState } from 'react';
import { art, formKeys, forms, type Chapter, type Form } from './catalog';
import { Glyph } from './Glyph';

const modes = { individual: 'Character', lineup: 'Lineup', details: 'Art study' };
export type View = keyof typeof modes;

interface ViewerProps {
    chapter: Chapter;
    form: Form;
    initial: View;
    onClose: () => void;
}

export function Viewer({ chapter, form, initial, onClose }: ViewerProps) {
    const dialog = useRef<HTMLDialogElement>(null);
    const [view, setView] = useState(initial);
    const [index, setIndex] = useState(formKeys.indexOf(form));
    const key = formKeys[index];
    const current = chapter.forms[key];

    useEffect(() => {
        dialog.current?.showModal();
    }, []);

    function step(delta: number) {
        setIndex((n) => (n + delta + formKeys.length) % formKeys.length);
    }

    return (
        <dialog
            className="codex-viewer"
            ref={dialog}
            aria-label={`${chapter.label} artwork`}
            onClose={onClose}
            onClick={(event) => {
                if (event.target === event.currentTarget) dialog.current?.close();
            }}
            onKeyDown={(event) => {
                if (view !== 'individual' || event.altKey || event.ctrlKey || event.metaKey) return;
                if (event.key === 'ArrowLeft') step(-1);
                if (event.key === 'ArrowRight') step(1);
            }}
        >
            <div className="viewer-header">
                <span>{chapter.label}</span>
                <div className="viewer-modes" role="group" aria-label="Artwork view">
                    {(Object.keys(modes) as View[]).map((mode) => (
                        <button key={mode} type="button" aria-pressed={mode === view} onClick={() => setView(mode)}>
                            {modes[mode]}
                        </button>
                    ))}
                </div>
                <button
                    type="button"
                    className="viewer-close"
                    aria-label="Close artwork"
                    onClick={() => dialog.current?.close()}
                >
                    <Glyph name="close" size={23} />
                </button>
            </div>
            {view === 'individual' && (
                <div className="viewer-individual">
                    <button type="button" onClick={() => step(-1)} aria-label="Previous character">
                        <Glyph name="previous" size={26} />
                    </button>
                    <figure aria-live="polite">
                        <img src={art(`${chapter.rig}/${key}`)} alt={current.name} />
                        <figcaption>
                            <span>{forms[key]} concept</span>
                            {current.name}
                        </figcaption>
                    </figure>
                    <button type="button" onClick={() => step(1)} aria-label="Next character">
                        <Glyph name="next" size={26} />
                    </button>
                </div>
            )}
            {view === 'lineup' && (
                <figure className="viewer-lineup">
                    <a
                        href={art(`${chapter.rig}/lineup`)}
                        target="_blank"
                        rel="noopener"
                        aria-label="Open full-resolution lineup"
                    >
                        <img
                            src={art(`${chapter.rig}/lineup`)}
                            alt={formKeys.map((k) => chapter.forms[k].name).join(', ')}
                        />
                    </a>
                    <figcaption>
                        {formKeys.map((k, i) => (
                            <button
                                type="button"
                                key={k}
                                onClick={() => {
                                    setIndex(i);
                                    setView('individual');
                                }}
                            >
                                <span>{forms[k]}</span>
                                {chapter.forms[k].name}
                            </button>
                        ))}
                    </figcaption>
                </figure>
            )}
            {view === 'details' && (
                <div className="viewer-details">
                    {formKeys.map((k) => {
                        const { name, subject, detail, focus } = chapter.forms[k];
                        const [x, y, zoom = 1.8] = focus;
                        return (
                            <figure key={k}>
                                <div className="detail-crop">
                                    <img
                                        src={art(`${chapter.rig}/${k}`)}
                                        alt={`${name} · ${subject}`}
                                        style={{
                                            width: `${zoom * 100}%`,
                                            transform: `translate(-${x}%, -${y}%)`,
                                        }}
                                    />
                                </div>
                                <figcaption>
                                    <span>{name}</span>
                                    {subject}
                                </figcaption>
                                <p>{detail}</p>
                            </figure>
                        );
                    })}
                </div>
            )}
        </dialog>
    );
}
