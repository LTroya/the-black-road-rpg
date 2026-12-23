"""Hero silhouettes, organized by the catalog's VFX hooks.

Only world-space artwork lives here. Reach and footprint come from combat
events. The gallery uses a smaller stage and poses the same artwork at will.
"""
from math import cos, pi, sin, tau
from random import Random

from geometry import Mesh, O, X, Y, Z, V, delay, radial
from motifs import beam, charging, dust, flare, footprint, rise, slash


def spell(stage, *, windup=None, **layers):
    return {"stage": stage, "layers": layers, "windup": windup or {}}


def cleric():
    gold, ivory, mint = "ffb630", "fff7c6", "36f8d1"
    field, mend, smite, wings, blessing, burn = (Mesh() for _ in range(6))

    # Eight sun rays, with a turquoise pulse on patients and a small hot star on enemies.
    footprint(field, gold, ivory, petals=0.19, intensity=0.79, duration=0.86)
    for i in range(8):
        v = radial(tau * i / 8, 0.99)
        field.dart([Y * 0.09 + v * k for k in (0, 0.14, 0.69)],
                   [v * k for k in (0.15, 0.84, 0.22)], 0.038, (-0.07, 0.14, 0.82), gold, ivory)
    rise(blessing, mint, ivory, n=2, radius=0.58, height=1.53, life=0.62, alpha=0.65)
    dust(blessing, mint, ivory, n=8, height=1.47, radius=0.58)
    flare(burn, O, gold, ivory, 0.75, tilt=pi / 4)
    burn.burst(O, 7, 0.49, "ff8431", ivory, size=0.037, lift=0.83)

    # A cross sketched in light, climbing through a double helix.
    rise(mend, mint, ivory, n=2, radius=0.68, twist=5.25)
    dust(mend, mint, ivory, n=18)
    for axis, length in [(X, 0.39), (Y, 0.47)]:
        def cross(u, k):
            p = V(0, [0.65, 1.54, 2.44][k], 0.4) + axis * (length * (u * 2 - 1))
            return p, (Y if axis == X else X) * 0.15
        mend.stroke(6, cross, (-0.08, 0.19, 0.75), mint, ivory, taper=False)
    mend.glow(V(0, 1.54, 0.4), 0.53, 0.53, mint, (0, 0.18, 0.61), 0.31)
    flare(smite, Y, gold, ivory, 1.03, tilt=pi / 4)
    smite.burst(Y, 16, 1.03, gold, ivory, lift=0.83, rise=-0.52, size=0.045)
    for i in [-1, 0, 1]:
        v = V(i * 0.23, 2.15 if not i else 1.3, 0.07)
        smite.dart([Y * h + v for h in [1.4, 0.87, 0.23]], [v * t for t in [-0.46, -1, -0.15]],
                   0.13 if i == 0 else 0.066, (-0.08, 0.026, 0.41), gold, ivory, ridge=0.8)

    # Feather roots start folded together. Outer primaries lift and open first.
    for sign in [-1, 1]:
        for i in range(7):
            def feather(u, k):
                a = i * 0.161
                root = V(0.2 + i * 0.042, 1.11 + i * 0.028, -0.09)
                bend = V(1.46 + i * 0.051, 2.83 - i * 0.319, -0.33 + i * 0.09)
                mid = V(0.82 + sin(a) * 0.66, 2.23 - i * 0.17, -0.29)
                curve = root * (1-u)**2 + mid * (2*u*(1-u)) + bend * (u*u)
                p = V(sign * curve.x * [0.23, 1, 1.16][k], curve.y + [-0.85, 0, 0.68][k], curve.z)
                return p, V(-0.14 * cos(a) * sign, 0.17 + 0.03 * sin(a), 0.05)
            wings.strip(8, feather, delay((-0.09, 0.26, 1.27), 0.026 * i), [
                (-1.2, gold, 0), (-0.39, gold, 0.69), (0.03, ivory, 0.97),
                (0.67, "fff3ae", 0.64), (1, "83f8ff", 0)
            ], stagger=0.09)
    flare(wings, Y * 1.41, gold, ivory, size=1.16)
    wings.glow(Y * 1.5, 0.55, 2.7, gold, (-0.05, 0.17, 0.82), 0.37)
    dust(wings, gold, ivory, n=27, radius=1.15, height=3.13, life=1.17)
    return {
        "vfx_sanctuary_mark": spell("field", field=field, ally=blessing, hit=burn),
        "vfx_holy_mend": spell("self", point=mend, ray=beam(mint, ivory, width=0.1, twist=5.4),
                               windup={"point": charging(mint, ivory)}),
        "vfx_purify": spell("aim", point=smite, ray=beam(gold, ivory, width=0.13, twist=6.28)),
        "vfx_rebirth": spell("self", point=wings,
                             windup={"point": charging(gold, ivory, radius=1.12, n=17, lift=0.38)}),
    }


