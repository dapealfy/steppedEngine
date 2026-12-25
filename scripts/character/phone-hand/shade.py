"""How open each place of the hand is to the light around it, with the phone in the hand."""

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree


def openness(places, normals, solids, ways=144, far=0.12, start=0.00025):
    """For each place the share of the sky over it that nothing hides, from 0 to 1. `solids` are pairs of
    places and triangles. What is far away hides less, and beyond `far` nothing."""
    corners, triangles, count = [], [], 0
    for own, faces in solids:
        corners.append(own)
        triangles.append(faces + count)
        count += len(own)
    tree = BVHTree.FromPolygons(np.concatenate(corners).tolist(), np.concatenate(triangles).tolist())
    # Directions around z, more of them where light counts more.
    index = np.arange(ways) + 0.5
    flat, turn = np.sqrt(index / ways), np.pi * (1.0 + 5.0**0.5) * index
    sky = np.stack([flat * np.cos(turn), flat * np.sin(turn), np.sqrt(1.0 - flat**2)], 1)
    result = np.zeros(len(places))
    luck = np.random.default_rng(1)
    cast = tree.ray_cast
    for it in range(len(places)):
        n = normals[it]
        a = np.cross(n, [0.0, 1.0, 0.0] if abs(n[1]) < 0.9 else [1.0, 0.0, 0.0])
        a /= np.linalg.norm(a)
        b = np.cross(n, a)
        angle = luck.random() * 6.2832
        c, s = np.cos(angle), np.sin(angle)
        rays = sky[:, :1] * (c * a + s * b) + sky[:, 1:2] * (c * b - s * a) + sky[:, 2:] * n
        begin, hidden = Vector(places[it] + n * start), 0.0
        for ray in rays.tolist():
            hit = cast(begin, ray, far)[3]
            if hit is not None:
                hidden += 1.0 - (hit / far) ** 2
        result[it] = 1.0 - hidden / ways
    return result
