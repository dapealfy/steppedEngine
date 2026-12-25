"""Small repairs of a finished head that was made from people of the streets, as the last step:

    cast_mend.py PARTS NAME

`PARTS` holds cast-NAME.part and its pictures. Thinning (cast_flat.py) leaves a gap here and there where two
surfaces only touched: a piece of skin is laid behind it. And an eye that is wider than its ball gets more of what
fills its inner corner. `cast.py` runs it after `cast_heads.py ... paint`, which writes the head anew."""
import json
import os
import struct
import sys

import numpy as np
from scipy import ndimage
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components
from scipy.spatial import cKDTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import surface as F
from cast_paint import read_picture

FORM = dict(
    places=("<f4", 3), normals=("<f4", 3), uv=("<f4", 2), bones=("u1", 4), weights=("<f4", 4), openness=("<f4", 1),
    heavier=("<f4", 3), corners=("<u4", 3), off=("<f4", 1), stuff=("u1", 1), moves=("<u4", 1), wet=("<f4", 1), hair=("<f4", 1),
)
FINE, EYE = 8, 10
# What is mended on whom. All places are from between the eyes, in metres.
MENDS = {
    # A gap in the forehead: where, how far around it, and how far below the skin the new piece lies.
    "rusli": [("ahead", (0.0420, 0.0535, 0.0052, -0.0016))],
    # Gaps at both temples: between which heights, and from where to where along the head. Then the corners of the eyes:
    # how many times as high, how much further up, how many times as wide, and how much further ahead.
    "lex": [("aside", (0.012, 0.046, -0.044, -0.010)), ("corners", (1.6, 0.0012, 1.1, -0.0004))],
}


class Head:
    def __init__(self, path):
        self.path = path
        data = open(path, "rb").read()
        long = struct.unpack("<I", data[8:12])[0]
        self.header = json.loads(data[12 : 12 + long])
        self.lists = {}
        for key, (at, size) in self.header.pop("arrays").items():
            kind, wide = FORM.get(key, ("u1", 0))
            own = np.frombuffer(data[12 + long + at : 12 + long + at + size], kind)
            self.lists[key] = own.reshape(-1, wide) if wide else own
        self.eyes = np.mean(self.header["eyes"], 0)
        self.picture = read_picture(path[:-5] + "-colour.png").astype(float)

    def colour(self, which):
        high, wide = self.picture.shape[:2]
        uv = self.lists["uv"][which]
        return self.picture[np.clip((uv[:, 1] * high).astype(int), 0, high - 1), np.clip((uv[:, 0] * wide).astype(int), 0, wide - 1), :3]

    def add(self, places, normals, triangles, like, colour_of, openness=None):
        """More skin, which moves as the corners `like` do, and has the colour of one of them."""
        triangles = triangles + len(self.lists["places"])
        for key in FORM:
            if key == "corners":
                self.lists[key] = np.concatenate([self.lists[key], triangles.astype("<u4")])
            elif key in self.lists:
                rows = self.lists[key][np.full(len(places), colour_of) if key == "uv" else like]
                if key == "openness" and openness is not None:
                    rows = np.full_like(rows, openness)
                rows = {"places": places, "normals": normals}.get(key, rows)
                self.lists[key] = np.concatenate([self.lists[key], np.asarray(rows, FORM[key][0])])

    def write(self):
        F.write(self.path, self.header, self.lists)


def ahead(head, x, y, reach, low):
    """Lays a small disc behind a gap that one sees from the front."""
    at, normals = head.lists["places"] - head.eyes, head.lists["normals"]
    skin = (head.lists["stuff"][:, 0] == FINE) & (head.lists["hair"][:, 0] < 0.5)
    far = np.hypot(at[:, 0] - x, at[:, 1] - y)
    near = np.flatnonzero((far < 1.5 * reach) & (at[:, 2] > -0.08) & (normals[:, 2] > 0.2) & skin)
    near = near[at[near, 2] > at[near, 2].max() - 0.03]
    form = np.column_stack([np.ones(len(near)), at[near, 0] - x, at[near, 1] - y])
    plane = np.linalg.lstsq(form, at[near, 2], rcond=None)[0]
    keep = np.abs(at[near, 2] - form @ plane) < 0.003
    plane = np.linalg.lstsq(form[keep], at[near[keep], 2], rcond=None)[0]
    grey = head.colour(near) @ [0.3, 0.6, 0.1]
    like = near[np.argsort(np.abs(grey - np.median(grey)) + 400.0 * far[near])[0]]
    turn = 2.0 * np.pi * np.arange(14) / 14
    ring = np.column_stack([np.cos(turn), np.sin(turn)])
    flat = np.concatenate([[[0.0, 0.0]], 0.5 * reach * ring, reach * ring])
    places = np.column_stack([x + flat[:, 0], y + flat[:, 1], plane[0] + flat @ plane[1:] + low]) + head.eyes
    side = np.array([-plane[1], -plane[2], 1.0])
    k = np.arange(14)
    m = (k + 1) % 14
    triangles = np.concatenate([np.stack([0 * k, 1 + k, 1 + m], 1), np.stack([1 + k, 15 + k, 15 + m], 1), np.stack([1 + k, 15 + m, 1 + m], 1)])
    head.add(places, np.tile(side / np.linalg.norm(side), (len(places), 1)), triangles, np.full(len(places), like), like)


