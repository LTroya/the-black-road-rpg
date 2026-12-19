"""Raven mantle, oxblood lining, and a pair of silver crescent knives."""

import math

import bmesh
from brkit import (
    Prop,
    add_facet,
    add_hood,
    add_jewel,
    add_medallion,
    add_profile,
    add_rivet,
    add_strap_segment,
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
    leg_pose,
    mirror_sides,
    planted_pose,
    raised_plate,
)

NAME = "assassin"
ANIM_STYLE = "dual_wield"
LOG_TAG = "Assassin"
RIG_NAME = "Rig_Assassin"


def _lean_rig():
    r = {
        "Root": ((0.0, 0.0, 0.0), (0.0, -0.20, 0.0), None, False, False),
        "Pelvis": ((0.0, 0.0, 0.89), (0.0, 0.0, 1.02), "Root", False, True),
        "Spine": ((0.0, 0.0, 1.02), (0.0, 0.0, 1.23), "Pelvis", True, True),
        "Chest": ((0.0, 0.0, 1.23), (0.0, 0.0, 1.45), "Spine", True, True),
        "Neck": ((0.0, 0.0, 1.45), (0.0, 0.0, 1.56), "Chest", True, True),
        "Head": ((0.0, 0.0, 1.56), (0.0, 0.0, 1.84), "Neck", True, True),
        "Socket_Head": ((0.0, 0.0, 1.64), (0.0, -0.15, 1.64), "Head", False, False),
        "Socket_Back": ((0.0, 0.16, 1.30), (0.0, 0.28, 1.30), "Chest", False, False),
        # cloak hangs off the LEFT shoulder (asymmetric chain)
        "Cape_01": ((0.14, 0.16, 1.40), (0.24, 0.22, 0.98), "Chest", False, True),
        "Cape_02": ((0.24, 0.22, 0.98), (0.36, 0.29, 0.58), "Cape_01", True, True),
        "Cape_03": ((0.36, 0.29, 0.58), (0.48, 0.36, 0.20), "Cape_02", True, True),
    }
    for side, s in mirror_sides():
        r[f"Clavicle_{side}"] = ((s * 0.04, 0.0, 1.40), (s * 0.205, 0.0, 1.37), "Chest", False, False)
        r[f"UpperArm_{side}"] = ((s * 0.205, 0.0, 1.37), (s * 0.305, 0.012, 1.075), f"Clavicle_{side}", True, True)
        r[f"Forearm_{side}"] = ((s * 0.305, 0.012, 1.075), (s * 0.360, -0.028, 0.838), f"UpperArm_{side}", True, True)
        r[f"Hand_{side}"] = ((s * 0.360, -0.028, 0.838), (s * 0.375, -0.040, 0.735), f"Forearm_{side}", True, True)
        r[f"Socket_Hand_{side}"] = (
            (s * 0.370, -0.038, 0.790),
            (s * 0.370, -0.200, 0.790),
            f"Hand_{side}",
            False,
            False,
        )
        r[f"Thigh_{side}"] = ((s * 0.120, 0.0, 0.88), (s * 0.146, -0.010, 0.51), "Pelvis", False, True)
        r[f"Shin_{side}"] = ((s * 0.146, -0.010, 0.51), (s * 0.158, 0.006, 0.12), f"Thigh_{side}", True, True)
        r[f"Foot_{side}"] = ((s * 0.158, 0.006, 0.12), (s * 0.158, -0.150, 0.03), f"Shin_{side}", True, False)
    return r


RIG = _lean_rig()
SKIN = {"torso": (0.94, 1.04, 1.11, 1.23, 1.46, 0.07), "cape": (1.32, 0.98, 0.58)}

COAL, INK, SMOKE, WINE, RED, HIDE, TAN, IRON, STEEL, PALE, EDGE, BRASS, EYES, VENOM = range(14)


