"""Spartan Warlord. The ivory and bronze outfits share their stance, grips and hit frames."""

from pathlib import Path

from brkit import character_spec

warrior = character_spec("spartan_warlord")
NAME = "spartan_warlord_evolution"
RIG_NAME = "Rig_SpartanWarlordEvolution"
RIG = warrior.RIG
STUDIO = warrior.STUDIO
RUN_UNDER_ACTIONS = warrior.RUN_UNDER_ACTIONS
IMPACT_SECONDS = warrior.IMPACT_SECONDS
BLADE_TRAILS = warrior.BLADE_TRAILS
LOCOMOTION_AFTER_SECONDS = warrior.LOCOMOTION_AFTER_SECONDS
materials = warrior.materials
animate = warrior.animate


def build(kit, mats):
    # The lion is one rigid casting. Let the collarbone carry it over the moving arm.
    return warrior.fit_armour(kit, Path(__file__).parent / "refs", Lion="bone:Clavicle_R")
