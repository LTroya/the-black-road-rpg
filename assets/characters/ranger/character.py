"""Trail Trapper. The bow, two limbs, cord and arrow form a single draw mechanism."""

import math
from pathlib import Path

from mathutils import Matrix, Vector

from brkit import (HeroMotion, body_rotation, cloak_chain, ease, fitted_limbs, fitted_rig,
                   fitted_torso, mix_bones, running_stride, smooth_rotations)

NAME = "ranger"
RIG_NAME = "Rig_TrailTrapper"
REFS = Path(__file__).parent / "refs"
BOW = Vector((.343, -.341, 1.123))
HAND = Vector((-.251, -.038, .763))
BRACE = Vector((-.03, .18, .072))
RIG = fitted_rig(
    spine=[(0, 0, .896), (0, -.009, 1.047), (0, -.008, 1.213), (0, .009, 1.419),
           (0, .017, 1.51), (0, .014, 1.716)],
    arms={
        "R": [(-.174, .025, 1.347), (-.199, .046, 1.06), (-.238, -.019, .837), HAND],
        "L": [(.174, .025, 1.347), (.237, -.009, 1.112), (.404, -.24, 1.114), BOW],
    },
    legs={
        "R": [(-.093, 0, .884), (-.149, -.024, .48), (-.23, .016, .1), (-.29, -.136, .034)],
        "L": [(.093, 0, .884), (.121, -.031, .481), (.152, .039, .1), (.244, -.116, .035)],
    },
    cape=[(0, .153, 1.242), (-.04, .221, .944), (-.118, .263, .605), (-.27, .332, .236)],
    back=(0, .183, 1.269),
)
LIMBS = (("Bow_Top", 1), ("Bow_Bottom", -1))
for bone, sign in LIMBS:
    pivot = BOW + Vector((0, 0, .082 * sign))
    end = BOW + Vector((0, .171, .722 * sign))
    RIG[bone] = (pivot, end, "Hand_L", False, False)
RIG["Nock"] = (BOW + BRACE, BOW + BRACE + Vector((0, -.09, 0)), "Hand_L", False, False)
RIG["Arrow"] = (HAND, HAND + Vector((0, -.776, 0)), "Hand_R", False, False)
STUDIO = {"playback_action": "Idle", "world_color": (.044, .053, .064), "world_strength": .86}
RUN_UNDER_ACTIONS = {"cape_lift_degrees": 5.}
IMPACT_SECONDS = {"Attack_Cast": 12/30, "Attack_Slash": 8/30, "Piercing_Arrow": 15/30,
                  "Hunters_Mark": 12/30, "Snare_Volley": 17/30, "Heartseeker": 30/30}
LOCOMOTION_AFTER_SECONDS = {"Attack_Cast": 16/30, "Attack_Slash": 12/30}
# The base of the upper limb lies at the height of the arrow rest.
PROJECTILE = {"socket": "Bow_Top", "color": "ffbd52", "mesh": "Arrow"}


def materials(kit):
    return {}


def bow_weights(point):
    h = point.z - BOW.z
    return mix_bones("Hand_L", "Bow_Top" if h > 0 else "Bow_Bottom", ease(.072, .319, abs(h)))


def cord_weights(point):
    h = point.z - BOW.z
    return {"Nock" if abs(h) < .28 else ("Bow_Top" if h > 0 else "Bow_Bottom"): 1.}


def outfit(kit, path):
    roles = fitted_limbs(RIG)
    roles.update(Head="bone:Head", Body=fitted_torso(RIG, skirt=.78),
                 Cape=cloak_chain(1.13, .956, .705, .379), Bow=bow_weights,
                 String=cord_weights, Arrow="bone:Arrow")
    outfit = kit.fitted_outfit(path / "bind.glb", RIG, roles, {})
    # Give the shaft and fletching enough width to survive the overhead
    # camera. Keep the nock and point on the original draw axis.
    arrow = outfit["parts"]["Arrow"][0]
    arrow.data.transform(Matrix.Translation(HAND) @ Matrix.Diagonal((1.6, 1., 1.6, 1.))
                         @ Matrix.Translation(-HAND))
    return outfit


