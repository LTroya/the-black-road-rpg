"""Glacier Seer. A left-handed ember staff and a right-hand star of floating ice."""

import math
from pathlib import Path

import bmesh
from mathutils import Matrix, Vector

from brkit import (CasterMotion, body_rotation, caster_limbs, cloak_chain, drape_rig, ease,
                   fitted_rig, mix_bones, robe_weights)

NAME = "magician"
RIG_NAME = "Rig_GlacierSeer"
REFS = Path(__file__).parent / "refs"
RIG = fitted_rig(
    spine=[(0, .008, .881), (0, .012, 1.043), (0, .003, 1.187), (0, .027, 1.448),
           (0, .026, 1.536), (0, .016, 1.729)],
    arms={
        "R": [(-.164, .031, 1.33), (-.229, .02, 1.15), (-.39, -.05, 1.25), (-.447, -.069, 1.299)],
        "L": [(.198, .026, 1.343), (.22, .012, 1.105), (.30, -.236, 1.167), (.371, -.319, 1.188)],
    },
    legs={
        "R": [(-.12, 0, .876), (-.165, .003, .473), (-.192, .014, .1), (-.273, -.159, .026)],
        "L": [(.086, 0, .876), (.091, .003, .473), (.137, .022, .1), (.221, -.135, .026)],
    },
    cape=[(-.135, -.005, 1.209), (-.208, -.008, .93), (-.337, -.034, .639), (-.451, -.084, .331)],
    back=(0, .164, 1.317),
)
drape_rig(RIG, palm="R", hover=.248, width=.179)
RIG["Ponytail"] = ((.023, .137, 1.633), (.009, .244, 1.415), "Head", False, True)
RIG["Orbit"] = ((.388, -.316, 1.664), (.388, -.316, 1.777), "Hand_L", False, True)
STUDIO = {"playback_action": "Idle", "world_color": (.044, .052, .069), "world_strength": .87}
RUN_UNDER_ACTIONS = {"cape_lift_degrees": 7.}
IMPACT_SECONDS = {"Attack_Cast": 10/30, "Attack_Slash": 11/30, "Frost_Nova": 12/30,
                  "Meteor_Strike": 33/30, "Ice_Lance": 9/30, "Arcane_Overload": 16/30}
LOCOMOTION_AFTER_SECONDS = {"Attack_Cast": 14/30, "Attack_Slash": 15/30}
PROJECTILE = {"socket": "Wisp", "color": "69deff"}


def materials(kit):
    return {}


def hair(point):
    return mix_bones("Head", "Ponytail", ease(.124, .217, point.y))


def ice_star(kit):
    """Four split diamond points with tiny chips between them."""
    bm = bmesh.new()
    center = RIG["Wisp"][0]
    for i in range(4):
        turn = Matrix.Rotation(i * math.pi / 2, 3, "Y")
        old = len(bm.verts)
        kit.add_jewel(bm, (0, 0, .069), (.023, .019, .054), 0, sides=4)
        kit.add_jewel(bm, (.038, 0, .051), (.009, .006, .014), 1, sides=4)
        for v in list(bm.verts)[old:]:
            v.co = turn @ v.co + center
    return kit.build_mesh_obj("Flare", bm, [
        kit.make_material("Rime", (.016, .287, .893), metallic=.39, roughness=.21,
                          emission=(.018, .376, .842), emission_strength=1.18),
        kit.make_material("Frost", (.173, .743, .961), emission=(.216, .72, .99), emission_strength=1.71),
    ], smooth_angle=1.)


def outfit(kit, path, *, evolved=False):
    roles = caster_limbs(RIG, hanging={"L": 1.059})
    roles.update(Head=hair, Body=robe_weights(RIG, .185), Ember="bone:Hand_L",
                 Cape=cloak_chain(1.207, .945, .704, .359))
    if evolved:
        roles.update(Orbit="bone:Orbit", Star="bone:Wisp")
    outfit = kit.fitted_outfit(path / "bind.glb", RIG, roles, {"Staff": "Socket_Hand_L"})
    if evolved:
        star = outfit["parts"]["Star"][0]
        star.data.transform(Matrix.Translation(RIG["Wisp"][0] - Vector((-.418, -.073, 1.482))))
    else:
        outfit["parts"]["Flare"] = (ice_star(kit), "bone:Wisp")
    return outfit


def build(kit, mats):
    return outfit(kit, REFS)


class Seer(CasterMotion):
    knee_spread = .078

    def secondary(self, poses, clip, looping):
        super().secondary(poses, clip, looping)
        self.trail(poses, "Ponytail", "Head", 3, 21., looping, wind=17 if clip == "Run" else 9)
        for i, p in enumerate(poses):
            phase = math.tau * i / (len(poses) - 1)
            turn = 26 * math.sin(phase) if clip == "Idle" else 13 * (1 - math.cos(phase))
            p.rotations["Orbit"] = p.rotations["Hand_L"] @ body_rotation(turn)
            # Keep the trailing points of the split mantle outside the right boot.
            for j, angle in enumerate((3, 7, 11), 1):
                bone = f"Cape_{j:02}"
                p.rotations[bone] = p.rotations[bone] @ body_rotation(0, 0, angle)


