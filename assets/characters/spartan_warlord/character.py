"""Black Road's Spartan Warlord. All dimensions are in metres in the shared rig's bind pose."""

import math

import bmesh
from brkit import (
    Prop,
    add_embroidery,
    add_loft,
    add_polyline_trim,
    add_rivet,
    banded_loft,
    build_palette_mesh,
    cloth_panel,
    ellipse_ring,
    fitted_animation_keys,
    leg_pose,
    make_material,
    mirror_sides,
    palette_material,
    raised_plate,
)

NAME = "spartan_warlord"
ANIM_STYLE = "one_hand"
RENDER_PREFIX = "spartan"
LOG_TAG = "SpartanWarlord"
RIG_NAME = "Rig_SpartanWarlord"
RIG = {"Socket_Hand_L": ((0.428, -0.025, 0.905), (0.560, -0.025, 0.905), "Forearm_L", False, False)}
# Once the blade has crossed the body, moving can replace the return to guard.
LOCOMOTION_AFTER_SECONDS = {"Attack_Slash": 11 / 30}

# Split the palette by surface, so a polished bevel can share a draw call with the plate it borders.
IRON, STEEL, EDGE, SILVER, BRONZE, GOLD, LIGHT, VOID, HIDE, TAN, WINE, RED, SCARLET, EMBER = range(14)


def materials(kit):
    metal = palette_material("Mat_Burnished", metallic=0.51, roughness=0.37, coat=0.08)
    matte = palette_material("Mat_Woven", roughness=0.78, sheen=0.08)
    eyes = make_material("Mat_Ember", (1.0, 0.46, 0.07), emission=(1.0, 0.23, 0.035), emission_strength=2.2)
    return {
        IRON: (metal, (0.038, 0.051, 0.077)),
        STEEL: (metal, (0.135, 0.181, 0.235)),
        EDGE: (metal, (0.312, 0.396, 0.475)),
        SILVER: (metal, (0.726, 0.823, 0.905)),
        BRONZE: (metal, (0.273, 0.117, 0.036)),
        GOLD: (metal, (0.635, 0.337, 0.096)),
        LIGHT: (metal, (0.945, 0.639, 0.243)),
        VOID: (matte, (0.005, 0.006, 0.012)),
        HIDE: (matte, (0.052, 0.026, 0.021)),
        TAN: (matte, (0.169, 0.068, 0.035)),
        WINE: (matte, (0.088, 0.003, 0.012)),
        RED: (matte, (0.312, 0.007, 0.019)),
        SCARLET: (matte, (0.51, 0.018, 0.024)),
        EMBER: (eyes, (1.0, 1.0, 1.0)),
    }


def pin(bm, center, radius, normal=(0, -1, 0), colors=(BRONZE, LIGHT), sides=8):
    add_rivet(bm, center, radius, normal, colors, sides)


def helmet(palette):
    bm = bmesh.new()
    # The recessed black liner remains visible through the eye slit and the gap between cheek guards.
    banded_loft(
        bm,
        [
            ellipse_ring(0, y, z, x, depth, 16)
            for z, x, depth, y in (
                (1.516, 0.074, 0.079, 0.001),
                (1.587, 0.111, 0.132, -0.002),
                (1.69, 0.128, 0.149, -0.006),
                (1.76, 0.118, 0.137, -0.004),
            )
        ],
        [VOID] * 3,
    )
    # Crown and brow. Shape the bottom edge to shade the eyes without a horizontal bucket rim.
    rings = []
    for z, rx, ry, brow in (
        (1.683, 0.139, 0.168, 1),
        (1.704, 0.151, 0.181, 1),
        (1.72, 0.148, 0.176, 1),
        (1.754, 0.142, 0.166, 0.75),
        (1.802, 0.121, 0.142, 0.45),
        (1.844, 0.077, 0.092, 0.2),
        (1.861, 0.027, 0.046, 0),
    ):
        ring = []
        for x, y, h in ellipse_ring(0, 0.002, z, rx, ry, 20):
            lift = 0.051 * (abs(x) / rx) ** 0.8 - 0.015 if y <= 0 else -0.07 * (y / ry)
            ring.append((x, y, h + brow * lift))
        rings.append(ring)
    banded_loft(bm, rings, [BRONZE, GOLD, STEEL, STEEL, STEEL, EDGE])
    for _, s in mirror_sides():
        # Cheeks wrap from the nose to the ear. The bevel along the jaw catches the rim light.
        cheek = [
            (0.024, -0.152, 1.648),
            (0.104, -0.123, 1.676),
            (0.146, -0.054, 1.697),
            (0.139, 0.049, 1.571),
            (0.063, -0.090, 1.505),
            (0.030, -0.136, 1.536),
        ]
        raised_plate(
            bm,
            [(s * x, y, z) for x, y, z in cheek],
            (s * 0.006, -0.008, 0),
            STEEL,
            GOLD,
            0.105,
            (s * 0.108, -0.144, 1.612),
        )
        brow = [
            (0.009, -0.185, 1.676),
            (0.102, -0.139, 1.716),
            (0.135, -0.082, 1.722),
            (0.105, -0.131, 1.697),
            (0.013, -0.178, 1.659),
        ]
        raised_plate(bm, [(s * x, y, z) for x, y, z in brow], (0, -0.006, 0), GOLD, LIGHT, 0.14)
        eye = [(0.024, -0.162, 1.658), (0.084, -0.144, 1.68), (0.062, -0.151, 1.66), (0.03, -0.166, 1.649)]
        raised_plate(bm, [(s * x, y, z) for x, y, z in eye], (0, -0.002, 0), EMBER, EMBER)
        pin(bm, (s * 0.146, -0.025, 1.698), 0.03, (s, -0.24, 0), (IRON, GOLD), 12)
    nasal = [
        (0, -0.132, 1.817),
        (0.024, -0.173, 1.708),
        (0.014, -0.176, 1.614),
        (0, -0.169, 1.585),
        (-0.014, -0.176, 1.614),
        (-0.024, -0.173, 1.708),
    ]
    raised_plate(bm, nasal, (0, -0.009, 0), EDGE, GOLD, 0.11, (0, -0.204, 1.696))

    # Hair bundles fan around a curved bronze comb. Alternate their tips so the crest reads in profile.
    def tuft(i, radius, half_width):
        a = math.radians(-31 + 151 * i / 15)
        return (half_width, 0.012 + radius * math.sin(a), 1.705 + radius * math.cos(a))

    banded_loft(
        bm,
        [
            [tuft(i, r, x) for r, x in ((0.134, -0.034), (0.134, 0.034), (0.188, 0.047), (0.188, -0.047))]
            for i in range(16)
        ],
        [GOLD] * 15,
    )
    for i in range(22):
        t = i / 21
        length = 0.389 - 0.009 * (i % 3) - 0.065 * t**2
        width = 0.055 + 0.017 * math.sin(4 * t) - 0.021 * t
        start = 0.675 * i
        rings = []
        for drift, span, r, w in (
            (0, 0.69, 0.17, 0.035),
            (0.14, 0.77, 0.243, width * 0.82),
            (0.48, 0.78, length - 0.033, width),
            (0.78, 0.66, length, width * 0.87),
        ):
            a = start + drift
            rings.append([tuft(a, r, -w), tuft(a, r, w), tuft(a + span, r, w * 0.86), tuft(a + span, r, -w * 0.86)])
        faces = banded_loft(bm, rings, [WINE, RED, SCARLET if i % 3 else RED])
        faces[-1].material_index = SCARLET
    return build_palette_mesh("Mesh_Helmet", bm, palette, 32)


