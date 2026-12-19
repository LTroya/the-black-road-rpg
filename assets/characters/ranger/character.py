"""Forest warden with an antler crown, a mantle of cut leaves and a recurved yew bow."""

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
    add_tube,
    add_visor_eyes,
    add_wrap,
    archer_draw_pose,
    build_palette_mesh,
    cloth_panel,
    color_fade,
    fitted_animations,
    fitted_limbs,
    hero_palette,
    mirror_sides,
    planted_pose,
    raised_plate,
)
from mathutils import Vector

NAME = "ranger"
ANIM_STYLE = "archer"

VOID, SHADE, PINE, MOSS, LEAF, BUFF, LEATHER, UMBER, RED, BONE, BRONZE, GOLD, LIME, STRING = range(14)


def materials(kit):
    return hero_palette(
        "Warden",
        {
            VOID: (0.005, 0.011, 0.012),
            SHADE: (0.014, 0.05, 0.042),
            PINE: color_fade((0.008, 0.038, 0.027), (0.041, 0.211, 0.112), 0.51, 1.85),
            MOSS: (0.091, 0.246, 0.072),
            LEAF: (0.29, 0.46, 0.079),
            BUFF: (0.44, 0.208, 0.075),
            LEATHER: (0.175, 0.058, 0.026),
            UMBER: (0.05, 0.024, 0.021),
            RED: (0.667, 0.108, 0.027),
            BONE: (0.677, 0.514, 0.301),
        },
        {BRONZE: (0.335, 0.137, 0.039), GOLD: (0.796, 0.464, 0.137)},
        {LIME: ((0.64, 1, 0.135), 2.25), STRING: ((0.25, 0.68, 0.066), 0.75)},
    )


def hood(pal):
    bm = bmesh.new()
    add_hood(bm, PINE, MOSS, SHADE, VOID, width=0.177, peak=0.004, fold=0.016)
    # Two forked antlers, darker at the root and pale along the tines.
    for _, s in mirror_sides():
        add_tube(
            bm,
            [
                (s * 0.124, 0.015, 1.709),
                (s * 0.183, 0.025, 1.756),
                (s * 0.218, 0.033, 1.821),
                (s * 0.249, 0.063, 1.921),
                (s * 0.242, 0.123, 1.988),
            ],
            [0.038, 0.034, 0.026, 0.015, 0.002],
            [BRONZE, BUFF, BONE, BONE],
            8,
        )
        add_tube(
            bm,
            [(s * 0.219, 0.039, 1.833), (s * 0.291, 0.055, 1.86), (s * 0.336, 0.081, 1.929)],
            [0.021, 0.016, 0.001],
            BONE,
        )
        add_tube(
            bm,
            [(s * 0.181, 0.022, 1.748), (s * 0.256, 0.021, 1.77), (s * 0.301, 0.01, 1.799)],
            [0.023, 0.012, 0.002],
            [BUFF, BONE],
        )
        # Yellow-green edge follows the hood above each eye.
        add_facet(
            bm,
            [
                (s * 0.131, -0.102, 1.657, 0.003),
                (s * 0.128, -0.134, 1.726, 0.017),
                (s * 0.074, -0.174, 1.784, 0.015),
                (0.012, -0.227, 1.824, 0.002),
            ],
            (s * 0.8, 0, 0.6),
            (0, -1, 0.25),
            (LEAF, MOSS, GOLD),
        )
    add_visor_eyes(bm, LIME, y=-0.13, z=1.689, size=0.039, rise=0.006)
    add_wrap(
        bm,
        [
            (1.498, 0.118, 0.123, 0.021, 0),
            (1.58, 0.145, 0.157, 0.02, 0.015),
            (1.638, 0.12, 0.158, 0.013, -0.012),
            (1.662, 0.092, 0.143, 0.014, -0.004),
        ],
        [PINE, SHADE, PINE],
    )
    add_facet(
        bm,
        [(0.012, -0.222, 1.781, 0.002), (0.016, -0.225, 1.835, 0.026), (0.014, -0.151, 1.867, 0.002)],
        (1, 0, 0),
        (0, -1, 1),
        (GOLD, BRONZE, GOLD),
    )
    return build_palette_mesh("Mesh_StagHood", bm, pal, 31)