def materials(kit):
    return hero_palette(
        "Raven",
        {
            COAL: (0.006, 0.005, 0.014),
            INK: color_fade((0.021, 0.013, 0.036), (0.062, 0.046, 0.103), 0.47, 1.83),
            SMOKE: (0.101, 0.086, 0.159),
            WINE: (0.125, 0.006, 0.021),
            RED: (0.48, 0.017, 0.037),
            HIDE: (0.055, 0.022, 0.027),
            TAN: (0.204, 0.066, 0.039),
        },
        {
            IRON: (0.038, 0.03, 0.062),
            STEEL: (0.14, 0.14, 0.208),
            PALE: (0.362, 0.47, 0.58),
            EDGE: (0.816, 0.908, 0.96),
            BRASS: (0.693, 0.351, 0.12),
        },
        {EYES: ((1, 0.125, 0.044), 2.8), VENOM: ((0.1, 0.71, 0.932), 1.0)},
    )


def hood(pal):
    bm = bmesh.new()
    add_hood(bm, INK, SMOKE, RED, COAL, peak=0.043, fold=-0.021)
    # The lower face is a little steel beak tucked into the collar.
    for side, s in mirror_sides():
        raised_plate(
            bm,
            [
                (0, -0.176, 1.657),
                (0.097 * s, -0.113, 1.664),
                (0.088 * s, -0.096, 1.572),
                (0.029 * s, -0.135, 1.514),
                (0, -0.156, 1.55),
            ],
            (0, -0.009, 0),
            IRON,
            STEEL,
            0.12,
            (0.038 * s, -0.169, 1.603),
        )
        for z in [1.585, 1.605, 1.625]:
            add_tube(bm, [(s * 0.029, -0.17, z), (s * 0.073, -0.143, z + 0.019)], 0.004, PALE, 4)
        add_tube(
            bm,
            [
                (s * 0.128, -0.105, 1.632),
                (s * 0.132, -0.143, 1.738),
                (s * 0.071 - 0.01, -0.202, 1.815),
                (-0.015, -0.234, 1.858),
            ],
            [0.007, 0.009, 0.009, 0.004],
            BRASS,
            5,
        )
    add_visor_eyes(bm, EYES, z=1.697, size=0.044, rise=0.014)
    # A diamond catches the key light from above.
    add_facet(
        bm,
        [
            (-0.015, -0.244, 1.788, 0.002),
            (-0.013, -0.229, 1.826, 0.022),
            (-0.014, -0.157, 1.875, 0.012),
            (-0.012, -0.112, 1.876, 0.002),
        ],
        (1, 0, 0),
        (0, -1, 1),
        (PALE, STEEL, BRASS),
    )
    return build_palette_mesh("Mesh_Hood", bm, pal, 31)


def harness(pal):
    bm = bmesh.new()
    add_profile(
        bm,
        [
            (0.875, 0.164, 0.121),
            (0.984, 0.16, 0.123),
            (1.081, 0.163, 0.128),
            (1.29, 0.228, 0.159),
            (1.37, 0.217, 0.148),
            (1.45, 0.102, 0.102),
            (1.55, 0.076, 0.082),
        ],
        [HIDE, WINE, INK, IRON, INK, COAL],
        16,
    )
    for i in range(3):
        z = 1.025 + i * 0.077
        d = 0.132 + i * 0.009
        x = 0.156 + i * 0.019
        banded_loft(
            bm,
            [
                [(u, y, h - 0.041 * (1 - abs(u) / w)) for u, y, h in ellipse_ring(0, -0.006, h, w, l, 16)]
                for h, w, l in [
                    (z, x, d),
                    (z + 0.012, x + 0.006, d + 0.007),
                    (z + 0.074, x + 0.016, d + 0.011),
                    (z + 0.094, x + 0.013, d + 0.01),
                ]
            ],
            [STEEL, IRON, STEEL],
        )
    for side, s in mirror_sides():
        raised_plate(
            bm,
            [
                (0.008 * s, -0.17, 1.215),
                (0.155 * s, -0.112, 1.255),
                (0.205 * s, -0.069, 1.366),
                (0.076 * s, -0.129, 1.414),
                (0.008 * s, -0.17, 1.35),
            ],
            (0, -0.014, 0),
            STEEL,
            PALE,
            0.077,
            (0.079 * s, -0.195, 1.301),
        )
    for y, mat, width in [(-0.172, HIDE, 0.068), (-0.18, TAN, 0.039)]:
        add_strap_segment(bm, (-0.17, y - 0.016, 1.38), (0.141, y + 0.013, 1.007), width, 0.017, mat)
    for i in range(4):
        add_rivet(bm, (0.11 - 0.062 * i, -0.179 - i * 0.006, 1.041 + 0.075 * i), 0.009, colors=(BRASS, PALE), sides=6)
    return build_palette_mesh("Mesh_Harness", bm, pal, 32)


