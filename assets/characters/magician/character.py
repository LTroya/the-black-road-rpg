"""Frost astronomer with a charted brim, a travelling lantern and a shard of winter."""

import math

import bmesh
from brkit import (
    Prop,
    add_embroidery,
    add_facet,
    add_jewel,
    add_medallion,
    add_pleated_skirt,
    add_profile,
    add_rivet,
    add_tube,
    add_wrap,
    banded_loft,
    build_palette_mesh,
    cloth_panel,
    color_fade,
    ellipse_ring,
    fitted_animations,
    fitted_limbs,
    hero_palette,
    mirror_sides,
    planted_pose,
    raised_staff,
    staff_arm,
    staff_guard,
    staff_prop,
)

NAME = "magician"
ANIM_STYLE = "caster"

VOID, TWILIGHT, LAPIS, COBALT, TEAL, SASH, TAN, HIDE, BRASS, GOLD, ICE, FROST, AMBER, SILVER = range(14)


def materials(kit):
    return hero_palette(
        "Winter",
        {
            VOID: (0.004, 0.005, 0.017),
            TWILIGHT: (0.021, 0.024, 0.092),
            LAPIS: color_fade((0.014, 0.013, 0.07), (0.024, 0.051, 0.266), 0.47, 1.95),
            COBALT: (0.066, 0.159, 0.46),
            TEAL: (0.036, 0.305, 0.47),
            SASH: (0.486, 0.021, 0.04),
            TAN: (0.233, 0.085, 0.034),
            HIDE: (0.062, 0.024, 0.012),
        },
        {
            BRASS: (0.35, 0.127, 0.04),
            GOLD: (0.847, 0.438, 0.088),
            ICE: (0.154, 0.614, 0.858),
            SILVER: (0.654, 0.753, 0.902),
        },
        {FROST: ((0.071, 0.752, 1), 1.8), AMBER: ((1, 0.345, 0.034), 2.4)},
    )


def star(bm, center, radius, colors, normal=(0, -1, 0)):
    # The four-point north star recurs on the hatband and the travelling coat.
    x, y, z = center
    for i in range(4):
        a = i * math.pi * 0.5
        dx, dz = math.sin(a), math.cos(a)
        path = [
            (x + dx * radius * t, y, z + dz * radius * t, w * radius)
            for t, w in [(-0.053, 0.148), (0.24, 0.242), (1 if i % 2 == 0 else 0.716, 0.012)]
        ]
        add_facet(bm, path, (dz, 0, -dx), normal, colors, 0.012)


