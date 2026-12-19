"""Dawn Cleric with a sunburst mitre, winged blue capelet and a gilded reliquary staff."""

import math

import bmesh
from brkit import (
    add_embroidery,
    add_facet,
    add_jewel,
    add_medallion,
    add_pleated_skirt,
    add_profile,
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
    raised_plate,
    raised_staff,
    staff_guard,
    staff_prop,
)

NAME = "cleric"
ANIM_STYLE = "caster"

NAVY, BLUE, AZURE, WHITE, PEARL, BROWN, COMPLEXION, ROSE, HAIR, FLAX, INK, GOLD, BRASS, LIGHT, JEWEL = range(15)


STUDIO = {
    "world_strength": 0.45,
    "lights": [
        ("KeyLight", (-2.4, -3.2, 3.8), (52, 0, -36), 245.0, (1.0, 0.97, 0.92), 2.2),
        ("FillLight", (3.0, -2.0, 2.2), (65, 0, 52), 83.0, (0.55, 0.72, 1.0), 3.0),
        ("HolyRim", (2.6, 1.4, 2.4), (100, 0, 120), 140.0, (1.0, 0.78, 0.42), 1.4),
        ("SkyRim", (-2.5, 2.0, 2.6), (112, 0, -134), 150.0, (0.62, 0.82, 1.0), 1.6),
    ],
}


def materials(kit):
    return hero_palette(
        "Dawn",
        {
            NAVY: (0.015, 0.027, 0.085),
            BLUE: color_fade((0.017, 0.054, 0.163), (0.034, 0.197, 0.417), 0.21, 1.468),
            AZURE: (0.081, 0.363, 0.584),
            WHITE: color_fade((0.29, 0.303, 0.35), (0.765, 0.71, 0.6), 0.137, 1.5),
            PEARL: (0.95, 0.847, 0.667),
            BROWN: (0.085, 0.029, 0.023),
            COMPLEXION: (0.552, 0.253, 0.139),
            ROSE: (0.36, 0.067, 0.052),
            HAIR: (0.322, 0.13, 0.041),
            FLAX: (0.716, 0.428, 0.122),
            INK: (0.012, 0.009, 0.022),
        },
        {GOLD: (0.734, 0.392, 0.096), BRASS: (0.258, 0.096, 0.029), LIGHT: (0.994, 0.726, 0.298)},
        {JEWEL: ((0.082, 0.721, 1), 2.2)},
    )


