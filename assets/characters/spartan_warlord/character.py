"""Spartan Warrior. The cutout, Tripo source and cleaned bind mesh share the same stance."""

import math
from functools import partial
from pathlib import Path

from mathutils import Vector

from brkit import BOUNCE, STEP, ModelPose, body_rotation as rotation, read_motion, sample_targets, smooth_rotations

REFS = Path(__file__).parent / "refs"

NAME = "spartan_warlord"
RENDER_PREFIX = "spartan"
RIG_NAME = "Rig_SpartanWarlord"
# Clearance while using an action over a running stride. Grip heights and
# distances are relative to the bottom of the spine, in bind metres.
RUN_UNDER_ACTIONS = {
    "grips": {
        "L": {"height": .242, "width": .54, "depth": .72, "fade": .12},
        "R": {"height": -.09, "width": .23, "depth": .68, "fade": .23},
    },
    "trail_degrees": {"Crest_01": 12., "Crest_02": 16.},
    "cape_lift_degrees": 8.,
}
# One contact per basic. Only the backswing and recovery can overlap the
# next attack. A returning blade never adds a second damage cue.
IMPACT_SECONDS = {"Attack_Thrust": 10 / 30, "Attack_Rising": 9 / 30, "Attack_Slash": 9 / 30,
                  "Shield_Bash": 12 / 30, "Phalanx_Strike": 16 / 30,
                  "War_Cry": 11 / 30, "Aegis_Wall": 13 / 30}
LOCOMOTION_AFTER_SECONDS = {"Attack_Thrust": 13 / 30, "Attack_Rising": 15 / 30, "Attack_Slash": 13 / 30}
BLADE_TRAILS = {
    "Attack_Thrust": dict(socket="Socket_Hand_R", start=7 / 30, end=12 / 30, color="ffc676", lifetime=.085),
    "Attack_Rising": dict(socket="Socket_Hand_R", charge=2 / 30, start=6 / 30, end=12.5 / 30,
                          color="ffda8c", lifetime=.125),
    "Attack_Slash": dict(socket="Socket_Hand_R", charge=4 / 30, start=6 / 30, end=12 / 30, color="ffbc69", lifetime=.145),
    "Phalanx_Strike": dict(socket="Socket_Hand_R", charge=4 / 30, start=11 / 30, end=21 / 30, color="ff882e"),
}

# Absolute Blender bind positions in metres. The stance is asymmetric, including
# the shield forearm and the forward foot. Keep the kit's joint names and parents.
GRIP = (-.481, .055, .788)
SHIELD_CENTER = (.286, -.264, .948)
ANKLE = {"R": (-.365, .032, .116), "L": (.363, .091, .116)}
RIG = {
    "Pelvis": ((0, -.024, .875), (0, -.024, 1.005), "Root", False, True),
    "Spine": ((0, -.024, 1.005), (0, -.024, 1.185), "Pelvis", True, True),
    "Chest": ((0, -.024, 1.185), (0, -.024, 1.445), "Spine", True, True),
    "Neck": ((0, -.024, 1.445), (0, .01, 1.505), "Chest", True, True),
    "Head": ((0, .01, 1.505), (0, .01, 1.748), "Neck", True, True),
    "Crest_01": ((0, .174, 1.874), (-.038, .445, 1.695), "Head", False, True),
    "Crest_02": ((-.038, .445, 1.695), (-.05, .486, 1.296), "Crest_01", True, True),
    "Socket_Head": ((0, .01, 1.713), (0, -.14, 1.713), "Head", False, False),
    "Socket_Back": ((0, .196, 1.315), (0, .33, 1.315), "Chest", False, False),
    "Cape_01": ((0, .205, 1.152), (0, .213, .857), "Chest", False, True),
    "Cape_02": ((0, .213, .857), (-.062, .227, .518), "Cape_01", True, True),
    "Cape_03": ((-.062, .227, .518), (-.175, .306, .166), "Cape_02", True, True),
    "Clavicle_R": ((-.044, -.02, 1.377), (-.246, .032, 1.334), "Chest", False, False),
    "UpperArm_R": ((-.246, .032, 1.334), (-.393, .066, 1.104), "Clavicle_R", True, True),
    "Forearm_R": ((-.393, .066, 1.104), (-.476, .079, .87), "UpperArm_R", True, True),
    "Hand_R": ((-.476, .079, .87), (-.488, .064, .742), "Forearm_R", True, True),
    "Socket_Hand_R": (GRIP, (-.456, -.105, .695), "Hand_R", False, False),
    "Clavicle_L": ((.044, -.02, 1.377), (.254, .023, 1.331), "Chest", False, False),
    "UpperArm_L": ((.254, .023, 1.331), (.363, -.068, 1.118), "Clavicle_L", True, True),
    "Forearm_L": ((.363, -.068, 1.118), (.277, -.206, .937), "UpperArm_L", True, True),
    "Hand_L": ((.277, -.206, .937), (.194, -.248, .869), "Forearm_L", True, True),
    "Socket_Hand_L": (SHIELD_CENTER, (.343, -.399, .948), "Forearm_L", False, False),
    "Thigh_R": ((-.125, -.027, .868), (-.231, -.055, .515), "Pelvis", False, True),
    "Shin_R": ((-.231, -.055, .515), ANKLE["R"], "Thigh_R", True, True),
    "Foot_R": (ANKLE["R"], (-.459, -.158, .043), "Shin_R", True, False),
    "Thigh_L": ((.125, -.011, .868), (.235, -.023, .515), "Pelvis", False, True),
    "Shin_L": ((.235, -.023, .515), ANKLE["L"], "Thigh_L", True, True),
    "Foot_L": (ANKLE["L"], (.466, -.099, .043), "Shin_L", True, False),
}


