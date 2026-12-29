"""Takes the clothes off him that he has from the beginning, or that somebody gives him: each becomes a garment of its
own, just as it is in the files of ../player, and with the skin below it as hide.py left it there.

    Blender -b --factory-startup --python-exit-code 1 -P scripts/character/wardrobe/own.py -- WORK

WORK is the folder of player/make.py where he is finished in both shirts, and with nothing on.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

from wearer import Body, png, write

import surface as F

# Where in his files each of them is: the folder, its name and its number among the clothes there, and from which
# height to which one the skin is that it covers.
CUT = 0.93
CLOTH = {
    "tank-top": ("", "shirt", 2, CUT, 1.6),
    "blue-shirt": ("blue", "shirt", 2, CUT, 1.6),
    "navy-shorts": ("", "shorts", 0, 0.3, CUT),
}
SHOES = (0.0, 0.3)
up = lambda p: np.stack([p[:, 0], p[:, 2], -p[:, 1]], 1)


def corners(places, normals, triangles, uv, open_, weights):
    """The same with one place in the picture for each corner."""
    key = np.concatenate([triangles.reshape(-1, 1), np.round(uv.reshape(-1, 2) * 65536)], 1).astype(np.int64)
    _, first, index = np.unique(key, axis=0, return_index=True, return_inverse=True)
    who, at = triangles.reshape(-1)[first], uv.reshape(-1, 2)[first]
    return up(places)[who], up(normals)[who], np.stack([at[:, 0], 1 - at[:, 1]], 1), open_[who], weights[who], index.reshape(-1, 3)


def picture(folder, uvs):
    """The part of his picture that a garment uses, at half its size."""
    tones = np.arange(256) / 255.0
    linear = np.where(tones <= 0.04045, tones / 12.92, ((tones + 0.055) / 1.055) ** 2.4).astype("f4")
    light = linear[np.load(os.path.join(folder, "painted_dressed.npz"))["rgb"]]
    light = 0.25 * (light[::2, ::2] + light[1::2, ::2] + light[::2, 1::2] + light[1::2, 1::2])
    side = len(light)
    used = np.zeros((side, side), bool)
    for uv in uvs:
        low = np.maximum(np.floor(uv.min(1) * side).astype(int) - 6, 0)
        high = np.ceil(uv.max(1) * side).astype(int) + 7
        for (x, y), (right, top) in zip(low, high):
            used[y:top, x:right] = True
    light[~used] = np.median(light[used][::50], 0)
    pixels = np.zeros((side, side, 4), "f4")
    pixels[..., :3] = np.where(light <= 0.0031308, light * 12.92, 1.055 * np.maximum(light, 1e-9) ** (1 / 2.4) - 0.055)
    return png(pixels)


def main():
    work = sys.argv[sys.argv.index("--") + 1]
    load = lambda *path: np.load(os.path.join(work, *path))
    him = Body()
    # Which place of the body each corner of his files is.
    number = {it.tobytes(): index for index, it in enumerate(him.exact + 0.0)}
    bare, rig = up(load("bare", "face.npz")["v"]).astype("f4") + 0.0, load("rig_wide.npz")
    own = np.array([number.get(it.tobytes(), -1) for it in bare[: len(rig["v"])]])
    light = load("bare", "shade.npz")["skin"][: len(own)]

    def below(folder, low, high):
        """What the clothes there do to the skin between two heights."""
        hide = load(folder, "hide.npz")
        mine = (own >= 0) & (rig["v"][:, 2] >= low) & (rig["v"][:, 2] < high)
        goes, gone = up(hide["v"] - rig["v"]), hide["gone"]
        goes[gone] = 0
        keeps = np.ones(len(him.places))
        keeps[own[own >= 0]] = np.clip(load(folder, "shade.npz")["skin"][: len(own)] / np.maximum(light, 0.01), 0, 1)[own >= 0]
        keeps = F.softened(keeps, him.triangles, 3)[own]
        changed = np.abs(hide["W"] - rig["W"]).sum(1) > 1e-3
        some = np.flatnonzero(mine & (gone | changed | (np.linalg.norm(goes, axis=1) > 5e-5) | (keeps < 0.96)))
        return him.exact[own[some]], goes[some], keeps[some], gone[some], hide["W"][some]

    for name, (folder, called, index, low, high) in CLOTH.items():
        cloth, bands, laid, shade = (load(folder, *it) for it in (("clothes", called, "fit.npz"), ("bands.npz",), ("clothlay.npz",), ("shade.npz",)))
        left = bands[called + "_keep"]
        sewn = [bands[f"{called}_{it}"] for it in ("v", "n", "t", "uv")]
        uvs = laid[called + "_uv"][left], sewn[3]
        pieces = [
            ("skin", *corners(bands[called + "_under"], cloth["n"], cloth["t"][left], uvs[0], shade[f"cloth{index}"], cloth["W"])),
            ("skin", *corners(*sewn, shade[f"cloth{index + 1}"], bands[called + "_W"])),
        ]
        write(name, him.bones, pieces, below(folder, low, high), picture(os.path.join(work, folder), uvs))

    shoe, shade, pieces = load("clothes", "shoe", "fit.npz"), load("shade.npz"), []
    for index, side in enumerate(("Left", "Right")):
        places, triangles = shoe[side + "_v"], shoe[side + "_t"]
        sole = (places[triangles][:, :, 2].mean(1) < 0.0055) & (shoe["lining"][triangles].mean(1) < 0.5)
        for kind, some in (("leather", ~sole), ("rubber", sole)):
            used, tris = F.used(triangles[some], len(places))
            # They have no picture.
            nowhere = np.zeros((len(used), 2))
            pieces.append((kind, up(places)[used], up(shoe[side + "_n"])[used], nowhere, shade[f"cloth{4 + index}"][used], shoe[side + "_W"][used], tris))
    write("white-shoes", him.bones, pieces, below("", *SHOES))


if __name__ == "__main__":
    main()
