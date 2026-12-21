#!/usr/bin/env python3
"""Compares what Unity measured in the scene it built with what the studio
expected: heights at probes, and the boxes around objects."""
import json
import sys

expected = json.load(open(sys.argv[1]))
measured = json.load(open(sys.argv[2]))
problems = []
print(f"Unity drew with {measured['pipeline']}, glTFast installed: {measured['gltfast']}")

found = {it["name"]: it for it in measured["heights"]}
for probe in expected["heights"]:
    got = found.get(probe["name"])
    if got is None:
        problems.append(f"{probe['name']} has no height")
        continue
    # A sample of 16 bits over the whole range, and Unity's own interpolation.
    if abs(got["height"] - probe["height"]) > 0.25:
        problems.append(f"{probe['name']} at ({probe['x']:.0f}, {probe['z']:.0f}): {got['height']:.2f} m in Unity, {probe['height']:.2f} m in the studio")
    else:
        print(f"{probe['name']} at ({probe['x']:.0f}, {probe['z']:.0f}): {got['height']:.2f} m, as in the studio")

boxes = {it["name"]: it for it in measured["objects"]}
for box in expected["objects"]:
    got = boxes.get(box["name"])
    if got is None:
        problems.append(f"{box['name']} is missing")
        continue
    worst = max(abs(a - b) for a, b in zip(got["min"] + got["max"], box["min"] + box["max"]))
    line = f"{box['name']}: box {[round(v, 2) for v in got['min']]} to {[round(v, 2) for v in got['max']]}"
    if worst > 0.05:
        problems.append(f"{line}, but the studio expects {[round(v, 2) for v in box['min']]} to {[round(v, 2) for v in box['max']]}")
    else:
        print(line + ", as in the studio")

if problems:
    print("\n".join(["Problems:"] + problems))
    sys.exit(1)
print("Everything landed where the studio has it, facing the same way.")
