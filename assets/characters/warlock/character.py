"""Warlock in an ivory funerary mask and a fan of blackthorn spines."""

import math

import bmesh
from brkit import (
    Prop,
    add_facet,
    add_hood,
    add_jewel,
    add_medallion,
    add_pleated_skirt,
    add_profile,
    add_rivet,
    add_tube,
    add_visor_eyes,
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
    raised_plate,
    raised_staff,
    staff_arm,
    staff_guard,
    staff_prop,
)

NAME = "warlock"
ANIM_STYLE = "caster"

VOID, SHADE, PLUM, VELVET, RUBY, BONE, BARK, IRON, SILVER, COPPER, GOLD, LILAC, ROT, VIOLET = range(14)


def materials(kit):
    return hero_palette(
        "Thorn",
        {
            VOID: (0.007, 0.004, 0.013),
            SHADE: (0.035, 0.011, 0.066),
            PLUM: color_fade((0.047, 0.009, 0.077), (0.24, 0.036, 0.169), 0.27, 1.79),
            VELVET: (0.14, 0.019, 0.208),
            RUBY: (0.389, 0.033, 0.132),
            BONE: (0.679, 0.561, 0.377),
            BARK: (0.044, 0.013, 0.027),
        },
        {
            IRON: (0.061, 0.055, 0.099),
            SILVER: (0.366, 0.342, 0.482),
            COPPER: (0.357, 0.132, 0.087),
            GOLD: (0.693, 0.389, 0.151),
            LILAC: (0.419, 0.155, 0.486),
        },
        {ROT: ((0.26, 1, 0.347), 2.2), VIOLET: ((0.721, 0.142, 1), 1.63)},
    )


def mask(pal):
    bm = bmesh.new()
    add_hood(bm, PLUM, RUBY, SHADE, VOID, width=0.179, peak=0.039)
    # An almond of carved ivory, split along the bridge of the nose.
    for _, s in mirror_sides():
        face = [
            (0, -0.166, 1.81),
            (s * 0.071, -0.142, 1.765),
            (s * 0.109, -0.119, 1.694),
            (s * 0.093, -0.14, 1.62),
            (s * 0.057, -0.151, 1.569),
            (0, -0.162, 1.518),
        ]
        raised_plate(bm, face, (0, -0.009, 0), BONE, COPPER, 0.1, (s * 0.029, -0.197, 1.663))
        # Dark eye sockets enclose the green lights.
        raised_plate(
            bm,
            [
                (s * 0.012, -0.198, 1.659),
                (s * 0.047, -0.187, 1.688),
                (s * 0.096, -0.156, 1.689),
                (s * 0.074, -0.176, 1.647),
                (s * 0.033, -0.194, 1.639),
            ],
            (0, -0.007, 0),
            VOID,
            IRON,
            0.16,
        )
        add_facet(
            bm,
            [(s * 0.068, -0.176, 1.656, 0.006), (s * 0.053, -0.181, 1.603, 0.008), (s * 0.044, -0.188, 1.57, 0.002)],
            (1, 0, 0),
            (0, -1, 0),
            (IRON, COPPER, IRON),
            0.005,
        )
        # Scalloped veil frames the mask and falls almost to the shoulders.
        for j in range(2):
            x = 0.11 + j * 0.037
            add_facet(
                bm,
                [
                    (x * s, -0.105 + j * 0.028, 1.738, 0.014),
                    (s * (x + 0.012), -0.151 + j * 0.023, 1.632, 0.034),
                    (s * (x + 0.009), -0.164 + j * 0.029, 1.51, 0.033),
                    (s * (x + 0.066), -0.192 + j * 0.012, 1.333 + 0.048 * j, 0.002),
                ],
                (1, 0.25 * s, 0),
                (0, -1, 0),
                (PLUM, SHADE, COPPER),
            )
        add_rivet(bm, (s * 0.136, -0.165, 1.627), 0.021, colors=(COPPER, GOLD), sides=6)
    add_visor_eyes(bm, ROT, y=-0.206, z=1.668, size=0.027, rise=0.012)
    add_jewel(bm, (0, -0.204, 1.741), (0.023, 0.011, 0.051), IRON)
    add_jewel(bm, (0, -0.212, 1.742), (0.011, 0.006, 0.031), ROT)
    add_jewel(bm, (0, -0.198, 1.591), (0.01, 0.006, 0.035), COPPER)
    return build_palette_mesh("Mesh_ThirdEye", bm, pal, 29)


