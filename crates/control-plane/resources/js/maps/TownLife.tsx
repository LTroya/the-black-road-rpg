import { Link } from '@inertiajs/react';
import { Glyph } from '../codex/Glyph';
import { mapLink, media, type Guide, type Outpost, type View } from './guide';

export function TownLife({ guide, open }: { guide: Outpost; open: (view: View) => void }) {
    const { slug, sites } = guide;
    return (
        <section className="field-section" id="services" aria-labelledby="services-title">
            <div className="field-heading">
                <h2 id="services-title">Your first visit</h2>
                <span className="eyebrow">Lantern Court</span>
            </div>
            <div className="route-layout">
                <div className="town-intro">
                    <h3>Playing solo</h3>
                    <p>
                        Start on the sun mosaic. Walk right to test your skills on the dummy, or visit a counter and
                        press <kbd>F</kbd> to see what it offers. Press <kbd>I</kbd> to see what you’re carrying.
                        Temporary equipment and loot last for this run.
                    </p>
                    <h3>Playing a saved hero</h3>
                    <p>
                        Walk up and press <kbd>F</kbd> to open a service. You can also reach the same tabs from your
                        character window with <kbd>I</kbd>. Accept a quest at the hall before you head out.
                    </p>
                    <button
                        type="button"
                        className="location-photo"
                        onClick={() =>
                            open({ image: media(slug, 'fountain.webp'), name: 'The fountain in Lantern Court' })
                        }
                    >
                        <img
                            src={media(slug, 'fountain.webp')}
                            alt="Fountain and flower beds beside the sun mosaic"
                            loading="lazy"
                        />
                        <span>
                            <Glyph name="expand" size={17} />
                        </span>
                    </button>
                </div>
                <ol className="town-services">
                    {sites.map(({ service, display_name, hint }, i) => (
                        <li key={service}>
                            <button
                                className="stop-photo"
                                type="button"
                                onClick={() => open({ image: media(slug, `${service}.webp`), name: display_name })}
                                aria-label={`Enlarge ${display_name}`}
                            >
                                <img src={media(slug, `${service}.webp`)} alt="" loading="lazy" />
                                <span>{i + 1}</span>
                            </button>
                            <div>
                                <h3>{display_name}</h3>
                                <p>{hint}</p>
                            </div>
                        </li>
                    ))}
                </ol>
            </div>
        </section>
    );
}

export function TravelLinks({ guide }: { guide: Guide | Outpost }) {
    return (
        <section id="travel" className="field-section" aria-labelledby="travel-title">
            <div className="field-heading">
                <h2 id="travel-title">Waypoint travel</h2>
                <span className="eyebrow">Press T</span>
            </div>
            <div className="route-layout">
                <div>
                    <p>
                        Press <kbd>T</kbd> to walk to the blue crystal. Choose a destination when the travel menu opens.
                        Your whole party travels together once everyone is out of combat.
                    </p>
                    <p className="road-detail mt-4">Connected roads · {guide.destinations.join(' · ')}</p>
                </div>
                <div>
                    {guide.neighbours.map(({ slug, title }) => (
                        <Link key={slug} className="neighbour" href={mapLink(slug)}>
                            <img src={media(slug, 'preview.webp')} loading="lazy" alt="" />
                            <span>
                                <small className="eyebrow">Open guide</small>
                                <strong>{title}</strong>
                            </span>
                            <Glyph name="next" size={18} />
                        </Link>
                    ))}
                </div>
            </div>
        </section>
    );
}
