"""Jackal Prince. The longer train and gilded blades follow the Jackal's choreography."""

from pathlib import Path

from brkit import character_spec

jackal = character_spec("assassin")
NAME = "assassin_evolution"
RIG_NAME = "Rig_JackalPrince"
RIG = jackal.RIG
STUDIO = jackal.STUDIO
RUN_UNDER_ACTIONS = jackal.RUN_UNDER_ACTIONS
IMPACT_SECONDS = jackal.IMPACT_SECONDS
BLADE_TRAILS = jackal.BLADE_TRAILS
LOCOMOTION_AFTER_SECONDS = jackal.LOCOMOTION_AFTER_SECONDS
materials = jackal.materials
animate = jackal.animate


def build(kit, mats):
    return jackal.outfit(kit, Path(__file__).parent / "refs", train=True)