def face(pal):
    bm = bmesh.new()
    # A shaped chin and cheekbones, dark lashes, raised brows and inset blue irises.
    add_profile(
        bm,
        [
            (1.524, 0.038, 0.063, 0, -0.053),
            (1.558, 0.081, 0.095, 0, -0.031),
            (1.594, 0.106, 0.114, 0, -0.026),
            (1.657, 0.122, 0.122, 0, -0.019),
            (1.732, 0.126, 0.126, 0, -0.011),
            (1.795, 0.104, 0.107, 0, -0.003),
            (1.842, 0.04, 0.049, 0, 0),
        ],
        COMPLEXION,
        16,
    )
    for _, s in mirror_sides():
        # The eye shapes sit on the same curved plane as the face.
        contour = [(0.023, 1.661), (0.042, 1.675), (0.064, 1.675), (0.084, 1.667), (0.064, 1.65), (0.047, 1.65)]
        ring = [(s * x, -0.158 + 0.44 * x, z) for x, z in contour]
        raised_plate(bm, ring, (0, -0.003, 0), PEARL, PEARL, 0.05)
        add_jewel(bm, (s * 0.054, -0.139, 1.663), (0.011, 0.006, 0.015), NAVY, 8)
        add_jewel(bm, (s * 0.054, -0.144, 1.66), (0.008, 0.004, 0.009), AZURE, 8)
        add_jewel(bm, (s * 0.051, -0.15, 1.668), (0.003, 0.002, 0.003), PEARL)
        add_tube(
            bm,
            [
                (0.022 * s, -0.153, 1.66),
                (0.047 * s, -0.148, 1.674),
                (0.068 * s, -0.136, 1.674),
                (0.092 * s, -0.118, 1.675),
            ],
            [0.002, 0.005, 0.005, 0.001],
            INK,
            5,
        )
        add_tube(
            bm,
            [(0.024 * s, -0.142, 1.694), (0.055 * s, -0.136, 1.704), (0.083 * s, -0.115, 1.697)],
            [0.005, 0.006, 0.001],
            BROWN,
            5,
        )
        add_tube(
            bm,
            [(0.115 * s, -0.055, 1.632), (0.128 * s, -0.086, 1.603), (0.128 * s, -0.089, 1.564)],
            [0.008, 0.006, 0.005],
            GOLD,
        )
        add_jewel(bm, (s * 0.128, -0.092, 1.552), (0.013, 0.013, 0.034), JEWEL)
    raised_plate(
        bm,
        [(-0.013, -0.139, 1.62), (0, -0.144, 1.668), (0.013, -0.139, 1.62), (0, -0.146, 1.609)],
        (0, -0.006, 0),
        COMPLEXION,
        COMPLEXION,
        0.1,
        (0, -0.163, 1.619),
    )
    add_tube(
        bm,
        [
            (-0.027, -0.139, 1.589),
            (-0.01, -0.144, 1.585),
            (0, -0.145, 1.586),
            (0.01, -0.144, 1.585),
            (0.027, -0.139, 1.589),
        ],
        [0.001, 0.004, 0.004, 0.004, 0.001],
        ROSE,
        6,
    )
    # Swept amber hair. Locks are part of the head. The long braid moves with the chest.
    add_profile(
        bm,
        [
            (1.556, 0.128, 0.09, 0, 0.051),
            (1.687, 0.143, 0.13, 0, 0.048),
            (1.772, 0.15, 0.145, 0, 0.006),
            (1.844, 0.102, 0.112, 0, 0),
        ],
        HAIR,
        16,
    )
    for _, s in mirror_sides():
        for j in range(3):
            path = [
                (s * (0.039 + 0.047 * j), -0.119 + j * 0.032, 1.79, 0.042),
                (s * (0.095 + 0.023 * j), -0.107 + j * 0.041, 1.7, 0.035),
                (s * (0.115 + 0.02 * j), -0.079 + j * 0.026, 1.621, 0.021),
                (s * (0.099 + 0.025 * j), -0.107 + j * 0.027, 1.524 - 0.03 * j, 0.004),
            ]
            add_facet(bm, path, (1, 0.28 * s, 0), (0, -1, 0), (FLAX, HAIR, FLAX))
        add_facet(
            bm,
            [
                (0.022, -0.152, 1.751, 0.011),
                (0.054 * s, -0.153, 1.732, 0.018),
                (0.104 * s, -0.126, 1.696, 0.014),
                (0.126 * s, -0.106, 1.614, 0.003),
            ],
            (0, 0, 1),
            (0, -1, 0),
            (FLAX, HAIR, FLAX),
        )
    return build_palette_mesh("Mesh_Face", bm, pal, 52)


def mitre(pal):
    bm = bmesh.new()
    rings = []
    for z, w, d, lift in [
        (1.718, 0.141, 0.158, 0),
        (1.739, 0.156, 0.171, 0),
        (1.752, 0.158, 0.17, 0),
        (1.793, 0.159, 0.168, 0.009),
        (1.808, 0.15, 0.164, 0.013),
        (1.909, 0.163, 0.15, 0.037),
        (1.956, 0.147, 0.123, 0.056),
        (1.99, 0.113, 0.091, 0.085),
        (2.054, 0.027, 0.036, 0.033),
    ]:
        rings.append([(x, y, z + lift * (1 - abs(x) / w)) for x, y, _ in ellipse_ring(0, 0, z, w, d, 16)])
    banded_loft(bm, rings, [BRASS, GOLD, NAVY, GOLD, WHITE, WHITE, WHITE, GOLD])
    for _, s in mirror_sides():
        add_facet(
            bm,
            [
                (s * 0.105, -0.122, 1.752, 0.016),
                (s * 0.079, -0.148, 1.871, 0.019),
                (s * 0.043, -0.122, 2.012, 0.018),
                (0, -0.054, 2.076, 0.003),
            ],
            (1, 0, 0),
            (0, -1, 0),
            (GOLD, BRASS, LIGHT),
        )
        # Wing tips at the temples.
        for i in range(3):
            y = -0.032 + 0.044 * i
            add_facet(
                bm,
                [
                    (s * 0.133, y, 1.739, 0.016),
                    (s * 0.17, y, 1.784, 0.029),
                    (s * (0.226 - i * 0.012), y + 0.048, 1.839 + 0.053 * i, 0.002),
                ],
                (s, 0, -0.7),
                (0, -1, 0.12),
                (PEARL, WHITE, GOLD),
            )
    for i in range(8):
        a = i * math.tau / 8
        dx, dz = math.sin(a), math.cos(a)
        ray = [
            (dx * t, -0.174 + 0.37 * t * abs(dx) + 0.35 * max(0, t * dz), 1.888 + dz * t, w)
            for t, w in [(0.019, 0.008), (0.042, 0.015), (0.105 if i % 2 == 0 else 0.072, 0.001)]
        ]
        add_facet(bm, ray, (dz, 0, -dx), (0, -1, 0), (LIGHT, GOLD, BRASS), 0.012)
    add_medallion(bm, (0, -0.176, 1.888), 0.041, (GOLD, LIGHT, JEWEL))
    add_medallion(bm, (0, -0.179, 1.768), 0.024, (BRASS, GOLD, AZURE))
    for s in (-1, 1):
        add_tube(
            bm,
            [(s * 0.105, 0.11, 1.77), (s * 0.118, 0.136, 1.834), (s * 0.054, 0.113, 2.0), (0, 0.04, 2.074)],
            [0.011, 0.01, 0.009, 0.006],
            GOLD,
        )
    return build_palette_mesh("Mesh_SunMitre", bm, pal, 33)


