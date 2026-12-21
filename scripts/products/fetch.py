#!/usr/bin/env python3
"""Fetches what render.py needs for pictures of food and drinks: models and
light from Poly Haven, all of them CC0, over its API. They go to
assets/downloads/products and are not kept in the repository, unlike the
pictures that are made from them."""

import json
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
TO = ROOT / "assets" / "downloads" / "products"
API = "https://api.polyhaven.com/files/"
MODELS = [
    "Camera_01", "bananas", "carved_wooden_plate", "croissant", "food_apple_01", "food_avocado_01",
    "food_kiwi_01", "food_lime_01", "food_lychee_01", "food_pomegranate_01", "hamburger_buns", "lemon",
    "potted_plant_01", "round_spectacles", "strawberry_chocolate_cake", "tea_set_01", "wine_bottles_01",
    "wooden_bowl_02", "wooden_cutting_board",
]
LIGHTS = ["studio_small_09"]


def read(url):
    request = urllib.request.Request(url, headers={"User-Agent": "Terrain Studio"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        return answer.read()


def main():
    whole = 0
    for name in MODELS:
        folder = TO / name
        if (folder / f"{name}.gltf").exists():
            continue
        file = json.loads(read(API + name))["gltf"]["1k"]["gltf"]
        parts = {f"{name}.gltf": file["url"], **{path: it["url"] for path, it in file["include"].items()}}
        for path, url in parts.items():
            target = folder / path
            target.parent.mkdir(parents=True, exist_ok=True)
            data = read(url)
            whole += len(data)
            target.write_bytes(data)
        print(name, len(parts), "files")
    for name in LIGHTS:
        target = TO / f"{name}.hdr"
        if not target.exists():
            target.parent.mkdir(parents=True, exist_ok=True)
            data = read(json.loads(read(API + name))["hdri"]["1k"]["hdr"]["url"])
            whole += len(data)
            target.write_bytes(data)
            print(name)
    print(f"{whole / 1e6:.0f} MB fetched")


if __name__ == "__main__":
    main()
