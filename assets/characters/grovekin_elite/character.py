"""
Grovekin Elite — ash-blighted variant of the Grovekin (first biome, ashen_road).

Same geometry, rig and animations as ../grovekin/character.py, built 20 % bigger
(kit SCALE) with the "elite" palette: ash stone, charcoal bark with ember seams,
crimson leaves, violet / ash-white flowers and ember-orange eyes.

  blender -b --factory-startup --python assets/characters/_kit/build.py -- grovekin_elite
"""

import importlib.util
import os

_base_path = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "grovekin", "character.py")
_spec = importlib.util.spec_from_file_location("character_grovekin_base", _base_path)
base = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(base)

NAME = "grovekin_elite"
LOG_TAG = "GrovekinElite"
SCALE = 1.2

RIG, SKIN, STUDIO = base.RIG, base.SKIN, base.STUDIO
build, animate = base.build, base.animate


def materials(kit):
    return base.make_materials(base.PALETTES["elite"])
