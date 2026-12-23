"""Shared silhouettes. Forward is +Z. Fields and fans use a unit footprint."""
from math import cos, pi, sin, tau
from random import Random

from geometry import Mesh, V, Y, Z, delay, fixed, radial


def flare(m, at, color, light, size=1, *, start=0, tilt=0.0):
    """A hard, glinting contact with a broad falloff."""
    m.glow(at, 0.62 * size, 0.56 * size, color, delay((-0.06, 0.04, 0.31), start), 0.46)
    for angle, length in ((tilt, 0.87), (tilt + pi / 2, 0.58)):
        for sign in [-1, 1]:
            v = V(cos(angle), sin(angle), 0.25) * (length * sign * size)
            m.dart(fixed(at), [v * k for k in (0.12, 1, 0.58)], 0.065 * size,
                   delay((-0.035, 0.045, 0.23), start), light, color, ridge=0.14)


def footprint(m, color, light, n=8, *, duration=0.65, petals=0, intensity=0.5):
    """A soft wash and separated points of light at the true radius, never a danger decal."""
    m.glow(Y * 0.045, 1.0, 1.0, color, (-0.03, 0.08, duration), 0.36 * intensity, ground=True)
    for i in range(n):
        angle = tau * i / n

        def edge(u, k):
            a = angle + (u - 0.5) * tau * 0.92 / n
            r = [0.24, 0.98, 1][k] - 0.05 * sin(u * pi)
            return radial(a, r, 0.064), radial(a, 0.049, 0.04)

        m.strip(6, edge, (-0.06, 0.19, duration), [
            (-1, color, 0), (-0.16, color, intensity * 0.73), (0, light, intensity), (0.42, color, 0)
        ])
        if petals:
            def leaf(u, k):
                a = angle + (0.04, 0.17, 0.26)[k] * sin(u * pi)
                return (radial(a, (0.16, 0.86, 0.96)[k] * u, 0.08 + u * u * petals),
                        radial(a + pi / 2, 0.68 / n, 0.04))
            m.stroke(6, leaf, (-0.02, 0.16, duration * 0.92), color, light, alpha=intensity * 0.68)


def beam(color, light, *, width=0.19, twist=0.0, life=0.32, weave=0.0):
    """A socket-to-contact trace. Z is stretched by the actual beam length."""
    m = Mesh()
    for i in [0, 1]:
        def path(u, k):
            a = pi * i / 2 + u * twist
            pos = V(weave * sin(u * tau) * sin(pi * u), weave * sin(u * pi) * 0.5, u)
            return pos, V(sin(a), cos(a)) * (width * (0.75, 1, 0.03)[k])
        m.stroke(12, path, (-0.08, 0.025, life), color, light, alpha=0.9)
    if twist:
        for sign in (-1, 1):
            def helix(u, k):
                a = twist * u + k * 1.15
                axis = V(sin(a), cos(a))
                return Z * u + axis * (width * sign * 1.4 * sin(pi * u)), axis * (width * 0.39)
            m.stroke(17, helix, (-0.08, 0.05, life * 1.1), color, light, alpha=0.78)
    return m


def rise(m, color, light, *, n=3, radius=0.75, height=2, life=0.75, twist=3.8, alpha=0.75):
    for i in range(n):
        def path(u, k):
            a = tau * i / n + twist * u + k * 0.71
            w = radius * (0.89 + sin(u * pi) * 0.22 - 0.5 * u ** 4)
            h = (0.04, 0.06, height * 0.43)[k] + u * height * (0.23, 1, 1.1)[k]
            return radial(a, w, h), radial(a, radius * 0.12, height * 0.13)
        m.stroke(15, path, (-0.075, 0.16, life), color, light, stagger=0.1, alpha=alpha)


def dust(m, color, light, *, n=15, radius=0.84, height=2.25, life=0.86, down=False, width=0.032):
    r = Random(21)
    for i in range(n):
        a = i * tau / n
        p = radial(a, radius * r.uniform(0.52, 1.06), r.uniform(0.06, 0.39))
        d = Y * (height * r.uniform(0.59, 1.1))
        path = [p, p + d * 0.33, p + d + radial(a + 1.1, radius * 0.1)]
        if down:
            path.reverse()
        v = d * (r.uniform(0.07, 0.19) * (-1 if down else 1))
        times = delay((-0.04, life * 0.32, life), r.uniform(-0.16, 0.16))
        m.dart(path, [v * k for k in (0.21, 1, 0.07)], width * r.uniform(0.65, 1.6),
               times, color, light, alpha=0.83)


def charging(color, light, *, lift=1.0, radius=0.64, n=9):
    """Open, inward strokes on the recipient. Leave the centre clear for impact."""
    m = Mesh()
    for band in range(3):
        def gather(u, k):
            a = tau * band / 3 + 0.98 * u + (0, 0.58, 1.66)[k]
            r = radius * (1.37 - 0.35 * u) * (1.04, 0.92, 0.22)[k]
            h = lift + (u - 0.5) * (0.45, 1.21, 0.15)[k] + (-0.37, 0, 0.02)[k]
            return radial(a, r, h), radial(a, 0.089, 0.125)
        m.stroke(10, gather, (-0.06, 0.51, 1.02), color, light, alpha=0.68, stagger=0.07)
    for i in range(n):
        a = i * tau / n
        start = radial(a, radius * 1.26, lift + sin(a * 2) * 0.45)
        end = Y * lift
        path = [start, start * 0.75 + end * 0.25, end]
        direction = end - start
        m.dart(path, [direction * k for k in (0.1, 0.31, 0.01)], 0.064,
               (i / n * 0.31, 0.57 + i % 3 * 0.05, 1.025), color, light, alpha=0.82)
    m.glow(Y * lift, 0.35, 0.48, color, (0.26, 0.96, 1.11), 0.34)
    return m


def slash(m, at, angle, reach, color, light, *, start=0, width=0.23, sag=0.16, life=0.37):
    """A curved cut with a fine, fast white leading edge and a broad colored wake."""
    line = V(cos(angle), sin(angle), 0.21)
    side = V(-sin(angle), cos(angle), 0.08)

    def path(u, k):
        pos = at + line * ((2 * u - 1) * reach) + side * (sag * sin(pi * u))
        return pos + side * (-0.12, 0, 0.09)[k], side * (width * (0.12, 1, 0.12)[k])

    m.strip(11, path, delay((-0.07, 0.04, life), start), [
        (-1.2, color, 0), (-0.14, color, 0.88), (0, light, 1), (0.1, color, 0.81),
        (0.24, color, 0.08), (0.38, light, 0.84), (0.64, color, 0)
    ], stagger=0.065)