def mantle(pal):
    bm = bmesh.new()
    add_wrap(
        bm,
        [
            (1.304, 0.339, 0.163, 0.073, -0.008),
            (1.384, 0.326, 0.181, 0.039, 0),
            (1.471, 0.185, 0.155, 0.02, 0),
            (1.501, 0.144, 0.126, 0, 0),
        ],
        [SHADE, PINE, PINE],
    )
    # Layered sprays of leaf armor wrap around both shoulders.
    for _, s in mirror_sides():
        for row in range(2):
            for i in range(7):
                a = math.radians(-82 + i * 27 + row * 8)
                n = Vector((s * math.cos(a), math.sin(a), 0))
                u = (s * -math.sin(a), math.cos(a), 0)
                root = Vector((s * (0.224 - 0.057 * row), 0, 1.409 + row * 0.049))
                length = 0.204 + 0.014 * math.cos(i * 3.1) - 0.012 * row
                path = []
                for dist, down, w in [
                    (0.008, 0, 0.023),
                    (0.094, 0.024, 0.069),
                    (0.154, 0.071, 0.058),
                    (0.205, 0.153, 0.002),
                ]:
                    p = root + n * (dist * length / 0.205) + Vector((s * dist * 0.145, 0, -down))
                    path.append((*p, w))
                green = [MOSS, LEAF, MOSS, PINE, LEAF, MOSS, LEAF][(i + row * 3) % 7]
                add_facet(bm, path, u, (*n[:2], 1.3), (green, PINE if row == 0 else MOSS, LEAF), 0.027)
    add_wrap(
        bm,
        [
            (1.354, 0.182, 0.175, 0.095, 0.04),
            (1.405, 0.238, 0.21, 0.104, 0.025),
            (1.451, 0.214, 0.206, 0.079, 0.006),
            (1.47, 0.192, 0.19, 0.054, -0.02),
            (1.482, 0.222, 0.193, 0.036, -0.023),
            (1.535, 0.195, 0.164, 0.012, 0.021),
            (1.556, 0.153, 0.148, 0.03, 0.026),
        ],
        [SHADE, PINE, MOSS, SHADE, PINE, MOSS],
    )
    add_medallion(bm, (-0.122, -0.182, 1.392), 0.044, (BRONZE, GOLD, RED), 8)
    for i, s in enumerate([1, -1]):
        add_facet(
            bm,
            [
                (-0.126 + s * 0.004, -0.183, 1.393, 0.006),
                (-0.13 + s * 0.018, -0.195, 1.345, 0.018),
                (-0.14 + s * 0.037, -0.182, 1.26 + 0.049 * i, 0.002),
            ],
            (1, 0, 0),
            (0, -1, 0),
            (RED, LEATHER, BUFF),
        )
    return build_palette_mesh("Mesh_LeafMantle", bm, pal, 28)


def tunic(pal):
    bm = bmesh.new()
    add_profile(
        bm,
        [
            (0.849, 0.182, 0.126),
            (0.979, 0.163, 0.129),
            (1.09, 0.172, 0.133),
            (1.209, 0.21, 0.15),
            (1.298, 0.228, 0.164),
            (1.376, 0.217, 0.136),
            (1.477, 0.103, 0.082),
            (1.546, 0.084, 0.078),
        ],
        [UMBER, LEATHER, LEATHER, LEATHER, LEATHER, PINE, SHADE],
        16,
    )
    # The warm leather breastplate carries a raised seed pattern.
    for s in [-1, 1]:
        for j in range(3):
            z = 1.032 + 0.078 * j
            x = 0.121 + j * 0.016
            raised_plate(
                bm,
                [
                    (0, -0.157 - j * 0.01, z),
                    (0.036 * s, -0.145 - j * 0.01, z + 0.113),
                    (s * x, -0.093, z + 0.14),
                    (s * (x + 0.028), -0.066, z + 0.063),
                    (0.046 * s, -0.148 - j * 0.01, z + 0.017),
                ],
                (0, -0.01, 0),
                LEATHER,
                BUFF,
                0.088,
            )
            add_rivet(bm, (s * 0.124, -0.123, z + 0.059), 0.009, colors=(BRONZE, GOLD), sides=6)
    path = [
        (-0.214, -0.085, 1.401),
        (-0.115, -0.189, 1.294),
        (-0.022, -0.187, 1.173),
        (0.089, -0.15, 1.05),
        (0.147, -0.112, 0.971),
    ]
    add_facet(bm, [(*p, 0.041) for p in path], (0.78, 0, 0.61), (0, -1, 0), (UMBER, UMBER, BUFF))
    add_medallion(bm, (-0.019, -0.205, 1.182), 0.042, (LEATHER, GOLD, MOSS), 6)
    return build_palette_mesh("Mesh_LeatherTunic", bm, pal, 34)


