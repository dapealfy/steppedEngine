"""Builds the night club, inside Blender:

    Blender -b --factory-startup -P scripts/club/build.py -- look OUT.png X,Y,Z X,Y,Z [OUT.png ...]
    Blender -b --factory-startup -P scripts/club/build.py -- all [SAMPLES]
    Blender -b --factory-startup -P scripts/club/build.py -- rooms [SAMPLES]
    Blender -b --factory-startup -P scripts/club/build.py -- list

`look` takes pictures from the first place towards the second one, to judge the design by.
`all` works out the light and writes what `prepare-assets -- club` and the town need.
`rooms` takes the pictures that polished things mirror, which `prepare-assets` needs too.
`list` writes only what the town needs: the solids, lamps and places. All of them keep
simplified models in assets/library/cache/club."""

import functools
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True

import numpy as np  # noqa: E402

import kit as kits  # noqa: E402
import materials  # noqa: E402
import plan  # noqa: E402
import props as models  # noqa: E402

ROOT = HERE.parents[1]
KEPT = ROOT / "assets" / "library" / "cache" / "club"


def told(text, since=[time.time()]):
    print(f"[club {time.time() - since[0]:6.1f} s] {text}", flush=True)


def built():
    """The whole club as a heap, and what it is made of."""
    library = materials.library()
    heap = kits.Heap()

    @functools.lru_cache(None)
    def prop(name):
        return models.load(name, library, KEPT / "props")

    plan.club(kits.Kit(heap, library), prop)
    told(f"built: {sum(len(it) for it in heap.faces)} faces, {len(heap.patches)} patches, {len(heap.lamps)} lamps, {len(heap.solids)} solids")
    return heap, library


def main():
    words = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    if not words:
        raise SystemExit(__doc__)
    if words[0] == "look":
        import look

        heap, library = built()
        views = [words[k:k + 3] for k in range(1, len(words), 3)]
        look.look(heap, library, views, told)
    elif words[0] == "all":
        import bake

        bake.everything(*built(), told, *[int(it) for it in words[1:2]])
    elif words[0] == "rooms":
        import rooms

        rooms.everything(*built(), told, *[int(it) for it in words[1:2]])
    elif words[0] == "list":
        import bake

        bake.small(built()[0])
    else:
        raise SystemExit(__doc__)


main()
