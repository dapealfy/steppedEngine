#!/usr/bin/env python3
"""Draws a map of what `cargo run --release -p studio-town --example site -- X Z HALF SITE.json` wrote: the ground with its
heights, the sea, roads with their names, paths, lots in the colours of their kinds, and what was planted. It is for
finding free land for a new place, and for seeing what a new place has moved.

    scripts/site-map.py SITE.json OUT.png              all of it, 2 pixels a metre
    scripts/site-map.py SITE.json OUT.png X Z HALF 7   only around X, Z, at 7 pixels a metre, with the numbers of the lots

It needs Pillow.
"""
import json, sys
from PIL import Image, ImageDraw, ImageFont

data = json.load(open(sys.argv[1]))
mx, mz = data["middle"]; half = data["half"]
cx, cz, view = (float(sys.argv[3]), float(sys.argv[4]), float(sys.argv[5])) if len(sys.argv) > 5 else (mx, mz, half)
scale = float(sys.argv[6]) if len(sys.argv) > 6 else 2.0
side = int(2 * view * scale)
image = Image.new("RGB", (side, side), (40, 60, 40))
draw = ImageDraw.Draw(image)
try:
    font = ImageFont.truetype("/System/Library/Fonts/Helvetica.ttc", 11)
    small = ImageFont.truetype("/System/Library/Fonts/Helvetica.ttc", 9)
except OSError:
    font = small = ImageFont.load_default()

def px(x, z):
    return ((x - cx + view) * scale, (z - cz + view) * scale)

# The ground: green by height, blue below the sea.
step, count, heights, sea = data["step"], data["count"], data["heights"], data["sea"] or 0.0
for row in range(count):
    for column in range(count):
        x, z = mx - half + column * step, mz - half + row * step
        if abs(x - cx) > view + step or abs(z - cz) > view + step:
            continue
        h = heights[row * count + column]
        if h < sea:
            colour = (40, 70, 130)
        elif h < sea + 3.3:
            colour = (210, 200, 160)
        else:
            t = max(0.0, min(1.0, (h - 4.0) / 30.0))
            colour = (int(70 + 110 * t), int(110 + 90 * t), int(60 + 60 * t))
        a, b = px(x - step / 2, z - step / 2), px(x + step / 2, z + step / 2)
        draw.rectangle([a, b], fill=colour)
# Heights as numbers every 40 m.
for row in range(0, count, 10):
    for column in range(0, count, 10):
        x, z = mx - half + column * step, mz - half + row * step
        if abs(x - cx) < view and abs(z - cz) < view:
            draw.text(px(x, z), f"{heights[row * count + column]:.1f}", fill=(20, 40, 20), font=small)
colours = {"Compound": (170, 120, 80), "House": (200, 170, 130), "Villa": (235, 235, 225), "Cottage": (180, 160, 140), "Shophouses": (220, 150, 60), "Warung": (230, 190, 60), "MiniMart": (60, 200, 200), "Guesthouse": (200, 140, 200), "Office": (120, 140, 220), "Cafe": (240, 120, 120), "Temple": (250, 90, 40), "Hall": (160, 90, 160), "Billboard": (255, 255, 0), "Unfinished": (130, 130, 130), "Park": (60, 160, 60), "Field": (90, 190, 90), "Square": (190, 190, 190), "Parking": (100, 100, 110), "GasStation": (255, 60, 60), "NightClub": (255, 0, 200), "ClothesShop": (255, 120, 200)}
for path in data["paths"]:
    draw.line([px(*it) for it in path[1]], fill=(150, 130, 100), width=max(1, int(2 * path[0] * scale)))
for name, kind, width, points in data["roads"]:
    line = [px(it[0], it[1]) for it in points]
    draw.line(line, fill=(70, 70, 76), width=max(2, int(width * scale)), joint="curve")
for index, kind, corners, level, street, low, width, depth, inner, front, into in data["lots"]:
    poly = [px(*it) for it in corners]
    draw.polygon(poly, fill=colours.get(kind, (255, 255, 255)), outline=(20, 20, 20))
    if scale >= 3:
        mid = px(sum(it[0] for it in corners) / 4, sum(it[1] for it in corners) / 4)
        draw.text((mid[0] - 12, mid[1] - 5), f"{kind[:4]}{index}", fill=(0, 0, 0), font=small)
for x, z, asset in data["green"]:
    p = px(x, z)
    draw.ellipse([p[0] - 2, p[1] - 2, p[0] + 2, p[1] + 2], outline=(0, 90, 0))
for x, z in data["camps"]:
    p = px(x, z)
    draw.rectangle([p[0] - 2, p[1] - 2, p[0] + 2, p[1] + 2], fill=(255, 255, 255))
for name, kind, width, points in data["roads"]:
    inside = [it for it in points if abs(it[0] - cx) < view and abs(it[1] - cz) < view]
    if inside:
        at = inside[len(inside) // 2]
        draw.text(px(at[0] + 3, at[1] + 3), f"{name} ({kind} {width:.0f} m)", fill=(255, 255, 255), font=font, stroke_width=2, stroke_fill=(0, 0, 0))
for name, x, z, radius, density in data["towns"]:
    a, b = px(x - radius, z - radius), px(x + radius, z + radius)
    draw.ellipse([a, b], outline=(255, 255, 255) if density > 0 else (255, 80, 80))
    draw.text(px(x, z), name, fill=(255, 255, 0), font=font, stroke_width=2, stroke_fill=(0, 0, 0))
grid = 100 if view > 200 else 20
first = lambda v: int((v - view) // grid) * grid
x = first(cx)
while x < cx + view:
    draw.line([px(x, cz - view), px(x, cz + view)], fill=(255, 255, 255, 60), width=1)
    draw.text((px(x, 0)[0] + 2, 2), str(x), fill=(255, 255, 255), font=font, stroke_width=2, stroke_fill=(0, 0, 0))
    x += grid
z = first(cz)
while z < cz + view:
    draw.line([px(cx - view, z), px(cx + view, z)], fill=(255, 255, 255, 60), width=1)
    draw.text((2, px(0, z)[1] + 2), str(z), fill=(255, 255, 255), font=font, stroke_width=2, stroke_fill=(0, 0, 0))
    z += grid
image.save(sys.argv[2])
print(sys.argv[2], image.size)