def spartan():
    bronze, light, red = "ff8724", "fff1ad", "ff3b15"
    bash, sweep, cry, wall, sparks, shout = (Mesh() for _ in range(6))
    flare(bash, O, bronze, light, size=1.04, tilt=0.24)
    bash.burst(O, 20, 1.01, bronze, light, size=0.056, lift=1.1, rise=-0.72)
    for i in range(6):
        a = i * tau / 6
        def chip(u, k):
            h = a + (u - 0.5) * 0.92
            v = V(sin(h), cos(h), 0.15)
            return v * (0.23, 0.51, 0.91)[k], v * 0.15
        bash.stroke(5, chip, (-0.035, 0.07, 0.38), bronze, light)
    # Carry the weapon's diagonal into a tapered, double-edged 90 degree arc.
    def arc(u, k):
        a = (u - 0.5) * pi / 2
        h = 1.56 - u - (0, 0.12, 0.39)[k]
        return radial(a, [0.58, 0.93, 1][k], h), radial(a, -0.305, 0.24)
    sweep.strip(40, arc, (-0.05, 0.125, 0.35), [
        (0, light, 0), (0.06, light, 1), (0.15, light, 0.91), (0.37, bronze, 0.74),
        (0.59, bronze, 0.28), (0.65, light, 0.86), (0.73, bronze, 0.4), (1.15, red, 0),
    ], stagger=0.03)
    sparks.burst(O, 14, 0.91, bronze, light, lift=0.66, rise=-0.56)
    flare(sparks, O, bronze, light, size=0.71, tilt=-0.57)
    # Broken flame front, with ember plumes close to the boots. The hero's
    # taunt must never resemble a solid red enemy danger circle.
    dust(shout, "ff6515", light, n=22, height=1.73, radius=0.97, life=0.65, width=0.043)
    for i in range(8):
        a = tau * i / 8
        def wedge(u, k):
            h = sin(pi * u)
            return (radial(a + (u - 0.5) * 0.67, [0.09, 0.82, 0.99][k], 0.14 + 0.17 * h),
                    radial(a, -0.092, 0.86 * h))
        cry.stroke(7, wedge, (-0.052, 0.235, 0.68), "ff4b12", "ffb735", alpha=0.86)

    # The shield breaks into overlapping bronze scales, each bearing a lambda.
    for i in range(8):
        a = i * pi / 4
        normal = radial(a)
        across = radial(a + pi / 2)
        corners = [(0, 0.96), (-0.42, 0.62), (-0.38, -0.28), (0, -0.77), (0.38, -0.28), (0.42, 0.62)]
        def panel(p, k):
            return (normal * [0.69, 1.01, 1.07][k] + across * p[0] +
                    Y * (1.02 + p[1] + [-0.68, 0, 0.26][k]))
        times = delay((-0.06, 0.17, 1.06), 0.024 * min(i, 8-i))
        centre = wall.vertex([panel((0, 0), k) for k in range(3)], times, bronze, 0.04)
        for j, corner in enumerate(corners + corners[:1]):
            index = wall.vertex([panel(corner, k) for k in range(3)], times, bronze, 0.24)
            if j:
                wall.indices.extend((centre, index-1, index))
        for group in [corners + corners[:1], [(-0.23, -0.17), (0, 0.37), (0.23, -0.17)]]:
            for p, q in zip(group, group[1:]):
                def rim(u, k):
                    line = panel(q, k) - panel(p, k)
                    return panel(p, k) + line * u, normal.cross(line).unit() * 0.036
                wall.strip(1, rim, times, [(-1, bronze, 0), (0, light, 0.78), (1, bronze, 0)], taper=False)
    return {
        "vfx_shield_bash": spell("melee", hit=bash),
        "vfx_phalanx_strike": spell("fan", fan=sweep, hit=sparks),
        "vfx_war_cry": spell("self", field=cry, body=shout),
        "vfx_aegis_wall": spell("self", body=wall),
    }


