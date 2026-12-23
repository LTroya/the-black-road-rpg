import { useState } from 'react';
import { Glyph } from '../codex/Glyph';
import { chapters, media, type Guide, type Outpost, type Point, type View } from './guide';

export function TrailMap({ guide, open }: { guide: Guide | Outpost; open: (view: View) => void }) {
    const { slug, waypoint, destinations, isSafeTown } = guide;
    const chapter = chapters[slug];
    const { span, gate } = chapter;
    const anchors: Record<string, Point> = { gate, crossroads: waypoint };
    if (!isSafeTown) anchors.choir = guide.bossPosition;
    const landmarks = chapter.landmarks.map((item) => {
        const site = isSafeTown ? guide.sites.find(({ service }) => service === item.id) : undefined;
        const camp = isSafeTown ? undefined : guide.camps[item.id];
        return {
            ...item,
            camp,
            site,
            kind: camp?.elite ? 'Elite camp' : item.kind,
            name: site?.display_name ?? item.name ?? item.id,
            pos: site?.pos ?? camp?.pos ?? anchors[item.id],
        };
    });
    const [index, setIndex] = useState(() => landmarks.findIndex((point) => point.id === 'crossroads'));
    const selected = landmarks[index];
    const { camp } = selected;
    const photo = media(slug, `${selected.id}.webp`);
    const scale = (value: number) => 50 + (100 * value) / span;

    function step(by: number) {
        setIndex((current) => (current + by + landmarks.length) % landmarks.length);
    }

    return (
        <section id="map" className="field-section route-section" aria-labelledby="map-title">
            <div className="field-heading">
                <h2 id="map-title">{isSafeTown ? 'Town map' : 'Trail map'}</h2>
                <button
                    type="button"
                    className="text-action"
                    onClick={() => open({ image: media(slug, 'game-map.webp'), name: 'In-game map · Press M to open' })}
                >
                    <Glyph name="expand" size={16} /> In-game map
                </button>
            </div>
            <p className="trail-count">
                <strong>
                    {guide.sideMetres} × {guide.sideMetres} m
                </strong>
                {isSafeTown
                    ? ` · ${guide.sites.length} stops · Choose a number to see what you can do there.`
                    : ` · ${Object.keys(guide.camps).length} camps · ${Object.values(guide.camps).filter((c) => c.elite).length} with elites`}
            </p>
            <div className="route-layout">
                <div className="terrain" role="group" aria-label="Choose a landmark">
                    <img
                        src={media(slug, 'overhead.webp')}
                        alt={
                            isSafeTown
                                ? 'A walled island with four bridges and a sun mosaic in the centre.'
                                : 'A paved causeway divides the valley. Branching trails lead to camps on both sides.'
                        }
                        width="1152"
                        height="1152"
                    />
                    <svg className="pin-leaders" viewBox="0 0 100 100" aria-hidden="true">
                        {landmarks.map(
                            ({ id, label, pos }) =>
                                label && (
                                    <g key={id}>
                                        <line
                                            x1={scale(pos.x)}
                                            y1={scale(pos.z)}
                                            x2={scale(label.x)}
                                            y2={scale(label.z)}
                                        />
                                        <circle cx={scale(pos.x)} cy={scale(pos.z)} r="0.72" />
                                    </g>
                                ),
                        )}
                    </svg>
                    {landmarks.map(({ id, name, kind, label, pos, camp: occupants }, i) => {
                        const point = label ?? pos;
                        return (
                            <button
                                key={id}
                                type="button"
                                className={`pin pin-${id}${occupants?.elite ? ' pin-elite' : ''}`}
                                title={name}
                                aria-label={`${i + 1}. ${name} · ${kind}`}
                                aria-pressed={i === index}
                                aria-controls="landmark"
                                style={{
                                    top: `${scale(point.z)}%`,
                                    left: `${scale(point.x)}%`,
                                }}
                                onClick={() => setIndex(i)}
                            >
                                <span>{i + 1}</span>
                            </button>
                        );
                    })}
                </div>
                <div className="landmark" id="landmark">
                    <button
                        type="button"
                        className="location-photo"
                        onClick={() => open({ image: photo, name: selected.name })}
                        aria-label={`Enlarge ${selected.name}`}
                    >
                        <img src={photo} alt={selected.name} width="1112" height="626" />
                        <span>
                            <Glyph name="expand" size={17} />
                        </span>
                    </button>
                    <div className="location-nav">
                        <span className="eyebrow">
                            Landmark {index + 1} / {landmarks.length} · {selected.kind}
                        </span>
                        <div className="stepper">
                            <button type="button" aria-label="Previous landmark" onClick={() => step(-1)}>
                                <Glyph name="previous" />
                            </button>
                            <button type="button" aria-label="Next landmark" onClick={() => step(1)}>
                                <Glyph name="next" />
                            </button>
                        </div>
                    </div>
                    <div aria-live="polite" aria-atomic="true">
                        <h3>{selected.name}</h3>
                        <p>{selected.note}</p>
                        {selected.site && <p className="road-detail">{selected.site.hint}</p>}
                        {camp && (
                            <p className="road-detail">
                                {Object.entries(camp.occupants)
                                    .map(([name, count]) => `${count} × ${name}`)
                                    .join(' · ')}
                            </p>
                        )}
                        {selected.id === 'crossroads' && (
                            <p className="road-detail">
                                <Glyph name="crystal" size={15} />
                                {destinations.join('  ·  ')}
                            </p>
                        )}
                        {selected.id === 'choir' && (
                            <a className="text-action" href="#boss">
                                See boss tactics <Glyph name="next" size={15} />
                            </a>
                        )}
                    </div>
                </div>
            </div>
            <p className="trail-help">
                Press <kbd>M</kbd> in the game and click a destination to walk there. Press <kbd>S</kbd> to stop.{' '}
                {isSafeTown ? (
                    <>
                        Use <kbd>F</kbd> beside a stop.
                    </>
                ) : (
                    'You can pass between camps on the central road. Side trails may lead you into combat.'
                )}
            </p>
        </section>
    );
}