def cuirass(palette):
    bm = bmesh.new()
    rings = [
        ellipse_ring(0, y, z, x, depth, 16)
        for z, x, depth, y in (
            (0.93, 0.159, 0.12, 0.0),
            (1.08, 0.18, 0.126, 0.0),
            (1.22, 0.233, 0.143, 0.0),
            (1.357, 0.263, 0.162, 0.002),
            (1.432, 0.226, 0.134, 0.0),
            (1.51, 0.103, 0.093, 0.0),
            (1.582, 0.086, 0.075, 0.0),
        )
    ]
    banded_loft(bm, rings, [HIDE, IRON, IRON, IRON, IRON, VOID])
    # Overlapping lames. Each front edge terminates in a central keel.
    for j in range(3):
        rx, ry, z = 0.19 + 0.021 * j, 0.147 + 0.013 * j, 1.007 + 0.071 * j
        rings = []
        for dz, dr in ((0, 0), (0.013, 0.004), (0.024, 0.005), (0.088, 0.008)):
            ring = ellipse_ring(0, 0, z + dz, rx + dr, ry + dr, 16)
            rings.append([(x, y, h - 0.034 * max(0, 1 - abs(x / rx)) if y < 0 else h) for x, y, h in ring])
        banded_loft(bm, rings, [BRONZE if j == 0 else IRON, GOLD if j == 0 else EDGE, STEEL])
    for _, s in mirror_sides():
        outline = [
            (0.004, -0.18, 1.326),
            (0.129, -0.151, 1.417),
            (0.236, -0.088, 1.386),
            (0.247, -0.081, 1.256),
            (0.136, -0.157, 1.174),
            (0.007, -0.182, 1.218),
        ]
        raised_plate(
            bm,
            [(s * x, y, z) for x, y, z in outline],
            (0, -0.012, 0),
            STEEL,
            EDGE,
            0.085,
            (s * 0.105, -0.223, 1.296),
        )
    # Folded mantle with an offset clasp and a deep red shadow between successive folds.
    for j in range(3):
        rings = []
        for dz, dr in ((0, 0), (0.014, 0.011), (0.032, 0.014), (0.066, -0.012)):
            rx, ry = 0.238 - 0.039 * j + dr, 0.198 - 0.019 * j + dr
            ring = ellipse_ring(0, -0.009, 1.405 + 0.042 * j + dz, rx, ry, 24)
            fold = []
            for x, y, z in ring:
                front = max(0, -y / ry)
                wave = 0.011 * math.sin(16 * x + 1.5 * j + 14 * dz) * front
                dip = (0.102 - 0.03 * j) * front**2 - (0.036 - 0.029 * j) * x / rx
                fold.append((x, y + wave * 0.52, z - dip + wave))
            rings.append(fold)
        banded_loft(bm, rings, [WINE, RED, SCARLET if j == 1 else RED])
    pin(bm, (-0.159, -0.187, 1.385), 0.055, colors=(BRONZE, GOLD), sides=12)
    pin(bm, (-0.159, -0.218, 1.385), 0.036, colors=(IRON, STEEL), sides=10)
    pin(bm, (-0.159, -0.234, 1.385), 0.021, colors=(BRONZE, LIGHT), sides=6)
    return build_palette_mesh("Mesh_Torso", bm, palette, 36)


def arm(parts, palette, side, s):
    def section(name, role, bm):
        part = f"{name}_{side}"
        parts[part] = (build_palette_mesh("Mesh_" + part, bm, palette, 33), f"{role}_{side.lower()}")

    bm = bmesh.new()
    add_loft(
        bm,
        [
            ellipse_ring(s * x, 0, z, r, r, 10)
            for x, z, r in ((0.329, 1.04, 0.064), (0.31, 1.19, 0.085), (0.25, 1.384, 0.105))
        ],
        mat_idx=HIDE,
    )
    for i in range(3):
        z, x, r = 1.117 + i * 0.073, 0.323 - i * 0.019, 0.087 + i * 0.01
        banded_loft(
            bm,
            [
                ellipse_ring(s * (x - 0.19 * h), 0, z + h, r + dr, r + dr + 0.012, 12)
                for h, dr in ((0, 0), (0.014, 0.007), (0.024, 0.007), (0.095, 0))
            ],
            [IRON, GOLD if i == 0 else EDGE, STEEL],
        )
    section("UpperArm", "upperarm", bm)

    bm = bmesh.new()
    # Low lip, high swept outer wing. Fasten the shell to the chest to clear raised arms.
    rings = []
    for z, rx, ry, out in (
        (1.288, 0.155, 0.175, 0.014),
        (1.30, 0.168, 0.183, 0.014),
        (1.325, 0.169, 0.185, 0.012),
        (1.335, 0.156, 0.175, 0.01),
        (1.423, 0.124, 0.139, 0),
        (1.487, 0.074, 0.085, -0.012),
        (1.495, 0.056, 0.062, -0.015),
    ):
        cx = (0.279 + out) * s
        ring = ellipse_ring(cx, 0.0, z, rx, ry, 14)
        rings.append([(x, y, h + 0.035 * (x - cx) * s / rx + 0.012 * abs(y) / ry) for x, y, h in ring])
    banded_loft(bm, rings, [BRONZE, GOLD, LIGHT, IRON, STEEL, EDGE])
    for i in (-1, 0, 1):
        pin(
            bm,
            (s * (0.288 + 0.07 * i), -0.171 + 0.023 * abs(i), 1.351 + 0.014 * i),
            0.013,
            (s * 0.4 * i, -1, 0.2),
            (BRONZE, LIGHT),
            6,
        )
    # Bronze ridge running over the shoulder.
    raised_plate(
        bm,
        [
            (s * x, y, z)
            for x, y, z in [
                (0.222, -0.145, 1.381),
                (0.242, -0.097, 1.463),
                (0.26, 0.016, 1.499),
                (0.24, 0.132, 1.445),
                (0.199, 0.115, 1.372),
                (0.193, -0.071, 1.41),
            ]
        ],
        (s * 0.018, 0, 0.008),
        GOLD,
        LIGHT,
        0.105,
        (s * 0.26, -0.032, 1.495),
    )
    parts[f"Pauldron_{side}"] = (build_palette_mesh(f"Mesh_Pauldron_{side}", bm, palette, 38), "chest")

    bm = bmesh.new()
    banded_loft(
        bm,
        [
            ellipse_ring(s * (0.384 - 0.225 * (z - 0.84)), -0.031 + 0.16 * (z - 0.84), z, r, r + 0.008, 12)
            for z, r in (
                (0.818, 0.055),
                (0.832, 0.075),
                (0.854, 0.077),
                (0.864, 0.071),
                (0.968, 0.091),
                (1.024, 0.096),
                (1.04, 0.095),
                (1.052, 0.075),
                (1.101, 0.069),
            )
        ],
        [HIDE, GOLD, BRONZE, IRON, STEEL, GOLD, BRONZE, HIDE],
    )
    raised_plate(
        bm,
        [
            (s * x, y, z)
            for x, y, z in [
                (0.34, -0.118, 0.874),
                (0.423, -0.109, 0.87),
                (0.42, -0.096, 1.032),
                (0.349, -0.092, 1.092),
                (0.273, -0.082, 1.024),
            ]
        ],
        (0, -0.008, 0),
        STEEL,
        EDGE,
        0.115,
        (s * 0.365, -0.154, 0.992),
    )
    section("Forearm", "forearm", bm)
    bm = bmesh.new()
    banded_loft(
        bm,
        [
            ellipse_ring(s * 0.396, -0.046, z, r, r + 0.012, 10)
            for z, r in ((0.719, 0.045), (0.741, 0.066), (0.805, 0.074), (0.837, 0.054))
        ],
        [VOID, HIDE, IRON],
    )
    for i in range(3):
        z = 0.746 + 0.029 * i
        banded_loft(
            bm,
            [
                ellipse_ring(s * 0.396, -0.052, z + h, r, r + 0.011, 8)
                for r, h in ((0.068, 0), (0.075, 0.008), (0.073, 0.027))
            ],
            [IRON, STEEL],
        )
    section("Hand", "hand", bm)