def assassin():
    violet, red, frost = "883bfa", "ff1844", "ffdeeb"
    flash, trail, cuts, knives, dance, flecks = (Mesh() for _ in range(6))
    # A dark skip, without a hit flash. Streaks pinch shut behind the caster.
    for sign in [-1, 1]:
        def skip(u, k):
            pos = V(sign * (0.28 + 0.32 * sin(u * pi)), u * 1.63, 0.12)
            return pos + Y * k * 0.12, V(0.25, 0, 0.1)
        flash.stroke(8, skip, (-0.05, 0.09, 0.42), violet, "b985ff")
        def stream(u, k):
            offset = sin(u * pi) * sign * (0.15 + 0.04 * k)
            return V(offset, 0.35 * sin(u * tau), u), Y * (0.2 if k == 1 else 0.07)
        trail.stroke(10, stream, (-0.055, 0.055, 0.323), violet, "ce75ff", stagger=0.06)
    dust(flash, violet, "ff80f4", down=True, n=10, height=1.67, radius=0.61, life=0.37)
    slash(cuts, O, -0.82, 1.26, red, frost, width=0.35)
    slash(cuts, O, pi + 0.74, 1, "ea103a", frost, width=0.26, sag=-0.22, start=0.029)
    cuts.burst(O, 13, 0.96, red, frost, size=0.042, lift=0.99, rise=-0.41)
    for i in range(9):
        a = (i - 4) * pi / 17.0
        direction = radial(a)
        h = 1.03 + 0.16 * cos(i * 3)
        def wake(u, k):
            head = [0.17, 0.94, 0.985][k]
            return radial(a + (1-u) * 0.08, head * (0.08 + 0.82*u), h + 0.14*(1-u)), radial(a + pi/2, 0.018, 0.059)
        times = delay((-0.065, 0.105, 0.39), abs(i-4) * 0.011)
        knives.stroke(5, wake, times, red, "ff6770", alpha=0.76)
        knives.dart([Y * h + direction * k for k in [0.06, 0.73, 0.92]],
                    [direction * k for k in [0.115, 0.26, 0.08]], 0.048, times,
                    "c9ddff", "ffffff")
    flecks.burst(O, 7, 0.56, red, frost, size=0.051, lift=0.53)
    # Keep the upper silhouette and both hands clear. The game also has a
    # persistent violet tint and a cut-aware burst controlled by the Rings switch.
    rise(dance, "6823d8", "c577ff", n=3, radius=0.65, height=1.04, life=0.56, alpha=0.63)
    dust(dance, violet, "c39fff", n=13, height=1.75, radius=0.74, life=0.6)
    return {
        "vfx_shadowstep": spell("dash", body=flash, ray=trail, point=flash),
        "vfx_eviscerate": spell("melee", hit=cuts),
        "vfx_fan_of_blades": spell("fan", fan=knives, hit=flecks),
        "vfx_shadow_dance": spell("self", body=dance),
    }