def belt(pal):
    bm = bmesh.new()
    add_profile(
        bm,
        [
            (0.748, 0.207, 0.147),
            (0.863, 0.206, 0.145),
            (0.915, 0.193, 0.149),
            (0.929, 0.204, 0.161),
            (0.991, 0.202, 0.155),
            (1.002, 0.194, 0.145),
            (1.034, 0.175, 0.141),
        ],
        [PINE, MOSS, BRONZE, UMBER, BUFF, SHADE],
        16,
    )
    for s in [-1, 1]:
        for i in range(2):
            x = 0.12 + 0.043 * i
            add_facet(
                bm,
                [
                    (x * s, -0.133 + 0.043 * i, 0.952, 0.061),
                    (s * (x + 0.027), -0.159 + 0.052 * i, 0.826, 0.072),
                    (s * (x + 0.046), -0.124 + 0.06 * i, 0.67, 0.062),
                    (s * (x + 0.04), -0.105 + 0.054 * i, 0.555 + 0.095 * i, 0.003),
                ],
                (1, 0.38 * s, 0),
                (0, -1, 0.2),
                (MOSS, PINE, LEAF),
            )
    cloth_panel(
        bm,
        [
            (0.946, -0.159, 0.097, 0.004, 0.012),
            (0.82, -0.179, 0.112, 0.011, 0.015),
            (0.671, -0.2, 0.091, 0.014, 0.014),
            (0.541, -0.198, 0.07, 0.011, 0.014),
            (0.521, -0.198, 0.067, 0.011, 0.014),
        ],
        cols=9,
        fold_waves=1.3,
        hem_tatters=[0.092, 0.072, 0.056, 0.032, 0, 0.035, 0.04, 0.068, 0.107],
        tatter_prev_row=0.92,
        mat_idx=PINE,
        border_mat=MOSS,
        hem_mat=LEAF,
    )
    add_medallion(bm, (0, -0.177, 0.96), 0.052, (BRONZE, GOLD, LEAF))
    # Stitched belt case and two arrowhead studs.
    add_profile(
        bm,
        [(0.812, 0.059, 0.032), (0.834, 0.073, 0.055), (0.914, 0.074, 0.054), (0.959, 0.07, 0.045)],
        [UMBER, LEATHER, BUFF],
        8,
        (-0.186, -0.117),
    )
    add_facet(
        bm,
        [(-0.186, -0.177, 0.94, 0.057), (-0.186, -0.181, 0.897, 0.064), (-0.186, -0.18, 0.86, 0.006)],
        (1, 0, 0),
        (0, -1, 0),
        (BUFF, LEATHER, UMBER),
    )
    add_rivet(bm, (-0.186, -0.193, 0.888), 0.012, colors=(BRONZE, GOLD))
    return build_palette_mesh("Mesh_LeafSkirt", bm, pal)


def cloak(pal):
    bm = bmesh.new()
    cloth_panel(
        bm,
        [
            (1.452, 0.097, 0.218, 0.006, 0.072),
            (1.277, 0.171, 0.282, 0.016, 0.066),
            (1.083, 0.193, 0.294, 0.019, 0.064),
            (0.747, 0.244, 0.329, 0.03, 0.062),
            (0.601, 0.278, 0.357, 0.037, 0.053),
            (0.57, 0.276, 0.355, 0.037, 0.052),
        ],
        cols=17,
        hem_tatters=[
            0.105,
            0.052,
            -0.058,
            0.033,
            0.012,
            -0.099,
            -0.047,
            0.013,
            -0.112,
            -0.021,
            0.014,
            -0.081,
            -0.031,
            0.051,
            -0.009,
            0.044,
            0.12,
        ],
        mat_idx=PINE,
        border_mat=MOSS,
        hem_mat=LEAF,
        tatter_prev_row=0.94,
        fold_waves=2.72,
        x_skew=0.062,
    )
    return build_palette_mesh("Mesh_ForestCloak", bm, pal)


