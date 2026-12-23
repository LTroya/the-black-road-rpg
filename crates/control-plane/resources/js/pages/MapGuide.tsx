import { Head, Link } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';
import '../../css/maps.css';
import concepts from '../../images/maps/concepts.json';
import { Glyph } from '../codex/Glyph';
import { BossFight } from '../maps/BossFight';
import { TownLife, TravelLinks } from '../maps/TownLife';
import { TrailMap } from '../maps/TrailMap';
import { chapters, mapLink, media, type Guide, type Outpost, type View } from '../maps/guide';

function Viewer({ view, close }: { view: View; close: () => void }) {
    const dialog = useRef<HTMLDialogElement>(null);
    useEffect(() => {
        dialog.current?.showModal();
    }, []);

    return (
        <dialog
            ref={dialog}
            className="map-viewer"
            aria-label={view.name}
            onClose={close}
            onClick={(event) => {
                if (event.target === event.currentTarget) dialog.current?.close();
            }}
        >
            <div>
                <header>
                    {view.name}
                    <button type="button" onClick={() => dialog.current?.close()} aria-label="Close viewer">
                        <Glyph name="close" size={22} />
                    </button>
                </header>
                {'movie' in view ? (
                    <video src={view.movie} aria-label={view.name} controls autoPlay muted playsInline />
                ) : (
                    <img src={view.image} alt={view.name} />
                )}
            </div>
        </dialog>
    );
}

function QuestList({ quests }: Pick<Guide, 'quests'>) {
    return (
        <section id="quests" className="field-section" aria-labelledby="quests-title">
            <div className="field-heading">
                <h2 id="quests-title">Quests</h2>
                <span className="eyebrow">
                    Hero window · <kbd>I</kbd>
                </span>
            </div>
            <p>On a saved character, open the Quests tab to accept a task and return there to claim its rewards.</p>
            {quests.map((quest) => (
                <details key={quest.name} className="task">
                    <summary>
                        <span>Lv {quest.level}</span>
                        <strong>{quest.name}</strong>
                        <span className="objective">{quest.objectives.join(' · ')}</span>
                        <Glyph name="next" size={17} />
                    </summary>
                    <div>
                        <p>
                            {quest.requires.length
                                ? `Turn in ${quest.requires.join(' and ')} first.`
                                : 'No prior quest required.'}
                        </p>
                        <p className="road-detail">
                            {[`${quest.xp} XP`, `${quest.gold} gold`, ...quest.items].join(' · ')}
                        </p>
                    </div>
                </details>
            ))}
        </section>
    );
}

function FutureMaps({ open }: { open: (view: View) => void }) {
    return (
        <section className="field-section" aria-labelledby="concepts-title">
            <div className="field-heading">
                <h2 id="concepts-title">Future map concepts</h2>
                <span className="eyebrow">Early artwork</span>
            </div>
            <div className="grid gap-10 md:grid-cols-2">
                {concepts.map(({ chapter, setting, image, family, lineup, note }) => (
                    <article key={chapter}>
                        <button
                            type="button"
                            className="location-photo mb-6"
                            aria-label={`Enlarge ${family}`}
                            onClick={() =>
                                open({ image: media('concepts', image), name: `${setting} concept · ${family}` })
                            }
                        >
                            <img src={media('concepts', image)} alt={lineup} width="1774" height="887" loading="lazy" />
                            <span>
                                <Glyph name="expand" size={17} />
                            </span>
                        </button>
                        <div className="eyebrow">
                            Map {chapter} · {setting}
                        </div>
                        <h3 className="mt-2 mb-3">{family}</h3>
                        <p className="road-detail mb-2">{lineup}</p>
                        <p>{note}</p>
                    </article>
                ))}
            </div>
        </section>
    );
}