def halo(pal):
    bm = bmesh.new()

    # An interrupted, double metal crescent behind the hood.
    def point(a, r, y=0.104):
        return (r * math.sin(a), y, 1.67 + r * math.cos(a))

    for radius, color, width in [(0.213, IRON, 0.023), (0.249, COPPER, 0.01)]:
        add_tube(bm, [point(math.radians(i), radius) for i in range(-124, 125, 4)], width, color, 7)
    for i in range(-6, 7):
        a = math.radians(18 * i)
        dx, dz = math.sin(a), math.cos(a)
        reach = 0.358 + 0.061 * (i % 2 == 0) + 0.047 * (i == 0) - 0.011 * abs(i)
        skew = 0.052 if i > 0 else -0.052 if i < 0 else 0
        add_facet(
            bm,
            [
                (*point(a, 0.188), 0.013),
                (*point(a, 0.238, 0.085), 0.042),
                (*point(a + skew, 0.29, 0.092), 0.026),
                (*point(a + 2 * skew, reach, 0.129), 0.001),
            ],
            (dz, 0, -dx),
            (0, -1, 0),
            (SILVER, IRON, COPPER),
            0.024,
        )
        add_facet(
            bm,
            [
                (*point(a, 0.232, 0.068), 0.01),
                (*point(a + skew, 0.285, 0.069), 0.012),
                (*point(a + 1.82 * skew, reach - 0.011, 0.12), 0.001),
            ],
            (dz, 0, -dx),
            (0, -1, 0),
            (IRON, IRON, LILAC),
            0.01,
        )
        if i % 2 == 0:
            add_medallion(bm, point(a, 0.239, 0.078), 0.022, (IRON, GOLD, VIOLET), 6)
            add_jewel(bm, point(a, 0.258, 0.132), (0.016, 0.014, 0.023), LILAC)
    return build_palette_mesh("Mesh_Blackthorn", bm, pal, 26)


def seal(bm, x, y, z, length, angle):
    # Folded ivory tags indexed to the same crooked three-stroke symbol.
    def p(a, b, shift=0):
        return (x + a + b * angle, y - b * 0.16 + shift, z - b)

    raised_plate(
        bm,
        [p(-0.023, 0), p(0.023, 0), p(0.025, length * 0.85), p(0.009, length), p(-0.024, length * 0.94)],
        (0, -0.007, 0),
        BONE,
        COPPER,
        0.1,
    )
    add_rivet(bm, p(0, 0.012, -0.009), 0.009, colors=(COPPER, GOLD), sides=6)
    add_tube(
        bm,
        [p(0.007, 0.025, -0.015), p(-0.008, 0.044, -0.015), p(0.007, 0.06, -0.015), p(-0.005, length - 0.016, -0.015)],
        0.004,
        VELVET,
        4,
    )