def quiver(pal):
    bm = bmesh.new()
    start = Vector((0.114, 0.27, 0.891))
    end = Vector((-0.227, 0.236, 1.486))
    axis = (end - start).normalized()
    add_tube(
        bm,
        [start.lerp(end, t) for t in [0, 0.046, 0.11, 0.66, 0.706, 0.921, 0.96, 1]],
        [0.052, 0.078, 0.079, 0.086, 0.09, 0.087, 0.094, 0.091],
        [GOLD, UMBER, LEATHER, BRONZE, LEATHER, GOLD, UMBER],
        12,
    )
    across = Vector((axis.z, 0, -axis.x)).normalized()
    # An embossed oak leaf, split leather wrapping and two brass ferrules.
    outward = axis.cross(across).normalized()
    for t in (0.109, 0.736):
        add_tube(
            bm,
            [start.lerp(end, t + dt) for dt in (-0.023, -0.01, 0.039, 0.052)],
            [0.094, 0.097, 0.097, 0.094],
            [GOLD, UMBER, GOLD],
            12,
        )

    def ridge(t, x=0):
        return start.lerp(end, t) + outward * (0.083 + t * 0.01) + across * x

    for s in (-1, 1):
        for t in (0.228, 0.354, 0.48):
            add_facet(
                bm,
                [(*ridge(t), 0.004), (*ridge(t + 0.063, s * 0.031), 0.016), (*ridge(t + 0.148, s * 0.061), 0.001)],
                across,
                outward,
                (LEAF, MOSS, GOLD),
                0.008,
            )
    add_facet(
        bm,
        [(*ridge(0.192), 0.006), (*ridge(0.524), 0.012), (*ridge(0.618), 0.03), (*ridge(0.71), 0.002)],
        across,
        outward,
        (GOLD, BUFF, GOLD),
        0.014,
    )
    for i in range(5):
        offset = (i - 2) * 0.028
        base = end + across * offset + Vector((0, 0.027 * (-1) ** i, 0))
        shaft = axis + across * offset * 1.25
        tip = base + shaft * (0.261 - 0.018 * (i % 3))
        add_tube(
            bm,
            [base - shaft * 0.046, tip - shaft * 0.11, tip - shaft * 0.009, tip],
            [0.008, 0.008, 0.007, 0.006],
            [BUFF, UMBER, GOLD],
            5,
        )
        for s in [-1, 1]:
            add_facet(
                bm,
                [
                    (*(tip - 0.133 * shaft), 0.002),
                    (*(tip - 0.071 * shaft + across * s * 0.012), 0.012),
                    (*(tip - 0.021 * shaft + across * s * 0.016), 0.013),
                    (*(tip - 0.029 * shaft), 0.002),
                ],
                across,
                (0, -1, 0),
                (RED, RED, BUFF),
                0.008,
            )
    return build_palette_mesh("Mesh_Quiver", bm, pal, 28)


def bracer(bm, side, s):
    add_facet(
        bm,
        [
            (s * 0.381, -0.102, 0.86, 0.007),
            (s * 0.364, -0.1, 0.926, 0.064),
            (s * 0.345, -0.095, 1.021, 0.072),
            (s * 0.329, -0.081, 1.082, 0.002),
        ],
        (1, 0, 0),
        (0, -1, 0),
        (PINE, SHADE, GOLD),
        0.023,
    )
    if side == "L":
        add_medallion(bm, (0.355, -0.126, 0.968), 0.027, (BRONZE, GOLD, LEAF), 6)


def greave(bm, side, s):
    for z in [0.207, 0.276, 0.396]:
        width = 0.078 if z < 0.25 else 0.086
        add_profile(bm, [(z, width, width + 0.008), (z + 0.021, width, width + 0.008)], BUFF, 10, (s * 0.165, 0.012))
    add_facet(
        bm,
        [
            (s * 0.175, -0.095, 0.172, 0.002),
            (s * 0.163, -0.093, 0.379, 0.047),
            (s * 0.156, -0.098, 0.481, 0.068),
            (s * 0.154, -0.091, 0.545, 0.002),
        ],
        (1, 0, 0),
        (0, -1, 0),
        (LEATHER, UMBER, BRONZE),
    )
    add_rivet(bm, (s * 0.16, -0.114, 0.455), 0.015, colors=(BRONZE, GOLD))


def bow(pal):
    # Cant the bow in the hand so the string passes inside the bracer at full draw.
    bm = bmesh.new()
    for sign in (-1, 1):
        curve = [
            (0, 0.006, 0.029),
            (0.076, 0, 0.033),
            (0.112, -0.01, 0.044),
            (0.156, -0.035, 0.037),
            (0.239, -0.057, 0.033),
            (0.363, -0.023, 0.031),
            (0.513, 0.082, 0.025),
            (0.625, 0.163, 0.021),
            (0.705, 0.169, 0.016),
            (0.767, 0.102, 0.003),
        ]
        path = [(0, sign * y, z) for y, z, _ in curve]
        add_tube(bm, path, [r for _, _, r in curve], [UMBER, GOLD, BRONZE, LEATHER, BUFF, BUFF, LEATHER, GOLD, BONE], 9)
        add_tube(bm, [(0.008, sign * y, z - 0.76 * r) for y, z, r in curve[2:9]], 0.008, GOLD, 6)
        for a in [-1, 1]:
            add_facet(
                bm,
                [
                    (a * 0.022, sign * 0.081, -0.019, 0.004),
                    (a * 0.033, sign * 0.165, -0.068, 0.044),
                    (a * 0.018, sign * 0.25, -0.078, 0.039),
                    (a * 0.008, sign * 0.379, -0.055, 0.002),
                ],
                (0, 0, 1),
                (a, 0, -0.4),
                (LEAF, PINE, GOLD),
                0.015,
            )
        add_jewel(bm, (0, sign * 0.694, 0.164), (0.022, 0.022, 0.027), LIME)
    add_tube(bm, [(0, -0.694, 0.164), (0, 0.694, 0.164)], 0.0045, STRING, 5)
    return build_palette_mesh("Equip_WardenBow", bm, pal, 32)


