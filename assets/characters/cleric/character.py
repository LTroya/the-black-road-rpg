"""Dawn Cleric. Right-hand crozier, articulated sleeves and a hovering sun on the left."""

from pathlib import Path

import bmesh

from brkit import CasterMotion, caster_limbs, drape_rig, ease, fitted_rig, mix_bones, robe_weights

NAME = "cleric"
RIG_NAME = "Rig_DawnCleric"
REFS = Path(__file__).parent / "refs"
RIG = fitted_rig(
    spine=[(0, 0, .888), (0, -.004, 1.04), (0, 0, 1.197), (0, .016, 1.437),
           (0, .009, 1.513), (0, .006, 1.734)],
    arms={
        "R": [(-.156, .017, 1.338), (-.205, .026, 1.128), (-.321, -.099, 1.237), (-.391, -.147, 1.281)],
        "L": [(.156, .017, 1.338), (.202, 0, 1.125), (.282, -.125, 1.259), (.349, -.189, 1.296)],
    },
    legs={
        "R": [(-.081, 0, .883), (-.113, -.012, .491), (-.141, -.002, .085), (-.192, -.125, .024)],
        "L": [(.081, 0, .883), (.113, -.012, .491), (.141, -.002, .085), (.192, -.125, .024)],
    },
    cape=[(0, .134, 1.32), (0, .161, .988), (0, .189, .662), (0, .232, .25)],
    back=(0, .138, 1.26),
)
drape_rig(RIG, palm="L", hover=.138, width=.17)
STUDIO = {"playback_action": "Idle", "world_color": (.039, .047, .064), "world_strength": .84}
RUN_UNDER_ACTIONS = {"cape_lift_degrees": 4.}
IMPACT_SECONDS = {"Attack_Cast": 10/30, "Attack_Slash": 11/30, "Sanctuary_Mark": 11/30,
                  "Holy_Mend": 27/30, "Purify": 13/30, "Rebirth": 60/30}
LOCOMOTION_AFTER_SECONDS = {"Attack_Cast": 14/30, "Attack_Slash": 15/30}
PROJECTILE = {"socket": "Wisp", "color": "ffd565"}


def materials(kit):
    return {}


def braid(point):
    return mix_bones("Chest", "Head", ease(1.31, 1.507, point.z))


def outfit(kit, path, *, evolved=False):
    roles = caster_limbs(RIG, hanging={"R": 1.074, "L": 1.073})
    roles.update(Head="bone:Head", Body=robe_weights(RIG, .164), Braid=braid)
    outfit = kit.fitted_outfit(path / "bind.glb", RIG, roles, {"Staff": "Socket_Hand_R"})
    light = kit.radiant_focus("Dawn", RIG["Wisp"][0], radius=.084 if evolved else .043,
                              rays=8 if evolved else 4, color=(1., .65, .21), accent=(.95, .23, .036))
    outfit["parts"]["Dawn"] = (light, "bone:Wisp")
    if not evolved:
        # Hang a pointed sapphire in the empty space between the wings of the crown.
        bm = bmesh.new()
        kit.add_column(bm, -.391, -.147, [(z, r, r * .82, 0, 0) for z, r in
                       ((1.623, .001), (1.677, .027), (1.702, .024), (1.75, .001))], segs=6)
        glass = kit.make_material("Sapphire", (.015, .28, .91), metallic=.38, roughness=.21,
                                  emission=(.031, .39, .99), emission_strength=.84)
        stone = kit.build_mesh_obj("Sapphire", bm, [glass], smooth_angle=1.)
        outfit["parts"]["Sapphire"] = (stone, "bone:Hand_R")
    return outfit


def build(kit, mats):
    return outfit(kit, REFS)


FEET = (-.153, .085, .085, 6, 0, .144, -.094, .085, -4, 0)
READY = ((0, 0, -.021), (-7, -9, 2, -1, 0, 2), (.428, -.245, 1.319, 5, 0, -4),
         (.356, -.269, 1.274, 7, 1, 3), (6, 12, 17, 0), FEET)
GATHER = ((-.034, .042, -.077), (6, 18, 3, -5, 11, 14), (.441, -.287, 1.376, 9, -3, 9),
          (.119, -.326, 1.287, 63, -9, 8), (8, 13, 22, -4), FEET)
RELEASE = ((.032, -.111, -.105), (-17, -33, 17, 4, -3, 8), (.491, .01, 1.252, -17, -4, -15),
           (.072, -.811, 1.295, 68, 77, -6), (20, 26, 36, 8), FEET)
RAISE = ((.026, -.042, -.009), (-6, -19, -6, 3, 3, -21), (.457, -.109, 1.509, -7, 4, -7),
         (.251, -.364, 1.654, 27, 7, -15), (5, 20, 31, -5), FEET)