def skirt(palette):
    bm = bmesh.new()
    # Each half of the skirt overlaps a thigh. Narrow central cloth hangs in front of the leather.
    banded_loft(
        bm,
        [
            ellipse_ring(0, 0.008, z, rx, ry, 16)
            for z, rx, ry in (
                (0.76, 0.231, 0.141),
                (0.871, 0.222, 0.161),
                (0.967, 0.189, 0.139),
                (1.016, 0.182, 0.141),
            )
        ],
        [IRON, HIDE, HIDE],
    )
    for _, s in mirror_sides():
        for j in range(3):
            x = 0.114 + 0.043 * j
            z = 0.635 + 0.034 * j
            y = -0.146 + 0.036 * j
            raised_plate(
                bm,
                [
                    (s * u, v, h)
                    for u, v, h in (
                        (x - 0.048, y - 0.04, z + 0.02),
                        (x + 0.041, y - 0.027, z),
                        (x + 0.045, y - 0.024, z + 0.087),
                        (0.141 + 0.035 * j, y, 0.951),
                        (0.075 + 0.038 * j, y - 0.022, 0.943),
                    )
                ],
                (s * 0.007, -0.008, 0),
                HIDE,
                TAN,
                0.12,
            )
            for i in range(3):
                h = z + 0.041 + 0.081 * i
                mid = x - 0.015 * i
                raised_plate(
                    bm,
                    [
                        (s * u, y - 0.051 + 0.008 * i, v)
                        for u, v in (
                            (mid - 0.041, h + 0.017),
                            (mid + 0.039, h),
                            (mid + 0.033, h + 0.082),
                            (mid - 0.037, h + 0.094),
                        )
                    ],
                    (s * 0.005, -0.006, 0),
                    STEEL,
                    IRON,
                    0.15,
                )
            pin(bm, (s * x, y - 0.062, z + 0.073), 0.011, sides=6)
    cloth_panel(
        bm,
        [
            (0.994, -0.166, 0.094, 0.006, 0.008),
            (0.863, -0.191, 0.092, 0.011, 0.011),
            (0.684, -0.202, 0.099, 0.014, 0.015),
            (0.492, -0.217, 0.089, 0.018, 0.018),
        ],
        cols=11,
        fold_waves=1.65,
        hem_tatters=[0.093, 0.078, 0.071, 0.054, 0.015, 0, 0.024, 0.037, 0.065, 0.073, 0.095],
        mat_idx=RED,
        x_skew=-0.048,
    )
    banded_loft(
        bm,
        [
            ellipse_ring(0, -0.006, z, r, r - 0.037, 18)
            for z, r in (
                (0.917, 0.198),
                (0.929, 0.205),
                (0.944, 0.209),
                (0.989, 0.21),
                (1.003, 0.208),
                (1.016, 0.197),
            )
        ],
        [BRONZE, TAN, HIDE, TAN, BRONZE],
    )
    for i in (-1, 1):
        pin(bm, (i * 0.116, -0.155, 0.964), 0.016)
    raised_plate(
        bm,
        [
            (-0.078, -0.186, 0.964),
            (-0.046, -0.189, 1.016),
            (0.046, -0.189, 1.016),
            (0.078, -0.186, 0.964),
            (0.04, -0.191, 0.911),
            (-0.04, -0.191, 0.911),
        ],
        (0, -0.016, 0),
        BRONZE,
        LIGHT,
        0.18,
    )
    pin(bm, (0, -0.213, 0.965), 0.033, colors=(GOLD, RED), sides=4)
    return build_palette_mesh("Mesh_Pelvis", bm, palette, 33)