def fade(a, b, z):
    u = min(1., max(0., (z - a) / (b - a)))
    return u * u * (3 - 2 * u)


def between(a, b, t):
    return {a: 1 - t, b: t}


def body_weights(point):
    x, y, z = point
    if z < .946:
        # The leather strips lift over the corresponding thigh while the belt stays firm.
        free = fade(.938, .634, z)
        left = fade(-.147, .147, x)
        return {"Pelvis": 1 - free, "Thigh_L": free * left, "Thigh_R": free * (1 - left)}
    if z < 1.068:
        return between("Pelvis", "Spine", fade(.95, 1.068, z))
    # Let the folds ride up with each shoulder. Keep the cuirass and the
    # centre of the cape fixed to the chest, including the neck of the clasp.
    if z > 1.19:
        side = "L" if x > 0 else "R"
        shoulder = .64 * fade(.135, .323, abs(x)) * fade(1.19, 1.324, z)
        neck = .42 * fade(1.46, 1.542, z) * fade(.177, .084, abs(x))
        return {"Chest": 1 - shoulder - neck, "Clavicle_" + side: shoulder, "Neck": neck}
    chest = fade(1.068, 1.19, z)
    return between("Spine", "Chest", max(chest, fade(.09, .127, y)))


def cloak_weights(point):
    z = point.z
    if z > .975:
        return between("Chest", "Cape_01", fade(1.091, .975, z))
    if z > .664:
        return between("Cape_01", "Cape_02", fade(.975, .664, z))
    return between("Cape_02", "Cape_03", fade(.664, .359, z))


def head_weights(point):
    # Only the horsehair behind the brass comb flexes.
    tail = fade(.205, .392, point.y)
    tip = fade(1.836, 1.493, point.z)
    return {"Head": 1 - tail, "Crest_01": tail * (1 - tip), "Crest_02": tail * tip}


def arm_weights(point, side):
    x, y, z = point
    if z > 1.25:
        return between("UpperArm_" + side, "Clavicle_" + side, .75 * fade(1.25, 1.4, z))
    if side == "L":
        # The straps and the bracer rotate with the shield socket.
        if z < .997:
            return between("Hand_L", "Forearm_L", fade(.87, .986, z))
        return between("Forearm_L", "UpperArm_L", fade(1.07, 1.196, z + .55 * (y + .052)))
    if z < .99:
        return between("Hand_R", "Forearm_R", fade(.852, .895, z - .18 * (y - .03)))
    return between("Forearm_R", "UpperArm_R", fade(1.037, 1.17, z + .36 * (x + .393)))


def leg_weights(point, side):
    x, y, z = point
    if z < .275:
        return between("Foot_" + side, "Shin_" + side, fade(.084, .159, z + .18 * (y - ANKLE[side][1])))
    # Keep the top of the pointed greave solid when the knee folds.
    return between("Shin_" + side, "Thigh_" + side, fade(.463, .586, z + .13 * (y + .036)))


def materials(kit):
    # The bind file carries one painted material shared by all nine meshes.
    return {}


def fit_armour(kit, refs, **extras):
    roles = {"Body": body_weights, "Head": head_weights, "Cape": cloak_weights, **extras}
    for side in ("R", "L"):
        for limb, weights in (("Arm_", arm_weights), ("Leg_", leg_weights)):
            roles[limb + side] = partial(weights, side=side)
    return kit.fitted_outfit(refs / "spartan_bind.glb", RIG, roles,
                             {"Sword": "Socket_Hand_R", "Shield": "Socket_Hand_L"})


def build(kit, mats):
    return fit_armour(kit, REFS)


STUDIO = {
    "playback_action": "Idle",
    "world_color": (.046, .051, .063),
    "world_strength": .87,
    "views": [
        ("front", (0, -4.1, 1.14), (0, 0, 1.03), 58., None),
        ("hero_34", (-2.44, -3.88, 1.18), (0, 0, 1.025), 67., None),
        ("back", (.76, 4.52, 1.38), (0, 0, 1.035), 64., None),
        ("iso_44", (-1.45, -2.93, 4.08), (0, 0, .9), 71., None),
    ]
}


# Per-pose controls. Positions are in metres in model space. A planted foot
# stays in world space as the hip turns, and the sword pivots inside the fist.
FEET = (*ANKLE["R"], 0, 0, *ANKLE["L"], 0, 0)
GUARD = (
    (0, 0, -.052),                      # pelvis offset
    (-2, -8, 7, 0, 0, 3),              # hip yaw, chest yaw, lean, bank, look yaw / pitch
    (-.502, -.125, .845, -19, 4, -3),  # grip, edge elevation, yaw, bank
    (.48, -.68, -.72, -7, -6, 8),      # elbow direction, forearm yaw, pitch, roll
    (4, 6, 4, 0),                      # absolute cape slopes and lateral sway
    FEET,
)


