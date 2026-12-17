"""
Abyssal Votary — elite of the Sunken Temple of Echoes.

Same geometry, rig and animations as ../drowned_votary/character.py, built 20 % bigger (kit SCALE)
with the "abyssal" palette: ink-violet robe, blackened bronze, magenta echo-glow.

  blender -b --factory-startup --python assets/characters/_kit/build.py -- abyssal_votary
"""

import importlib.util
import os

_base_path = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "drowned_votary", "character.py")
_spec = importlib.util.spec_from_file_location("character_drowned_votary_base", _base_path)
base = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(base)

NAME = "abyssal_votary"
LOG_TAG = "AbyssalVotary"
SCALE = 1.2
ANIM_STYLE = base.ANIM_STYLE

build, animate = base.build, base.animate


def materials(kit):
    return base.make_materials(base.PALETTES["abyssal"])