def leg(parts, palette, side, s):
    bm = bmesh.new()
    banded_loft(
        bm,
        [
            ellipse_ring(s * x, 0, z, r, r + 0.01, 12)
            for z, x, r in (
                (0.491, 0.157, 0.079),
                (0.56, 0.156, 0.086),
                (0.583, 0.154, 0.096),
                (0.62, 0.152, 0.1),
                (0.65, 0.15, 0.094),
                (0.793, 0.133, 0.113),
                (0.904, 0.122, 0.119),
            )
        ],
        [VOID, HIDE, TAN, IRON, HIDE, IRON],
    )
    parts["Thigh_" + side] = (build_palette_mesh("Mesh_Thigh_" + side, bm, palette), "thigh_" + side.lower())
    bm = bmesh.new()
    banded_loft(
        bm,
        [
            ellipse_ring(s * (0.175 - 0.035 * z), y, z, rx, ry, 12)
            for z, rx, ry, y in (
                (0.085, 0.073, 0.076, 0.002),
                (0.143, 0.079, 0.081, 0),
                (0.161, 0.079, 0.082, 0),
                (0.176, 0.071, 0.073, 0),
                (0.294, 0.093, 0.088, 0.012),
                (0.39, 0.10, 0.102, 0.005),
                (0.445, 0.092, 0.10, 0),
                (0.462, 0.094, 0.095, 0),
                (0.48, 0.084, 0.09, 0),
                (0.544, 0.078, 0.085, 0),
            )
        ],
        [HIDE, GOLD, BRONZE, IRON, STEEL, STEEL, GOLD, BRONZE, VOID],
    )

    def greave(poly, peak, face, rim):
        raised_plate(
            bm,
            [(s * (0.161 + x), y, z) for x, y, z in poly],
            (0, -0.009, 0),
            face,
            rim,
            0.105,
            (s * 0.161, peak[0], peak[1]),
        )

    greave(
        [
            (-0.047, -0.062, 0.17),
            (0.013, -0.086, 0.123),
            (0.066, -0.054, 0.173),
            (0.087, -0.056, 0.423),
            (0, -0.111, 0.467),
            (-0.079, -0.05, 0.422),
        ],
        (-0.133, 0.334),
        STEEL,
        EDGE,
    )
    greave(
        [
            (0, -0.11, 0.408),
            (0.095, -0.068, 0.49),
            (0.076, -0.083, 0.574),
            (0, -0.094, 0.616),
            (-0.077, -0.082, 0.574),
            (-0.092, -0.066, 0.49),
        ],
        (-0.165, 0.521),
        IRON,
        GOLD,
    )
    greave(
        [(0, -0.151, 0.451), (0.061, -0.115, 0.518), (0, -0.124, 0.584), (-0.061, -0.117, 0.518)],
        (-0.181, 0.518),
        STEEL,
        EDGE,
    )
    parts["Shin_" + side] = (build_palette_mesh("Mesh_Shin_" + side, bm, palette, 31), "shin_" + side.lower())
    bm = bmesh.new()
    banded_loft(
        bm,
        [
            ellipse_ring(s * 0.174, y, z, x, d, 12)
            for z, x, d, y in (
                (0.0, 0.084, 0.149, -0.062),
                (0.018, 0.094, 0.155, -0.062),
                (0.039, 0.095, 0.157, -0.062),
                (0.054, 0.097, 0.157, -0.062),
                (0.089, 0.09, 0.144, -0.057),
                (0.124, 0.079, 0.105, -0.022),
                (0.158, 0.07, 0.078, -0.004),
            )
        ],
        [VOID, HIDE, BRONZE, STEEL, IRON, HIDE],
    )
    for j in range(2):
        y, z = -0.147 + 0.049 * j, 0.089 + 0.02 * j
        raised_plate(
            bm,
            [
                (s * (0.174 + x), y + dy, z + h)
                for x, dy, h in (
                    (-0.087, -0.02, -0.021),
                    (0, -0.042, 0.003),
                    (0.087, -0.02, -0.021),
                    (0.077, 0.034, 0.002),
                    (0, 0.031, 0.032),
                    (-0.077, 0.034, 0.002),
                )
            ],
            (0, -0.006, 0.006),
            STEEL,
            EDGE,
            0.13,
        )
    parts["Foot_" + side] = (build_palette_mesh("Mesh_Foot_" + side, bm, palette, 33), "foot_" + side.lower())


def mantle(palette):
    bm = bmesh.new()
    # Silk folds open out below the shoulders. The central fold is long, with two notches at the hem.
    widths = [
        (0.243, 0.068),
        (0.291, 0.146),
        (0.307, 0.191),
        (0.349, 0.221),
        (0.416, 0.262),
        (0.465, 0.308),
        (0.482, 0.321),
        (0.494, 0.337),
    ]
    hem = (
        0.002,
        0.051,
        -0.007,
        0.067,
        0.032,
        -0.036,
        -0.071,
        0.028,
        -0.059,
        -0.066,
        -0.089,
        -0.061,
        -0.035,
        -0.083,
        -0.049,
        -0.041,
        0.037,
        -0.06,
        -0.02,
        0.013,
        0.031,
    )
    rows = []
    for row, (z, (w, y)) in enumerate(zip([1.474, 1.382, 1.195, 0.928, 0.65, 0.405, 0.376, 0.326], widths)):
        t = 1.474 - z
        strip = []
        for i, drop in enumerate(hem):
            u = (i - 10) / 10
            fold = (0.012 + 0.023 * t) * (math.sin(3.2 * u * math.pi) + 0.38 * math.cos(5 * u * math.pi))
            strip.append(
                (
                    w * u - 0.074 * t,
                    y + (0.101 + 0.024 * t) * (1 - u * u) + fold,
                    z + (0.047 * u - 0.048) * (t / 1.15) + drop * max(0, (row - 4) / 3),
                )
            )
        rows.append(strip)
    front = [[(x, y - 0.015, z) for x, y, z in row] for row in rows]
    # Wrap the inside back along the same cross sections. This keeps the cloth closed on both sides.
    rings = [a + list(reversed(b)) for a, b in zip(rows, front)]
    faces = banded_loft(bm, rings, [RED, RED, RED, RED, RED, GOLD, WINE])
    for i, face in enumerate(faces[:-2]):
        row, col = divmod(i, 2 * len(hem))
        if row == 5 or col in (0, 19):
            face.material_index = GOLD if row == 5 else WINE
        elif col >= 20 or row == 6:
            face.material_index = WINE
        elif col in (3, 9, 15):
            face.material_index = SCARLET

    # Embroider the shield device in the upper folds. Sample the cloth so the stitching
    # follows the drape and inherits the cape's skin weights during a turn.
    for side in (-1, 1):
        add_embroidery(
            bm, rows, [(0.23, 0.025, 1.21), (1.56, 0.73, 1.97), (2.69, 0.72, 2.30), (4.84, 0.02, 2.74)], GOLD, side=side
        )
        add_embroidery(bm, rows, [(0.97, 0.01, 2.29), (1.37, 0.55, 2.57), (0.17, 0.015, 3.43)], GOLD, side=side)
    add_embroidery(bm, rows, [(0, 0.015, 1.96), (0, 0.55, 2.27), (0, 0.012, 2.73)], GOLD)

    # Bake the falloff into the cloth, including the dark underside. The colors travel in COLOR_0.
    cloth = palette.copy()
    cloth[GOLD] = (palette[RED][0], (0.56, 0.282, 0.072))
    for dye in (WINE, RED, SCARLET):
        surface, color = palette[dye]
        cloth[dye] = (surface, lambda p, rgb=color: tuple(c * min(1, 0.2 + 0.48 * p.z) for c in rgb))
    return build_palette_mesh("Mesh_Cape", bm, cloth, 52)


