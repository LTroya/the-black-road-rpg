"""
Ashwing Broodmother — elite of the Cinderwood.

Same geometry, rig and animations as ../ashwing_harpy/character.py (including Cinder_Dive), built
20 % bigger (kit SCALE) with the "brood" palette: crimson plumage, gold beak and talons, and
gold-hot ember tips.

  blender -b --factory-startup --python assets/characters/_kit/build.py -- ashwing_broodmother
"""

import importlib.util
import os

_base_path = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "ashwing_harpy", "character.py")
_spec = importlib.util.spec_from_file_location("character_ashwing_harpy_base", _base_path)
base = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(base)

NAME = "ashwing_broodmother"
LOG_TAG = "AshwingBroodmother"
SCALE = 1.2
ANIM_STYLE = base.ANIM_STYLE

build, animate = base.build, base.animate


def materials(kit):
    return base.make_materials(base.PALETTES["brood"])
