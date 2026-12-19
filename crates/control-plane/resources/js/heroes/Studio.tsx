import { Link, router } from '@inertiajs/react';
import { useState } from 'react';
import { archiveUrl, formatCount, heroUrl, heroes, portrait, views, type Edition, type Hero, type View } from './art';
import { Choices, Heading, Still, useArrows } from './Controls';

const editions = { before: 'Earlier', after: 'Revised', compare: 'Side by side' };
const pair: Edition[] = ['before', 'after'];

function Detail({ hero, view }: { hero: Hero; view: View }) {
    const signature = view === 'action' || view === 'battle';
    const clip = signature ? hero.clip : view === 'run' ? 'Run' : view === 'fall' ? 'Death' : 'Idle';
    const frame = signature ? hero.frame : view === 'run' ? 2 : view === 'fall' ? 24 : 1;
    const actions: Record<string, number | undefined> = hero.actions;

    return (
        <>
            <div className="pairs">
                {pair.map((edition) => (
                    <Still
                        key={edition}
                        size={512}
                        src={portrait(hero.visual_rig_id, edition, view)}
                        alt={`${hero.label}, ${editions[edition]}, ${views[view]}`}
                    >
                        <strong>{edition === 'before' ? 'Earlier' : hero.approved ? 'Approved' : 'Proposed'}</strong>
                        <span>
                            {formatCount(edition === 'before' ? hero.previous_triangles : hero.triangles)} triangles
                        </span>
                    </Still>
                ))}
            </div>
            <div className="readout">
                <span>
                    {clip.replaceAll('_', ' ')} · Frame {frame} of {actions[clip]}
                </span>
                <span>{hero.bones} bones</span>
                <span>{Object.keys(hero.actions).length} clips</span>
                <span>{formatCount(hero.samples)} pose samples</span>
            </div>
        </>
    );
}

export function Studio({ hero }: { hero?: Hero }) {
    const [version, setVersion] = useState<keyof typeof editions>('after');
    const [view, setView] = useState<View>('front');
    const index = hero ? heroes.indexOf(hero) : -1;
    const shots: Edition[] = version === 'compare' ? pair : [version];

    function step(delta: number) {
        const next = heroes[(index + delta + heroes.length) % heroes.length];
        router.replace({ url: heroUrl(next.visual_rig_id), preserveState: true, preserveScroll: true });
    }
    useArrows(hero ? step : undefined, () => router.replace({ url: archiveUrl, preserveState: true }));

    return (
        <>
            {hero ? (
                <Heading
                    title={hero.label}
                    actions={
                        <div className="pager">
                            <Link href={archiveUrl} preserveState>
                                All heroes
                            </Link>
                            <button type="button" onClick={() => step(-1)} aria-label="Previous hero">
                                ←
                            </button>
                            <span>
                                {index + 1} / {heroes.length}
                            </span>
                            <button type="button" onClick={() => step(1)} aria-label="Next hero">
                                →
                            </button>
                        </div>
                    }
                >
                    {hero.note}
                </Heading>
            ) : (
                <Heading
                    title="Hero gallery"
                    actions={<Choices label="Design" options={editions} value={version} onChange={setVersion} />}
                >
                    Select a hero to compare both designs from the same angle.
                </Heading>
            )}
            <div className="toolbar">
                <Choices label="Camera and pose" options={views} value={view} onChange={setView} />
            </div>
            {hero ? (
                <Detail hero={hero} view={view} />
            ) : (
                <div className={`roster ${version === 'compare' ? 'side-by-side' : ''}`}>
                    {heroes.map((item) => (
                        <Link
                            key={item.visual_rig_id}
                            href={heroUrl(item.visual_rig_id)}
                            preserveState
                            className="hero-tile"
                            aria-label={`Compare ${item.label} designs`}
                        >
                            <span className="portraits">
                                {shots.map((edition) => (
                                    <span className="shot" key={edition}>
                                        <img
                                            src={portrait(item.visual_rig_id, edition, view)}
                                            width="512"
                                            height="512"
                                            alt={`${item.label}, ${editions[edition]}, ${views[view]}`}
                                        />
                                        {version === 'compare' && <small>{editions[edition]}</small>}
                                    </span>
                                ))}
                            </span>
                            <span className="hero-name">
                                <span>
                                    <strong>{item.label}</strong>
                                    {version === 'before' ? (
                                        <small>Earlier design</small>
                                    ) : item.approved ? (
                                        <small className="tested">Approved · Godot tested</small>
                                    ) : (
                                        <small>Design preview</small>
                                    )}
                                </span>
                                <span aria-hidden="true" className="expand">
                                    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
                                        <path d="M4 16 16 4M5 4h11v11" stroke="currentColor" strokeWidth="1.5" />
                                    </svg>
                                </span>
                            </span>
                        </Link>
                    ))}
                </div>
            )}
            <footer>
                The Spartan Warlord has been built and tested in Godot. The other five designs are Blender previews. The
                downloadable game clients still use their previous artwork.
            </footer>
        </>
    );
}