def shawl(pal):
    bm = bmesh.new()
    add_wrap(
        bm,
        [
            (1.274, 0.316, 0.147, 0.072, 0),
            (1.339, 0.346, 0.186, 0.081, 0),
            (1.404, 0.292, 0.186, 0.039, 0),
            (1.484, 0.157, 0.156, 0.036, 0),
        ],
        [SHADE, PLUM, PLUM],
    )
    # Two rows of talon-like lacquered scales. Each one turns around the neck opening.
    for _, s in mirror_sides():
        for j in range(5):
            x = 0.057 + j * 0.062
            y = -0.172 + 0.006 * j * j
            z = 1.238 + 0.046 * math.sin(0.71 * j) + 0.113 * (j / 4) ** 3
            add_facet(
                bm,
                [
                    (s * (x * 0.58), y + 0.024, 1.439, 0.017),
                    (s * 0.926 * x, y - 0.018, 1.393, 0.054),
                    (s * (x + 0.033), y - 0.029, 1.317, 0.057),
                    (s * (x + 0.057), y - 0.037, z - 0.087, 0.002),
                ],
                (1, 0.14 * s * j, 0),
                (0, -1, 0.24),
                (PLUM, SHADE, LILAC),
                0.022,
            )
            add_facet(
                bm,
                [
                    (s * (x * 0.53), y + 0.047, 1.481, 0.015),
                    (s * x * 0.86, y - 0.034, 1.412, 0.048),
                    (s * (x + 0.031), y - 0.051, 1.362, 0.049),
                    (s * (x + 0.093), y - 0.063, z + 0.018, 0.001),
                ],
                (1, 0.12 * s * j, 0.26 * s),
                (0, -1, 0.48),
                (VELVET, PLUM, COPPER),
                0.024,
            )
            if j in (0, 2):
                seal(bm, s * (x + 0.034), y - 0.031, z - 0.023, 0.128 if j == 0 else 0.1, s * 0.14)
        # A high collar, swept upward at the sides.
        add_facet(
            bm,
            [
                (s * 0.185, 0, 1.322, 0.085),
                (s * 0.266, 0.001, 1.422, 0.096),
                (s * 0.352, 0.052, 1.521, 0.021),
                (s * 0.359, 0.09, 1.557, 0.002),
            ],
            (0, 1, 0),
            (s, 0, 0.56),
            (IRON, VELVET, COPPER),
            0.033,
        )
    add_wrap(
        bm,
        [
            (1.397, 0.186, 0.186, 0.072, -0.034),
            (1.421, 0.205, 0.213, 0.064, -0.026),
            (1.47, 0.188, 0.198, 0.054, 0.023),
            (1.498, 0.192, 0.177, 0.041, 0.019),
            (1.53, 0.159, 0.162, 0.014, -0.013),
            (1.558, 0.14, 0.142, 0.02, -0.01),
        ],
        [GOLD, PLUM, RUBY, SHADE, PLUM],
    )
    add_medallion(bm, (0, -0.221, 1.348), 0.058, (IRON, GOLD, ROT), 6)
    add_jewel(bm, (0, -0.234, 1.254), (0.027, 0.021, 0.057), VIOLET)
    return build_palette_mesh("Mesh_ThornShawl", bm, pal, 28)


def tunic(pal):
    bm = bmesh.new()
    add_profile(
        bm,
        [
            (0.874, 0.183, 0.124),
            (0.998, 0.153, 0.118),
            (1.104, 0.151, 0.109),
            (1.228, 0.196, 0.152),
            (1.346, 0.206, 0.141),
            (1.45, 0.133, 0.119),
            (1.547, 0.077, 0.079),
        ],
        [VOID, SHADE, SHADE, VELVET, PLUM, VOID],
        16,
    )
    for _, s in mirror_sides():
        add_facet(
            bm,
            [(s * 0.131, -0.153, 1.262, 0.041), (s * 0.077, -0.142, 1.114, 0.038), (s * 0.058, -0.136, 0.958, 0.022)],
            (1, 0.36 * s, 0),
            (0, -1, 0),
            (PLUM, VELVET, COPPER),
        )
        for i in range(3):
            z = 1.021 + 0.046 * i
            add_tube(bm, [(s * 0.039, -0.152, z + 0.041), (-s * 0.042, -0.151, z)], 0.005, COPPER, 5)
    return build_palette_mesh("Mesh_Corsage", bm, pal)