def magician():
    ice, white, violet, fire, amber = "36c8ff", "dcfcff", "7752ff", "ff4916", "ffd34d"
    nova, shards, fall, crater, lance, surge, fuse = (Mesh() for _ in range(7))
    # Frost branches from the centre into three offset rings of angled facets.
    footprint(nova, ice, white, n=6, intensity=0.68)
    r = Random(27)
    for i in range(24):
        a = i * tau / 24
        radius = [0.14, 0.44, 0.65][i % 3]
        h = r.uniform(0.75, 1.38) * [1.14, 0.76, 0.52][i % 3]
        root = radial(a, radius, 0.03)
        v = radial(a, r.uniform(0.12, 0.31), h)
        nova.dart([root, root, root + v * 0.18], [v * k for k in (0.02, 1, 0.34)], 0.069,
                  delay((-0.062, 0.096, 0.65), radius * 0.16), ice, white, alpha=0.87, ridge=0.26)
    nova.burst(Y * 0.5, 19, 0.82, ice, white, size=0.018, lift=1.14, duration=0.71)
    shards.burst(O, 8, 0.53, ice, white, size=0.063, lift=0.89, rise=-0.83)
    # Falling ember, broad hot core, trailing swept tongues and a blazing crater.
    footprint(fall, fire, amber, n=5, intensity=0.76, duration=1.4)
    rock = [V(-0.72, 7, -0.57), V(-0.17, 2, -0.12), Y * 0.17]
    fall.glow(O, 0.22, 0.97, fire, (-0.07, 0.85, 1.21), 0.84, motion=rock)
    for i in range(14):
        a = i * tau / 14
        origins = [p + radial(a, 0.085, -0.43) for p in rock]
        v = V(-0.19, r.uniform(1.36, 3.5), -0.12) + radial(a, 0.061)
        fall.dart(origins, [v * k for k in (0.22, 1, 0.35)], 0.05, (-0.1, 0.85, 1.2),
                  fire, amber, ridge=0.13, alpha=0.83)
    footprint(crater, fire, amber, n=7, intensity=0.83, duration=0.95)
    crater.glow(Y * 0.46, 0.61, 1.61, amber, (-0.085, 0.066, 0.48), 0.89)
    crater.burst(O, 29, 0.91, fire, amber, size=0.033, lift=2.67, rise=-0.45, duration=0.92)
    for i in range(11):
        a = i * tau / 11
        def crack(u, k):
            v = a + 0.12 * sin(u * 14 + i) + u * 0.16
            return radial(v, (0.04 + u * 0.88) * (0.27, 1, 1.04)[k], 0.1), radial(v+pi/2, 0.04, 0.085)
        crater.stroke(8, crack, (-0.063, 0.12, 0.96), fire, amber, stagger=0.081)
    for i in range(7):
        a = tau * i / 7
        v = radial(a, 0.25, r.uniform(0.72, 1.7))
        fuse.dart([radial(a, 0.68, 0.62), Y, Y + v * 0.86], [v * k for k in (0.14, 0.66, 0.03)],
                  0.118, (-0.12, 0.03, 0.57), ice, white, ridge=0.23)
    flare(fuse, Y, ice, white, 0.91, tilt=0.5)
    lance.dart([Z * 0.13, Z * 0.56, Z * 0.95], [Z * k for k in (0.66, 0.48, 0.11)],
               0.176, (-0.1, 0.021, 0.21), ice, white, ridge=0.21)
    for side in (X, Y):
        lance.stroke(4, lambda u, k: (Z * u, side * [0.04, 0.103, 0.01][k]),
                     (-0.07, 0.017, 0.31), ice, white)
    # A double helix holding orbiting, elongated amethysts.
    rise(surge, violet, white, n=2, radius=0.91, height=2.6, life=0.83, twist=5.4)
    for i in range(6):
        a = i * pi / 3
        path = [radial(a + j * 0.69, 0.94, h) for j, h in enumerate([0.1, 0.75+0.32*(i%2), 2])]
        surge.dart(path, [Y * h for h in (0.1, 0.82, 0.09)], 0.115, (-0.03, 0.33, 0.94),
                   violet, "cbf6ff", ridge=0.48)
    dust(surge, ice, white, n=12, height=2.78)
    return {
        "vfx_frost_nova": spell("field", field=nova, hit=shards),
        "vfx_meteor_strike": spell("field", field=crater, windup={"field": fall}),
        "vfx_ice_lance": spell("aim", ray=lance, point=fuse),
        "vfx_arcane_overload": spell("self", body=surge),
    }