def aside(head, low, high, back, front, step=0.0005):
    """Fills what is open at the temples, as one sees them from the side, with skin that goes on from around it."""
    heights, along = np.arange(low, high, step), np.arange(back, front, step)
    for side in (1, -1):
        at, normals, corners = head.lists["places"] - head.eyes, head.lists["normals"], head.lists["corners"].astype(int)
        tint = head.colour(slice(None))
        # Hair is less red than skin.
        skin = (head.lists["stuff"][:, 0] == FINE) & (tint[:, 0] > 1.22 * tint[:, 1])
        own = corners[skin[corners].all(1)]
        its = at[own]
        inside = (its[:, :, 1].max(1) > low) & (its[:, :, 1].min(1) < high) & (its[:, :, 2].max(1) > back) & (its[:, :, 2].min(1) < front)
        its = its[inside & (normals[own].mean(1)[:, 0] * side > 0.05) & (its[:, :, 0].mean(1) * side > 0.03)]
        deep = np.full((len(heights), len(along)), np.nan)
        for it in its:
            x, y, z = it[:, 0] * side, it[:, 1], it[:, 2]
            rows = slice(*np.searchsorted(heights, [y.min(), y.max()]))
            columns = slice(*np.searchsorted(along, [z.min(), z.max()]))
            twice = (y[1] - y[0]) * (z[2] - z[0]) - (y[2] - y[0]) * (z[1] - z[0])
            if rows.start >= rows.stop or columns.start >= columns.stop or abs(twice) < 1e-14:
                continue
            a, b = np.meshgrid(heights[rows], along[columns], indexing="ij")
            u = ((a - y[0]) * (z[2] - z[0]) - (y[2] - y[0]) * (b - z[0])) / twice
            v = ((y[1] - y[0]) * (b - z[0]) - (a - y[0]) * (z[1] - z[0])) / twice
            within = (u >= -1e-6) & (v >= -1e-6) & (u + v <= 1 + 1e-6)
            deep[rows, columns] = np.fmax(deep[rows, columns], np.where(within, x[0] + u * (x[1] - x[0]) + v * (x[2] - x[0]), np.nan))
        miss = np.isnan(deep)
        filled = deep[tuple(ndimage.distance_transform_edt(miss, return_distances=False, return_indices=True))]
        gap = miss | (filled < ndimage.median_filter(filled, 31) - 0.0022)
        marks, count = ndimage.label(ndimage.binary_dilation(gap, iterations=2))
        for number in range(1, count + 1):
            hole = (marks == number) & gap
            if 2 * (miss & hole).sum() < hole.sum() or not 4 <= hole.sum() <= 480:
                continue
            wide = np.argwhere(ndimage.binary_dilation(hole, iterations=5))
            sure = np.argwhere(ndimage.binary_dilation(hole, iterations=16) & ~ndimage.binary_dilation(gap, iterations=2))
            far, near = cKDTree(sure).query(wide, k=min(120, len(sure)))
            much = 1.0 / (far + 1.5) ** 2
            height = (much * filled[tuple(sure[near].reshape(-1, 2).T)].reshape(near.shape)).sum(1) / much.sum(1)
            # Beside the gap it goes on below the skin that is there.
            beside = ndimage.distance_transform_edt(~hole)[tuple(wide.T)] * step
            height -= 0.0002 + 0.0010 * np.clip(beside / 0.0025, 0.0, 1.0)
            places = np.column_stack([side * height, heights[wide[:, 0]], along[wide[:, 1]]]) + head.eyes
            index = np.full(deep.shape, -1)
            index[tuple(wide.T)] = np.arange(len(wide))
            a, b, c, d = index[:-1, :-1].ravel(), index[1:, :-1].ravel(), index[1:, 1:].ravel(), index[:-1, 1:].ravel()
            triangles = np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)])
            triangles = triangles[(triangles >= 0).all(1)]
            way = np.cross(places[triangles[:, 1]] - places[triangles[:, 0]], places[triangles[:, 2]] - places[triangles[:, 0]])
            if (way[:, 0] * side).mean() < 0.0:
                triangles = triangles[:, ::-1]
            middle = [heights[np.argwhere(hole)[:, 0]].mean(), along[np.argwhere(hole)[:, 1]].mean()]
            close = np.flatnonzero(skin & (normals[:, 0] * side > 0.2) & (at[:, 0] * side > 0.03) & (np.hypot(at[:, 1] - middle[0], at[:, 2] - middle[1]) < 0.013))
            grey = head.colour(close) @ [0.3, 0.6, 0.1]
            share, some = cKDTree(at[close]).query(places - head.eyes, k=min(24, len(close)))
            turn = (normals[close[some]] / (share + 0.002)[..., None] ** 2).sum(1)
            turn /= np.linalg.norm(turn, axis=1, keepdims=True)
            open_ = np.percentile(head.lists["openness"][close], 70)
            head.add(places, turn, triangles, close[some[:, 0]], close[np.argmin(np.abs(grey - np.percentile(grey, 60)))], open_)
            print(f"  a gap of {hole.sum() * step * step * 1e6:.0f} mm2 at the temple is filled")


