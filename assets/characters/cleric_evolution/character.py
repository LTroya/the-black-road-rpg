"""Sun Hierophant. Uses the Dawn Cleric performance and fitted skeleton."""

from pathlib import Path

from brkit import character_spec

base = character_spec("cleric")
NAME = "cleric_evolution"
RIG_NAME = "Rig_SunHierophant"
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