FEET = (-.183, -.119, .101, 9, 0, .188, .121, .1, -15, 0)
READY = ((0, 0, -.039), (-12, -13, 4, 2, 1, 1), (.462, -.293, 1.234, 4, 2, -3),
         (.462, -.157, 1.301, 13, -2, 6), (4, 7, 12, -2), FEET)
DRAW = ((-.04, .061, -.086), (7, 24, -4, -5, -8, -3), (.439, -.421, 1.268, 12, -4, 16),
        (.441, -.229, 1.434, 44, 1, -3), (1, 14, 28, -3), FEET)
BOLT = ((.048, -.134, -.121), (-22, -43, 18, 5, -2, 8), (.558, .086, 1.174, -24, -7, -15),
        (.079, -.808, 1.339, 65, 79, 2), (21, 30, 43, 9), FEET)
LIFT = ((-.039, -.009, -.009), (8, 17, -8, -9, 1, -18), (.479, -.293, 1.593, 7, -2, 6),
        (.51, -.241, 1.41, 21, 7, 5), (7, 17, 25, 5), FEET)
BRACE = ((.031, -.079, -.172), (-9, -13, 22, 3, 7, 17), (.48, -.387, 1.104, 31, -5, 3),
         (.236, -.511, .929, 52, 58, -12), (21, 36, 54, 7), FEET)


def animate(P):
    rig = Seer(P, REFS / "motion.csv", RIG, staff="L", extra=("Ponytail", "Orbit"))
    rig.bake("Idle", 126, lambda t: rig.breathe(t, 126, READY, 1.05, 18), period=126)
    rig.bake("Run", 18, lambda t: rig.running(t, width=.102, toe=8, lift=.702, stride=.857, lean=17,
             staff=(.467, -.281, 1.209, 26, -4, -7), hand=(.376, -.262, 1.195, 31, 7, -6)), period=18)
    rig.reactions(READY, width=.171, weight=.98)
    rig.action("Attack_Cast", [
        (0, READY), (5, DRAW), (10, BOLT),
        (13, ((.039, -.111, -.139), (-21, -34, 17, 6, 6, 8),
              (.513, .044, 1.19, -29, -8, -21), (.204, -.673, 1.212, 57, 71, 3), (24, 43, 58, 13), FEET)),
        (25, READY),
    ])
    rig.action("Attack_Slash", [
        (0, READY), (5, LIFT),
        (11, ((-.056, -.113, -.103), (16, 28, 12, -7, 1, 6),
              (.371, -.745, 1.245, 48, -9, 2), (.474, -.127, 1.203, 23, 17, 7), (19, 36, 46, -3), FEET)),
        (16, BRACE), (24, READY),
    ])
    rig.action("Frost_Nova", [
        (0, READY),
        (6, ((-.026, .014, -.078), (8, 14, -6, -6, 2, -16),
             (.408, -.344, 1.519, 7, -3, 13), (.239, -.341, 1.564, 38, -3, -7), (4, 19, 33, 2), FEET)),
        (12, BRACE),
        (16, ((.016, -.133, -.191), (-15, -26, 26, 7, -2, 19),
              (.463, -.36, 1.121, 32, -1, -2), (.372, -.561, .932, 37, 84, -3), (31, 52, 64, 8), FEET)),
        (30, READY),
    ])
    # Hold the burning core aloft, then pull the meteor down with the other hand.
    rig.action("Meteor_Strike", [
        (0, READY), (11, BRACE), (22, LIFT),
        (28, ((.016, .044, -.012), (-6, -18, -11, 4, -7, -36),
              (.501, -.133, 1.512, -6, -2, 1), (.285, -.328, 1.76, 31, -4, -6), (1, 11, 27, -4), FEET)),
        (33, ((.042, -.113, -.118), (-17, -36, 17, 5, 6, 13),
              (.532, -.039, 1.26, 14, -3, -5), (.066, -.768, 1.08, 61, 82, 0), (21, 31, 38, 9), FEET)),
        (37, BRACE), (51, READY),
    ])
    rig.action("Ice_Lance", [
        (0, READY),
        (4, ((-.027, .018, -.134), (9, 18, 14, -4, 5, 6),
             (.457, -.399, 1.24, 8, -5, 21), (.229, -.315, 1.061, 53, 14, 8), (19, 23, 29, -2), FEET)),
        (9, BOLT),
        (12, ((.053, -.149, -.099), (-24, -48, 12, 4, 4, 1),
              (.586, .091, 1.213, -19, -3, -17), (.051, -.798, 1.501, 72, 72, -7), (13, 39, 52, 7), FEET)),
        (24, READY),
    ])
    rig.action("Arcane_Overload", [
        (0, READY), (8, DRAW),
        (16, ((.013, 0, -.012), (-3, -4, -14, 0, -3, -31),
              (.627, -.164, 1.527, 6, 10, 1), (.589, -.233, 1.529, 14, -8, 7), (4, 12, 32, -4), FEET)),
        (27, ((.006, .036, -.021), (-3, -7, -11, 2, 2, -19),
              (.57, -.182, 1.45, 4, 5, 7), (.481, -.286, 1.553, 31, 2, -6), (13, 28, 44, 1), FEET)),
        (36, BRACE), (44, READY),
    ])