# Motion reference extracted from the nine Higgsfield Meshy actions. The
# channels are retimed offsets from guard (mm, degrees). Leave the generated
# limb lengths, root travel and weapon weights out of the playable skeleton.
def pose(P, m, root, body, sword, shield, cloth, feet=FEET, *, sweep=False):
    p = ModelPose(P, (root[0] + m.shift * .001, root[1], root[2] + m.lift * .001))
    hip, yaw, lean, bank, look, nod = body
    hip += m.hip_yaw
    yaw += m.chest_yaw
    lean += m.chest_pitch
    bank += m.chest_roll
    look += m.look
    nod += m.nod
    p.rotations["Pelvis"] = rotation(hip, m.hip_pitch, m.hip_roll)
    p.rotations["Spine"] = rotation(.53 * yaw + .47 * hip, .58 * lean + .42 * m.hip_pitch,
                                    .6 * bank + .4 * m.hip_roll)
    chest = p.rotations["Chest"] = rotation(yaw, lean, bank)
    p.rotations["Neck"] = rotation(.43 * yaw + .57 * look, .52 * lean + .48 * nod, .6 * bank)
    p.rotations["Head"] = rotation(look, nod, .32 * bank + m.tilt)

    # A reach leads with the collarbone. Protract the sword shoulder on a
    # forward cut and lift the shield shoulder independently under its load.
    raised = fade(1.05, 1.72, sword[2])
    forward = fade(.17, .75, root[1] - sword[1])
    brace = fade(-.6, -.98, shield[1])
    p.rotations["Clavicle_R"] = chest @ rotation(m.right_forward + 14 * forward,
                                                 0, m.right_up + 16 * raised + 4 * forward)
    p.rotations["Clavicle_L"] = chest @ rotation(-m.left_forward - 10 * brace,
                                                 0, -m.left_up - 6 * brace - 6 * fade(-.6, .2, shield[2]))

    for i, side in enumerate(("R", "L")):
        x, y, z, toe, tilt = feet[i*5:i*5+5]
        boot = rotation(0, tilt, 0) @ rotation(toe)
        z = max(z, -min(boot[2].dot(point) for point in P.soles[side]))
        p.reach("Thigh_" + side, "Shin_" + side, (x, y, z), (math.sin(math.radians(toe)) + .32 * (2*i-1), -1, 0))
        p.rotations["Foot_" + side] = boot

    # The source blade points down 30 degrees and inward 9 degrees. Construct
    # the desired cutting edge first, then solve back to the wrist and elbow.
    x, y, z, elevation, direction, bank = sword
    hand = rotation(direction, -elevation, bank) @ rotation(0, -30.4) @ rotation(-8.6)
    wrist = Vector((x, y, z)) + hand @ (Vector(RIG["Hand_R"][0]) - Vector(GRIP))
    # Lead an overhead cut with the elbow. Swing it back as a shield push
    # draws the grip behind the hip, keeping the pole clear of the wrist axis.
    overhead = fade(1.0, 1.75, z)
    trailing = fade(-.12, .27, y - root[1]) * (1 - overhead)
    pole = (-1, .55 - 1.55 * overhead + 1.15 * trailing, -.82)
    # Carry the elbow and biceps around with the chest on the cross-body
    # follow-through. A fixed pole makes the upper arm flip at full turn.
    if sweep:
        turn = rotation(yaw * fade(0, 50, yaw))
        pole = turn @ Vector(pole)
    p.reach("UpperArm_R", "Forearm_R", wrist, pole, softness=.077)
    if sweep:
        upper = p.bones["UpperArm_R"]
        rest = upper.tail_local - upper.head_local
        solved = p.rotations["UpperArm_R"] @ rest
        p.rotations["UpperArm_R"] = (turn @ rest).rotation_difference(solved).to_matrix() @ turn
    # Transport the arm and hand frames onto the solved forearm axis, then
    # share pronation between them. A world-space aim can flip the cuff as
    # the blade passes overhead, almost opposite the downward bind direction.
    bone = p.bones["Forearm_R"]
    rest = bone.tail_local - bone.head_local
    axis = (p.head("Hand_R") - p.head("Forearm_R")).normalized()

    def align(basis):
        return (basis @ rest).rotation_difference(axis) @ basis.to_quaternion()

    p.rotations["Forearm_R"] = align(p.rotations["UpperArm_R"]).slerp(align(hand), .62).to_matrix()
    p.rotations["Hand_R"] = hand

    p.aim("UpperArm_L", shield[:3])
    p.rotations["Forearm_L"] = rotation(*shield[3:])
    top, middle, hem, sway = cloth
    for index, (pitch, delay) in enumerate(((top, .66), (middle, .32), (hem, .12)), 1):
        p.rotations[f"Cape_{index:02}"] = rotation(yaw * delay, pitch, sway * (1.15 - delay))
    return p