def shield(palette):
    bm = bmesh.new()
    # The shield is a shallow bowl facing local +X. A stepped bronze rim breaks up the silhouette.
    # Each entry gives the depth, radius and the finish of the strip to the next ring.
    profile = [
        (-0.053, 0.045, HIDE),
        (-0.049, 0.19, HIDE),
        (-0.044, 0.32, IRON),
        (-0.033, 0.395, BRONZE),
        (-0.019, 0.419, GOLD),
        (0.01, 0.423, LIGHT),
        (0.023, 0.409, GOLD),
        (0.023, 0.39, BRONZE),
        (0.018, 0.379, IRON),
        (0.02, 0.36, LIGHT),
        (0.033, 0.35, GOLD),
        (0.024, 0.34, RED),
        (0.064, 0.236, RED),
        (0.087, 0.13, BRONZE),
        (0.098, 0.111, GOLD),
        (0.12, 0.1, STEEL),
        (0.149, 0.056, EDGE),
        (0.15, 0.027, None),
    ]
    rings = [
        [(x, r * math.cos(i * math.tau / 32), r * math.sin(i * math.tau / 32)) for i in range(32)]
        for x, r, _ in profile
    ]
    banded_loft(bm, rings, [finish for _, _, finish in profile[:-1]])
    for i in range(16):
        a = math.tau * (i + 0.5) / 16
        pin(bm, (0.026, 0.374 * math.cos(a), 0.374 * math.sin(a)), 0.012, (1, 0, 0), (BRONZE, LIGHT), 6)

    # A split spearhead around the raised boss. The silhouette also reads as a lambda at a distance.
    for s in (-1, 1):
        for poly in (
            ((0.018, 0.304), (0.119, 0.115), (0.061, 0.066), (0.013, 0.109)),
            ((0.119, 0.115), (0.301, -0.171), (0.196, -0.118), (0.069, 0.047)),
            ((0.05, -0.113), (0.123, -0.098), (0.055, -0.255), (0.014, -0.299)),
        ):
            raised_plate(
                bm,
                [(0.124 - 0.257 * math.hypot(y, z), s * y, z) for y, z in poly],
                (0.013, 0, 0),
                GOLD,
                LIGHT,
                0.09,
            )
    pin(bm, (0.151, 0, 0), 0.044, (1, 0, 0), (GOLD, LIGHT), 8)
    # A leather grip and an upper bracer bridge the bowl to the fist and forearm.
    add_polyline_trim(
        bm,
        [(-0.045, -0.18, -0.032), (-0.21, -0.18, -0.032), (-0.21, 0.01, -0.085), (-0.045, 0.01, -0.085)],
        0.035,
        0.032,
        TAN,
        pad=0.026,
    )
    add_polyline_trim(
        bm,
        [
            (-0.04, -0.14, 0.119),
            (-0.236, -0.134, 0.113),
            (-0.3, -0.084, 0.1),
            (-0.3, 0.012, 0.074),
            (-0.241, 0.056, 0.061),
            (-0.04, 0.065, 0.058),
        ],
        0.06,
        0.018,
        HIDE,
        pad=0.015,
    )
    enamel = palette.copy()
    enamel[RED] = (palette[STEEL][0], lambda p: (0.27 + 0.48 * p.z, 0.008 + 0.015 * p.z, 0.023 + 0.026 * p.z))
    return build_palette_mesh("Equip_HopliteShield", bm, enamel, 26)


def sword(palette):
    bm = bmesh.new()

    # Leaf blade with a steel fuller and contrasting cutting planes. Grip is at the socket origin.
    def round_grip(y, r):
        return [(r * math.cos(i * math.pi / 4), y, r * math.sin(i * math.pi / 4)) for i in range(8)]

    banded_loft(
        bm,
        [
            round_grip(y, r)
            for y, r in (
                (0.163, 0.019),
                (0.135, 0.039),
                (0.118, 0.036),
                (0.097, 0.023),
                (-0.091, 0.023),
                (-0.111, 0.038),
                (-0.149, 0.042),
            )
        ],
        [GOLD, LIGHT, BRONZE, HIDE, GOLD, BRONZE],
    )
    for s in (-1, 1):
        guard = [(-0.147, 0.0), (-0.165, 0.079), (-0.203, 0.129), (-0.142, 0.113), (-0.091, 0.05), (-0.091, 0.0)]
        raised_plate(bm, [(-0.03, y, s * z) for y, z in guard], (0.06, 0, 0), LIGHT, GOLD, 0.12)
    pin(bm, (-0.031, -0.129, 0), 0.031, (-1, 0, 0), (GOLD, RED))
    pin(bm, (0.031, -0.129, 0), 0.031, (1, 0, 0), (GOLD, RED))
    rings = []
    for y, w, d in (
        (-0.146, 0.046, 0.019),
        (-0.211, 0.063, 0.021),
        (-0.322, 0.049, 0.017),
        (-0.57, 0.068, 0.021),
        (-0.697, 0.061, 0.018),
        (-0.826, 0.035, 0.012),
        (-0.956, 0.001, 0.001),
    ):
        rings.append(
            [
                (d * x, y, w * z)
                for x, z in (
                    (0, -1),
                    (0.74, -0.67),
                    (1, -0.16),
                    (0.8, 0),
                    (1, 0.16),
                    (0.74, 0.67),
                    (0, 1),
                    (-0.74, 0.67),
                    (-1, 0.16),
                    (-0.8, 0),
                    (-1, -0.16),
                    (-0.74, -0.67),
                )
            ]
        )
    faces = add_loft(bm, rings, mat_idx=SILVER)
    for i, f in enumerate(faces[:-2]):
        f.material_index = (SILVER, EDGE, STEEL, STEEL, EDGE, SILVER, SILVER, EDGE, STEEL, STEEL, EDGE, SILVER)[i % 12]
    return build_palette_mesh("Equip_SpartanSword", bm, palette, 21)


def build(kit, mats):
    parts = {
        "Torso": (cuirass(mats), "torso"),
        "Helmet": (helmet(mats), "head"),
        "Pelvis": (skirt(mats), "pelvis"),
        "Cape": (mantle(mats), "cape"),
    }
    for side, s in mirror_sides():
        arm(parts, mats, side, s)
        leg(parts, mats, side, s)
    return {
        "parts": parts,
        "props": [
            Prop(shield(mats), "Socket_Hand_L", (0.532, -0.197, 0.901), (17, -7, -66)),
            Prop(sword(mats), "Socket_Hand_R", (-0.392, -0.042, 0.795), (14, -33, -15)),
        ],
    }


def arms(shield_arm, shield_elbow, sword_arm, sword_elbow, wrist):
    return {
        "UpperArm_L": shield_arm,
        "Forearm_L": shield_elbow,
        "UpperArm_R": sword_arm,
        "Forearm_R": sword_elbow,
        "Hand_R": wrist,
    }


