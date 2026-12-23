const shapes = {
    helmet: (
        <>
            <path d="M5 10a7 7 0 0 1 14 0v8l-5 3v-6l3-2v-2l-5 2-5-2v2l3 2v6l-5-3z" />
            <path d="M12 4v6m-4-4 4-4 4 4" />
        </>
    ),
    sun: (
        <>
            <circle cx="12" cy="12" r="5" />
            <path d="M12 1v4m0 14v4M1 12h4m14 0h4M4 4l3 3m10 10 3 3M4 20l3-3M17 7l3-3" />
        </>
    ),
    star: <path d="m12 1 2.6 8.4L23 12l-8.4 2.6L12 23l-2.6-8.4L1 12l8.4-2.6zM12 1v22M1 12h22" />,
    bow: <path d="M2 5q17-1 17 17L2 5Zm1 16L21 3m-5 1 5-1-1 5M3 17v4h4" />,
    daggers: (
        <path d="m3 3 5 1 10 12-2 2L4 8 3 3Zm11 17 6-6m-3 3 4 4M9 14l-3 2 2 2 3-3m3-6 2-5 5-1-1 5-4 3M4 14l6 6m-3-3-4 4" />
    ),
    bloom: (
        <>
            <circle cx="12" cy="12" r="2.4" />
            {[0, 60, 120, 180, 240, 300].map((angle) => (
                <path key={angle} transform={`rotate(${angle} 12 12)`} d="M10.6 10Q7.3 6 12 1.5Q16.7 6 13.4 10" />
            ))}
        </>
    ),
    archive: <path d="M3 4h18v4H3zm1 4v12h16V8M9 12h6" />,
    back: <path d="M20 12H4m7-7-7 7 7 7" />,
    shield: <path d="M12 2 3.5 5v6q0 6 8.5 11 8.5-5 8.5-11V5zM12 6v12" />,
    cross: <path d="M9 3h6v6h6v6h-6v6H9v-6H3V9h6z" />,
    crystal: <path d="m12 2 7 10-7 10-7-10zm0 0v20M5 12l7 2 7-2" />,
    clock: (
        <>
            <circle cx="12" cy="12" r="9" />
            <path d="M12 6v6l4 2" />
        </>
    ),
    expand: <path d="M9 4H4v5m11-5h5v5m0 6v5h-5M4 15v5h5" />,
    play: <path d="M6 4v16l13-8Z" fill="currentColor" />,
    pause: <path d="M7 4v16m10-16v16" strokeWidth="4" />,
    replay: <path d="M4 11a8 8 0 1 1 2 6M4 4v7h7" />,
    rotate: <path d="M8 9C4 10 2 11 2 13c0 3 5 4 10 4s10-1 10-4c0-2-2-3-6-4M9 13l4 4-4 4M12 3v7" />,
    close: <path d="m5 5 14 14M19 5 5 19" />,
    lineup: <path d="M2 6h4v12H2zm7-3h6v18H9zm9 3h4v12h-4z" />,
    inspect: (
        <>
            <circle cx="10" cy="10" r="7" />
            <path d="m15 15 6 6m-11-14v6m-3-3h6" />
        </>
    ),
    next: <path d="m9 5 7 7-7 7" />,
    previous: <path d="m15 5-7 7 7 7" />,
};

export function classGlyph(sigil: string) {
    return Object.hasOwn(shapes, sigil) ? (sigil as keyof typeof shapes) : 'crystal';
}

export function Glyph({ name, size = 18 }: { name: keyof typeof shapes; size?: number }) {
    return (
        <svg
            aria-hidden="true"
            viewBox="0 0 24 24"
            width={size}
            height={size}
            fill="none"
            stroke="currentColor"
            strokeWidth="1.65"
            strokeLinecap="round"
            strokeLinejoin="round"
        >
            {shapes[name]}
        </svg>
    );
}