def braid(pal):
    bm = bmesh.new()
    # A dark undertwist fills the spaces between the interlocking gold strands.
    add_tube(
        bm,
        [(0, 0.123, 1.683), (0.02, 0.209, 1.493), (0.046, 0.272, 1.315), (0.063, 0.348, 1.082), (0.074, 0.388, 0.938)],
        [0.071, 0.064, 0.052, 0.041, 0.027],
        HAIR,
        9,
    )
    for i in range(9):
        t = i / 8
        h = 1.655 - 0.66 * t
        w = 0.093 - 0.047 * t
        x = 0.07 * t
        y = 0.118 + 0.259 * t
        for s in (-1, 1):
            add_facet(
                bm,
                [
                    (x + s * w * 0.6, y, h + 0.076, 0.017),
                    (x + s * w * 0.46, y + 0.023, h + 0.031, w * 0.55),
                    (x - s * w * 0.32, y + 0.026, h - 0.035, w * 0.45),
                    (x - s * w * 0.51, y + 0.013, h - 0.057, 0.002),
                ],
                (1, 0, 0.34 * s),
                (0, 1, -0.09),
                (FLAX, HAIR, FLAX),
                0.034,
            )
    add_profile(
        bm, [(0.906, 0.042, 0.038), (0.934, 0.058, 0.056), (0.983, 0.058, 0.056)], [GOLD, BRASS], 10, (0.074, 0.395)
    )
    add_facet(
        bm,
        [(0.072, 0.387, 0.946, 0.041), (0.077, 0.427, 0.857, 0.065), (0.124, 0.439, 0.715, 0.004)],
        (1, 0, 0),
        (0, 1, 0),
        (FLAX, HAIR, FLAX),
        0.034,
    )
    return build_palette_mesh("Mesh_Braid", bm, pal, 32)


def vestment(pal):
    bm = bmesh.new()
    add_profile(
        bm,
        [
            (0.816, 0.18, 0.137),
            (0.953, 0.166, 0.12),
            (1.042, 0.148, 0.109),
            (1.136, 0.16, 0.123),
            (1.26, 0.209, 0.151),
            (1.347, 0.216, 0.137),
            (1.435, 0.138, 0.129),
            (1.486, 0.087, 0.087),
            (1.582, 0.076, 0.069),
        ],
        [NAVY, BLUE, BLUE, BLUE, BLUE, NAVY, GOLD, COMPLEXION],
        16,
    )
    for _, s in mirror_sides():
        add_facet(
            bm,
            [
                (s * 0.143, -0.112, 1.374, 0.071),
                (s * 0.119, -0.149, 1.261, 0.069),
                (s * 0.094, -0.122, 1.108, 0.051),
                (s * 0.075, -0.116, 0.967, 0.043),
            ],
            (1, 0.36 * s, 0),
            (0, -1, 0),
            (WHITE, WHITE, GOLD),
        )
        add_tube(bm, [(s * 0.038, -0.167, 1.265), (s * 0.025, -0.138, 1.118), (s * 0.017, -0.129, 1.003)], 0.006, GOLD)
    return build_palette_mesh("Mesh_Vestment", bm, pal, 37)