def ranger():
    leaf, lemon, red, rose = "85ef52", "fff8af", "ff2042", "ffedf4"
    pierce, mark, volley, seeker, charged, quarry = (Mesh() for _ in range(6))
    # Emerald fletching. A piercing arrow keeps the same line through all confirmed targets.
    for i in range(3):
        a = tau * i / 3
        side = V(cos(a), sin(a))
        def vane(u, k):
            return Z * u + side * (0.12 * sin(u * 3 * pi) * (1-u)), side * 0.093
        pierce.stroke(12, vane, (-0.061, 0.034, 0.27), leaf, lemon)
        pierce.dart([Z * k for k in [0.07, 0.69, 0.93]], [Z * k for k in [0.3, 0.31, 0.12]],
                    0.075, (-0.11, 0.02, 0.18), lemon, "ffffff")
    quarry.burst(O, 7, 0.6, leaf, lemon, size=0.051, lift=0.6, rise=-0.37)
    # Four points close in on the quarry, leaving its persistent status marker to the HUD.
    for i in range(4):
        a = i * pi / 2
        v = V(cos(a), sin(a))
        def chevron(u, k):
            axis = V(sin(a), -cos(a))
            p = v * ([1.42, 0.46, 0.27][k] + abs(2*u-1) * 0.28) + axis * ((u - 0.5) * 0.63)
            return Y + Z * 0.16 + p, v * 0.137
        mark.stroke(6, chevron, (-0.033, 0.219, 0.66), "ff5322", lemon, taper=False)
    mark.glow(Y, 0.34, 0.41, red, (0.07, 0.18, 0.39), 0.42)
    footprint(volley, leaf, lemon, n=7, intensity=0.61, duration=0.77)
    for i in range(15):
        a = tau * i / 15
        p = radial(a, (0.24, 0.49, 0.76)[i % 3], 0.064)
        arrow = V(-0.09, 1.18, -0.09)
        # Barbs land in a wave. Keep the finished bolt embedded during the short green bind.
        times = delay((-0.083, 0.092, 0.77), (i % 4) * 0.044)
        def shaft(u, k):
            return p + arrow * ([2.67, 0, 0][k] + u * [1, 1, 0.29][k]), V(0.025, 0, 0.009)
        volley.stroke(4, shaft, times, leaf, lemon, alpha=0.83, taper=False)
        volley.dart([p + arrow * k for k in [3.34, 0.68, 0.18]], [arrow * 0.32] * 3,
                    0.043, times, leaf, lemon)
        def snare(u, k):
            off = radial(a + tau * u, 0.12, u * (0.06, 0.73, 0.97)[k])
            return p + off, V(0.017, 0.086, 0.011)
        volley.strip(8, snare, delay((0.02, 0.21, 0.88), i % 4 * 0.043),
                     [(-1, leaf, 0), (0, leaf, 0.72), (1, lemon, 0)])
    flare(seeker, Y, red, rose, size=1.27, tilt=0.2)
    seeker.burst(Y, 21, 1.31, red, rose, lift=0.91, rise=-0.74, size=0.052)
    for i in [-1, 1]:
        def lock(u, k):
            x = (1.04 - u * 0.41) * i * (1, 0.66, 0.07)[k]
            return V(x, 1 + cos(pi * u) * 0.68, 0.25), X * 0.137
        charged.stroke(8, lock, (-0.025, 0.64, 1.12), red, rose)
    charged.glow(Y, 0.25, 0.37, red, (0.17, 0.95, 1.18), 0.49)
    return {
        "vfx_piercing_arrow": spell("aim", ray=pierce, hit=quarry),
        "vfx_hunters_mark": spell("aim", point=mark),
        "vfx_snare_volley": spell("field", field=volley),
        "vfx_heartseeker": spell("aim", point=seeker, ray=beam(red, rose, width=0.184, twist=9),
                                windup={"point": charged}),
    }


