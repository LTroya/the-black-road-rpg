"""Small, deterministic mesh authoring kit shared by the Godot and Three.js viewers.

Each point has a birth, crest and end position. The UV holds two times for the
crest. Each custom attribute holds one of the other positions and its time.
Vertices can have different lifetimes in the same draw, even along one stroke.
"""
from math import cos, isfinite, pi, sin, sqrt, tau
from random import Random
import struct
from typing import NamedTuple


class V(NamedTuple):
    x: float = 0
    y: float = 0
    z: float = 0

    def __add__(self, other):
        return V(self.x + other.x, self.y + other.y, self.z + other.z)

    def __sub__(self, other):
        return V(self.x - other.x, self.y - other.y, self.z - other.z)

    def __mul__(self, scale):
        return V(self.x * scale, self.y * scale, self.z * scale)

    def cross(self, other):
        return V(self.y * other.z - self.z * other.y, self.z * other.x - self.x * other.z,
                 self.x * other.y - self.y * other.x)

    def unit(self):
        return self * (1 / max(1e-6, sqrt(sum(n * n for n in self))))


O, X, Y, Z = V(), V(1), V(0, 1), V(0, 0, 1)


def radial(angle, radius=1, height=0):
    return V(sin(angle) * radius, height, cos(angle) * radius)


def delay(times, offset):
    return tuple(value + offset for value in times)


def axes(direction):
    side = direction.cross(Y if abs(direction.y) < 0.9 else Z).unit()
    return side, direction.cross(side).unit()


def fixed(point):
    return (point, point, point)


class Mesh:
    def __init__(self):
        self.vertices = []
        self.indices = []
        self.duration = 0

    def vertex(self, positions, times, color, opacity):
        """Times in seconds, or fractional cast time for a wind-up."""
        a, b, c = positions
        start, crest, end = times
        assert start < crest < end and 0 <= opacity <= 1
        assert all(isfinite(n) for n in (*a, *b, *c, *times))
        self.duration = max(self.duration, end)
        # Short crest holds give the eye a clear silhouette between motion and dissolve.
        hold = crest + (end - crest) * 0.12
        rgba = bytes.fromhex(color) + bytes((round(opacity * 255),))
        self.vertices.append((b, (crest, hold), (*a, start), (*c, end), rgba))
        return len(self.vertices) - 1

    def strip(self, samples, path, times, bands, *, stagger=0, taper=True):
        """Sweep a feathered profile along a curve. path(progress, pose) -> centre, half-width."""
        for i in range(samples + 1):
            u = i / samples
            poses = [path(u, k) for k in range(3)]
            width = sin(pi * u) ** 0.66 if taper else 1
            for j, (edge, color, alpha) in enumerate(bands):
                verts = [p + side * (width * edge) for p, side in poses]
                n = self.vertex(verts, delay(times, u * stagger), color, alpha)
                if i and j:
                    m = n - len(bands)
                    self.indices.extend((m - 1, n - 1, n, n, m, m - 1))

    def stroke(self, samples, path, times, color, accent, *, alpha=1, **kwargs):
        self.strip(samples, path, times, [
            (-1, color, 0), (-0.22, color, alpha * 0.69), (0, accent, alpha),
            (0.19, color, alpha * 0.78), (1, color, 0),
        ], **kwargs)

    def glow(self, centre, width, height, color, times, intensity=0.55, *, ground=False, motion=None):
        """Radial gradient in the ground plane or a pair of intersecting upright planes."""
        points = motion or fixed(centre)
        for right, up in ([(X, Z)] if ground else [(X, Y), (Z, Y)]):
            core = self.vertex(points, times, color, intensity)
            for i in range(13):
                a = tau * i / 12
                off = right * (width * cos(a)) + up * (height * sin(a))
                edge = self.vertex([p + off * k for p, k in zip(points, [0.19, 1, 1.3])], times, color, 0)
                if i:
                    self.indices.extend((core, edge - 1, edge))

    def dart(self, origins, directions, half_width, times, color, accent, *, alpha=1, ridge=0.4):
        """A chisel-cut four-sided point. Can grow into a crystal, blade or airborne ember."""
        base = self.vertex(origins, times, color, 0.04)
        tip = self.vertex([p + d for p, d in zip(origins, directions)], times, accent, alpha)
        basis = [axes(d.unit()) for d in directions]
        for i, shade in enumerate([1, 0.58, 0.26, 0.75, 1]):
            a = pi * i / 2
            edges = [p + d * ridge + (side * cos(a) + up * sin(a)) * (half_width * k)
                     for p, d, (side, up), k in zip(origins, directions, basis, [0.18, 1, 0.25])]
            n = self.vertex(edges, times, color, shade * alpha)
            if i:
                self.indices.extend((base, n - 1, n, tip, n, n - 1))

    def burst(self, centre, n, reach, color, accent, *, size=0.04, start=0, rise=0.15,
              lift=0.4, duration=0.5, seed=0):
        r = Random(seed)
        for i in range(n):
            angle = (i + r.uniform(-0.3, 0.3)) * tau / n
            v = radial(angle, r.uniform(0.45, 1) * reach, r.uniform(-0.22, 1) * lift)
            origins = [centre, centre + v * 0.49, centre + v + Y * rise]
            directions = [v * t for t in (0.05, r.uniform(0.13, 0.41), 0.03)]
            times = delay((-0.025, r.uniform(0.04, 0.12), r.uniform(0.7, 1) * duration), start)
            self.dart(origins, directions, size * r.uniform(0.4, 1.3), times, color, accent, alpha=0.87)

    def pack(self, output):
        """Write aligned little-endian planes, in the same order as the two renderers."""
        offset = len(output)
        assert self.vertices and self.indices and len(self.indices) % 3 == 0
        for column, count in enumerate((3, 2, 4, 4)):
            for vertex in self.vertices:
                output.extend(struct.pack(f"<{count}f", *vertex[column]))
        for vertex in self.vertices:
            output.extend(vertex[4])
        output.extend(struct.pack(f"<{len(self.indices)}I", *self.indices))
        assert len(output) - offset == len(self.vertices) * 56 + len(self.indices) * 4
        return {"offset": offset, "vertices": len(self.vertices), "indices": len(self.indices),
                "duration": round(self.duration, 4)}