def hat(pal):
    bm = bmesh.new()

    # Tilt the brim up over the face. A wave along the rear edge breaks its circular outline.
    def brim_point(a, r, offset=0.035):
        u, v = math.cos(a), math.sin(a)
        h = 0.066 * u + 0.046 * math.sin(2 * a + 0.34) - 0.037 * v - 0.048
        return (r * u, r * v * 0.817, 1.786 + offset + h * r / 0.445)

    def brim(r, offset):
        return [brim_point(i * math.tau / 32, r, offset) for i in range(32)]

    rings = [
        brim(r, h)
        for r, h in [
            (0.108, -0.03),
            (0.224, -0.046),
            (0.389, -0.027),
            (0.457, -0.001),
            (0.47, 0.016),
            (0.467, 0.027),
            (0.438, 0.033),
            (0.405, 0.027),
            (0.381, 0.024),
            (0.229, 0.034),
            (0.13, 0.078),
        ]
    ]
    banded_loft(bm, rings, [VOID, TWILIGHT, TWILIGHT, BRASS, GOLD, COBALT, TWILIGHT, GOLD, LAPIS, LAPIS])
    # The chart is inlaid into the brim. Tiny cool points interrupt warm brass spokes.
    for i in range(20):
        a = i * math.tau / 20
        add_tube(bm, [brim_point(a, 0.297 if i % 5 == 0 else 0.344), brim_point(a, 0.387)], 0.004, GOLD, 4)
        if i % 2 == 0:
            add_jewel(bm, brim_point(a, 0.315), (0.015, 0.015, 0.012), FROST if i % 4 == 0 else GOLD)

    # Drooping tip is lofted across tilted sections rather than squashed into a flat cap.
    rings = []
    for z, x, y, rx, ry, angle in [
        (1.77, 0, 0, 0.194, 0.187, 0),
        (1.845, 0, 0, 0.206, 0.185, 0),
        (1.873, 0.006, 0, 0.199, 0.181, 0),
        (1.895, 0.017, 0.004, 0.18, 0.171, 0),
        (1.928, 0.026, 0.014, 0.178, 0.162, 7),
        (2.001, 0.047, 0.034, 0.145, 0.144, 14),
        (2.057, 0.092, 0.061, 0.119, 0.109, 37),
        (2.116, 0.141, 0.067, 0.095, 0.086, 50),
        (2.142, 0.217, 0.053, 0.066, 0.062, 77),
        (2.126, 0.281, 0.031, 0.05, 0.046, 106),
        (2.087, 0.335, 0.009, 0.027, 0.032, 132),
        (2.007, 0.351, -0.024, 0.003, 0.003, 163),
    ]:
        a = math.radians(angle)
        rings.append(
            [(x + u * math.cos(a), y + v, z - u * math.sin(a)) for u, v, _ in ellipse_ring(0, 0, 0, rx, ry, 18)]
        )
    banded_loft(bm, rings, [LAPIS, COBALT, TWILIGHT, LAPIS, LAPIS, LAPIS, LAPIS, LAPIS, COBALT, LAPIS, TWILIGHT])
    banded_loft(
        bm,
        [
            [(x, y, z + 0.027 * x / 0.2) for x, y, _ in ellipse_ring(0, 0, z, r, r * 0.936, 20)]
            for z, r in [(1.798, 0.21), (1.813, 0.217), (1.868, 0.214), (1.882, 0.209)]
        ],
        [GOLD, HIDE, BRASS],
    )
    star(bm, (0, -0.211, 1.864), 0.096, (GOLD, BRASS, GOLD))
    add_medallion(bm, (0, -0.218, 1.862), 0.041, (BRASS, GOLD, FROST), 6)
    add_tube(bm, [(0.351, -0.024, 2.022), (0.355, -0.029, 1.956)], 0.005, GOLD, 5)
    add_jewel(bm, (0.354, -0.026, 1.946), (0.021, 0.021, 0.041), FROST)
    # Tall swept plume, visible even behind the staff.
    for i in range(2):
        y = 0.014 + i * 0.036
        add_facet(
            bm,
            [
                (-0.176, y, 1.839, 0.018),
                (-0.246, y + 0.026, 1.944, 0.047),
                (-0.31 + i * 0.032, y + 0.072, 2.039 - 0.071 * i, 0.028),
                (-0.318 - i * 0.052, y + 0.124, 2.092 - 0.079 * i, 0.001),
            ],
            (1, 0, 0.63),
            (0, -1, 0),
            (ICE, COBALT, GOLD),
            0.018,
        )
    return build_palette_mesh("Mesh_StarHat", bm, pal, 30)


def mask(pal):
    bm = bmesh.new()
    add_profile(
        bm, [(1.468, 0.088, 0.085), (1.573, 0.136, 0.13), (1.704, 0.14, 0.151), (1.794, 0.118, 0.122)], VOID, 16
    )
    for _, s in mirror_sides():
        add_profile(
            bm,
            [
                (1.602, 0.005, 0.005),
                (1.618, 0.019, 0.012),
                (1.648, 0.019, 0.013),
                (1.658, 0.013, 0.008),
                (1.663, 0.004, 0.003),
            ],
            AMBER,
            9,
            (s * 0.054, -0.142),
        )
    add_wrap(
        bm,
        [
            (1.411, 0.154, 0.147, 0.046, 0.01),
            (1.476, 0.193, 0.172, 0.072, -0.025),
            (1.492, 0.216, 0.193, 0.069, -0.028),
            (1.508, 0.2, 0.172, 0.039, -0.026),
            (1.551, 0.195, 0.191, 0.046, 0.013),
            (1.568, 0.184, 0.168, 0.021, 0.022),
            (1.61, 0.149, 0.166, 0.032, 0.014),
        ],
        [TWILIGHT, COBALT, TEAL, LAPIS, COBALT, TWILIGHT],
    )
    return build_palette_mesh("Mesh_FrostMask", bm, pal, 42)


