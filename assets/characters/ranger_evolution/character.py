"""Golden Harrier. The recurve and feathered arrow use the Trapper's draw."""

from pathlib import Path

from brkit import character_spec

trapper = character_spec("ranger")
NAME = "ranger_evolution"
RIG_NAME = "Rig_GoldenHarrier"
RIG = trapper.RIG
STUDIO = trapper.STUDIO
RUN_UNDER_ACTIONS = trapper.RUN_UNDER_ACTIONS
IMPACT_SECONDS = trapper.IMPACT_SECONDS
LOCOMOTION_AFTER_SECONDS = trapper.LOCOMOTION_AFTER_SECONDS
PROJECTILE = trapper.PROJECTILE
materials = trapper.materials
animate = trapper.animate


def build(kit, mats):
    return trapper.outfit(kit, Path(__file__).parent / "refs")
