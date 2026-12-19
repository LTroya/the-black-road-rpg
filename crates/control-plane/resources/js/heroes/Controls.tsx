import { useEffect, type ReactNode } from 'react';
import { columns } from './art';

export function Choices<K extends string>({
    label,
    options,
    value,
    onChange,
}: {
    label: string;
    options: Record<K, string>;
    value: K;
    onChange: (key: K) => void;
}) {
    return (
        <div className="choices" role="group" aria-label={label}>
            {(Object.keys(options) as K[]).map((key) => (
                <button type="button" key={key} aria-pressed={value === key} onClick={() => onChange(key)}>
                    {options[key]}
                </button>
            ))}
        </div>
    );
}

export function Heading({ title, children, actions }: { title: string; children: ReactNode; actions?: ReactNode }) {
    return (
        <div className="intro">
            <div>
                <h1>{title}</h1>
                <p>{children}</p>
            </div>
            {actions}
        </div>
    );
}

export function Still({ src, alt, size, children }: { src: string; alt: string; size: number; children: ReactNode }) {
    return (
        <figure className="still">
            <figcaption>{children}</figcaption>
            <a href={src} target="_blank" rel="noopener" aria-label={`Open full size · ${alt}`}>
                <img width={size} height={size} src={src} alt={alt} />
            </a>
        </figure>
    );
}

export function Sprite({ src, index, alt }: { src: string; index: number; alt: string }) {
    return (
        <span className="sprite">
            <img
                src={src}
                alt={alt}
                style={{
                    width: `${columns * 100}%`,
                    left: `${-(index % columns) * 100}%`,
                    top: `${-Math.floor(index / columns) * 100}%`,
                }}
            />
        </span>
    );
}

export function useArrows(step?: (delta: number) => void, close?: () => void) {
    useEffect(() => {
        if (!step) return;
        function onKey(event: KeyboardEvent) {
            if (
                event.altKey ||
                event.ctrlKey ||
                event.metaKey ||
                event.target instanceof HTMLInputElement ||
                event.target instanceof HTMLSelectElement
            )
                return;
            if (event.key === 'Escape') close?.();
            if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
                event.preventDefault();
                step?.(event.key === 'ArrowLeft' ? -1 : 1);
            }
        }
        window.addEventListener('keydown', onKey);
        return () => window.removeEventListener('keydown', onKey);
    }, [step, close]);
}