def idle(frame):
    # Two breaths to one transfer of weight. The eyes turn before the torso,
    # then the wrist settles and the hem catches up.
    phase = frame * math.tau / 156
    drift = math.sin(phase)
    settle = .5 * (1 - math.cos(phase))
    breath = .5 * (1 - math.cos(2 * phase))
    wrist = .5 * (1 - math.cos(2 * phase - .52)) - .066
    glance = fade(39, 61, frame) * fade(97, 81, frame)
    return (
        (.023 * drift, -.016 * settle, -.052 - .012 * settle),
        (-2 + 2.7 * drift, -8 + 4 * drift - 2 * settle, 7 + 1.5 * settle, -1.9 * drift,
         9 * glance - 3.6 * settle, 3 + 1.6 * settle),
        (-.502 + .022 * drift, -.125 - .068 * wrist - .058 * settle,
         .845 + .046 * wrist + .028 * settle, -19 + 5 * wrist + 7 * settle, 4 - 4 * drift, -3 - 5 * settle),
        (.48 + .08 * drift, -.68 - .12 * breath, -.72 + .05 * settle,
         -7 - 3 * drift, -6 + 2 * wrist, 8 + 3 * breath),
        (4 + 3 * breath, 6 + 6 * wrist, 4 + 8 * wrist - 2.5 * drift, 4 * drift - 3 * wrist), FEET,
    )


def run(frame):
    i = frame % len(STEP)
    phase = math.tau * i / len(STEP)
    swing = math.cos(phase + .26)
    trail = math.cos(phase - .42)
    load = math.cos(2 * phase - 1.36)
    feet = ()
    for sign, step in ((-1, i), (1, (i + 9) % 18)):
        y, z, pitch = STEP[step]
        arc = math.sin(math.pi * max(0, step - 3) / 15) ** 2
        # The shield side carries more weight and has a lower heel recovery.
        feet += (sign * (.14 + (.028 + .009 * sign) * arc), y + .019 * sign * arc,
                 z - .024 * sign * arc, -sign * (23 - 7 * arc), pitch - sign * 4 * arc)
    return (
        (-.033 * math.cos(phase - .46), .009 * load, BOUNCE[i % 9] + .005 * trail),
        (0, -7, 18, 0, 0, 6),
        (-.473 - .072 * swing, -.286 + .263 * swing, .997 - .117 * trail - .045 * load,
         1 - 19 * trail, -12 - 15 * swing, -12 - 7 * load),
        (.78 + .09 * trail, -.69 - .4 * trail, -.58 + .14 * swing,
         11 - 16 * trail, -7 + 4 * load, 8 + 6 * trail),
        (37 + 5 * load, 55 + 7 * math.cos(2 * phase - 2.35),
         67 + 10 * math.cos(2 * phase - 3.5), 9 * math.sin(phase - 1.1)), feet,
    )


def follow_crest(poses, looping, running):
    # Retain a short history of the rear of the helmet. A turn pulls the
    # base first, then the tip. Wrap history through the stride boundary.
    points = [p.head("Crest_02") / p.poser.scale for p in poses]
    end = len(poses) - 1
    for t, p in enumerate(poses):
        head = p.rotations["Head"]
        for bone, delay, wind in (("Crest_01", 2, 7), ("Crest_02", 4, 19)):
            past = (t - delay) % end if looping else max(0, t - delay)
            lag = head.transposed() @ (points[past] - points[t])
            weight = 1 if looping else fade(end, end - delay, t)
            yaw = -13 * math.tanh(5 * lag.x) * weight
            lift = 13 * math.tanh(5 * lag.z + 2.8 * lag.y) * weight
            p.rotations[bone] = head @ rotation(yaw, lift + (wind if running else 0))


def bake(P, name, length, controls, period=None):
    def record():
        poses = [pose(P, P.motion[name](t % period if period else t), *controls(t), sweep=name == "Attack_Rising")
                 for t in range(length + 1)]
        if not period:
            smooth_rotations(poses, ("Spine", "Chest", "Neck", "Head", "Clavicle_R", "Clavicle_L",
                                     "UpperArm_R", "Forearm_R", "Hand_R", "UpperArm_L", "Forearm_L"),
                             passes=2)
        follow_crest(poses, bool(period), name == "Run")
        for t, p in enumerate(poses):
            p.key(t)
    P.push_action(name, 0, length, record)


def motion(P, name, keys):
    def controls(t):
        root, body, sword, shield, cloth, feet = sample_targets(keys, t)
        # Let the cloth roll away from the shoulders rather than coming to
        # a stop with the hands. Taper the delay to close on the guard pose.
        delay = fade(keys[-1][0], keys[-1][0] - 5, t)
        middle = sample_targets(keys, t - .8 * delay)[4]
        hem = sample_targets(keys, t - 1.6 * delay)[4]
        return root, body, sword, shield, (cloth[0], middle[1], hem[2], middle[3]), feet
    bake(P, name, keys[-1][0], controls)