def gorget(pal):
    bm = bmesh.new()
    # Stacked folds of the red scarf cross under an asymmetric shoulder mantle.
    add_wrap(
        bm,
        [
            (1.325, 0.323, 0.188, 0.088, -0.028),
            (1.35, 0.341, 0.205, 0.082, -0.028),
            (1.387, 0.313, 0.209, 0.075, -0.017),
            (1.474, 0.195, 0.18, 0.01, 0.021),
            (1.49, 0.148, 0.146, 0.018, 0.015),
        ],
        [SMOKE, INK, INK, COAL],
    )
    add_wrap(
        bm,
        [
            (1.414, 0.204, 0.186, 0.059, -0.03),
            (1.448, 0.224, 0.201, 0.055, -0.019),
            (1.479, 0.181, 0.185, 0.032, 0.015),
            (1.5, 0.206, 0.187, 0.039, 0.019),
            (1.526, 0.185, 0.163, 0.016, -0.018),
            (1.565, 0.154, 0.158, 0.033, -0.028),
            (1.571, 0.116, 0.111, 0.02, -0.023),
        ],
        [WINE, RED, WINE, WINE, RED, WINE],
    )
    add_medallion(bm, (0.154, -0.153, 1.391), 0.045, (IRON, BRASS, RED))
    # A layered wing, with the longest feather sweeping past the right shoulder.
    for s in [-1, 1]:
        for i in range(3):
            z = 1.238 + i * 0.053
            pauldron_layer(bm, s, z, i)
    for j in range(3):
        x = -0.263 - 0.036 * j
        y = 0.1 - 0.087 * j
        add_facet(
            bm,
            [
                (x + 0.038, y, 1.36, 0.042),
                (x - 0.04, y + 0.006, 1.452 - 0.019 * j, 0.046),
                (x - 0.202 + 0.015 * j, y + 0.055, 1.642 - 0.088 * j, 0.002),
            ],
            (1, 0.18, 1),
            (0, -1, 0.26),
            (STEEL, IRON, PALE),
            0.028,
        )
    for i in range(3):
        add_rivet(
            bm,
            (0.227 + 0.069 * i, -0.132 + 0.019 * abs(i - 1), 1.362 - 0.012 * i),
            0.012,
            colors=(IRON, BRASS),
            sides=6,
        )
    # A small red enamel pin holds the folds together.
    for s in [-1, 1]:
        add_facet(
            bm,
            [
                (0.132 + s * 0.02, -0.196, 1.395, 0.007),
                (0.112 + s * 0.032, -0.221, 1.34, 0.013),
                (0.089 + s * 0.055, -0.215, 1.276, 0.002),
            ],
            (1, 0, 0),
            (0, -1, 0),
            (PALE, STEEL, BRASS),
        )
    return build_palette_mesh("Mesh_Mantle", bm, pal, 30)


def pauldron_layer(bm, s, z, i):
    r = 0.116 + 0.014 * i
    cx = s * (0.316 - 0.012 * i)
    rings = []
    for h, radius in [(0, r * 0.93), (0.014, r), (0.049, r * 0.985), (0.11, r * 0.69)]:
        ring = ellipse_ring(cx, 0, z + h, radius, radius + 0.02, 12)
        rings.append([(x, y, v - 0.029 * s * (x - cx) / r) for x, y, v in ring])
    banded_loft(bm, rings, [PALE if i == 2 else STEEL, IRON, STEEL if i == 2 else IRON])