def capelet(pal):
    bm = bmesh.new()
    add_wrap(
        bm,
        [
            (1.312, 0.355, 0.162, 0.081, 0.005),
            (1.323, 0.369, 0.178, 0.077, 0.005),
            (1.342, 0.375, 0.187, 0.08, 0.004),
            (1.424, 0.302, 0.197, 0.098, 0.008),
            (1.474, 0.17, 0.164, 0.044, 0),
            (1.492, 0.128, 0.121, 0.011, 0),
        ],
        [NAVY, GOLD, BLUE, AZURE, GOLD],
    )
    add_wrap(
        bm,
        [
            (1.421, 0.212, 0.176, 0.066, -0.002),
            (1.441, 0.251, 0.192, 0.064, 0),
            (1.464, 0.194, 0.162, 0.045, 0.012),
            (1.495, 0.137, 0.133, 0.022, 0.008),
            (1.536, 0.093, 0.112, 0.03, 0),
        ],
        [GOLD, WHITE, PEARL, NAVY],
    )
    for s in (-1, 1):
        for j in range(3):
            x = 0.176 + 0.053 * j
            y = -0.129 + 0.033 * j
            add_facet(
                bm,
                [
                    (s * (x - 0.04), y - 0.017, 1.446, 0.02),
                    (s * (x + 0.013), y - 0.021, 1.403, 0.052),
                    (s * (x + 0.074), y - 0.025, 1.357, 0.056),
                    (s * (x + 0.121), y - 0.009, 1.273 + 0.013 * j, 0.002),
                ],
                (s, 0.12, 0.86),
                (0, -1, 0.38),
                (PEARL, WHITE, GOLD),
                0.026,
            )
        add_tube(
            bm,
            [
                (0.013 * s, -0.211, 1.372),
                (0.074 * s, -0.214, 1.289),
                (0.164 * s, -0.178, 1.305),
                (0.251 * s, -0.151, 1.38),
            ],
            0.006,
            GOLD,
            6,
        )
    add_medallion(bm, (0, -0.205, 1.378), 0.066, (GOLD, LIGHT, JEWEL))
    add_jewel(bm, (0, -0.223, 1.281), (0.019, 0.017, 0.043), JEWEL)
    return build_palette_mesh("Mesh_WingCapelet", bm, pal, 33)