def mantle(pal):
    bm = bmesh.new()
    add_wrap(
        bm,
        [
            (1.308, 0.333, 0.172, 0.094, -0.006),
            (1.339, 0.353, 0.187, 0.098, -0.006),
            (1.434, 0.282, 0.19, 0.059, 0.01),
            (1.487, 0.196, 0.158, 0.069, 0),
        ],
        [GOLD, TWILIGHT, LAPIS],
    )
    # Overlapping broad, pointed panels frame the upper silhouette.
    for row in [0, 1]:
        for i in range(12):
            a = math.tau * (i + 0.5 * row) / 12
            u, v = math.sin(a), -math.cos(a)
            path = []
            for radius, depth, h, w in [
                (0.17, 0.126, 1.436, 0.029),
                (0.268, 0.177, 1.392, 0.089),
                (0.343, 0.203, 1.304, 0.084),
                (0.401, 0.212, 1.15 - 0.041 * (i % 2), 0.002),
            ]:
                lift = 0.17 * u * u if h < 1.2 else 0
                path.append(
                    (u * (radius - 0.034 * row - 0.224 * lift), v * (depth + 0.016 * row), h + row * 0.073 + lift, w)
                )
            add_facet(
                bm,
                path,
                (-v, u * 0.54, 0),
                (u, v, 0.46),
                (COBALT, LAPIS, GOLD) if row else (LAPIS, TWILIGHT, TEAL),
                0.023,
            )
    # A chain of warm enamel beads holds the collar.
    for i in range(-5, 6):
        a = i * 0.241
        p = (0.254 * math.sin(a), -0.237 * math.cos(a), 1.356 + 0.088 * (1 - math.cos(a)))
        add_jewel(bm, p, (0.022, 0.024, 0.022), GOLD if i % 2 == 0 else SASH, 7)
    add_medallion(bm, (0, -0.244, 1.313), 0.06, (GOLD, SILVER, ICE), 6)
    star(bm, (0, -0.241, 1.203), 0.061, (GOLD, BRASS, GOLD))
    return build_palette_mesh("Mesh_StarMantle", bm, pal, 29)


def tunic(pal):
    bm = bmesh.new()
    add_profile(
        bm,
        [
            (0.876, 0.194, 0.138),
            (0.965, 0.181, 0.13),
            (1.113, 0.187, 0.14),
            (1.261, 0.225, 0.16),
            (1.373, 0.231, 0.148),
            (1.464, 0.108, 0.109),
            (1.586, 0.077, 0.076),
        ],
        [HIDE, TWILIGHT, TWILIGHT, TWILIGHT, LAPIS, VOID],
        16,
    )
    for s in [-1, 1]:
        add_facet(
            bm,
            [
                (s * 0.159, -0.141, 1.334, 0.067),
                (s * 0.136, -0.152, 1.231, 0.057),
                (s * 0.112, -0.147, 1.066, 0.066),
                (s * 0.09, -0.151, 0.974, 0.046),
            ],
            (1, 0.41 * s, 0),
            (0, -1, 0),
            (COBALT, LAPIS, GOLD),
        )
    add_facet(
        bm,
        [
            (-0.167, -0.117, 0.999, 0.037),
            (-0.046, -0.193, 1.113, 0.038),
            (0.093, -0.199, 1.22, 0.037),
            (0.191, -0.131, 1.341, 0.035),
        ],
        (1, 0, -1),
        (0, -1, 0),
        (TAN, HIDE, BRASS),
    )
    add_rivet(bm, (-0.058, -0.209, 1.109), 0.016, colors=(BRASS, GOLD))
    return build_palette_mesh("Mesh_StormCoat", bm, pal, 34)