# One right boot cycle, fitted to the greaves at 30 fps. Each entry is a thigh XYZ,
# knee bend and ankle XYZ in degrees. The opposite boot is half a cycle out of phase.
# Run With Sword supplies the carry and weight transfer. Hunched Sprint and Frenzied
# Dash inform the folded knee, heel lift and quicker recovery under the hips.
STRIDE = (
    # Heel to toe. Cancel 6.5 / 30 metres of travel per frame while planted.
    ((38.14, 11.85, 9.21), -35.25, (-3.12, -5.03, 4.07)),
    ((34.5, 10.75, 9.15), -59.17, (-25.47, -3.76, 4.47)),
    ((16.49, 8.45, 7.64), -59.48, (-39.32, -3.07, 3.5)),
    ((0.79, 4.8, 5.77), -56.25, (-31.44, -2.28, 2.25)),
    ((-11.3, 0.64, 3.74), -45.3, (-0.49, -1.44, 0.82)),
    # Push off and fold the shin behind the thigh.
    ((-28.63, -3.3, 2.34), -30.31, (14.03, -0.78, -0.01)),
    ((-33.25, -7.3, 0.91), -40.3, (14.1, 0.6, -1.23)),
    ((-31.13, -10.32, -0.19), -57.98, (11.21, 1.62, -2.81)),
    ((-23.93, -11.94, -1.21), -78.15, (5.98, 1.99, -4.68)),
    ((-7.92, -12.2, -3.08), -101.58, (-2.67, 1.6, -7.13)),
    # Pass the hip and drive the knee forward.
    ((14.98, -9.85, -5.98), -120.58, (-12.73, 0.55, -8.92)),
    ((40.9, -3.52, -7.9), -129.4, (-14.91, -0.25, -8.43)),
    ((63.06, 4.04, -5.58), -126.85, (-11.32, -0.36, -5.25)),
    ((71.3, 8.56, -1.47), -109.09, (-4.22, -0.31, -1.55)),
    # Reach, then draw the foot back into contact.
    ((67.74, 10.94, 1.7), -82.94, (-0.88, -1.04, 1.08)),
    ((58.32, 12.34, 4.1), -52.73, (2.54, -2.52, 2.42)),
    ((43.67, 12.89, 6.06), -21.24, (10.02, -4.24, 2.51)),
    ((39.32, 12.53, 7.99), -18.29, (6.21, -5.24, 3.07)),
)
# Local vertical offsets in metres. Both steps share the same compression and flight.
STEP_HEIGHT = (-0.069, -0.107, -0.119, -0.101, -0.062, -0.022, 0.002, 0.001, -0.024)


def footwork(left, right):
    """Keep the thigh twist needed to turn the hips over a planted boot."""
    (lh, lk, lf), (rh, rk, rf) = left, right
    return {
        "Thigh_L": lh,
        "Shin_L": (lk, 0, 0),
        "Foot_L": lf,
        "Thigh_R": rh,
        "Shin_R": (rk, 0, 0),
        "Foot_R": rf,
    }