def warlock():
    plum, violet, poison, mint = "9417dc", "dc7bff", "86f021", "c7ffab"
    hexed, bloom, stitch, reap, decay = (Mesh() for _ in range(5))
    # Three hooked talons suggest the three stacks needed to feed Reap.
    for i in range(3):
        a = tau * i / 3
        def hook(u, k):
            b = a + 1.53 * u + k * 0.38
            v = V(sin(b), cos(b), 0.21)
            return Y + v * ((1.5 - 0.87 * u * u) * [1, 0.59, 0.31][k]), v * (0.27 * u + 0.08)
        hexed.stroke(10, hook, (-0.044, 0.14, 0.57), plum, violet)
    dust(hexed, poison, mint, down=True, radius=0.63, height=1.95, life=0.54, n=9)
    flare(hexed, Y, plum, "eeafff", size=0.56, tilt=pi / 4)
    # A poisonous flower splits into six thorned lobes.
    footprint(bloom, "669819", poison, n=6, intensity=0.52)
    for i in range(6):
        a = tau * i / 6
        for side in [-1, 1]:
            def petal(u, k):
                b = a + (0.15 * u + side * 0.36 * sin(u * pi))
                h = (0.07, 0.6, 0.17)[k] * (sin(pi*u) + u**4)
                return radial(b, u * [0.11, 0.83, 0.97][k], 0.052 + h), radial(b+pi/2, 0.078, 0.17)
            bloom.stroke(9, petal, (-0.074, 0.176, 0.9), plum, poison, alpha=0.81)
        p = radial(a + 0.14, 0.77)
        v = radial(a, 0.16, 1.28)
        bloom.dart([p * 0.3, p, p + Y * 0.23], [v * k for k in (0.05, 1, 0.1)],
                   0.053, (-0.04, 0.206, 0.81), plum, poison)
    dust(bloom, poison, mint, radius=0.68, height=1.38, life=0.96, n=23, width=0.017)
    decay.burst(O, 8, 0.64, poison, mint, size=0.048, lift=0.77, rise=-0.89, duration=0.63)
    # Stitches pull together from opposite sides. The heal-over-time remains a server status.
    for i in range(5):
        for sign in [-1, 1]:
            def seam(u, k):
                pos = V((2 * u - 1) * 0.49 + [0.94, 0, 0][k] * sign,
                        0.5 + i * 0.263 + sign * (u-0.5) * 0.34 + k * 0.08, 0.49)
                return pos, Y * 0.097
            stitch.stroke(5, seam, delay((-0.09, 0.136, 0.53), i * 0.074), plum, mint)
    rise(stitch, plum, violet, n=2, twist=-3.6, height=1.78, radius=0.69)
    dust(stitch, poison, mint, n=10, height=1.65, radius=0.61, life=0.81)
    # Reap draws a single hooked scythe rather than a second dagger cross.
    def scythe(u, k):
        a = u * pi * 1.43 - 0.72 + k * 0.63
        v = V(cos(a), sin(a), sin(a) * -0.44)
        return Y + v * (1.46 - u * 0.74), v * -0.41
    reap.strip(24, scythe, (-0.105, 0.134, 0.58), [
        (-0.17, plum, 0), (0, poison, 1), (0.13, mint, 0.88),
        (0.44, violet, 0.77), (0.79, plum, 0.47), (1.2, plum, 0)
    ], stagger=0.074)
    reap.burst(Y, 16, 1.37, plum, violet, size=0.081, lift=1.36, rise=-0.48, duration=0.78)
    flare(reap, Y, poison, mint, 0.82, tilt=0.85)
    return {
        "vfx_withering_hex": spell("aim", point=hexed, ray=beam(plum, violet, width=0.11, weave=0.32)),
        "vfx_blight_bloom": spell("field", field=bloom, hit=decay),
        "vfx_dark_mending": spell("self", point=stitch, ray=beam(plum, mint, width=0.09, twist=7)),
        "vfx_reap": spell("aim", point=reap, windup={"point": charging(plum, poison, n=13, radius=1.24)}),
    }