def robes(pal):
    bm = bmesh.new()
    add_pleated_skirt(
        bm,
        [
            (0.981, 0.193, 0.157),
            (0.815, 0.249, 0.189),
            (0.661, 0.285, 0.244),
            (0.484, 0.332, 0.29),
            (0.466, 0.334, 0.29),
            (0.448, 0.336, 0.287),
        ],
        [TWILIGHT, TWILIGHT, LAPIS, TEAL, TWILIGHT],
        folds=8,
        pleat=0.014,
        scallop=0.112,
    )
    add_pleated_skirt(
        bm,
        [
            (0.942, 0.21, 0.161),
            (0.781, 0.263, 0.213),
            (0.644, 0.313, 0.24),
            (0.577, 0.34, 0.278),
            (0.562, 0.343, 0.279),
        ],
        [LAPIS, LAPIS, COBALT, GOLD],
        folds=7,
        pleat=0.018,
        slit=0.339,
        scallop=0.084,
    )
    cloth_panel(
        bm,
        [
            (0.971, -0.178, 0.081, 0.01, 0.018),
            (0.784, -0.216, 0.087, 0.01, 0.014),
            (0.554, -0.29, 0.082, 0.016, 0.023),
            (0.321, -0.327, 0.075, 0.017, 0.023),
            (0.299, -0.33, 0.073, 0.017, 0.023),
        ],
        cols=11,
        mat_idx=SASH,
        hem_mat=GOLD,
        border_mat=BRASS,
        x_skew=-0.057,
        fold_waves=1.27,
        hem_tatters=[0.105, 0.077, 0.055, 0.022, 0.006, 0, 0.004, 0.024, 0.065, 0.071, 0.108],
        tatter_prev_row=0.92,
    )
    star(bm, (-0.038, -0.369, 0.47), 0.064, (GOLD, BRASS, GOLD))
    add_profile(
        bm,
        [(0.911, 0.207, 0.173), (0.928, 0.221, 0.18), (1.014, 0.206, 0.167), (1.03, 0.199, 0.147)],
        [TAN, HIDE, BRASS],
        16,
    )
    add_medallion(bm, (-0.012, -0.197, 0.965), 0.057, (BRASS, GOLD, ICE), 6)
    for i in range(2):
        x = -0.19 - 0.052 * i
        z = 0.899 + 0.031 * i
        add_profile(
            bm,
            [
                (z - 0.091, 0.055, 0.047),
                (z - 0.065, 0.069, 0.063),
                (z + 0.044, 0.076, 0.064),
                (z + 0.072, 0.063, 0.061),
            ],
            [HIDE, TAN, HIDE],
            8,
            (x, -0.129 + 0.061 * i),
        )
        add_rivet(bm, (x, -0.195 + 0.061 * i, z + 0.008), 0.014, colors=(BRASS, GOLD))
    # Twin etched potion flasks on the opposite hip.
    for j in range(2):
        x = 0.146 + j * 0.059
        y = -0.167 + j * 0.049
        add_profile(
            bm,
            [
                (0.829, 0.022, 0.022),
                (0.856, 0.04, 0.04),
                (0.899, 0.04, 0.04),
                (0.934, 0.018, 0.018),
                (0.959, 0.022, 0.022),
                (0.979, 0.016, 0.016),
            ],
            [TEAL, ICE, ICE, GOLD, HIDE],
            7,
            (x, y),
        )
    return build_palette_mesh("Mesh_TravellerBelt", bm, pal, 29)


def cloak(pal):
    bm = bmesh.new()
    back = cloth_panel(
        bm,
        [
            (1.431, 0.112, 0.204, 0.015, 0.048),
            (1.264, 0.192, 0.258, 0.023, 0.07),
            (1.023, 0.229, 0.319, 0.021, 0.076),
            (0.741, 0.266, 0.347, 0.027, 0.088),
            (0.43, 0.309, 0.421, 0.034, 0.086),
            (0.39, 0.315, 0.425, 0.035, 0.092),
        ],
        cols=17,
        mat_idx=LAPIS,
        border_mat=TEAL,
        hem_mat=GOLD,
        x_skew=0.064,
        fold_waves=2.4,
        hem_tatters=[
            0.156,
            0.127,
            0.028,
            0.03,
            0.084,
            0.021,
            -0.048,
            -0.094,
            0.046,
            -0.051,
            -0.08,
            0.026,
            0.045,
            0.078,
            0.026,
            0.042,
            0.181,
        ],
        tatter_prev_row=0.923,
    )
    # North star with four secondary rays. Work in cloth coordinates so the star
    # is visible across the pleats during the cast and follows the cape chain.
    for sign in (-1, 1):
        for row, direction in ((2.18, 1), (2.18, -1)):
            add_embroidery(
                bm,
                back,
                [
                    (1.09, 0.19, row + 0.14 * direction),
                    (1.53, 0.22, row + 0.262 * direction),
                    (2.78, 0.03, row + 0.46 * direction),
                ],
                TEAL,
                side=sign,
            )
        add_embroidery(bm, back, [(4.7, 0.022, 2.175), (1.48, 0.9, 2.089), (0.47, 0.43, 2.018)], GOLD, side=sign)
        add_embroidery(bm, back, [(4.7, 0.022, 2.175), (1.48, 0.9, 2.247), (0.47, 0.43, 2.333)], ICE, side=sign)
    add_embroidery(
        bm,
        back,
        [(0, 0.025, 1.226), (0, 0.632, 1.99), (0, 1.269, 2.173), (0, 0.625, 2.38), (0, 0.027, 3.53)],
        GOLD,
        lift=0.012,
    )
    add_embroidery(bm, back, [(0, 0.022, 1.86), (0, 0.858, 2.173), (0, 0.025, 2.56)], TWILIGHT, lift=0.018)
    add_embroidery(bm, back, [(0, 0.018, 1.985), (0, 0.508, 2.173), (0, 0.021, 2.402)], ICE, lift=0.021)
    return build_palette_mesh("Mesh_TravellerCloak", bm, pal, 39)