def run_cycle(P):
    def reflect(angles):
        x, y, z = angles
        return x, -y, -z

    for frame in range(len(STRIDE) + 1):
        i = frame % len(STRIDE)
        thigh, knee, foot = STRIDE[(i + len(STRIDE) // 2) % len(STRIDE)]
        phase = math.tau * i / len(STRIDE)
        twist = math.cos(phase + 0.65)
        swing = -math.cos(phase + 1.05)
        compress = math.cos(2 * phase - 1.27)
        hips = 8.5 * math.cos(phase + 0.5)
        turn = -4 - 12 * twist - hips
        lean = 24.5 - 3.6 * math.cos(phase + 0.46) + 2.3 * compress
        body = {
            **footwork((reflect(thigh), knee, reflect(foot)), STRIDE[i]),
            # Counter-rotate the shoulders. Flex the sword elbow to steady the blade.
            **arms(
                (18 - 3 * swing, -3 - 2 * compress, 18 + 3 * twist),
                (24 - 2 * swing + compress, -34 + compress, -18),
                (1 + 2 * swing, 13 + 10 * twist, -1),
                (78 + 5 * swing + 10 * compress, 4 - 13 * twist, 4),
                (-41 - 4 * swing - 4 * compress, 6 - 9 * twist, 6),
            ),
            "Pelvis": (0, hips, -3 * math.cos(phase - 0.51)),
            "Spine": (0.58 * lean, 0.54 * turn, 2.6 * math.cos(phase - 0.51)),
            "Chest": (0.42 * lean, 0.46 * turn, 1.6 * math.cos(phase - 0.11)),
            "Head": (6 - lean, 4 + 9 * twist, -2 * math.cos(phase - 0.35)),
            "Cape_01": (-15 - 3 * math.cos(2 * phase), 6 * twist, -4 * math.cos(phase - 0.3)),
            "Cape_02": (-18 - 5 * math.cos(2 * phase - 1.14), 3 * math.cos(phase), -3 * math.cos(phase - 1)),
            "Cape_03": (4 - 7 * math.cos(2 * phase - 2.5), 0, -4 * math.cos(phase - 1.55)),
        }
        shift = -0.024 * math.cos(phase - 0.6)
        P.pose(body, {"Pelvis": (shift, STEP_HEIGHT[i % len(STEP_HEIGHT)], 0)})
        P.key_all(frame)


def downward_strike(P, rest):
    """Fit Standing Melee Attack Downward to this sword, shield and 0.8 s attack."""
    # Frame, pelvis offset (metres), (hip yaw, lean, shoulder yaw, bank), cape bends,
    # arm rotations, then both legs. Keep the root stationary throughout the step.
    stroke = (
        # Load the rear foot and bring the sword around the outside of the helmet.
        (1, (-0.01, -0.03, -0.009), (-4, 5, -8, 1), (-4, -2, -2),
         arms((8.5, -7.2, 11.2), (7.7, -13.5, -10.3), (-11, 9, -10), (38, 6, 8), (-25, 22, 11)),
         footwork(((20.4, -3.7, 4.7), -21.6, (-0.2, -7.5, -3.7)), ((7.4, -7.4, -2.4), -26, (-19, 8.5, 4)))),
        (2, (-0.033, -0.058, -0.026), (-11, 1, -25, 3), (-6, -3, -2),
         arms((14, -6, 14), (6, -22, -12), (-4, 17, -31), (59, 12, 8), (-39, 22, 6)),
         footwork(((26.5, -14.8, 6.8), -35.3, (-6.1, -6.7, 1.5)), ((18.2, -11.8, -1.1), -41.4, (-24, 6.3, 2.7)))),
        (3, (-0.054, -0.074, -0.03), (-16, -5, -39, 6), (-9, -6, -3),
         arms((20.5, -4, 14.5), (4.7, -34.2, -15), (29, 34, -41), (74, 24, 8), (-55, 19, -4)),
         footwork(((36.3, -21.2, 9.8), -52.4, (-16.4, -7.5, 4.9)), ((22.9, -17.1, 0.5), -48, (-26.1, 6, 3.9)))),
        (4, (-0.052, -0.061, 0.002), (-12, -7, -42, 7), (-13, -9, -4),
         arms((25, -2, 15), (4, -42, -17), (92, 47, 1), (73, 35, 8), (-54, 17, -12)),
         footwork(((46.1, -18.5, 9.2), -55.5, (-16, -7.5, 4.7)), ((16.2, -12.9, 0.5), -42, (-26.5, 5.5, 3.7)))),
        # Turn the hips first, plant the lead boot, then drive the hand down.
        (5, (-0.025, -0.049, 0.091), (-4, -4, -31, 6), (-15, -11, -4),
         arms((26, -1, 18), (5, -36, -17), (135, 30, 22), (61, 31, 5), (-32, 14, -8)),
         footwork(((40.5, -10, 6.2), -31.3, (4, -6.6, 0.5)), ((5.2, -5.1, -1.7), -36.4, (-26.9, 6.5, 1.2)))),
        (6, (0.009, -0.084, 0.213), (6, 3, -9, 2), (-15, -10, -7),
         arms((20, -2, 20), (6, -28, -15), (127, 26, 18), (44, 18, 3), (-25, 10, -5)),
         footwork(((37.6, 2, 4.4), -25.6, (11.8, -5.8, -2.1)), ((-3.5, 3.2, -4.8), -42.8, (-31.9, 8.2, -3.3)))),
        (7, (0.037, -0.082, 0.312), (13, 11, 15, -2), (-13, -8, -8),
         arms((8, -3, 21), (10, -25, -15), (96, 31, 6), (35, 9, 1), (-43, 5, -5)),
         footwork(((39.3, 11.2, 3.2), -39.1, (-1.1, -6.1, -2.9)), ((-14.6, 8.1, -7.3), -36.7, (-23.6, 9.8, -5.9)))),
        # Strike on frame eight. Carry the edge across as the shield pulls back.
        (8, (0.055, -0.081, 0.386), (17, 21, 32, -5), (-10, -6, -8),
         arms((-3, -5, 21), (12, -26, -16), (75, 32, 2), (16, 2, -3), (-62, 0, -7)),
         footwork(((37.5, 16.6, 2.2), -44.8, (-9, -6.4, -3.5)), ((-23.7, 10.4, -8.7), -28.9, (-14.9, 11.2, -7)))),
        (9, (0.068, -0.096, 0.418), (18, 29, 41, -6), (-7, -5, -7),
         arms((-8.3, -6.6, 21.5), (11.2, -27.2, -16.7), (63, 18, 8), (12, 1, 0), (-68, -2, 0)),
         footwork(((38.9, 18.1, 1.2), -52, (-14.7, -6.3, -3.7)), ((-23.3, 10.1, -9.7), -33.7, (-13.2, 12, -8.8)))),
        (10, (0.074, -0.106, 0.421), (17.7, 31.2, 44.5, -6), (-4.6, -3.7, -5.6),
         arms((-11, -8, 22), (10, -28, -17), (59, 4, 14), (19, -1, 3), (-68, -2, 3)),
         footwork(((40.3, 17.9, 0.7), -55.4, (-16.5, -6.2, -3.9)), ((-20.8, 9.2, -10.1), -39, (-13.9, 12.1, -9.9)))),
        (11, (0.076, -0.111, 0.422), (17, 32, 46, -6), (-3, -2, -4),
         arms((-11.7, -9.3, 22), (9.3, -28, -17), (59, -3, 18), (25, -4, 4), (-67, -2, 2)),
         footwork(((41.1, 17.2, 0.5), -57.3, (-17.5, -6.1, -3.9)), ((-19.2, 8.3, -10.2), -42, (-14.7, 12.2, -10.4)))),
        (12, (0.074, -0.108, 0.404), (15.8, 31, 44.7, -5.3), (-2.3, 0.8, -2),
         arms((-12, -10, 22), (9, -28, -17), (60, -6, 16), (26, -4, 4), (-65, -2, 3)),
         footwork(((41.5, 15.7, 0.5), -56, (-15.6, -5.9, -3.9)), ((-17.6, 7.5, -10.1), -42.3, (-16.3, 12, -10.1)))),
        # Unwind the shoulders before lifting the front boot back into guard.
        (13, (0.07, -0.102, 0.368), (14, 29, 42, -4), (-2, 3, 0),
         arms((-11, -9.7, 21.7), (9.8, -26.8, -16.5), (60, -7, 12), (23, -4, 4), (-63, -1, 4)),
         footwork(((41.5, 13.4, 0.7), -51.4, (-10.9, -5.4, -4)), ((-14.7, 6.5, -9.7), -43.2, (-19.6, 11.7, -9.4)))),
        (14, (0.061, -0.091, 0.318), (11.3, 25.9, 37.5, -2.5), (-2.4, 3.7, 1.9),
         arms((-8.4, -9, 21), (11.2, -24, -15.3), (59.4, -6, 10.9), (19.2, -1.6, 4), (-62.3, 0.8, 4)),
         footwork(((40.5, 10, 1.2), -43.5, (-3.8, -4.9, -4)), ((-10.6, 5.1, -9), -43.7, (-22.6, 11.1, -8.2)))),
        (15, (0.048, -0.081, 0.257), (8, 22, 31, -1), (-3, 4, 3),
         arms((-5, -8, 20), (12, -21, -14), (58, -4, 10), (17, 2, 4), (-62, 3, 4)),
         footwork(((38.7, 5.6, 1.8), -33.2, (5, -4.4, -3.7)), ((-5.6, 3.3, -7.9), -44, (-25.8, 10.3, -6.5)))),
        (16, (0.033, -0.079, 0.197), (4.5, 17.9, 22.4, 0.3), (-3.5, 3.3, 2.7),
         arms((1, -5.2, 18.2), (12, -17.9, -12.2), (55.5, -1.7, 8.4), (17, 4.3, 3), (-62, 5.2, 4)),
         footwork(((40.7, 1, 2.5), -31.2, (10.9, -4.4, -3)), ((-0.5, 1, -6.7), -44.7, (-29.4, 9.5, -4.8)))),
        (17, (0.018, -0.078, 0.14), (1, 14, 13, 1), (-4, 2, 2),
         arms((7, -3, 16), (12, -15, -11), (51, 1, 7), (17, 6, 2), (-62, 8, 4)),
         footwork(((46.3, -3.6, 3.3), -37.8, (12.9, -4.9, -1.7)), ((3.1, -1.4, -5.2), -42.6, (-31.9, 8.7, -2.8)))),
        (18, (0.004, -0.072, 0.093), (-2, 11, 5, 1), (-5, 0, 1),
         arms((10.4, -3, 13.9), (11.2, -12.7, -11), (41.5, 4.2, 6.5), (24.9, 7.3, 2.3), (-60.8, 13.6, 4)),
         footwork(((50.8, -7.1, 4.3), -48.9, (9.3, -5.6, -0.2)), ((3.5, -3.7, -3.9), -35.8, (-32.5, 7.9, -0.6)))),
        (19, (-0.01, -0.06, 0.05), (-4, 7, -1, 2), (-5, -1, -1),
         arms((12, -3, 12), (10, -11, -11), (28, 7, 6), (35, 8, 3), (-58, 20, 4)),
         footwork(((49.3, -9, 5.3), -54.1, (3.9, -6.2, 1.1)), ((7.5, -5.1, -2.8), -35.8, (-28.6, 7.1, 0.7)))),
        (20, (-0.017, -0.048, 0.018), (-4, 5, -4, 2), (-4, -3, -2),
         arms((10.5, -3.8, 10.4), (9.3, -9.9, -10), (9.3, 9, 1.8), (39.1, 6.2, 4.5), (-52.2, 25.8, 7.3)),
         footwork(((41.5, -8, 5.6), -50.7, (-2.4, -6.6, 1.1)), ((9, -4.6, -2.3), -33.5, (-24.9, 6.5, 1.4)))),
        (21, (-0.013, -0.038, 0.001), (-3, 4, -4, 1), (-3, -3, -3),
         arms((8, -5, 9), (9, -9, -9), (-4, 10, -2), (41, 4, 6), (-44, 29, 11)),
         footwork(((30.9, -6, 4.8), -38.3, (-4, -6.2, -0.2)), ((8.1, -3.4, -2.6), -29.6, (-21.7, 6.4, 1.5)))),
        (22, (-0.006, -0.032, -0.004), (-1, 5, -2, 0.5), (-3, -3, -2),
         arms((6.2, -6, 7.8), (9.1, -8, -9), (-6.2, 9, -1.7), (32.5, 3.3, 6.5), (-33.8, 27.5, 11.7)),
         footwork(((21.7, -3.4, 3.9), -23, (-0.7, -5.6, -1.7)), ((6.1, -1.3, -3.2), -26, (-19.9, 6.5, 1.2)))),
        (23, (-0.002, -0.026, -0.004), (-0.3, 6, -0.7, 0.2), (-3, -2.7, -2),
         arms((4.5, -7, 6.8), (9.4, -7, -9), (-7, 8, -1), (24, 3, 7), (-26, 26, 12)),
         footwork(((19.9, 0.4, 4), -19.2, (1.1, -7.2, -4.6)), ((3.8, -3.5, -3), -21.9, (-18, 8.5, 3.5)))),
    )
    P.pose(*rest)
    P.key_all(0)
    for frame, offset, (hips, lean, turn, bank), (top, mid, hem), upper, lower in stroke:
        twist = turn - hips
        body = {
            **lower,
            **upper,
            "Pelvis": (0, hips, 0),
            "Spine": (0.57 * lean, 0.53 * twist, 0.6 * bank),
            "Chest": (0.43 * lean, 0.47 * twist, 0.4 * bank),
            "Head": (3 - 0.69 * lean, -0.77 * turn, -0.7 * bank),
            "Cape_01": (top, 0.38 * turn, -0.2 * turn),
            "Cape_02": (mid, 0, -0.14 * turn),
            "Cape_03": (hem, 0, -0.04 * turn),
        }
        P.pose(body, {"Pelvis": offset})
        P.key_all(frame)
    P.pose(*rest)
    P.key_all(24)


def animate(P):
    guard = arms((3, -8, 6), (10, -6, -9), (-7, 8, 0), (25, 3, 8), (-24, 26, 12))
    clips = fitted_animation_keys(ANIM_STYLE, lambda breath: {**guard, "UpperArm_R": (-7 + 3 * breath, 8, 0)})
    rest = clips["Idle"][0][1:]
    P.keyframes("Idle", clips["Idle"])

    # Start at frame zero so glTF playback has no leading hold at the loop seam.
    P.push_action("Run", 0, len(STRIDE), lambda: run_cycle(P))
    P.push_action("Attack_Slash", 0, 24, lambda: downward_strike(P, rest))

    clips["Hit"][1][1].update(arms((28, 11, -4), (3, -26, -13), (15, 13, 2), (10, 11, -7), (-32, -1, -8)))
    P.keyframes("Hit", clips["Hit"])
    # Settle on the right knee with the sword tip just above the ground.
    clips["Death"][1][1].update(arms((27, 15, 11), (3, -38, -13), (43, 20, 4), (2, -5, -14), (-48, 7, 7)))
    clips["Death"][2][1].update(arms((15, -12, 11), (12, -20, -12), (5, 5, -8), (18, 0, 4), (-9, -4, -7)))
    P.keyframes("Death", clips["Death"])
    # Turn the torso away, then drive the shield forward off the front foot.
    P.keyframes(
        "Shield_Bash",
        [
            (1, *rest),
            (
                8,
                {
                    **arms((40, 31, 20), (3, -16, -13), (-18, 18, -8), (42, 2, 1), (-20, 10, 2)),
                    **leg_pose((36.6, 4.1, -41.7, (-6.8, -7.8, -3.3)), (14, -3.9, -38.3, (-24.1, 7, 0))),
                    "Spine": (2, 22, 0),
                    "Chest": (0, 18, 0),
                    "Head": (-4, -20, 0),
                    "Cape_01": (-4, 0, 0),
                },
                {"Pelvis": (0, -0.05, -0.03)},
            ),
            (
                13,
                {
                    **arms((60, 6, 44), (3, -67, -12), (-15, -3, -14), (49, 0, 5), (-31, 4, -3)),
                    **leg_pose((31.3, 4.9, -23, (8.8, -7.5, -5)), (-2.9, -4.2, -28.4, (-31, 6.3, -1.5))),
                    "Spine": (14, -22, 0),
                    "Chest": (10, -18, 0),
                    "Head": (-10, 20, 0),
                    "Cape_01": (-14, 0, 0),
                    "Cape_02": (-8, 0, 0),
                },
                {"Pelvis": (0, -0.06, 0.12)},
            ),
            (
                18,
                {
                    **arms((63, 11, 44), (4, -68, -12), (-13, -1, -9), (41, 3, 0), (-29, 6, 0)),
                    **leg_pose((30.9, 4.9, -20.9, (10.5, -7.4, -5.3)), (-1.3, -4.2, -30, (-31.1, 6.4, -1.5))),
                    "Spine": (12, -20, 0),
                    "Chest": (8, -16, 0),
                    "Head": (-8, 18, 0),
                    "Cape_01": (-10, 0, 0),
                    "Cape_02": (-6, 0, 0),
                },
                {"Pelvis": (0, -0.06, 0.11)},
            ),
            (30, *rest),
        ],
    )