def build(kit, mats):
    return outfit(kit, REFS)


# For each bow limb, rotate its end back until the half string reaches the
# archer's fingertips at its original length. Solve in the bow hand's frame.
def flex(bone, sign, nock):
    pivot, end = RIG[bone][:2]
    length = (end - BOW - BRACE).length
    low, high = -.12, .88
    for _ in range(13):
        mid = (low + high) * .5
        delta = Matrix.Rotation(-sign * mid, 3, "X")
        if (pivot - BOW + delta @ (end - pivot) - nock).length > length:
            low = mid
        else:
            high = mid
    return Matrix.Rotation(-sign * (low + high) * .5, 3, "X")


class Archery(HeroMotion):
    def arms(self, p, m, right, left):
        bow = body_rotation(*left[3:])
        self.reach(p, m, "L", left[:3], bow, pole=(1, .42, -.75), softness=.042)
        x, y, z, yaw, elevation, engage, pull, show = right
        pivot = p.head("Socket_Hand_L") / self.poser.scale
        target = pivot + bow @ Vector((-.055, pull, .082))
        anchor = ease(.265, .6, pull)
        target.x = min(target.x, .049 - .258 * anchor)
        target.y = min(target.y, -.228 + .012 * anchor)
        target.z = min(target.z, 1.42 + .083 * anchor)
        lift = max(engage, ease(1.03, 1.529, z))
        hand = body_rotation(25 * lift, -73 * lift, 14 * lift)
        self.reach(p, m, "R", Vector((x, y, z)).lerp(target, engage), hand,
                   pole=(-1.64, .81 + .19 * lift, -.83 + .55 * lift), softness=.027)
        p.draw = (engage, body_rotation(yaw, -elevation), show)

    def secondary(self, poses, clip, looping):
        # Solve after filtering the arm motion. The draw point always meets
        # the fingertips, even in the few frames between nocking and release.
        if clip in IMPACT_SECONDS:
            release = round(IMPACT_SECONDS[clip] * 30)
            smooth_rotations(poses[release:], ("UpperArm_R", "Forearm_R"), passes=3)
        for p in poses:
            weight, low, visible = p.draw
            grip = p.head("Socket_Hand_L")
            fingers = p.head("Socket_Hand_R")
            bow = p.rotations["Hand_L"]
            relative = bow.transposed() @ (fingers - grip) / self.poser.scale
            nock = BRACE.lerp(relative, weight)
            for bone, sign in LIMBS:
                p.rotations[bone] = bow @ flex(bone, sign, nock)
            p.targets["Nock"] = grip + bow @ nock * self.poser.scale
            shelf = grip + bow @ Vector((-.055, -.01, .082)) * self.poser.scale
            aim = Vector((0, -1, 0)).rotation_difference((shelf - fingers).normalized())
            p.rotations["Arrow"] = low.to_quaternion().slerp(aim, weight).to_matrix()
            p.sizes["Arrow"] = max(.0001, visible)


# The arrow control carries free-hand position and direction, engagement with
# the cord, draw distance and visibility. Each shot releases on its own cue.
FEET = (-.226, .171, .099, 5, 0, .196, -.134, .099, -25, 0)
LOOSE = (-.293, -.19, .827, 19, -48, 0, .178, 1)
STAVE = (.423, -.41, 1.081, 32, -4, -13)
READY = ((0, 0, -.039), (-9, -11, 5, -1, 3, 1), LOOSE, STAVE, (4, 8, 5, 2), FEET)
NOCK = ((-.017, -.053, -.092), (-18, -33, 13, -5, -1, 12),
        (-.063, -.313, 1.21, 0, 0, 1, .215, 1), (.068, -.632, 1.22, 20, -6, -9),
        (17, 29, 24, 5), FEET)