def sleeve(bm, side, s):
    rings = []
    for z, x, r in [
        (0.875, 0.395, 0.091),
        (0.89, 0.389, 0.111),
        (0.905, 0.382, 0.114),
        (0.916, 0.378, 0.117),
        (0.972, 0.356, 0.085),
        (1.044, 0.335, 0.078),
        (1.071, 0.328, 0.068),
    ]:
        ring = ellipse_ring(s * x, -0.012, z, r, r, 14)
        rings.append(
            [
                (u, y, h - (0.12 if side == "L" else 0.028) * max(0, y / r) ** 2 - 0.037 * s * (u - s * x) / r)
                for u, y, h in ring
            ]
        )
    banded_loft(bm, rings, [TWILIGHT, GOLD, TEAL, LAPIS, LAPIS, GOLD])
    add_facet(
        bm,
        [(s * 0.324, -0.093, 1.077, 0.003), (s * 0.365, -0.116, 0.942, 0.046), (s * 0.402, -0.131, 0.836, 0.003)],
        (1, 0, 0),
        (0, -1, 0),
        (COBALT, LAPIS, GOLD),
    )
    add_jewel(bm, (s * 0.36, -0.131, 0.954), (0.014, 0.012, 0.036), ICE)


def staff(pal):
    bm = bmesh.new()
    add_tube(
        bm,
        [
            (0, 0, -0.875),
            (-0.011, 0, -0.812),
            (-0.007, 0, -0.783),
            (0.016, 0, -0.432),
            (0, 0, -0.138),
            (0, 0, -0.116),
            (0, 0, 0.091),
            (0, 0, 0.117),
            (-0.011, 0.007, 0.435),
            (-0.047, 0, 0.694),
            (-0.017, 0, 0.792),
            (-0.008, 0, 0.844),
        ],
        [0.004, 0.026, 0.028, 0.021, 0.026, 0.036, 0.029, 0.032, 0.023, 0.041, 0.046, 0.039],
        [GOLD, BRASS, HIDE, TAN, GOLD, HIDE, GOLD, TAN, HIDE, BRASS, GOLD],
        9,
    )
    # Three twisted branches form the cage of an ice shard.
    for i in range(3):
        a = math.tau * i / 3 + 0.32
        path = [
            (r * math.cos(a + twist), r * math.sin(a + twist), z)
            for z, r, twist in [
                (0.704, 0.03, -1.03),
                (0.817, 0.054, -0.45),
                (0.938, 0.132, 0.16),
                (1.06, 0.146, 0.43),
                (1.196, 0.076, 0.822),
            ]
        ]
        add_tube(bm, path, [0.026, 0.039, 0.026, 0.018, 0.001], [HIDE, TAN, BRASS, GOLD], 8)
    for z, r in [(0.381, 0.034), (0.402, 0.034), (0.704, 0.054), (0.794, 0.058)]:
        x = -0.014 if z < 0.6 else -0.044 if z < 0.75 else -0.017
        add_profile(bm, [(z, r, r), (z + 0.017, r, r)], GOLD, 10, (x, 0))
    add_jewel(bm, (0, 0, 1.023), (0.083, 0.085, 0.163), FROST, 7)
    for s in [-1, 1]:
        add_jewel(bm, (s * 0.092, 0.017, 0.978), (0.033, 0.028, 0.076), ICE, 5)
    # The amber lantern hangs off the outside of the staff.
    add_tube(
        bm,
        [(-0.019, 0, 0.635), (-0.142, 0, 0.71), (-0.237, 0, 0.671), (-0.231, 0, 0.601)],
        [0.017, 0.015, 0.011, 0.006],
        BRASS,
    )
    add_profile(
        bm,
        [
            (0.434, 0.014, 0.014),
            (0.465, 0.055, 0.055),
            (0.483, 0.054, 0.054),
            (0.562, 0.054, 0.054),
            (0.573, 0.062, 0.062),
            (0.609, 0.022, 0.022),
        ],
        [BRASS, GOLD, AMBER, GOLD, BRASS],
        6,
        (-0.231, 0),
    )
    for i in range(6):
        a = i * math.tau / 6
        x, y = -0.231 + 0.053 * math.cos(a), 0.053 * math.sin(a)
        add_tube(bm, [(x, y, 0.477), (x, y, 0.568)], 0.005, HIDE, 5)
    return build_palette_mesh("Equip_FrostStaff", bm, pal, 31)


