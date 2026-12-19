import { Head, Link, usePage } from '@inertiajs/react';
import '../../css/heroes.css';
import { Studio } from '../heroes/Studio';
import { Directions, Godot } from '../heroes/Studies';
import { Motion } from '../heroes/Motion';
import { Battlefield } from '../heroes/Battlefield';
import { archiveUrl, heroes } from '../heroes/art';

const tabs = {
    studio: 'Heroes',
    directions: 'Directions',
    motion: 'Motion',
    godot: 'Godot',
    battlefield: 'Battlefield',
};

export default function DeprecatedHeroes() {
    const query = new URLSearchParams(usePage().url.split('?')[1]);
    const tab = Object.keys(tabs).find((key) => key === query.get('tab')) ?? 'studio';
    const rig = query.get('hero') ?? '';
    const hero = heroes.find((item) => item.visual_rig_id === rig || item.aliases?.includes(rig));
    const title = (tab === 'studio' && hero?.label) || tabs[tab as keyof typeof tabs];

    return (
        <div className="gallery">
            <Head title={`${title} · Deprecated · Black Road RPG`} />
            <header className="gallery-mast">
                <div className="gallery-wrap">
                    <Link className="road" href="/" aria-label="Black Road home">
                        <svg viewBox="0 0 36 44" width="31" height="38" fill="none" aria-hidden="true">
                            <path d="M18 2 34 8v14q-3 12-16 20Q5 34 2 22V8Z" stroke="currentColor" strokeWidth="1.5" />
                            <path d="M18 7 29 28 18 19 7 28ZM18 22l3 7-3 7-3-7Z" fill="currentColor" />
                        </svg>
                        Black Road
                    </Link>
                    <nav aria-label="Deprecated hero gallery">
                        {Object.entries(tabs).map(([key, name]) => (
                            <Link
                                key={key}
                                href={key === 'studio' ? archiveUrl : `${archiveUrl}?tab=${key}`}
                                aria-current={tab === key ? 'page' : undefined}
                            >
                                {name}
                            </Link>
                        ))}
                    </nav>
                    <Link href="/heroes" className="site-link">
                        Character gallery <span aria-hidden="true">→</span>
                    </Link>
                </div>
            </header>
            <main className="gallery-wrap">
                <div className="archive-note">
                    <strong>Deprecated</strong>
                    <span>Earlier character models and motion studies</span>
                    <Link href="/heroes">View current artwork →</Link>
                </div>
                {tab === 'studio' && <Studio hero={hero} />}
                {tab === 'directions' && <Directions />}
                {tab === 'motion' && <Motion />}
                {tab === 'godot' && <Godot />}
                {tab === 'battlefield' && <Battlefield />}
            </main>
        </div>
    );
}
