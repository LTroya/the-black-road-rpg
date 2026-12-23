import { useState } from 'react';
import { Glyph } from '../codex/Glyph';
import { chapters, media, type Guide, type View } from './guide';

export function BossFight({ guide, open }: { guide: Guide; open: (view: View) => void }) {
    const { slug, phases, partyHp, enemies } = guide;
    const [party, setParty] = useState(1);
    const boss = enemies.find(({ rank }) => rank === 'boss');
    const warning = media(slug, 'ground-slam.webp');
    return (
        <section id="boss" className="field-section" aria-labelledby="boss-title">
            <div className="field-heading">
                <h2 id="boss-title">{boss?.name}</h2>
                <span className="eyebrow">Boss · Level {boss?.level}</span>
            </div>
            <div className="battle-layout">
                <div className="battle-visual">
                    <div className="relative">
                        <button
                            className="location-photo"
                            type="button"
                            aria-label="Enlarge the Ground Slam warning"
                            onClick={() => open({ image: warning, name: 'Ground Slam · Step outside the red circle' })}
                        >
                            <img
                                src={warning}
                                width="1280"
                                height="720"
                                loading="lazy"
                                alt="Ground Slam marks the impact area in red on the choir floor."
                            />
                            <span>
                                <Glyph name="expand" size={17} />
                            </span>
                        </button>
                        <button
                            type="button"
                            className="text-action absolute bottom-3 left-3 rounded-sm border border-[#d8b7849c] bg-[#090a0ee6] px-3"
                            onClick={() =>
                                open({ movie: media(slug, 'dodge.mp4'), name: 'Ground Slam · Dodge and counterattack' })
                            }
                        >
                            <Glyph name="play" size={14} /> Watch the dodge
                        </button>
                    </div>
                    <div className="health">
                        <div>
                            <label htmlFor="party">
                                Party size <b>{party}</b>
                            </label>
                            <output htmlFor="party" aria-live="polite">
                                {partyHp[party - 1].toLocaleString('en-US')} HP
                            </output>
                        </div>
                        <input
                            id="party"
                            type="range"
                            min={1}
                            max={partyHp.length}
                            value={party}
                            onChange={(event) => setParty(event.currentTarget.valueAsNumber)}
                            aria-valuetext={`${party} ${party === 1 ? 'player' : 'players'}`}
                        />
                        <p>Boss health with standard party scaling. Classic raids use fixed health.</p>
                    </div>
                </div>
                <ol className="phases">
                    {phases.map((phase, i) => (
                        <li key={phase.name}>
                            <h3>
                                {phase.name}{' '}
                                <span>{i === 0 ? 'Opening' : `${Math.round(phase.hpBelow * 100)}% HP`}</span>
                            </h3>
                            <p>{chapters[slug].tactics[phase.name]}</p>
                            <p className="ability-list">{phase.skills.join(' · ')}</p>
                            <p className="phase-info">
                                <Glyph name="clock" size={15} /> {phase.recoverySecs.toLocaleString('en-US')}s recovery
                            </p>
                            {phase.summons.map(({ name, count, onEnter, everySecs }) => (
                                <p className="phase-info" key={name}>
                                    <Glyph name="helmet" size={15} />
                                    {count} × {name}
                                    {onEnter && ' on entry'}
                                    {everySecs > 0 &&
                                        `${onEnter ? ' and' : ''} every ${everySecs.toLocaleString('en-US')}s`}
                                </p>
                            ))}
                        </li>
                    ))}
                </ol>
            </div>
        </section>
    );
}