def belt(pal):
    bm = bmesh.new()
    add_profile(
        bm,
        [
            (0.768, 0.2, 0.121),
            (0.903, 0.194, 0.134),
            (0.938, 0.192, 0.152),
            (0.95, 0.195, 0.157),
            (0.995, 0.193, 0.15),
            (1.004, 0.183, 0.143),
            (1.053, 0.166, 0.131),
        ],
        [INK, WINE, BRASS, HIDE, TAN, RED],
        16,
    )
    for side, s in mirror_sides():
        for i in range(2):
            x = 0.126 + 0.046 * i
            add_facet(
                bm,
                [
                    (s * (x - 0.02), -0.111 + 0.039 * i, 0.953, 0.06),
                    (s * x, -0.133 + 0.035 * i, 0.83, 0.072),
                    (s * (x + 0.026), -0.122 + 0.045 * i, 0.716, 0.058),
                    (s * (x + 0.071), -0.097 + 0.042 * i, 0.59 + 0.03 * i, 0.004),
                ],
                (1, 0.28 * s, 0),
                (0, -1, 0),
                (INK, IRON, SMOKE),
            )
    cloth_panel(
        bm,
        [
            (0.981, -0.166, 0.077, 0.002, 0.01),
            (0.869, -0.175, 0.085, 0.009, 0.01),
            (0.714, -0.189, 0.066, 0.013, 0.016),
            (0.536, -0.188, 0.054, 0.014, 0.014),
            (0.519, -0.189, 0.052, 0.014, 0.014),
        ],
        cols=9,
        hem_tatters=[0.067, 0.056, 0.041, 0.019, 0, 0.023, 0.043, 0.048, 0.061],
        mat_idx=WINE,
        border_mat=RED,
        hem_mat=BRASS,
        x_skew=0.083,
        tatter_prev_row=0.86,
    )
    add_medallion(bm, (0, -0.178, 0.976), 0.055, (STEEL, BRASS, RED), 6)
    for j in range(3):
        x = -0.1 - 0.046 * j
        y = -0.145 + 0.033 * j
        add_tube(
            bm, [(x - 0.02, y, 0.838), (x, y, 0.961), (x + 0.008, y, 1.0)], [0.022, 0.021, 0.019], [IRON, BRASS], 6
        )
        add_jewel(bm, (x + 0.008, y, 1.009), (0.016, 0.016, 0.027), VENOM)
    return build_palette_mesh("Mesh_Belt", bm, pal, 31)


def cape(pal):
    bm = bmesh.new()
    for i in range(2):
        cloth_panel(
            bm,
            [
                (1.429, 0.079 + i * 0.02, 0.161, 0.013, 0.057),
                (1.314, 0.167 + i * 0.02, 0.192, 0.02, 0.052),
                (1.035, 0.214 + i * 0.033, 0.219, 0.024, 0.041),
                (0.711, 0.276 + i * 0.041, 0.266, 0.025, 0.06),
                (0.389 + 0.085 * i, 0.34 + i * 0.042, 0.272, 0.028, 0.065),
                (0.363 + 0.085 * i, 0.34 + i * 0.042, 0.271, 0.028, 0.065),
            ],
            cols=13,
            hem_tatters=[0.144, 0.035, -0.042, 0.076, 0.014, -0.094, 0.121, 0.084, 0.014, -0.043, 0.109, 0.077, 0.147],
            x_offset=0.143,
            x_skew=0.19,
            fold_waves=2.1,
            mat_idx=WINE if not i else INK,
            border_mat=RED if not i else SMOKE,
            hem_mat=RED if not i else SMOKE,
            tatter_prev_row=0.94,
        )

    # Three swept quills. Follow the same folds as the outer cape.
    def mark(u, z):
        t = (1.314 - z) / 0.279
        x = 0.143 + (1.429 - z) * 0.19 + u * (0.192 + 0.027 * t)
        y = (
            0.187
            + 0.06 * t
            + (0.052 - 0.011 * t) * (1 - u * u)
            + (0.02 + 0.004 * t) * (math.sin(u * math.pi * 2.1) + 0.35 * math.cos(u * math.tau))
        )
        return (x, y + 0.013, z)

    for s in (-1, 1):
        for i in range(2):
            z = 1.195 - i * 0.066
            add_facet(
                bm,
                [
                    (*mark(0.04 * s, z - 0.052), 0.004),
                    (*mark(0.33 * s, z + 0.012), 0.02),
                    (*mark(0.54 * s, z + 0.04), 0.017),
                    (*mark(0.81 * s, z + 0.093), 0.002),
                ],
                (0, 0, 1),
                (0, 1, 0),
                (RED, WINE, RED) if i == 0 else (PALE, STEEL, PALE),
            )
    add_facet(
        bm,
        [(*mark(0, 1.194), 0.006), (*mark(0, 1.14), 0.028), (*mark(0, 1.028), 0.002)],
        (1, 0, 0),
        (0, 1, 0),
        (BRASS, STEEL, BRASS),
    )
    return build_palette_mesh("Mesh_MoonCloak", bm, pal, 29)