def build(kit, mats):
    parts = fitted_limbs(
        mats,
        sleeve=PINE,
        bracer=LEATHER,
        glove=UMBER,
        trousers=SHADE,
        boot=LEATHER,
        sole=UMBER,
        trim=BRONZE,
        bulk=0.94,
        cuffs=bracer,
        greaves=greave,
    )
    parts.update(
        Hood=(hood(mats), "head"),
        Mantle=(mantle(mats), "chest"),
        Tunic=(tunic(mats), "torso"),
        Belt=(belt(mats), "pelvis"),
        Cloak=(cloak(mats), "cape"),
        Quiver=(quiver(mats), "chest"),
    )
    return {"parts": parts, "props": [Prop(bow(mats), "Socket_Hand_L", (0.398, -0.046, 0.758), (0, -49, 0))]}


def _aim_up(pose, degrees):
    """Tilts a draw pose so the arrow leaves upward (volleys)."""
    rots, locs = dict(pose[0]), dict(pose[1])
    for bone in ("UpperArm_L", "UpperArm_R"):
        rx, ry, rz = rots[bone]
        rots[bone] = (rx + degrees, ry, rz)
    # Pull the string hand away from the rising bow arm after release.
    rx, ry, rz = rots["UpperArm_R"]
    rots["UpperArm_R"] = (rx - 14, ry + 21, rz)
    sx, sy, sz = rots["Spine"]
    rots["Spine"] = (sx - degrees * 0.35, sy, sz)
    hx, hy, hz = rots["Head"]
    rots["Head"] = (hx - degrees * 0.4, hy, hz)
    return rots, locs


def animate(P):
    def guard(breath):
        return {
            "UpperArm_L": (34 - breath, -18, 5),
            "Forearm_L": (27, -20, -4),
            "Hand_L": (24, -14, -6),
            "UpperArm_R": (-9 + breath, 5, -2),
            "Forearm_R": (21, -4, 4),
        }

    rest = fitted_animations(P, ANIM_STYLE, guard)

    def draw(amount, release=0, lean=0, elevation=0, stance="lean"):
        pose = archer_draw_pose(amount, release, lean)
        if elevation:
            pose = _aim_up(pose, elevation)
        return planted_pose(pose[0], stance)

    P.keyframes(
        "Piercing_Arrow",
        [
            (1, *rest),
            (8, *draw(1, lean=6)),
            (11, *draw(1, 0.5, 8)),
            (14, *draw(0.95, 1, 10)),
            (24, *draw(0.85, 1, 6)),
            (34, *rest),
        ],
    )
    # Indicate the quarry while keeping the bow out of the way.
    point = {
        **guard(0),
        "Spine": (4, -10, 0),
        "Chest": (2, -8, 0),
        "Head": (-6, 16, 0),
        "UpperArm_R": (84, 0, -4),
        "Forearm_R": (4, 0, 0),
        "Hand_R": (-10, 0, 0),
    }
    P.keyframes("Hunters_Mark", [(1, *rest), (8, *planted_pose(point)), (20, *planted_pose(point)), (30, *rest)])
    P.keyframes(
        "Snare_Volley",
        [
            (1, *rest),
            (8, *draw(1, elevation=38)),
            (11, *draw(1, 0.5, elevation=40)),
            (14, *draw(0.95, 1, elevation=40)),
            (24, *draw(0.85, 1, elevation=30)),
            (34, *rest),
        ],
    )
    # Heartseeker holds a lower stance for the full one-second wind-up.
    P.keyframes(
        "Heartseeker",
        [
            (1, *rest),
            (10, *draw(0.7, lean=4)),
            (26, *draw(1, lean=10, stance="brace")),
            (30, *draw(1, 0.5, 12, stance="brace")),
            (34, *draw(0.95, 1, 12, stance="brace")),
            (48, *rest),
        ],
    )