def wisp(pal):
    bm = bmesh.new()
    add_jewel(bm, (0, 0, 0), (0.056, 0.052, 0.091), FROST)
    for i in range(5):
        a = i * math.tau / 5
        x, y = math.cos(a), math.sin(a)
        add_jewel(
            bm, (x * 0.077, y * 0.071, 0.025 * (i % 3) - 0.014), (0.016, 0.017, 0.034), ICE if i % 2 else FROST, 5
        )
    return build_palette_mesh("Equip_FrostWisp", bm, pal, 24)


def build(kit, mats):
    parts = fitted_limbs(
        mats,
        sleeve=LAPIS,
        bracer=TWILIGHT,
        glove=VOID,
        trousers=TWILIGHT,
        boot=HIDE,
        sole=VOID,
        trim=BRASS,
        bulk=0.97,
        cuffs=sleeve,
        long_skirt=True,
    )
    parts.update(
        Mask=(mask(mats), "head"),
        Hat=(hat(mats), "head"),
        Mantle=(mantle(mats), "chest"),
        Tunic=(tunic(mats), "torso"),
        Robes=(robes(mats), "skirt"),
        Cloak=(cloak(mats), "cape"),
    )
    return {
        "parts": parts,
        "props": [staff_prop(staff(mats)), Prop(wisp(mats), "Socket_Hand_L", (0.423, -0.208, 0.837), (48, 0, 0))],
    }


def animate(P):
    rest = fitted_animations(P, ANIM_STYLE, staff_guard)
    # Raise the staff before the Nova, then drive its ferrule towards the floor.
    raised = {
        **raised_staff(True),
        "Spine": (-8, 0, 0),
        "Chest": (-8, 0, 0),
        "Head": (-10, 0, 0),
        "UpperArm_L": (30, 0, 45),
        "Forearm_L": (20, 0, 0),
        "Cape_01": (-6, 0, 0),
        "Cape_02": (-4, 0, 0),
    }
    slam = {
        **staff_arm((53, 6, -30), (45, 36, 7), (-2, 5, 1)),
        "Spine": (20, -7, 0),
        "Chest": (8, -4, 0),
        "Head": (-8, 0, 0),
        "UpperArm_L": (20, 0, 60),
        "Forearm_L": (10, 0, 0),
        "Cape_01": (-22, 0, 0),
        "Cape_02": (-12, 0, 0),
        "Cape_03": (-8, 0, 0),
    }
    P.keyframes(
        "Cast_FrostNova",
        [
            (1, *rest),
            (12, *planted_pose(raised)),
            (18, *planted_pose(slam, "brace")),
            (28, *planted_pose(slam, "brace")),
            (40, *rest),
        ],
    )
    # Frost Bolt travels from the free hand. Keep the lantern outside the hat.
    gather = {
        **staff_arm((26, -4, -25), (67, 4, 7), (2, 3, -7)),
        "Spine": (4, -18, 0),
        "Chest": (2, -14, 0),
        "UpperArm_L": (60, -6, 15),
        "Forearm_L": (55, 0, 0),
    }
    cast = {
        **staff_arm((-22, 34, -26), (76, 6, 12), (10, 17, 4)),
        "Spine": (10, 14, 0),
        "Chest": (8, 12, 0),
        "UpperArm_L": (88, 0, 8),
        "Forearm_L": (5, 0, 0),
        "Cape_01": (-8, 0, 0),
    }
    P.keyframes(
        "Cast_FrostBolt", [(1, *rest), (8, *planted_pose(gather)), (14, *planted_pose(cast, "lean")), (26, *rest)]
    )