def vambrace(bm, side, s):
    add_facet(
        bm,
        [
            (s * 0.361, -0.104, 0.834, 0.008),
            (s * 0.344, -0.101, 0.912, 0.063),
            (s * 0.328, -0.097, 1.013, 0.072),
            (s * 0.308, -0.076, 1.096, 0.006),
        ],
        (1, 0, 0),
        (0, -1, 0),
        (STEEL, IRON, PALE),
        0.024,
    )
    for z in [0.885, 0.973]:
        add_profile(
            bm, [(z, 0.074, 0.081), (z + 0.014, 0.074, 0.081)], TAN, 10, (s * (0.348 - 0.2 * (z - 0.88)), -0.019)
        )


def greave(bm, side, s):
    add_facet(
        bm,
        [
            (s * 0.16, -0.096, 0.138, 0.005),
            (s * 0.154, -0.086, 0.36, 0.056),
            (s * 0.148, -0.092, 0.483, 0.078),
            (s * 0.144, -0.077, 0.57, 0.002),
        ],
        (1, 0, 0),
        (0, -1, 0),
        (STEEL, IRON, PALE),
        0.024,
    )
    add_medallion(bm, (s * 0.15, -0.115, 0.466), 0.026, (STEEL, BRASS, RED), 5)


def knife(pal, side):
    bm = bmesh.new()
    add_tube(
        bm,
        [(0, y, 0) for y in [0.16, 0.125, 0.092, -0.084, -0.111, -0.15]],
        [0.009, 0.038, 0.023, 0.023, 0.041, 0.037],
        [PALE, BRASS, HIDE, BRASS, IRON],
        8,
    )
    for s in (-1, 1):
        add_facet(
            bm,
            [(0, -0.107, 0, 0.023), (0, -0.123, s * 0.074, 0.018), (0, -0.178, s * 0.117, 0.002)],
            (0, 1, 0),
            (1, 0, 0),
            (STEEL, IRON, BRASS),
        )
        add_rivet(bm, (0.026 * s, -0.119, 0), 0.029, (s, 0, 0), (BRASS, RED))
    rings = []
    for y, z, w, d in [
        (-0.123, 0, 0.034, 0.012),
        (-0.173, 0.006, 0.061, 0.016),
        (-0.247, 0.017, 0.049, 0.018),
        (-0.394, 0.031, 0.056, 0.018),
        (-0.525, 0.067, 0.047, 0.016),
        (-0.652, 0.139, 0.029, 0.013),
        (-0.73, 0.229, 0.002, 0.002),
    ]:
        rings.append(
            [
                (a * d, y, z + b * w)
                for a, b in [
                    (0, -1),
                    (0.67, -0.35),
                    (1, 0.18),
                    (0.68, 0.55),
                    (0, 1),
                    (-0.68, 0.55),
                    (-1, 0.18),
                    (-0.67, -0.35),
                ]
            ]
        )
    faces = banded_loft(bm, rings, [EDGE] * 6)
    for i, face in enumerate(faces[:-2]):
        face.material_index = (EDGE, PALE, IRON, STEEL, STEEL, IRON, PALE, EDGE)[i % 8]
    return build_palette_mesh("Equip_AssassinDagger_" + side, bm, pal, 20)


def build(kit, mats):
    parts = fitted_limbs(
        mats,
        sleeve=INK,
        bracer=IRON,
        glove=COAL,
        trousers=INK,
        boot=HIDE,
        sole=COAL,
        trim=BRASS,
        arm_width=0.944,
        leg_width=0.919,
        bulk=0.94,
        cuffs=vambrace,
        greaves=greave,
    )
    parts.update(
        Hood=(hood(mats), "head"),
        Harness=(harness(mats), "torso"),
        Mantle=(gorget(mats), "chest"),
        Belt=(belt(mats), "pelvis"),
        Cape=(cape(mats), "cape"),
    )
    return {
        "parts": parts,
        "props": [
            Prop(knife(mats, "R"), "Socket_Hand_R", (-0.371, -0.052, 0.752), (4, -27, -39)),
            Prop(knife(mats, "L"), "Socket_Hand_L", (0.371, -0.052, 0.752), (6, 22, 58)),
        ],
    }