def idle(t):
    a = math.tau * t / 108
    weight = math.sin(a)
    breath = .5 * (1 - math.cos(a * 2))
    glance = ease(16, 39, t) * ease(79, 56, t)
    return (
        (.022 * weight, -.012 * breath, -.039 - .014 * breath),
        (-9 + 3 * weight, -11 + 3 * weight, 5 + 2 * breath, -1 - 1.5 * weight, 3 + 12 * glance, 1 + 3 * breath),
        (-.293 + .022 * weight, -.19 - .041 * breath, .827 + .028 * breath, 19 + 5 * weight, -48 + 6 * breath, 0, .178, 1),
        (.423 + .033 * weight, -.41 - .027 * breath, 1.081 + .042 * breath, 32 + 5 * weight, -4 - 5 * breath, -13 + 5 * weight),
        (4 + 3 * breath, 8 + 5 * breath, 5 + 7 * math.sin(2 * a), 2 + 6 * weight), FEET,
    )


def run(t):
    a, root, feet = running_stride(t, width=.101, toe=17., lift=.87)
    arc, lag = math.cos(a + .28), math.cos(a - .42)
    return (
        root, (0, -9, 18, 0, 0, 5),
        (-.365 - .068 * arc, -.214 + .235 * arc, .959 - .118 * lag, -9 - 18 * lag, -25 - 9 * arc, 0, .178, 1),
        (.404 - .033 * arc, -.461 - .15 * arc, 1.146 + .076 * lag, 36, 9 - 11 * lag, -19 - 7 * arc),
        (22 + 4 * lag, 37 + 7 * arc, 52 + 9 * lag, 8 * arc), feet,
    )


