"""Blight Keeper. A broad stance, heavy thorn staff and a living bloom above the left palm."""

import math
from pathlib import Path

from mathutils import Vector

from brkit import (CasterMotion, body_rotation, caster_limbs, cloak_chain, drape_rig, ease,
                   fitted_rig, mix_bones, robe_weights)

NAME = "warlock"
RIG_NAME = "Rig_BlightKeeper"
REFS = Path(__file__).parent / "refs"
RIG = fitted_rig(
    spine=[(0, .008, .842), (0, .014, 1.009), (0, .027, 1.165), (0, .024, 1.385),
           (0, -.024, 1.455), (0, -.067, 1.705)],
    arms={
        "R": [(-.283, .023, 1.326), (-.425, .005, 1.086), (-.502, -.21, 1.15), (-.554, -.301, 1.161)],
        "L": [(.272, .02, 1.344), (.38, -.038, 1.083), (.427, -.301, 1.226), (.439, -.372, 1.302)],
    },
    legs={
        "R": [(-.151, -.034, .841), (-.245, -.063, .437), (-.287, -.036, .116), (-.393, -.219, .034)],
        "L": [(.146, -.034, .841), (.193, -.063, .437), (.248, -.031, .116), (.356, -.221, .034)],
    },
    cape=[(0, .251, 1.327), (0, .31, 1.205), (0, .325, 1.034), (0, .352, .898)],
    back=(0, .273, 1.256),
)
drape_rig(RIG, palm="L", hover=.301, width=.256)
STUDIO = {"playback_action": "Idle", "world_color": (.035, .049, .055), "world_strength": .94}
RUN_UNDER_ACTIONS = {"cape_lift_degrees": 5.}
IMPACT_SECONDS = {"Attack_Cast": 12/30, "Attack_Slash": 14/30, "Withering_Hex": 14/30,
                  "Blight_Bloom": 14/30, "Dark_Mending": 17/30, "Reap": 27/30}
LOCOMOTION_AFTER_SECONDS = {"Attack_Cast": 17/30, "Attack_Slash": 18/30}
PROJECTILE = {"socket": "Wisp", "color": "dd63f0"}


def materials(kit):
    return {}


def beard(point):
    return mix_bones("Chest", "Head", ease(1.256, 1.433, point.z))


def outfit(kit, path):
    roles = caster_limbs(RIG, hanging={"R": 1.039, "L": 1.044})
    roles.update(Head="bone:Head", Beard=beard, Body=robe_weights(RIG, .215), Bloom="bone:Wisp",
                 Cape=cloak_chain(1.358, 1.214, 1.054, .907))
    return kit.fitted_outfit(path / "bind.glb", RIG, roles, {"Staff": "Socket_Hand_R"})


def build(kit, mats):
    return outfit(kit, REFS)


class Thorn(CasterMotion):
    knee_spread = .175

    def secondary(self, poses, clip, looping):
        super().secondary(poses, clip, looping)
        # Tighten the petals while drawing power. The bloom opens sharply on
        # release, settles as the hand retracts and wilts during the death pose.
        cue = IMPACT_SECONDS.get(clip, 0) * 30
        for i, p in enumerate(poses):
            phase = math.tau * i / (len(poses) - 1)
            extent = .94 + .06 * math.cos(phase * 2)
            fan = 0.
            if cue:
                gather = ease(0, cue - 3, i) * ease(cue + 1, cue - 3, i)
                fan = ease(cue - 3, cue, i) * ease(cue + 7, cue, i)
                extent += -.31 * gather + (.24 if clip == "Blight_Bloom" else .086) * fan
            elif clip == "Death":
                extent *= ease(52, 17, i)
            elif clip in ("Run", "Hit"):
                extent -= .17 * (1. if looping else ease(0, 4, i) * ease(17, 10, i))
            p.sizes["Wisp"] = max(.0001, extent)
            p.targets["Wisp"] += Vector((.024, -.061, .064)) * self.poser.scale
            p.rotations["Wisp"] = body_rotation(18 * math.sin(phase), 11 * math.sin(2 * phase),
                                                 12 * math.sin(phase) + fan * 16)


FEET = (-.292, .049, .116, 6, 0, .267, -.123, .116, -8, 0)
READY = ((0, 0, -.038), (-8, -10, 6, 2, 3, 0), (.593, -.377, 1.214, 7, -2, -4),
         (.478, -.462, 1.296, 6, 4, 1), (8, 16, 24, 3), FEET)
CURL = ((-.052, .039, -.137), (14, 21, 10, -5, 9, 18), (.592, -.527, 1.204, 18, -3, 4),
        (.369, -.476, 1.138, 18, 3, 9), (17, 28, 34, -4), FEET)