def animate(P):
    def guard(breath):
        return {
            "UpperArm_R": (-6 + 3 * breath, 3, -5),
            "Forearm_R": (16, -4, -1),
            "Hand_R": (-36, -4, -4),
            "UpperArm_L": (8 - 3 * breath, 5, 9),
            "Forearm_L": (26, 3, 4),
            "Hand_L": (-23, 7, 4),
            "Spine": (8 + 3 * breath, 0, 0),
            "Chest": (4, -8, 0),
            "Head": (-7, 9, 0),
        }

    rest = fitted_animations(P, ANIM_STYLE, guard)
    # The right blade cuts across, then the left answers.
    wind = {
        "Spine": (8, -20, 0),
        "Chest": (6, -16, 0),
        "UpperArm_R": (36, 12, -21),
        "Forearm_R": (40, 0, 0),
        "UpperArm_L": (15, 0, 15),
        "Forearm_L": (40, 0, 0),
    }
    right = {
        "Spine": (12, 24, 0),
        "Chest": (8, 20, 0),
        "UpperArm_R": (85, -10, 25),
        "Forearm_R": (10, 0, 0),
        "UpperArm_L": (12, -5, 17),
        "Forearm_L": (45, 0, 0),
        "Cape_01": (-10, 0, 0),
    }
    left = {
        "Spine": (12, -24, 0),
        "Chest": (8, -20, 0),
        "UpperArm_L": (85, 10, -25),
        "Forearm_L": (10, 0, 0),
        "UpperArm_R": (12, 5, -17),
        "Forearm_R": (45, 0, 0),
        "Cape_01": (-12, 0, 0),
    }
    P.keyframes(
        "Attack_DualSlash",
        [
            (1, *rest),
            (5, *planted_pose(wind, "ready")),
            (9, *planted_pose(right, "step")),
            (14, *planted_pose(left, "step")),
            (24, *rest),
        ],
    )
    # Coil low, lunge forward and scissor both blades across the target.
    coil = {
        "Spine": (25, 0, 0),
        "Chest": (12, 0, 0),
        "Head": (-20, 0, 0),
        "UpperArm_L": (-18, -7, 18),
        "Forearm_L": (30, 0, 0),
        "UpperArm_R": (-18, 7, -18),
        "Forearm_R": (30, 0, 0),
        **leg_pose((54.8, 5.5, -60.3, (-5.2, -9.6, -2.5)), (15.5, -5.5, -65, (-49.4, 6.1, -5.2))),
        "Cape_01": (-6, 0, 0),
    }
    strike = {
        "Spine": (30, 0, 0),
        "Chest": (10, 0, 0),
        "Head": (-22, 0, 0),
        "UpperArm_L": (80, -5, 3),
        "Forearm_L": (15, 0, 0),
        "UpperArm_R": (80, 5, -3),
        "Forearm_R": (15, 0, 0),
        **leg_pose((50.8, 5.4, -45.2, (6.1, -8.9, -4.7)), (-9.5, -5.7, -37.9, (-47.2, 5.4, -5.3))),
        "Cape_01": (-30, 0, 0),
        "Cape_02": (-15, 0, 0),
        "Cape_03": (-10, 0, 0),
    }
    gather = {
        **guard(0),
        "Spine": (17, 0, 0),
        "Chest": (8, -3, 0),
        "Head": (-14, 5, 0),
        "UpperArm_L": (-5, -2, 14),
        "UpperArm_R": (-11, 3, -13),
    }
    release = {
        **guard(0),
        "Spine": (17, 0, 0),
        "Chest": (9, -4, 0),
        "Head": (-14, 6, 0),
        "UpperArm_L": (34, -3, 12),
        "UpperArm_R": (31, 4, -16),
    }
    P.keyframes(
        "Shadowstep_Eviscerate",
        [
            (1, *rest),
            (4, *planted_pose(gather, "brace")),
            (8, coil, {"Pelvis": (0, -0.161, -0.034)}),
            (13, strike, {"Pelvis": (0, -0.133, 0.43)}),
            (22, strike, {"Pelvis": (0, -0.122, 0.46)}),
            (28, *planted_pose(release, "step")),
            (34, *rest),
        ],
    )