def animate(P):
    rig = CasterMotion(P, REFS / "motion.csv", RIG, staff="R")
    rig.bake("Idle", 144, lambda t: rig.breathe(t, 144, READY, .86, 14), period=144)
    rig.bake("Run", 18, lambda t: rig.running(t, width=.107, toe=4, lift=.633, stride=.811, lean=14,
             staff=(.418, -.267, 1.279, 25, -3, -6), hand=(.298, -.248, 1.178, 33, 5, -9)), period=18)
    rig.reactions(READY, width=.181, weight=.99)
    rig.action("Attack_Cast", [
        (0, READY), (5, GATHER), (10, RELEASE),
        (14, ((.047, -.083, -.096), (-13, -25, 13, 4, 2, 6),
              (.477, -.036, 1.243, -23, -8, -15), (.207, -.647, 1.185, 41, 63, -7), (18, 31, 44, 11), FEET)),
        (26, READY),
    ])
    rig.action("Attack_Slash", [
        (0, READY), (5, RAISE),
        (11, ((-.031, -.097, -.127), (16, 31, 19, -6, 2, 13),
              (.314, -.634, 1.186, 43, -8, 12), (.466, -.13, 1.203, 27, 38, 3), (26, 34, 37, -6), FEET)),
        (16, ((-.039, -.067, -.139), (17, 26, 17, -4, 2, 9),
              (.431, -.51, 1.193, 36, -12, 17), (.392, -.167, 1.156, 17, 21, 5), (19, 32, 42, -11), FEET)),
        (27, READY),
    ])
    rig.action("Sanctuary_Mark", [
        (0, READY), (5, GATHER),
        (11, ((.025, -.043, -.02), (-13, -22, 5, -1, 0, -4),
              (.451, -.233, 1.489, 6, -3, 8), (.136, -.641, 1.478, 48, 48, -14), (10, 18, 22, 6), FEET)),
        (17, ((.021, -.082, -.077), (-16, -27, 12, 2, 2, 12),
              (.494, -.161, 1.322, 11, -4, -6), (.242, -.604, 1.169, 51, 72, -5), (18, 21, 29, 7), FEET)),
        (30, READY),
    ])
    rig.action("Holy_Mend", [
        (0, READY), (9, GATHER),
        (19, ((-.031, .017, -.11), (8, 5, 12, -3, 3, 25),
              (.339, -.384, 1.302, 4, -5, 16), (.086, -.4, 1.166, 68, -3, 11), (19, 25, 31, -4), FEET)),
        (27, ((.014, -.078, -.029), (-9, -22, 2, -5, 4, -7),
              (.438, -.258, 1.553, 14, -3, -4), (.11, -.571, 1.448, 64, 18, -2), (6, 14, 23, 3), FEET)),
        (31, RAISE), (43, READY),
    ])
    rig.action("Purify", [
        (0, READY),
        (5, ((-.042, .014, -.097), (13, 18, 14, -7, -8, 18),
             (.413, -.376, 1.318, 16, -1, 9), (.098, -.397, 1.037, 69, 41, 4), (16, 25, 33, -7), FEET)),
        (13, ((.019, -.057, -.046), (-7, -16, 6, 5, 6, -9),
              (.462, -.218, 1.387, -6, -5, -8), (.326, -.531, 1.516, 36, 28, -8), (9, 19, 29, 6), FEET)),
        (18, ((.053, -.001, -.025), (-7, -4, 1, 9, 18, -16),
              (.453, -.247, 1.335, -4, -3, -5), (.559, -.216, 1.538, 18, 17, 7), (6, 15, 25, 9), FEET)),
        (31, READY),
    ])
    # Trace a slow offering low over the fallen ally, lift, then open both hands.
    rig.action("Rebirth", [
        (0, READY), (14, GATHER),
        (27, ((.028, -.061, -.173), (-8, -17, 16, 2, 1, 23),
              (.442, -.249, 1.237, 21, -4, 2), (.101, -.532, .931, 53, 42, -7), (21, 34, 39, 1), FEET)),
        (41, ((.033, -.109, -.206), (-13, -24, 25, 3, 2, 31),
              (.468, -.383, 1.178, 27, -6, 6), (.045, -.661, .848, 66, 26, -4), (31, 42, 53, 3), FEET)),
        (53, RAISE),
        (60, ((.009, -.033, -.006), (-4, -3, -12, 1, -4, -34),
              (.47, -.165, 1.659, 8, -2, 4), (.384, -.301, 1.739, 35, 6, -9), (5, 17, 29, -1), FEET)),
        (66, ((.012, -.063, -.051), (-6, -15, -2, 5, 3, -17),
              (.572, -.195, 1.518, 5, 3, -8), (.59, -.362, 1.495, 12, 15, -5), (12, 19, 28, 5), FEET)),
        (81, READY),
    ])