def robe(pal):
    bm = bmesh.new()
    add_pleated_skirt(
        bm,
        [
            (0.963, 0.173, 0.136),
            (0.804, 0.226, 0.179),
            (0.566, 0.286, 0.248),
            (0.356, 0.354, 0.305),
            (0.243, 0.378, 0.32),
            (0.228, 0.385, 0.325),
        ],
        [SHADE, SHADE, PLUM, VELVET, SILVER],
        folds=9,
        pleat=0.021,
        scallop=0.109,
    )
    add_pleated_skirt(
        bm,
        [
            (0.937, 0.197, 0.164),
            (0.783, 0.272, 0.221),
            (0.562, 0.345, 0.28),
            (0.389, 0.389, 0.329),
            (0.377, 0.394, 0.334),
        ],
        [PLUM, PLUM, RUBY, COPPER],
        folds=8,
        pleat=0.022,
        slit=0.489,
        scallop=0.152,
    )
    cloth_panel(
        bm,
        [
            (0.954, -0.151, 0.071, 0.006, 0.024),
            (0.744, -0.227, 0.093, 0.011, 0.028),
            (0.467, -0.32, 0.111, 0.015, 0.026),
            (0.264, -0.36, 0.108, 0.016, 0.029),
            (0.233, -0.362, 0.101, 0.014, 0.026),
        ],
        cols=11,
        mat_idx=VOID,
        border_mat=PLUM,
        hem_mat=COPPER,
        x_skew=-0.043,
        fold_waves=1.45,
        hem_tatters=[0.132, 0.1, 0.085, 0.063, 0.022, 0, 0.021, 0.041, 0.09, 0.113, 0.147],
        tatter_prev_row=0.954,
    )
    for i in range(3):
        z = 0.657 - 0.118 * i
        y = -0.31 - 0.045 * i
        add_facet(
            bm,
            [
                (-0.016, y + 0.033, z + 0.063, 0.001),
                (-0.019, y, z, 0.036 - i * 0.005),
                (-0.026, y - 0.021, z - 0.046, 0.001),
            ],
            (1, 0, 0),
            (0, -1, 0.39),
            (LILAC, VELVET, GOLD),
        )
    add_profile(
        bm,
        [
            (0.887, 0.201, 0.171),
            (0.913, 0.211, 0.176),
            (0.968, 0.196, 0.162),
            (0.988, 0.181, 0.149),
            (1.013, 0.164, 0.144),
        ],
        [COPPER, IRON, PLUM, GOLD],
        14,
    )
    for _, s in mirror_sides():
        chain = []
        for i in range(8):
            a = i * math.pi / 14
            p = (s * 0.219 * math.sin(a), -0.194 * math.cos(a) - 0.021, 0.919 - 0.049 * math.sin(2 * a))
            chain.append(p)
            add_jewel(bm, p, (0.012, 0.012, 0.015), GOLD if i % 2 == 0 else SILVER, 5)
            if i == 3:
                add_jewel(bm, (p[0], p[1] - 0.009, p[2] - 0.053), (0.021, 0.018, 0.05), BONE, 5)
        add_tube(bm, chain, 0.006, COPPER, 5)
    add_medallion(bm, (0, -0.195, 0.935), 0.063, (IRON, GOLD, LILAC), 6)
    return build_palette_mesh("Mesh_HexRobes", bm, pal, 32)


def veil(pal):
    bm = bmesh.new()
    for i in (-1, 0, 1):
        cloth_panel(
            bm,
            [
                (1.416, 0.126, 0.12, 0.011, 0.048),
                (1.264, 0.188, 0.141, 0.016, 0.073),
                (0.939, 0.259, 0.141, 0.018, 0.064),
                (0.553, 0.322, 0.163, 0.019, 0.067),
                (0.367 + 0.097 * abs(i), 0.398, 0.176, 0.022, 0.048),
                (0.34 + 0.097 * abs(i), 0.399, 0.176, 0.022, 0.048),
            ],
            cols=11,
            mat_idx=SHADE if i else PLUM,
            border_mat=RUBY,
            hem_mat=COPPER,
            x_offset=0.124 * i,
            x_skew=0.132 * i,
            fold_waves=1.45,
            tatter_prev_row=0.94,
            hem_tatters=[0.114, 0.061, 0.019, -0.036, 0.022, -0.115, 0.014, -0.013, 0.047, 0.066, 0.095],
        )
    for i in range(5):
        z = 1.31 - i * 0.128
        p = (0, 0.279 + i * 0.034, z)
        add_jewel(bm, p, (0.047 - 0.005 * i, 0.024, 0.068 - i * 0.004), COPPER if i % 2 == 0 else VELVET)
        add_jewel(bm, (0, p[1] + 0.016, z), (0.022, 0.017, 0.034), VIOLET if i == 0 else BONE)
    return build_palette_mesh("Mesh_ThreeVeils", bm, pal, 29)


def sleeve(bm, side, s):
    rings = []
    for z, x, r in [
        (0.856, 0.386, 0.111),
        (0.871, 0.383, 0.117),
        (0.891, 0.379, 0.116),
        (0.931, 0.366, 0.112),
        (1.009, 0.348, 0.086),
        (1.056, 0.329, 0.073),
    ]:
        rings.append(
            [
                (u, y, h - (0.196 if side == "L" else 0.026) * max(0, y / r) ** 2 - 0.037 * s * (u - s * x) / r)
                for u, y, h in ellipse_ring(s * x, -0.012, z, r, r, 14)
            ]
        )
    banded_loft(bm, rings, [IRON, COPPER, SHADE, PLUM, VELVET])
    add_facet(
        bm,
        [(s * 0.322, -0.084, 1.068, 0.01), (s * 0.359, -0.115, 0.976, 0.05), (s * 0.391, -0.145, 0.846, 0.002)],
        (1, 0, 0),
        (0, -1, 0),
        (VELVET, IRON, GOLD),
        0.022,
    )
    add_jewel(bm, (s * 0.366, -0.139, 0.946), (0.016, 0.01, 0.031), VIOLET)