HEX = ((.074, -.123, -.14), (-16, -39, 22, 6, -6, 9), (.712, -.059, 1.155, -17, -9, -22),
       (.149, -.936, 1.273, 24, 72, -8), (26, 35, 41, 9), FEET)
OPEN = ((.041, -.054, -.049), (-12, -16, 0, 6, 1, -12), (.649, -.263, 1.37, 3, -3, -11),
        (.583, -.387, 1.569, 6, 7, -12), (9, 24, 36, 6), FEET)
SMASH = ((-.036, -.127, -.194), (17, 24, 27, -5, 2, 19), (.504, -.817, 1.059, 46, -9, 8),
         (.587, -.35, 1.068, 6, 39, 9), (31, 47, 52, -4), FEET)


def animate(P):
    rig = Thorn(P, REFS / "motion.csv", RIG, staff="R")
    rig.bake("Idle", 108, lambda t: rig.breathe(t, 108, READY, 1.14, 19), period=108)
    rig.bake("Run", 18, lambda t: rig.running(t, width=.148, toe=12, lift=.582, stride=.812, lean=23,
             staff=(.626, -.361, 1.208, 29, -2, -4), hand=(.543, -.428, 1.216, 9, 21, -3)), period=18)
    rig.reactions(READY, width=.262, weight=.90)
    rig.action("Attack_Cast", [
        (0, READY), (6, CURL), (12, HEX),
        (17, ((.067, -.114, -.158), (-14, -29, 18, 8, -8, 13),
              (.661, -.092, 1.203, -18, -6, -14), (.293, -.836, 1.122, 16, 67, -4), (23, 41, 58, 12), FEET)),
        (29, READY),
    ])
    rig.action("Attack_Slash", [
        (0, READY),
        (7, ((.024, .045, -.094), (-9, -17, -7, 4, 2, -14),
             (.615, -.183, 1.554, -12, -2, -9), (.441, -.539, 1.276, 21, 6, 3), (6, 18, 26, 6), FEET)),
        (14, SMASH), (19, CURL), (30, READY),
    ])
    rig.action("Withering_Hex", [
        (0, READY), (7, OPEN),
        (14, ((.069, -.117, -.119), (-21, -32, 16, 8, 6, 12),
              (.67, -.139, 1.238, -8, -3, -7), (.273, -.857, 1.359, 17, 63, -6), (24, 36, 43, 12), FEET)),
        (19, ((.026, -.079, -.147), (-9, -17, 16, 0, -3, 16),
              (.61, -.384, 1.156, 13, -7, -12), (.231, -.706, 1.104, 26, 53, 3), (18, 33, 51, 5), FEET)),
        (33, READY),
    ])
    rig.action("Blight_Bloom", [
        (0, READY), (6, CURL),
        (14, ((.021, -.058, -.026), (-11, -24, -7, -4, 4, -17),
              (.639, -.231, 1.403, 9, -1, -7), (.386, -.662, 1.599, 19, 22, -7), (4, 18, 31, 4), FEET)),
        (19, OPEN), (35, READY),
    ])
    rig.action("Dark_Mending", [
        (0, READY),
        (9, ((-.041, -.01, -.182), (12, 9, 17, -2, -3, 27),
             (.545, -.521, 1.162, 21, -4, 5), (.302, -.53, .962, 26, 15, -4), (23, 38, 45, -5), FEET)),
        (17, ((.031, -.063, -.072), (-9, -23, 7, -4, 5, -7),
              (.597, -.337, 1.299, 4, -4, 3), (.277, -.73, 1.431, 12, 13, -8), (8, 24, 36, 1), FEET)),
        (26, OPEN), (44, READY),
    ])
    # Reach through the mark and pull the consumed hex back to the chest.
    rig.action("Reap", [
        (0, READY), (8, OPEN), (18, HEX),
        (23, ((.083, -.168, -.186), (-22, -42, 24, 6, 1, 13),
              (.687, -.104, 1.112, -25, -5, -18), (.064, -.983, 1.172, 26, 78, -8), (31, 48, 56, 12), FEET)),
        (27, ((-.016, .012, -.079), (8, 18, -3, -1, -6, -11),
              (.622, -.478, 1.366, 15, -7, 6), (.286, -.488, 1.373, 25, 24, -3), (9, 34, 51, -7), FEET)),
        (31, ((-.041, .062, -.041), (11, 21, -12, -6, 10, -18),
              (.647, -.493, 1.443, 11, -7, 3), (.381, -.408, 1.414, 16, 2, 8), (4, 21, 44, -9), FEET)),
        (46, READY),
    ])