def basic_attacks(P):
    # The first recovery feeds the low sweep. The second leaves the blade
    # out to the side for the overhead finish. Continue breathing in those
    # guards at a slower cadence, then settle back to idle if no hit follows.
    low = ((-.052, -.071, -.171), (-14, -37, 28, -7, -3, 14), (-.658, .023, .764, -40, -55, -43),
           (.29, -.96, -.28, -12, -6, 20), (19, 27, 35, -11), FEET)
    open_side = ((-.052, .013, -.068), (-12, -29, 4, -8, -4, 3), (-.763, -.022, 1.208, 9, -65, -35),
                 (.28, -.87, -.46, -19, -6, 17), (15, 25, 33, 7), FEET)

    # Step out behind the rim. Keep the elbow high on the draw, drive the
    # point in off a diagonal cut, then pull it out low past the forward knee.
    drive = (-.341, -.045, .183, 10, 29, .205, -.686, .116, -18, 0)
    motion(P, "Attack_Thrust", [
        (0, GUARD),
        (3, ((-.078, .031, -.128), (-18, -41, 9, -4, -5, 7), (-.764, .022, 1.127, 46, -66, -23),
             (.32, -.94, -.22, -14, -10, 22), (6, 10, 9, -9), FEET)),
        (5, ((-.103, .06, -.108), (-25, -60, 5, -9, -11, 6), (-.79, .275, 1.487, 55, -136, -38),
             (.28, -.94, -.15, -23, -11, 25), (13, 20, 22, -17),
             (-.365, .032, .116, 0, 0, .294, -.117, .213, -12, -6))),
        (7, ((-.071, -.074, -.114), (-11, -49, 8, -10, -8, 6), (-.817, .283, 1.406, 27, -139, -46),
             (.34, -.97, -.16, -19, -9, 21), (22, 31, 37, -20),
             (-.365, .032, .116, 0, 0, .239, -.496, .231, -17, -8))),
        (8, ((-.031, -.26, -.127), (5, -19, 16, -9, -3, 5), (-.876, -.48, 1.277, 6, -92, -54),
             (.66, -.80, -.33, 1, -6, 15), (32, 41, 44, -14),
             (-.354, -.018, .162, 5, 18, .205, -.686, .116, -18, 0))),
        (9, ((.015, -.432, -.139), (19, 23, 25, 1, 2, 6), (-.186, -1.304, 1.194, -2, -10, -48),
             (.94, -.15, -.52, 32, -3, 1), (45, 57, 61, -1), drive)),
        (10, ((.039, -.467, -.143), (25, 49, 32, 7, 5, 8), (.083, -1.42, 1.115, 4, 19, -40),
              (.85, .39, -.53, 51, -6, -13), (52, 67, 76, 13), drive)),
        (12, ((.069, -.477, -.167), (27, 56, 32, 10, 7, 10), (.047, -1.334, 1.059, 4, -5, -34),
              (.67, .61, -.53, 63, -8, -18), (39, 63, 82, 23), drive)),
        (16, ((.062, -.46, -.16), (25, 47, 27, 9, 5, 12), (.016, -1.154, 1.055, -5, 2, -32),
              (.81, .39, -.54, 52, -5, -15), (24, 42, 64, 18), drive)),
        (21, ((.017, -.287, -.174), (6, 10, 24, 1, 2, 12), (-.355, -.923, .853, -21, 14, -23),
              (.84, -.22, -.43, 23, -3, 5), (16, 25, 36, -1),
              (-.35, -.005, .148, 6, 14, .205, -.686, .116, -18, 0))),
        (26, ((-.028, -.161, -.189), (-5, -16, 28, -4, -1, 14), (-.618, -.51, .748, -38, -12, -29),
              (.53, -.66, -.37, 3, -6, 13), (15, 21, 28, -6),
              (-.365, .032, .116, 0, 0, .286, -.37, .213, -10, 8))),
        (32, ((-.049, -.083, -.183), (-12, -33, 30, -7, -3, 16), (-.683, -.056, .738, -45, -46, -38),
              (.32, -.93, -.27, -11, -8, 20), (17, 24, 31, -9), FEET)),
        (42, low),
        (51, GUARD),
    ])

    # Wind low outside the right boot. Accelerate through the centre, let
    # the point rise over the retreating shield, then fold the elbow.
    # Keep the planted boot down while the shoulder unwinds. The hilt
    # passes close to the ribs so the return never reaches the target.
    sweep = (-.357, -.09, .2, 15, 36, .223, -.659, .116, -6, 0)
    pivot = (-.392, -.149, .216, 36, 42, .223, -.659, .116, -6, 0)
    motion(P, "Attack_Rising", [
        (0, low),
        (3, ((-.113, .048, -.202), (-23, -57, 25, -12, -10, 16), (-.763, .285, .694, -21, -103, -48),
             (.19, -.96, -.31, -21, -7, 22), (26, 42, 56, -16), FEET)),
        (5, ((-.11, -.012, -.238), (-21, -63, 32, -14, -11, 16), (-.806, .253, .72, -11, -124, -46),
             (.23, -.91, -.32, -26, -6, 20), (41, 57, 74, -24),
             (-.365, .032, .116, 0, 0, .286, -.161, .24, -4, -8))),
        (7, ((-.042, -.219, -.242), (3, -34, 34, -12, -4, 12), (-.965, -.383, .61, -20, -91, -60),
             (.75, -.72, -.43, 7, -2, 11), (50, 72, 84, -18),
             (-.347, -.024, .166, 5, 20, .224, -.588, .145, -6, -4))),
        (8, ((.019, -.394, -.208), (19, 9, 31, -4, 2, 9), (-.554, -1.128, .826, -17, -55, -78),
             (.92, -.08, -.53, 34, -5, -2), (55, 76, 83, 0), sweep)),
        (9, ((.057, -.486, -.144), (30, 47, 27, 4, 10, 5), (-.028, -1.56, 1.15, 4, 4, -87),
             (.76, .47, -.57, 56, -10, -17), (50, 74, 84, 16), sweep)),
        (10, ((.096, -.47, -.115), (39, 69, 19, 12, 22, 1), (.419, -1.286, 1.522, 23, 49, -80),
              (.59, .76, -.53, 78, -11, -24), (49, 67, 79, 25), sweep)),
        (12, ((.118, -.424, -.095), (52, 98, 13, 10, 39, -5), (.829, -.524, 1.722, 23, 119, -60),
              (.05, .87, -.55, 113, -15, -32), (40, 56, 74, 34), pivot)),
        (14, ((.101, -.372, -.105), (48, 92, 10, 6, 32, -3), (.618, -.282, 1.534, 13, 147, -54),
              (.09, .83, -.58, 106, -15, -31), (32, 45, 65, 32), pivot)),
        (17, ((.053, -.306, -.128), (32, 61, 8, 3, 18, 1), (.431, -.745, 1.265, -2, 90, -58),
              (.65, .49, -.44, 65, -10, -13), (25, 38, 53, 21),
              (-.348, -.037, .161, 14, 20, .223, -.659, .116, -6, 0))),
        (21, ((-.009, -.194, -.12), (12, 31, 8, -2, 7, 5), (.017, -.796, 1.15, -8, 44, -62),
              (.91, .1, -.32, 34, -9, -3), (20, 31, 42, 9),
              (-.365, .032, .116, 0, 0, .247, -.525, .184, -6, 6))),
        (26, ((-.039, -.074, -.092), (-1, 1, 6, -5, 2, 6), (-.444, -.57, 1.141, -1, 1, -48),
              (.87, -.5, -.24, 16, -9, 11), (18, 28, 39, -3),
              (-.365, .032, .116, 0, 0, .302, -.209, .209, -4, 7))),
        (31, ((-.056, -.008, -.072), (-9, -17, 5, -6, -1, 4), (-.718, -.226, 1.182, 7, -36, -39),
              (.47, -.76, -.32, -5, -8, 14), (17, 26, 36, 2), FEET)),
        (36, ((-.061, .012, -.064), (-13, -27, 4, -8, -4, 3), (-.773, -.041, 1.221, 11, -61, -37),
              (.29, -.86, -.44, -18, -7, 17), (16, 26, 35, 8), FEET)),
        (42, open_side),
        (51, GUARD),
    ])

    # Carry the recoil into a high step. The head finds the target first,
    # the sword trails the elbow, then the knees absorb the downward cut.
    step = (-.321, -.08, .213, 15, 38, .202, -.747, .116, -19, 0)
    motion(P, "Attack_Slash", [
        (0, open_side),
        (3, ((-.103, .055, -.139), (-19, -51, 4, -10, -8, 5), (-.757, .244, 1.289, 36, -118, -31),
             (.24, -.96, -.16, -23, -8, 23), (13, 21, 28, -14), FEET)),
        (5, ((-.09, -.033, -.04), (-18, -48, -10, -9, -7, -4), (-.639, .162, 1.758, 131, 1, 14),
             (.14, -1, -.17, -24, -6, 28), (23, 31, 36, -18),
             (-.365, .032, .116, 0, 0, .297, -.192, .292, -10, -6))),
        (6, ((-.059, -.148, -.008), (-9, -39, -12, -9, -6, -1), (-.539, .09, 1.935, 153, 9, 24),
             (.27, -.92, -.19, -16, -5, 22), (31, 44, 51, -15),
             (-.355, .017, .148, 4, 13, .231, -.445, .334, -15, -13))),
        (7, ((-.008, -.321, -.038), (4, -18, 1, -6, -2, 3), (-.446, -.308, 1.965, 129, 9, 16),
             (.61, -.8, -.24, 3, -5, 11), (40, 58, 67, -8),
             (-.337, -.03, .181, 10, 26, .207, -.702, .204, -19, -11))),
        (8, ((.027, -.465, -.097), (15, 11, 17, 0, 3, 8), (-.246, -1.091, 1.674, 58, -1, 2),
             (.91, -.31, -.52, 26, -4, 3), (50, 72, 82, 2), step)),
        (9, ((.052, -.535, -.166), (22, 39, 32, 10, 6, 16), (-.043, -1.517, 1.126, -2, 7, -6),
             (.87, .28, -.62, 47, -5, -11), (59, 79, 88, 13), step)),
        (11, ((.078, -.55, -.257), (28, 60, 46, 17, 11, 23), (.228, -1.143, .654, -45, 42, -16),
              (.66, .64, -.61, 68, -11, -16), (54, 77, 87, 26), step)),
        (14, ((.077, -.529, -.228), (26, 57, 38, 15, 8, 20), (.326, -1.027, .695, -51, 62, -16),
              (.76, .53, -.62, 62, -11, -14), (34, 52, 74, 21), step)),
        (17, ((.048, -.389, -.136), (18, 37, 18, 8, 6, 12), (.018, -.914, .902, -18, 49, -18),
              (.81, .24, -.49, 38, -9, -4), (23, 34, 49, 13),
              (-.345, -.03, .166, 7, 20, .202, -.747, .116, -19, 0))),
        (20, ((-.047, -.098, -.081), (-2, 4, 6, 0, 2, 5), (-.364, -.629, 1.057, -7, 36, -22),
              (.87, -.28, -.39, 16, -8, 6), (21, 36, 46, 3),
              (-.365, .032, .116, 0, 0, .273, -.352, .24, -11, 6))),
        (24, ((-.02, .005, -.058), (-8, -14, 3, -3, -2, 2), (-.544, -.215, .95, -8, 8, -9),
              (.56, -.76, -.63, -6, -6, 13), (10, 19, 25, -5), FEET)),
        (29, GUARD),
    ])