def skirt(pal):
    bm = bmesh.new()
    add_pleated_skirt(
        bm,
        [
            (0.984, 0.164, 0.13),
            (0.779, 0.227, 0.191),
            (0.565, 0.267, 0.222),
            (0.257, 0.315, 0.289),
            (0.221, 0.318, 0.291),
            (0.19, 0.325, 0.292),
            (0.152, 0.33, 0.297),
        ],
        [NAVY, BLUE, BLUE, AZURE, GOLD, NAVY],
        folds=10,
        pleat=0.012,
    )
    add_pleated_skirt(
        bm,
        [
            (0.981, 0.19, 0.154),
            (0.849, 0.254, 0.201),
            (0.767, 0.279, 0.22),
            (0.49, 0.344, 0.306),
            (0.309, 0.36, 0.313),
            (0.284, 0.367, 0.316),
            (0.273, 0.367, 0.316),
            (0.237, 0.365, 0.312),
        ],
        [WHITE, WHITE, WHITE, WHITE, GOLD, BLUE, WHITE],
        folds=12,
        slit=0.39,
        pleat=0.014,
        scallop=0.018,
    )
    for _, s in mirror_sides():
        edge = [
            (s * 0.038, -0.153, 0.948),
            (s * 0.077, -0.224, 0.765),
            (s * 0.124, -0.306, 0.49),
            (s * 0.152, -0.301, 0.223),
        ]
        add_tube(bm, edge, 0.008, GOLD, 6)
        add_facet(
            bm,
            [
                (s * 0.127, -0.134, 0.962, 0.042),
                (s * 0.183, -0.161, 0.81, 0.069),
                (s * 0.237, -0.179, 0.59, 0.055),
                (s * 0.266, -0.215, 0.346, 0.002),
            ],
            (1, 0.64 * s, 0),
            (0, -1, 0),
            (WHITE, PEARL, GOLD),
        )
    cloth_panel(
        bm,
        [
            (0.99, -0.152, 0.084, 0.002, 0.01),
            (0.76, -0.23, 0.099, 0.004, 0.012),
            (0.469, -0.315, 0.126, 0.007, 0.008),
            (0.261, -0.32, 0.13, 0.008, 0.01),
            (0.235, -0.32, 0.129, 0.008, 0.01),
        ],
        cols=11,
        hem_tatters=[0.071, 0.061, 0.042, 0.026, 0.012, 0, 0.012, 0.026, 0.042, 0.061, 0.071],
        mat_idx=BLUE,
        border_mat=GOLD,
        hem_mat=LIGHT,
        tatter_prev_row=0.97,
    )
    for s in [-1, 1]:
        add_tube(bm, [(0, -0.305, 0.612), (s * 0.046, -0.325, 0.506), (0, -0.339, 0.368)], 0.007, GOLD, 5)
    add_jewel(bm, (0, -0.332, 0.504), (0.024, 0.014, 0.054), AZURE)
    add_profile(
        bm,
        [(0.902, 0.183, 0.151), (0.924, 0.198, 0.163), (0.999, 0.186, 0.147), (1.015, 0.175, 0.14)],
        [BRASS, NAVY, GOLD],
        16,
    )
    add_medallion(bm, (0, -0.176, 0.974), 0.058, (BRASS, GOLD, AZURE), 6)
    for i in range(3):
        add_jewel(bm, ((i - 1) * 0.034, -0.212, 0.877 + 0.033 * abs(i - 1)), (0.012, 0.012, 0.028), LIGHT)
    return build_palette_mesh("Mesh_SunVestments", bm, pal, 32)


def coat(pal):
    bm = bmesh.new()
    for _, s in mirror_sides():
        back = cloth_panel(
            bm,
            [
                (1.416, 0.106, 0.131, 0.014, 0.046),
                (1.161, 0.179, 0.128, 0.018, 0.058),
                (0.743, 0.244, 0.148, 0.025, 0.048),
                (0.356, 0.308, 0.162, 0.026, 0.046),
                (0.331, 0.31, 0.162, 0.027, 0.046),
            ],
            cols=11,
            mat_idx=BLUE,
            border_mat=AZURE,
            hem_mat=GOLD,
            x_offset=0.098 * s,
            x_skew=0.066 * s,
            tatter_prev_row=0.94,
            fold_waves=1.58,
            hem_tatters=[0.097, 0.07, 0.055, 0.033, 0.015, 0, 0.015, 0.033, 0.055, 0.07, 0.097],
        )
        add_embroidery(bm, back, [(0, 0.039, 1.65), (0, 1.64, 2.35), (0, 0.017, 2.9)], GOLD)
        add_embroidery(bm, back, [(0, 0.061, 1.891), (0, 1.036, 2.35), (0, 0.031, 2.762)], AZURE, lift=0.011)
        add_embroidery(bm, back, [(0, 0.041, 2.11), (0, 0.524, 2.35), (0, 0.017, 2.583)], PEARL, lift=0.015)
    return build_palette_mesh("Mesh_Coat", bm, pal, 42)


def cuff(bm, side, s):
    rings = []
    for z, x, r in [
        (0.866, 0.384, 0.104),
        (0.876, 0.379, 0.114),
        (0.886, 0.376, 0.118),
        (0.904, 0.373, 0.116),
        (0.919, 0.367, 0.107),
        (0.982, 0.347, 0.083),
        (1.024, 0.338, 0.079),
        (1.036, 0.338, 0.079),
    ]:
        rings.append([(u, y, h + 0.027 * s * (s * x - u) / r) for u, y, h in ellipse_ring(s * x, -0.014, z, r, r, 14)])
    banded_loft(bm, rings, [NAVY, GOLD, BLUE, GOLD, WHITE, WHITE, GOLD])
    add_facet(
        bm,
        [(s * 0.344, -0.096, 1.007, 0.004), (s * 0.366, -0.117, 0.928, 0.022), (s * 0.382, -0.138, 0.875, 0.004)],
        (1, 0, 0),
        (0, -1, 0),
        (LIGHT, GOLD, BRASS),
    )