def shoot(rig, name, cue, end, lift=0., cant=6., pull=.706):
    # Rise through the release. The elbow continues past the jaw while the
    # bow hand stays on target. The arrow disappears as the projectile takes over.
    deep = name == "Heartseeker"
    rest = ((-.02, -.074, -.092), (-32, -69, 9, -7, -4, 4),
            (-.13, -.117, 1.475, 0, 0, 1, pull - .117, 1), (-.052, -.827, 1.376 + lift, 11, -63 * lift, cant + 4),
            (15, 28, 41, -8), FEET)
    anchor = ((-.022, -.065, -.041), (-36, -79, 5, -4, -4, 3 - 58 * lift),
              (-.106, -.114, 1.535, 0, 0, 1, pull, 1), (-.056, -.894, 1.452 + lift, 7, -60 * lift, cant),
              (10, 19, 33, -7), FEET)
    release = ((-.019, -.067, -.036), (-36, -80, 3, -4, -3, 2 - 57 * lift),
               (-.132, -.054, 1.576, -3, 3, 0, .178, 0), (-.055, -.899, 1.461 + lift, 7, -58 * lift, cant - 2),
               (9, 16, 24, -7), FEET)
    after = ((-.011, -.039, -.046), (-29, -72, 3, -9, 1, 1 - 51 * lift),
             (-.196, .166, 1.565, 0, 1, 0, .178, 0), (-.03, -.834, 1.419 + lift, 13, 4 - 51 * lift, cant - 6),
             (6, 18, 26, -4), FEET)
    lower = ((.006, -.026, -.061), (-16, -39, 11, -6, 3, 5),
             (-.395, -.063, 1.074, -19, -28, 0, .178, 0), (.292, -.641, 1.251, 29, 2, -6),
             (12, 21, 26, 0), FEET)
    keys = [
        (0, READY), (min(7, cue // 2), NOCK), (cue - (12 if deep else 4), rest),
        (cue - (7 if deep else 2), anchor), (cue - 1, anchor), (cue, release),
        (cue + 3, after),
    ]
    if name == "Attack_Cast":
        # Reach back for the next arrow. Bring it into view beside the hip
        # while lowering the bow, so another shot can start straight away.
        keys.append((cue + 6, ((0, -.03, -.063), (-24, -56, 8, -6, 3, 4),
                              (-.42, .078, 1.197, -28, -45, 0, .178, 0),
                              (.119, -.756, 1.342, 22, 3, -6), (9, 17, 25, 0), FEET)))
        lower = (*lower[:2], (-.429, -.105, .966, -14, -37, 0, .178, 1), *lower[3:])
    rig.action(name, keys + [(end - 5, lower), (end, READY)])


def animate(P):
    rig = Archery(P, REFS / "motion.csv", extra=("Bow_Top", "Bow_Bottom", "Nock", "Arrow"))
    rig.bake("Idle", 108, idle, period=108)
    rig.bake("Run", 18, run, period=18)
    shoot(rig, "Attack_Cast", 12, 26)
    shoot(rig, "Piercing_Arrow", 15, 32, cant=19., pull=.746)
    shoot(rig, "Snare_Volley", 17, 35, lift=.242, cant=-7., pull=.662)
    shoot(rig, "Heartseeker", 30, 46, cant=2., pull=.774)
    # A close-range sweep with the grip and a deliberate sighting gesture.
    rig.action("Attack_Slash", [
        (0, READY),
        (4, ((.034, .016, -.113), (12, 19, 13, 5, 8, 6), LOOSE, (.638, -.187, 1.253, 33, -12, -7), (14, 21, 29, 8), FEET)),
        (8, ((-.026, -.171, -.131), (-19, -58, 20, -4, -1, 9),
             (-.433, .035, .94, -34, -31, 0, .178, 1), (.035, -.926, 1.194, 13, -8, 12), (21, 32, 43, -13), FEET)),
        (13, NOCK), (22, READY),
    ])
    rig.action("Hunters_Mark", [
        (0, READY), (5, NOCK),
        (12, ((-.023, -.067, -.045), (-24, -59, 4, 2, -12, 3),
              (-.151, -.347, 1.342, -7, 7, 1, .457, 1), (.017, -.795, 1.332, 10, -2, 11), (14, 21, 31, 9), FEET)),
        (18, ((-.029, -.069, -.052), (-24, -64, 8, 4, 6, 8),
              (-.134, -.334, 1.292, 0, 0, 1, .491, 1), (.037, -.807, 1.271, 14, 5, 12), (11, 24, 35, -4), FEET)),
        (23, NOCK), (29, READY),
    ])
    rig.action("Hit", [
        (0, READY),
        (4, ((.059, .062, -.092), (10, 24, -14, 9, 18, -12),
             (-.37, -.066, 1.087, -23, -28, 0, .178, 1), (.553, -.138, 1.276, 36, -7, -9), (1, 24, 27, 13), FEET)),
        (9, ((-.024, -.07, -.147), (-18, -27, 23, -7, -8, 17), LOOSE,
             (.327, -.459, .943, 21, -8, -11), (27, 32, 41, -9), FEET)), (15, READY),
    ])
    kneel = (-.236, .389, .181, 17, 74, .236, -.326, .101, -24, 0)
    down = ((-.039, .047, -.421), (-2, -14, 48, 8, -11, 63),
            (-.355, -.391, .291, -24, -13, 0, .178, 0), (.325, -.512, .342, 12, 79, -10), (35, 60, 71, -6), kneel)
    rig.action("Death", [
        (0, READY),
        (6, ((-.045, .068, -.076), (12, 20, -18, 5, 1, -27),
             (-.406, -.005, 1.167, -49, -21, 0, .178, 1), (.582, -.301, 1.281, 36, -6, -17), (6, 22, 29, 9), FEET)),
        (13, ((.032, .014, -.215), (-3, -13, 12, -5, -6, 8),
              (-.402, -.067, .762, -49, -41, 0, .178, 0), (.532, -.314, .936, 27, 22, -16), (21, 35, 49, -8), FEET)),
        (22, ((-.024, .014, -.428), (-8, -20, 26, -5, -17, 37),
              (-.371, -.265, .431, -19, -26, 0, .178, 0), (.427, -.409, .652, 26, 45, -13), (47, 63, 75, -8), kneel)),
        (27, ((-.023, .054, -.403), (-4, -15, 19, -1, -9, 21),
              (-.431, -.304, .48, -28, -26, 0, .178, 0), (.446, -.371, .637, 19, 56, -11), (35, 53, 78, 6), kneel)),
        (43, down), (52, down),
    ])
