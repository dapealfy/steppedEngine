"""Puts the hand, the phone and its glass into the file for the game."""

import os

import numpy as np

import phone
from glbfile import File, tangents
from mesh import normals_of
from shade import openness


def save(work, out):
    its, flat = np.load(os.path.join(work, "shape.npz")), np.load(os.path.join(work, "layout.npz"))
    places, triangles = its["places"], its["triangles"]
    normals = normals_of(places, triangles)
    body, body_normals, colours, rough, body_triangles = phone.surface()
    cache = os.path.join(work, "openness.npy")
    if os.path.exists(cache) and os.path.getmtime(cache) > os.path.getmtime(os.path.join(work, "shape.npz")):
        open_ = np.load(cache)
    else:
        open_ = openness(places, normals, [(places, triangles), (body, body_triangles)])
        np.save(cache, open_)
    which, uv, corners = flat["which"], flat["uv"], flat["corners"]
    file = File()
    picture = lambda name: file.picture(os.path.join(work, name))
    skin = file.material(
        "skin", pbrMetallicRoughness=dict(baseColorTexture=dict(index=picture("colour.jpg")), metallicFactor=0.0, roughnessFactor=1.0, metallicRoughnessTexture=dict(index=picture("rough.jpg"))),
        normalTexture=dict(index=picture("bumps.jpg")),
    )
    plastic = file.material("phone", pbrMetallicRoughness=dict(metallicFactor=0.0, roughnessFactor=0.3))
    lit = file.material("glass", pbrMetallicRoughness=dict(baseColorFactor=[0.02, 0.022, 0.026, 1.0], metallicFactor=0.0, roughnessFactor=0.08))
    grey = lambda it: np.stack([it, it, it, np.ones_like(it)], 1)
    targets = {}
    for name in ("up", "down", "left", "right", "press"):
        moved = its["key_" + name]
        targets[name] = (moved[which], (normals_of(places + moved, triangles) - normals)[which] * (np.abs(moved).max(1) > 1e-7)[which][:, None])
    file.mesh(
        "hand", dict(POSITION=places[which], NORMAL=normals[which], TANGENT=tangents(places[which], normals[which], uv, corners), TEXCOORD_0=uv, COLOR_0=grey(open_[which])),
        corners, skin, targets,
    )
    file.mesh("phone", dict(POSITION=body, NORMAL=body_normals, COLOR_0=np.concatenate([colours, np.ones((len(colours), 1))], 1), _ROUGHNESS=rough), body_triangles, plastic)
    page, page_uv, page_triangles = phone.page()
    file.mesh("glass", dict(POSITION=page, NORMAL=np.tile([0.0, 0.0, 1.0], (4, 1)), TEXCOORD_0=page_uv), page_triangles, lit)
    file.write(out)
    print(f"{out}: {os.path.getsize(out) / 1e6:.2f} MB; hand {len(corners)} triangles, {len(which)} corners; phone {len(body_triangles)} triangles, {len(body)} corners")