def staff(pal):
    bm = bmesh.new()
    add_profile(
        bm,
        [
            (z, r, r)
            for z, r in [
                (-0.893, 0.004),
                (-0.826, 0.029),
                (-0.77, 0.023),
                (-0.17, 0.021),
                (-0.125, 0.033),
                (-0.101, 0.029),
                (0.124, 0.028),
                (0.143, 0.034),
                (0.198, 0.021),
                (0.674, 0.019),
                (0.734, 0.031),
                (0.789, 0.056),
                (0.816, 0.042),
                (0.874, 0.03),
            ]
        ],
        [LIGHT, BRASS, NAVY, GOLD, BRASS, BROWN, GOLD, BRASS, NAVY, GOLD, BRASS, LIGHT, GOLD],
        10,
    )
    for _, s in mirror_sides():
        add_tube(bm, [(s * 0.014, -0.014, 0.182), (s * 0.013, -0.014, 0.673)], 0.004, LIGHT, 5)
        # Layered golden wings cradle the blue flame.
        for j in range(3):
            arc = []
            for i in range(6):
                a = (1.019 - 0.12 * j) * math.pi * i / 5
                radius = 0.189 - 0.032 * j
                x = s * radius * math.sin(a * 0.74)
                arc.append(
                    (
                        x,
                        -0.026 * j,
                        0.986 - radius * math.cos(a * 0.74) - 0.012 * j,
                        [0.012, 0.024, 0.027, 0.023, 0.014, 0.001][i],
                    )
                )
            add_facet(bm, arc, (s, 0, -0.66), (0, -1, 0), (GOLD, BRASS, LIGHT), 0.023)
    for i in range(12):
        a = i * math.tau / 12
        add_facet(
            bm,
            [
                (r * math.sin(a), 0.026, 1.014 + r * math.cos(a), w)
                for r, w in [(0.089, 0.004), (0.121, 0.013), (0.198 if i % 3 == 0 else 0.157, 0.001)]
            ],
            (math.cos(a), 0, -math.sin(a)),
            (0, -1, 0),
            (LIGHT, GOLD, BRASS),
        )
    arc = [(0.109 * math.sin(i * math.tau / 24), 0.017, 1.014 + 0.109 * math.cos(i * math.tau / 24)) for i in range(25)]
    add_tube(bm, arc, 0.012, GOLD, 7)
    add_jewel(bm, (0, -0.012, 1.014), (0.063, 0.054, 0.104), JEWEL, 8)
    add_medallion(bm, (0, -0.044, 0.815), 0.042, (GOLD, LIGHT, JEWEL))
    return build_palette_mesh("Equip_SunStaff", bm, pal, 26)


def build(kit, mats):
    parts = fitted_limbs(
        mats,
        sleeve=WHITE,
        bracer=BLUE,
        glove=NAVY,
        trousers=NAVY,
        boot=BROWN,
        sole=BROWN,
        trim=GOLD,
        bulk=0.9,
        cuffs=cuff,
        long_skirt=True,
    )
    parts.update(
        Face=(face(mats), "head"),
        Mitre=(mitre(mats), "head"),
        Braid=(braid(mats), "chest"),
        Vestment=(vestment(mats), "torso"),
        Capelet=(capelet(mats), "chest"),
        Skirt=(skirt(mats), "skirt"),
        Coat=(coat(mats), "cape"),
    )
    return {"parts": parts, "props": [staff_prop(staff(mats))]}


def animate(P):
    rest = fitted_animations(P, ANIM_STYLE, staff_guard)
    # Hold the sun above the shoulder, then reach forward with the free hand.
    heal = {
        **raised_staff(),
        "Spine": (-6, 0, 0),
        "Chest": (-8, 0, 0),
        "Head": (-12, 0, 0),
        "UpperArm_L": (70, 0, 28),
        "Forearm_L": (25, 0, 0),
        "Cape_01": (-6, 0, 0),
        "Cape_02": (-4, 0, 0),
    }
    peak = {
        **heal,
        **raised_staff(True),
        "UpperArm_L": (78, 0, 32),
        "Chest": (-10, 0, 0),
        "Cape_01": (-9, 0, 0),
        "Cape_02": (-6, 0, 4),
    }
    P.keyframes("Cast_Heal", [(1, *rest), (10, *planted_pose(heal)), (24, *planted_pose(peak)), (36, *rest)])