export default function MapGuide(guide: Guide | Outpost) {
    const { slug, title, isSafeTown } = guide;
    const chapter = chapters[slug];
    const [view, setView] = useState<View | null>(null);
    return (
        <div className="field-guide" id="top">
            <Head title={`${title} · Map guide · Black Road`} />
            <header className="field-mast">
                <div className="field-wrap">
                    <Link className="field-brand" href="/" aria-label="Black Road home">
                        <svg viewBox="0 0 36 44" width="32" height="39" fill="none" aria-hidden="true">
                            <path d="M18 2 34 8v14q-3 12-16 20Q5 34 2 22V8Z" stroke="currentColor" strokeWidth="1.5" />
                            <path d="M18 7 29 28 18 19 7 28ZM18 22l3 7-3 7-3-7Z" fill="currentColor" />
                        </svg>
                        Black Road
                    </Link>
                    <nav aria-label="Map guide">
                        {isSafeTown ? (
                            <>
                                <a href="#map">Town map</a>
                                <a href="#services">Services</a>
                                <a href="#travel">Travel</a>
                            </>
                        ) : (
                            <>
                                <a href="#map">Trail map</a>
                                <a href="#enemies">Enemies</a>
                                <a href="#boss">Boss fight</a>
                                <a href="#quests">Quests</a>
                            </>
                        )}
                    </nav>
                    <Link className="gallery-return" href="/heroes">
                        <Glyph name="helmet" size={19} />
                        Heroes
                    </Link>
                </div>
            </header>
            <main>
                <section className="panorama" aria-labelledby="guide-title">
                    <img className="panorama-art" src={media(slug, 'cover.webp')} alt="" fetchPriority="high" />
                    <div className="field-wrap">
                        <span className="eyebrow">
                            <i />
                            {isSafeTown
                                ? 'Safe town · All levels'
                                : `Map ${chapter.chapter} · Levels ${guide.levelMin}–${guide.levelMax}`}
                        </span>
                        <h1 id="guide-title">{title}</h1>
                        <p>{chapter.intro}</p>
                        <div className="guide-actions">
                            <Link href={`${mapLink(slug)}/play`} className="gold-action">
                                <Glyph name="helmet" size={20} /> Play solo
                            </Link>
                            <button
                                type="button"
                                className="tour-button"
                                onClick={() => setView({ movie: media(slug, 'tour.mp4'), name: `${title} · Map tour` })}
                            >
                                <Glyph name="play" size={15} /> Watch tour <span>{isSafeTown ? '0:18' : '0:21'}</span>
                            </button>
                        </div>
                    </div>
                </section>
                <div className="field-wrap">
                    <TrailMap key={slug} guide={guide} open={setView} />
                    {isSafeTown ? (
                        <TownLife guide={guide} open={setView} />
                    ) : (
                        <>
                            <section id="enemies" className="field-section" aria-labelledby="choir-title">
                                <div className="field-heading">
                                    <h2 id="choir-title">{chapter.family}</h2>
                                    <button
                                        type="button"
                                        className="text-action"
                                        onClick={() =>
                                            setView({
                                                movie: media(slug, 'choir.mp4'),
                                                name: `${chapter.family} · Enemy animations`,
                                            })
                                        }
                                    >
                                        <Glyph name="play" size={14} /> Watch attacks
                                    </button>
                                </div>
                                <div className="bestiary">
                                    {guide.enemies.map(({ rig, rank, level, name, count, hp }) => (
                                        <article key={rig}>
                                            <button
                                                type="button"
                                                aria-label={`Inspect ${name}`}
                                                onClick={() =>
                                                    setView({
                                                        image: media(slug, `${rig}.webp`),
                                                        name: `${name} · ${chapter.creatures[rig].name}`,
                                                    })
                                                }
                                            >
                                                <img
                                                    src={media(slug, `${rig}.webp`)}
                                                    loading="lazy"
                                                    alt={chapter.creatures[rig].name}
                                                />
                                                <Glyph name="expand" size={16} />
                                            </button>
                                            <div>
                                                <div className="eyebrow">
                                                    {rank === 'normal' ? 'Common' : rank} · Level {level}
                                                </div>
                                                <h3>{name}</h3>
                                                <em>{chapter.creatures[rig].name}</em>
                                                <p>{chapter.creatures[rig].note}</p>
                                                <p className="road-detail">
                                                    {hp.toLocaleString('en-US')} HP{' '}
                                                    {rank === 'boss' ? 'solo' : `· ${count} across the camps`}
                                                </p>
                                            </div>
                                        </article>
                                    ))}
                                </div>
                            </section>
                            <BossFight guide={guide} open={setView} />
                            <QuestList quests={guide.quests} />
                        </>
                    )}
                    <TravelLinks guide={guide} />
                    {!isSafeTown && <FutureMaps open={setView} />}
                </div>
            </main>
            <footer className="field-wrap">
                <Link href="/">
                    <Glyph name="back" size={16} /> Control plane
                </Link>
                <Link href="/#downloads">
                    Desktop game <Glyph name="next" size={15} />
                </Link>
            </footer>
            {view && <Viewer view={view} close={() => setView(null)} />}
        </div>
    );
}