def crook(pal):
    bm = bmesh.new()
    # Blackthorn splinters curl around the rot stone.
    add_tube(
        bm,
        [
            (0.001, 0, -0.881),
            (-0.026, 0, -0.776),
            (-0.07, 0, -0.574),
            (0.019, 0, -0.246),
            (0, 0, -0.139),
            (0, 0, -0.104),
            (0, 0, 0.129),
            (0, 0, 0.154),
            (-0.018, 0, 0.418),
            (0.047, 0, 0.64),
            (0.014, 0, 0.728),
            (-0.079, 0, 0.786),
            (-0.165, 0, 0.864),
            (-0.178, 0, 0.972),
            (-0.101, 0, 1.086),
            (0.006, 0, 1.129),
            (0.09, 0, 1.092),
            (0.136, 0, 1.003),
            (0.096, 0, 0.921),
        ],
        [
            0.004,
            0.029,
            0.025,
            0.022,
            0.029,
            0.032,
            0.029,
            0.032,
            0.026,
            0.044,
            0.043,
            0.054,
            0.052,
            0.037,
            0.039,
            0.039,
            0.032,
            0.023,
            0.001,
        ],
        [
            SILVER,
            IRON,
            BARK,
            BARK,
            COPPER,
            VOID,
            GOLD,
            BARK,
            IRON,
            BARK,
            IRON,
            BARK,
            IRON,
            COPPER,
            IRON,
            BARK,
            IRON,
            SILVER,
        ],
        9,
    )
    for j in range(4):
        x = -0.14 - 0.042 * math.sin(0.84 * j)
        z = 0.85 + 0.075 * j
        add_facet(
            bm,
            [
                (x + 0.021, 0, z - 0.039, 0.021),
                (x - 0.016, 0, z, 0.034),
                (x - 0.106 + 0.019 * j, 0.036, z + 0.113, 0.002),
            ],
            (1, 0, 0.4),
            (0, -1, 0),
            (SILVER, IRON, COPPER),
        )
    for z, x in [(-0.67, -0.049), (0.342, -0.013), (0.612, 0.038), (0.718, 0.016)]:
        add_profile(bm, [(z, 0.042, 0.042), (z + 0.026, 0.041, 0.041)], COPPER, 8, (x, 0))
    add_tube(bm, [(-0.03, 0, 1.121), (-0.03, 0, 1.04)], 0.009, GOLD)
    for radius, y, color in [(0.104, 0, SILVER), (0.085, -0.006, VIOLET)]:
        add_tube(
            bm,
            [
                (-0.03 + radius * math.sin(i * math.tau / 6), y, 0.942 + radius * math.cos(i * math.tau / 6))
                for i in range(7)
            ],
            0.01 if not y else 0.005,
            color,
            5,
        )
    add_jewel(bm, (-0.03, -0.006, 0.943), (0.054, 0.041, 0.081), ROT, 6)
    add_tube(bm, [(0.024, 0, 0.655), (0.099, 0, 0.578), (0.082, 0, 0.496)], [0.017, 0.008, 0.003], COPPER)
    seal(bm, 0.081, -0.005, 0.522, 0.136, -0.083)
    return build_palette_mesh("Equip_HexCrook", bm, pal, 27)


def sigil(pal):
    bm = bmesh.new()
    for n, r, w, color in [(6, 0.115, 0.009, VIOLET), (3, 0.094, 0.005, LILAC), (3, -0.094, 0.005, LILAC)]:
        add_tube(
            bm, [(r * math.sin(i * math.tau / n), 0, r * math.cos(i * math.tau / n)) for i in range(n + 1)], w, color, 5
        )
    for i in range(6):
        a = i * math.tau / 6
        add_jewel(bm, (0.116 * math.sin(a), 0, 0.116 * math.cos(a)), (0.013, 0.011, 0.017), GOLD)
    add_jewel(bm, (0, 0, 0), (0.029, 0.028, 0.052), ROT)
    return build_palette_mesh("Equip_HexSigil", bm, pal, 27)


def build(kit, mats):
    parts = fitted_limbs(
        mats,
        sleeve=PLUM,
        bracer=IRON,
        glove=VOID,
        trousers=SHADE,
        boot=IRON,
        sole=VOID,
        trim=COPPER,
        bulk=0.884,
        cuffs=sleeve,
        long_skirt=True,
    )
    parts.update(
        Mask=(mask(mats), "head"),
        Halo=(halo(mats), "head"),
        Shawl=(shawl(mats), "chest"),
        Tunic=(tunic(mats), "torso"),
        Robe=(robe(mats), "skirt"),
        Veil=(veil(mats), "cape"),
    )
    return {
        "parts": parts,
        "props": [staff_prop(crook(mats)), Prop(sigil(mats), "Socket_Hand_L", (0.46, -0.225, 0.838), (57, 6, 5))],
    }