def animate(P):
    P.anim_bones.extend(("Clavicle_R", "Clavicle_L", "Neck", "Crest_01", "Crest_02"))
    P.motion = read_motion(REFS / "motion.csv")
    # Use the actual toe and heel when the boot rolls onto its edge.
    P.soles = {}
    for side, ankle in ANKLE.items():
        leg = next(obj for obj in P.arm.children if obj.name == "Leg_" + side)
        P.soles[side] = [v.co / P.scale - Vector(ankle) for v in leg.data.vertices
                         if v.co.z < ankle[2] * P.scale]

    bake(P, "Idle", 156, idle, period=78)
    bake(P, "Run", 18, run, period=18)

    basic_attacks(P)

    motion(P, "Hit", [
        (0, GUARD),
        (3, ((-.039, .067, -.077), (-8, -19, -13, -9, -7, -14),
             (-.531, -.089, .964, 2, -8, -4), (.19, -.76, -.42, -17, -16, 12), (16, 25, 22, 1), FEET)),
        (6, ((-.02, .04, -.09), (-5, -13, -5, -4, 1, 5),
             (-.56, -.067, .859, -11, 2, -9), (.27, -.63, -.39, -11, -14, 21), (17, 24, 18, 1), FEET)),
        (13, GUARD),
    ])

    # Q. Draw the shield back, turn the left shoulder toward the target,
    # then push straight through with the forearm. Recover behind the rim.
    brace = (-.334, .08, .148, 2, 9, .252, -.239, .116, -9, 0)
    motion(P, "Shield_Bash", [
        (0, GUARD),
        (5, ((-.048, .048, -.081), (10, 21, 7, -5, 0, -3), (-.57, -.238, .954, 4, -19, -25),
             (.88, -.48, -.59, 28, -11, 1), (11, 13, 9, 4), FEET)),
        (8, ((-.012, -.019, -.088), (7, 11, 10, -2, -2, -1), (-.608, -.227, .932, 3, -32, -23),
             (.70, -.78, -.5, 10, -14, 9), (18, 17, 15, 2), (-.365, .032, .116, 0, 0, .324, -.054, .202, -5, 1))),
        (12, ((.043, -.244, -.1), (-19, -41, 23, 3, -8, 8), (-.515, .038, .883, -30, -62, 3),
              (.07, -1, -.09, -24, -7, 20), (36, 39, 32, -8), brace)),
        (15, ((.054, -.263, -.109), (-22, -44, 24, 5, -7, 10), (-.488, .087, .862, -33, -71, 8),
              (-.07, -1, .11, -25, -4, 17), (37, 43, 48, -11), brace)),
        (19, ((.029, -.175, -.118), (-17, -32, 15, 3, -3, 6), (-.447, .031, .873, -21, -37, 1),
              (.08, -.94, -.32, -21, -8, 22), (25, 31, 40, -7), brace)),
        (24, ((.001, -.046, -.064), (-6, -14, 8, 1, 0, 3), (-.462, -.084, .864, -12, -8, -3),
              (.28, -.63, -.59, -13, -7, 17), (13, 16, 21, -4), (-.365, .032, .116, 0, 0, .318, -.056, .187, -3, -4))),
        (30, GUARD),
    ])

    # W. Compress behind the rim and draw the entire sword behind the body.
    # The hips unwind while the edge still trails. Plant before the sweep,
    # let the shield swing out as a counterweight, then settle in a low guard.
    cleave = (-.294, -.136, .228, 20, 46, .242, -.832, .116, -21, 0)
    motion(P, "Phalanx_Strike", [
        (0, GUARD),
        (4, ((-.052, -.04, -.115), (-12, -24, 16, -4, -3, 11), (-.616, -.131, 1.007, 13, -42, -35),
             (.28, -.96, -.22, -14, -6, 17), (11, 15, 13, -5), FEET)),
        (8, ((-.116, .078, -.185), (-24, -54, 12, -5, -6, 12), (-.689, .238, 1.294, 22, -122, -39),
             (.16, -1, .01, -26, -5, 29), (18, 24, 22, -13), FEET)),
        (11, ((-.123, .044, -.223), (-21, -63, 19, -5, -7, 14), (-.674, .321, 1.356, 17, -137, -50),
              (.09, -1, .03, -29, -6, 32), (21, 34, 39, -19),
              (-.365, .032, .116, 0, 0, .305, -.056, .229, -9, -7))),
        (13, ((-.069, -.19, -.155), (0, -45, 18, 0, -1, 9), (-.795, .006, 1.356, 12, -115, -63),
              (.31, -.98, -.24, -18, -7, 18), (39, 48, 43, -20),
              (-.358, .021, .145, 5, 9, .247, -.51, .308, -19, -12))),
        (15, ((.021, -.54, -.143), (21, 11, 28, 6, 6, 11), (-.425, -1.289, 1.233, 9, -50, -86),
              (.96, -.12, -.5, 24, -3, 4), (53, 71, 74, -6), cleave)),
        (16, ((.065, -.626, -.164), (28, 48, 31, 12, 10, 12), (.012, -1.627, 1.121, -2, 0, -89),
              (.8, .51, -.46, 57, -5, -14), (61, 73, 81, 11), cleave)),
        (18, ((.103, -.604, -.222), (32, 79, 30, 19, 16, 16), (.582, -1.152, .976, -11, 79, -72),
              (.46, .83, -.43, 82, -9, -21), (56, 71, 84, 31), cleave)),
        (21, ((.117, -.531, -.235), (32, 83, 27, 18, 17, 13), (.659, -.916, .891, -17, 96, -51),
              (.47, .86, -.38, 86, -12, -22), (43, 57, 69, 35), cleave)),
        (24, ((.09, -.477, -.19), (23, 63, 23, 12, 12, 9), (.376, -1.042, .847, -18, 74, -53),
              (.75, .56, -.50, 62, -10, -13), (27, 41, 56, 23), cleave)),
        (28, ((-.012, -.223, -.146), (6, 9, 19, 5, 3, 8), (-.295, -.793, .87, -8, 32, -37),
              (.86, -.31, -.54, 25, -5, 2), (16, 25, 31, 6),
              (-.35, .004, .143, 6, 9, .257, -.471, .214, -16, 11))),
        (32, ((-.041, -.021, -.08), (-8, -23, 10, -2, -3, 4), (-.525, -.231, 1.041, -4, 16, -12),
              (.36, -.87, -.44, -14, -10, 18), (6, 13, 18, -7), FEET)),
        (37, GUARD),
    ])

    # E. Gather the weapons close, rise through the hips and open both arms.
    motion(P, "War_Cry", [
        (0, GUARD),
        (7, ((-.02, -.032, -.116), (0, 4, 20, -3, 0, 23), (-.298, -.545, .966, 52, 32, -2),
             (.62, -.66, -.58, -10, -9, 25), (20, 21, 15, 0), FEET)),
        (11, ((.003, .012, -.014), (0, -8, -9, 4, -9, -22), (-.575, -.207, 1.427, 68, -35, 9),
              (.86, -.14, -.03, 17, -13, 18), (16, 20, 31, 2), FEET)),
        (16, ((.003, .018, -.004), (2, -11, -13, 5, -5, -29), (-.618, -.118, 1.765, 62, -39, 16),
              (1, -.14, .31, 28, -9, 22), (8, 9, 21, 3), FEET)),
        (22, ((.006, .012, -.017), (1, -6, -9, 4, 7, -22), (-.635, -.153, 1.681, 63, -42, 13),
              (1, -.18, .18, 23, -6, 19), (5, 7, 11, -2), FEET)),
        (29, ((0, -.012, -.066), (-3, -2, 7, -2, 5, 6), (-.607, -.198, 1.091, 12, -26, -6),
              (.74, -.37, -.53, 12, -5, 11), (11, 8, 6, -1), FEET)),
        (39, GUARD),
    ])

    # R. Brace low and set the center of the shield in front of the chest.
    motion(P, "Aegis_Wall", [
        (0, GUARD),
        (7, ((.046, 0, -.117), (-9, -16, 16, 6, -7, 14), (-.478, -.013, .766, -15, -21, 3),
             (.88, -.36, -.75, 12, -1, 4), (16, 19, 13, -1), FEET)),
        (13, ((.006, -.057, -.081), (-18, -39, 12, -5, -7, 3), (-.427, .026, .954, 11, -43, -4),
              (-.29, -.91, .14, -22, -15, 33), (24, 31, 25, -9), FEET)),
        (17, ((.008, -.08, -.125), (-17, -36, 19, -3, -7, 9), (-.41, .026, .927, 8, -31, -1),
              (-.29, -1, -.06, -23, -9, 24), (23, 30, 33, -6), FEET)),
        (25, ((.008, -.077, -.111), (-17, -35, 16, -3, -7, 5), (-.412, .014, .964, 13, -29, -3),
              (-.28, -1, -.04, -23, -9, 25), (19, 24, 29, -4), FEET)),
        (36, GUARD),
    ])

    # Settle on one knee. Leave the shield upright and lower the point of the blade.
    kneel = (-.289, .369, .216, 17, 78, .259, -.312, .116, -11, 0)
    fallen = ((-.071, .039, -.42), (-7, -12, 39, -9, -11, 66), (-.432, -.464, .368, -32, -21, 5),
              (.83, -.89, -.71, 32, 0, -18), (25, 38, 50, 0), kneel)
    motion(P, "Death", [
        (0, GUARD),
        (5, ((-.022, .074, -.085), (8, 16, -12, -7, 11, -20), (-.651, -.113, 1.139, 13, -11, -4),
             (.88, -.44, -.46, 21, -18, 6), (15, 24, 22, 2), FEET)),
        (13, ((-.048, .05, -.243), (-2, 3, 4, -5, -3, 12), (-.535, -.09, .731, -32, -13, 4),
              (.88, -.78, -.32, 35, -14, -15), (27, 39, 46, 4), (-.331, .237, .189, 11, 34, .293, -.146, .205, -7, 0))),
        (21, ((-.066, .044, -.42), (-8, -16, 17, -9, -10, 31), (-.484, -.252, .432, -25, -24, 6),
              (.86, -.79, -.57, 32, 0, -16), (34, 54, 63, 2), kneel)),
        (25, ((-.071, .043, -.406), (-8, -16, 22, -8, -12, 42), (-.461, -.296, .494, -27, -23, 4),
              (.86, -.82, -.64, 32, 0, -17), (35, 48, 60, 1), kneel)),
        (40, fallen),
        (48, fallen),
    ])
