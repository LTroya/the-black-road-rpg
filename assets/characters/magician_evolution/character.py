"""Starfall Archmage. Uses the Glacier Seer performance and fitted skeleton."""

from pathlib import Path

from brkit import character_spec

base = character_spec("magician")
NAME = "magician_evolution"
RIG_NAME = "Rig_StarfallArchmage"
RIG = base.RIG
STUDIO = base.STUDIO
RUN_UNDER_ACTIONS = base.RUN_UNDER_ACTIONS
IMPACT_SECONDS = base.IMPACT_SECONDS
LOCOMOTION_AFTER_SECONDS = base.LOCOMOTION_AFTER_SECONDS
PROJECTILE = base.PROJECTILE
materials = base.materials
animate = base.animate


def build(kit, mats):
    return base.outfit(kit, Path(__file__).parent / "refs", evolved=True)
