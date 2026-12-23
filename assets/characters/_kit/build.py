"""
Build one character with the shared kit.

  blender -b --factory-startup --python assets/characters/_kit/build.py -- <name> [--quick] [--out DIR]

  <name>    folder under assets/characters/ that contains character.py
  --quick   one 512px front render only (~5 s): use while iterating on shapes
  --out DIR write every output (renders, preview, .blend, .glb) to DIR instead of the repo
"""

import os
import sys

KIT_DIR = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, KIT_DIR)

import brkit  # noqa: E402


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    if not argv or argv[0].startswith("-"):
        raise SystemExit(__doc__)
    name = argv[0]
    quick = "--quick" in argv
    out_dir = os.path.abspath(argv[argv.index("--out") + 1]) if "--out" in argv else None

    char_dir = os.path.join(brkit.CHARACTERS_DIR, name)
    spec = brkit.character_spec(name)
    brkit.build_character(spec, char_dir, quick=quick, out_dir=out_dir)


main()
