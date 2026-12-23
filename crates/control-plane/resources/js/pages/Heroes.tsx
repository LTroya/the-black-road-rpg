import { Head, Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';
import '../../css/codex.css';
import {
    art,
    chapters,
    chapterUrl,
    formKeys,
    forms,
    selection,
    type ClassInfo,
    type PlayableForm,
} from '../codex/catalog';
import { classGlyph, Glyph } from '../codex/Glyph';
import { MotionViewer } from '../codex/MotionViewer';
import { Skills } from '../codex/Skills';
import { Viewer, type View } from '../codex/Viewer';

interface Props {
    classes: Record<string, ClassInfo>;
}

export default function Heroes({ classes }: Props) {
    const { chapter, form, animation } = selection(usePage().url);
    const [viewer, setViewer] = useState<View | null>(null);
    const current = chapter.forms[form];
    const info = classes[chapter.rig];
    const roleGlyph = info?.role === 'Healer' ? 'cross' : info?.role === 'Tank' ? 'shield' : classGlyph(chapter.sigil);
    const rig = chapter.rig;

    function preview(variant: PlayableForm, clip?: string) {
        const url = chapterUrl(chapter, variant) + (clip ? `&animation=${encodeURIComponent(clip)}` : '');
        router.replace({ url, preserveState: true, preserveScroll: true });
    }

    return (
        <div className="codex">
            <Head title={`${current.name} · Character gallery · Black Road`} />
            <header className="codex-mast">
                <div className="codex-wrap">
                    <Link className="codex-brand" href="/" aria-label="Black Road home">
                        <svg viewBox="0 0 36 44" width="32" height="39" fill="none" aria-hidden="true">
                            <path d="M18 2 34 8v14q-3 12-16 20Q5 34 2 22V8Z" stroke="currentColor" strokeWidth="1.5" />
                            <path d="M18 7 29 28 18 19 7 28ZM18 22l3 7-3 7-3-7Z" fill="currentColor" />
                        </svg>
                        Black Road
                    </Link>
                    <nav className="class-nav" aria-label="Character classes">
                        {chapters.map((entry) => (
                            <Link
                                href={chapterUrl(entry)}
                                key={entry.slug}
                                aria-current={chapter === entry ? 'page' : undefined}
                                prefetch
                            >
                                <Glyph name={classGlyph(entry.sigil)} size={21} />
                                {entry.label}
                            </Link>
                        ))}
                    </nav>
                    <div className="codex-links">
                        <Link href="/heroes/deprecated">
                            <Glyph name="archive" size={16} />
                            Deprecated
                        </Link>
                        <Link className="return" href="/">
                            <Glyph name="back" size={16} />
                            Control plane
                        </Link>
                    </div>
                </div>
            </header>
            <main>
                <section className="codex-stage" aria-labelledby="character-title">
                    <div className="codex-wrap codex-scene">
                        <div className="character-heading">
                            <div className="codex-kicker">
                                <i aria-hidden="true" />
                                {forms[form]} concept
                            </div>
                            <h1 id="character-title">{current.name}</h1>
                            {form === 'hero' && info && (
                                <div className="character-traits">
                                    <span>
                                        <Glyph name={roleGlyph} />
                                        {info.role}
                                    </span>
                                    <span>
                                        <Glyph name="crystal" />
                                        {info.resource}
                                    </span>
                                </div>
                            )}
                        </div>
                        <p className="character-summary">{current.summary}</p>
                        <div className="stage-art">
                            <button
                                className="stage-zoom"
                                type="button"
                                onClick={() => setViewer('individual')}
                                aria-label={`Enlarge ${current.name}`}
                            >
                                <img
                                    key={`${rig}/${form}`}
                                    src={art(`${rig}/${form}`)}
                                    alt={`${current.name} full-body concept`}
                                    fetchPriority="high"
                                />
                                <span>
                                    <Glyph name="expand" size={20} />
                                </span>
                            </button>
                            {form !== 'boss' && info && (
                                <button
                                    type="button"
                                    className="play-motions"
                                    onClick={() => preview(form, 'Idle')}
                                    aria-haspopup="dialog"
                                >
                                    <Glyph name="play" size={15} /> Animations
                                </button>
                            )}
                        </div>
                        <div className="character-details">
                            {form === 'hero' && info && (
                                <Skills key={rig} info={info} onPreview={(slot) => preview(form, slot)} />
                            )}
                            {'notes' in current && (
                                <section className="concept-notes">
                                    <h2 className="codex-rule">Design notes</h2>
                                    {current.notes.map(([title, description]) => (
                                        <div key={title}>
                                            <h3>{title}</h3>
                                            <p>{description}</p>
                                        </div>
                                    ))}
                                </section>
                            )}
                            <div className="character-actions">
                                <Link className="practice-link" href={`/playground?class=${chapter.slug}`}>
                                    <Glyph name="daggers" size={17} />
                                    {form === 'hero' ? 'Try in playground' : `Play as ${chapter.label}`}
                                </Link>
                                <button className="study-link" type="button" onClick={() => setViewer('details')}>
                                    <Glyph name="inspect" size={16} /> Art study
                                </button>
                            </div>
                        </div>
                    </div>
                </section>
                <nav className="form-track" aria-label={`${chapter.label} designs`}>
                    <div className="codex-wrap">
                        {formKeys.map((key) => (
                            <Link
                                className="form-link"
                                key={key}
                                aria-label={`${forms[key]} · ${chapter.forms[key].name}`}
                                href={chapterUrl(chapter, key)}
                                aria-current={form === key ? 'page' : undefined}
                                preserveScroll
                                prefetch
                            >
                                <img src={art(`${rig}/${key}-portrait`)} alt="" width="100" height="100" />
                                <span>
                                    <small>{forms[key]}</small>
                                    <span className="form-name">{chapter.forms[key].name}</span>
                                </span>
                            </Link>
                        ))}
                        <button type="button" className="lineup-link" onClick={() => setViewer('lineup')}>
                            <Glyph name="lineup" size={21} />
                            View lineup
                        </button>
                    </div>
                </nav>
            </main>
            {viewer && <Viewer initial={viewer} chapter={chapter} form={form} onClose={() => setViewer(null)} />}
            {animation && form !== 'boss' && info && (
                <MotionViewer
                    key={rig}
                    chapter={chapter}
                    form={form}
                    info={info}
                    animation={animation}
                    onSelect={preview}
                />
            )}
        </div>
    );
}