def animate(P):
    rest = fitted_animations(P, ANIM_STYLE, staff_guard)
    # Withering Hex flicks the sigil forward, leaving the crook to one side.
    claw = {
        **staff_arm((26, -4, -25), (67, 4, 7), (2, 3, -7)),
        "Spine": (6, -16, 0),
        "Chest": (4, -12, 0),
        "Head": (-4, 22, 0),
        "UpperArm_L": (80, 0, 10),
        "Forearm_L": (25, 0, 0),
        "Hand_L": (-30, 0, 0),
    }
    flick = {
        **claw,
        "UpperArm_L": (92, 0, 4),
        "Forearm_L": (4, 0, 0),
        "Hand_L": (20, 0, 0),
        "Spine": (10, -20, 0),
        "Cape_01": (-8, 0, 0),
    }
    P.keyframes(
        "Withering_Hex",
        [
            (1, *rest),
            (6, *planted_pose(claw)),
            (10, *planted_pose(flick, "lean")),
            (18, *planted_pose(flick, "lean")),
            (28, *rest),
        ],
    )
    # Blight Bloom pushes down until the rot bursts through the ground.
    rise = {
        **raised_staff(True),
        "Spine": (-8, 0, 0),
        "Chest": (-6, 0, 0),
        "Head": (-14, 0, 0),
        "UpperArm_L": (120, 0, 30),
        "Forearm_L": (20, 0, 0),
        "Cape_01": (-6, 0, 0),
    }
    push = {
        **staff_arm((53, 6, -30), (45, 36, 7), (-2, 5, 1)),
        "Spine": (20, -7, 0),
        "Chest": (8, -4, 0),
        "Head": (-10, 0, 0),
        "UpperArm_L": (50, 0, 30),
        "Forearm_L": (10, 0, 0),
        "Hand_L": (-50, 0, 0),
        "Cape_01": (-20, 0, 0),
        "Cape_02": (-10, 0, 0),
    }
    P.keyframes(
        "Blight_Bloom",
        [
            (1, *rest),
            (10, *planted_pose(rise)),
            (16, *planted_pose(push, "brace")),
            (26, *planted_pose(push, "brace")),
            (38, *rest),
        ],
    )
    # Dark Mending weaves the staff slowly while offering the sigil to an ally.
    mend_a = {
        **raised_staff(),
        "Spine": (-4, 8, 0),
        "Chest": (-2, 6, 0),
        "Head": (-10, -8, 0),
        "UpperArm_L": (60, 0, 20),
        "Forearm_L": (35, 0, 0),
        "Hand_L": (-20, 0, 0),
    }
    mend_b = {**mend_a, "UpperArm_L": (70, 0, 34), "Forearm_L": (20, 0, 0), "Spine": (-6, -6, 0)}
    P.keyframes(
        "Dark_Mending",
        [
            (1, *rest),
            (10, *planted_pose(mend_a)),
            (20, *planted_pose(mend_b)),
            (30, *planted_pose(mend_a)),
            (40, *rest),
        ],
    )
    # Reap bends the crook across the target as the shoulders turn.
    wind = {
        **raised_staff(),
        "Spine": (-4, 20, 0),
        "Chest": (-2, 14, 0),
        "Head": (-6, -30, 0),
        "UpperArm_L": (40, 0, 30),
        "Forearm_L": (40, 0, 0),
    }
    sweep = {
        **staff_arm((67, 7, -13), (30, 29, 5), (6, 12, -3)),
        "Spine": (18, -34, 0),
        "Chest": (10, -26, 0),
        "Head": (-10, 30, 0),
        "UpperArm_L": (20, 0, 40),
        "Forearm_L": (30, 0, 0),
        "Cape_01": (-18, 0, 0),
        "Cape_02": (-10, 0, 0),
    }
    P.keyframes(
        "Reap",
        [
            (1, *rest),
            (12, *planted_pose(wind)),
            (18, *planted_pose(sweep, "step")),
            (28, *planted_pose(sweep, "step")),
            (40, *rest),
        ],
    )