def corners(head, high, up, wide, further):
    """Brings what fills the inner corners of the eyes back to where cast_heads.caruncle had it, only larger. Where no
    skin is in front of it, it had been pushed as far back as the next skin behind."""
    places = head.lists["places"].astype(float)
    eye = np.flatnonzero(head.lists["stuff"][:, 0] == EYE)
    triangles = head.lists["corners"].astype(int)
    back = np.full(len(places), -1)
    back[eye] = np.arange(len(eye))
    own = back[triangles[(back[triangles] >= 0).all(1)]]
    pairs = np.concatenate([own[:, :2], own[:, 1:]])
    _, which = connected_components(coo_matrix((np.ones(len(pairs)), tuple(pairs.T)), shape=(len(eye),) * 2), directed=False)
    turn = np.arange(16) / 16 * 2.0 * np.pi
    ways = [[0.0, 0.0, 1.0]]
    for it in np.linspace(0.0, 0.5 * np.pi, 7)[1:]:
        ways += np.column_stack([np.sin(it) * np.cos(turn), np.sin(it) * np.sin(turn), np.full(16, np.cos(it))]).tolist()
    ways = np.array(ways)
    swell = 1.0 + 0.45 * np.exp(-(((ways[:, 0] - 0.45) / 0.30) ** 2)) * (ways[:, 2] > 0.0)
    form = np.column_stack([np.ones(len(ways)), ways[:, 0], ways[:, 1], ways[:, 2] * swell])
    light = head.lists["openness"].copy()
    for number in range(which.max() + 1):
        group = eye[which == number]
        at = places[group]
        if len(group) != len(ways):
            # The ball itself is no dark band beside it either.
            way = head.lists["normals"][group]
            inward = -way[:, 0] * np.sign(at[:, 0].mean())
            much = np.clip((inward - 0.35) / 0.25, 0.0, 1.0) * (way[:, 2] > -0.1) * (np.abs(way[:, 1]) < 0.6)
            light[group, 0] = np.maximum(light[group, 0], 0.62 * much)
            continue
        keep = at[:, 2] > np.percentile(at[:, 2], 90) - 0.0040
        for _ in range(12):
            held = np.linalg.lstsq(form[keep], at[keep], rcond=None)[0]
            off = np.abs(at[:, 2] - form @ held[:, 2])
            keep = off < max(0.0004, 1.5 * np.median(off[keep]))
        places[group] = held[0] + (form @ held - held[0]) * [wide, high, 1.0] + [0.0, up, further]
        light[group] = np.maximum(light[group], 0.55)
    head.lists["openness"] = light
    head.lists["places"] = places.astype("<f4")


if __name__ == "__main__":
    head = Head(f"{sys.argv[1]}/cast-{sys.argv[2]}.part")
    for how, numbers in MENDS.get(sys.argv[2], ()):
        {"ahead": ahead, "aside": aside, "corners": corners}[how](head, *numbers)
    head.write()
    print(f"{sys.argv[2]}: mended")
