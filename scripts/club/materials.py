"""What the night club is made of. Every material has a picture that somebody scanned, or
one that drawings.py has drawn, and says how large that is and how it takes the light."""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DOWNLOADS = ROOT / "assets" / "downloads"
DRAWN = ROOT / "assets" / "town" / "club"

# How the renderer treats a material. Matches club.wgsl.
PLAIN, HOLES, GLOWS, GLASS, VELVET, MIRROR, SCREEN, WATER = range(8)


class Material:
    def __init__(self, name, colour, normal=None, arm=None, size=1.0, kind=PLAIN, tint=(1, 1, 1), rough=1.0,
                 metal=None, relief=1.0, side=1024, repeats=True, albedo=None):
        self.name = name
        self.colour, self.normal, self.arm = colour, normal, arm
        # How many metres a picture covers, or 1 where a model brings its own coordinates.
        self.size = size
        self.kind = kind
        self.tint = tint
        # Its roughness is multiplied by this, and how much of it is metal if that is known.
        # The three have another meaning for a screen, see `sheet`.
        self.rough, self.metal = rough, metal
        self.relief = relief
        self.side, self.repeats = side, repeats
        # The colour that it throws around in the room, worked out from its picture if none is given.
        self.albedo = albedo
        self.number = -1


def scan(name, source, size, **more):
    folder = DOWNLOADS / source
    return Material(name, folder / "Diffuse.jpg", folder / "nor_gl.jpg", folder / "arm.jpg", size, **more)


def drawn(name, size, source=None, holes=False, **more):
    source = source or name
    colour = DRAWN / f"{source}.png" if holes else DRAWN / f"{source}.jpg"
    normal, arm = DRAWN / f"{source}-normal.png", DRAWN / f"{source}-arm.png"
    more.setdefault("kind", HOLES if holes else PLAIN)
    return Material(name, colour, normal if normal.exists() else None, arm if arm.exists() else None, size, **more)


def sheet(name, columns, rows, beat=0):
    """Pictures for a screen, side by side and one above the other: a film with so many of
    them in a beat of the music, or numbers that count down, one a second. The film that
    follows a countdown has to be the next material."""
    return drawn(name, 1.0, kind=SCREEN, repeats=False, rough=columns, metal=rows, relief=beat)


def flat(name, colour, rough=0.6, metal=0.0, **more):
    """One colour all over, without a picture. Colours are linear."""
    return Material(name, colour, None, None, 1.0, rough=rough, metal=metal, **more)


class Library(dict):
    """Materials by name. Those of models join as the models are loaded."""

    def add(self, material):
        if material.name in self:
            return self[material.name]
        material.number = len(self)
        self[material.name] = material
        return material

    def ordered(self):
        return sorted(self.values(), key=lambda it: it.number)


def library():
    all_of_them = Library()
    for it in (
        # Walls.
        scan("brick", "medieval_red_brick", 2.0, tint=(0.92, 0.84, 0.78)),
        scan("brick_plaster", "red_brick_plaster_patch_02", 1.8),
        scan("old_plaster", "damaged_plaster", 1.85, tint=(0.9, 0.84, 0.74)),
        scan("blue", "blue_plaster_weathered", 2.0),
        scan("red", "red_plaster_weathered", 2.0, tint=(0.95, 0.8, 0.75)),
        scan("worn", "worn_plaster_wall", 1.8, tint=(0.88, 0.84, 0.75)),
        scan("mossy_plaster", "worn_mossy_plasterwall", 2.6),
        scan("mossy_stone", "mossy_stone_wall", 2.0),
        scan("stone", "rustic_stone_wall", 1.8),
        # Floors.
        scan("herringbone", "herringbone_brick_03", 1.98, rough=0.75),
        scan("brick_floor", "worn_brick_floor", 2.0, rough=0.8),
        scan("dance_floor", "old_wooden_floor_02", 2.03, tint=(0.42, 0.36, 0.34), rough=0.38, relief=0.6),
        scan("dark_floor", "old_wooden_floor_02", 2.03, tint=(0.6, 0.5, 0.45), rough=0.6),
        scan("deck", "weathered_planks", 2.0, tint=(0.9, 0.84, 0.78)),
        scan("checker", "floor_tiles_06", 3.0, rough=0.7),
        scan("mosaic", "marble_mosaic_tiles", 1.6, rough=0.6),
        scan("terracotta", "terracotta_floor_tiles", 2.08, rough=0.7),
        scan("cobble", "mossy_cobblestone", 2.0),
        # Wood, metal, cloth.
        scan("beam", "dark_wooden_planks", 2.0, tint=(0.75, 0.68, 0.62)),
        scan("ceiling", "dark_wooden_planks", 2.4, tint=(0.62, 0.55, 0.5)),
        scan("panel", "wooden_panels", 2.1, tint=(0.8, 0.66, 0.58), rough=0.8),
        scan("timber", "weathered_peeling_timber", 1.1),
        scan("green_planks", "green_rough_planks", 1.5),
        scan("red_planks", "green_rough_planks", 1.5, tint=(1.6, 0.42, 0.34)),
        scan("black_planks", "black_painted_planks", 1.6, rough=0.8),
        scan("wood", "wood_cabinet_worn_long", 1.0, tint=(0.7, 0.58, 0.5), rough=0.8),
        scan("counter", "wood_cabinet_worn_long", 1.0, tint=(0.34, 0.27, 0.24), rough=0.35, relief=0.5),
        scan("red_iron", "rusty_painted_metal", 2.2, tint=(1.0, 0.72, 0.66), metal=0.0),
        scan("rust", "rusty_metal_04", 2.0, metal=0.35),
        scan("shingles", "roof_slates_02", 3.0),
        scan("velvet", "velour_velvet", 0.55, kind=VELVET, tint=(0.80, 0.045, 0.05), relief=0.5, side=512),
        # Drawn ones.
        drawn("tin", 1.2, metal=0.8),
        drawn("tin_red", 1.2, "tin", metal=0.35, tint=(1.5, 0.42, 0.34)),
        drawn("star_tiles", 1.6),
        drawn("octagons", 1.6),
        drawn("peeling", 1.5, tint=(0.80, 0.72, 0.60)),
        drawn("gilt", 1.6, tint=(0.92, 0.80, 0.66)),
        drawn("lattice", 0.96),
        drawn("leaves", 1.0, holes=True, repeats=False),
        drawn("carved", 1.0),
        drawn("books", 1.0),
        drawn("rugs", 1.0, repeats=False),
        drawn("posters", 1.0, repeats=False),
        drawn("signs", 1.0, repeats=False),
        drawn("labels", 1.0, repeats=False, rough=1.0),
        drawn("umbrella", 1.0, repeats=False),
        drawn("murals", 1.0, holes=True, repeats=False),
        sheet("screens", 2, 2),
        sheet("film", 4, 6, beat=6),
        # Plain ones.
        flat("black", (0.012, 0.012, 0.013), 0.45),
        flat("black_iron", (0.022, 0.021, 0.021), 0.42, 0.6),
        flat("steel", (0.42, 0.42, 0.44), 0.32, 0.95),
        flat("brass", (0.62, 0.40, 0.14), 0.30, 0.95),
        flat("gold", (0.80, 0.50, 0.16), 0.38, 0.85),
        flat("copper", (0.66, 0.28, 0.16), 0.30, 0.95),
        flat("white", (0.62, 0.60, 0.56), 0.6),
        flat("cream", (0.55, 0.47, 0.34), 0.6),
        flat("lacquer", (0.28, 0.018, 0.014), 0.22),
        flat("lacquer_green", (0.02, 0.10, 0.06), 0.25),
        flat("leather", (0.055, 0.026, 0.016), 0.38),
        flat("red_leather", (0.23, 0.012, 0.012), 0.36),
        flat("rubber", (0.02, 0.02, 0.02), 0.8),
        flat("cord", (0.03, 0.028, 0.026), 0.8),
        flat("paper", (0.62, 0.55, 0.42), 0.85),
        flat("mirror_black", (0.010, 0.009, 0.010), 0.05),
        flat("green_tiles", (0.03, 0.16, 0.10), 0.22),
        flat("statue", (0.66, 0.65, 0.61), 0.75),
        flat("leafy", (0.045, 0.10, 0.022), 0.6),
        flat("soil", (0.035, 0.024, 0.016), 0.95),
        flat("water", (0.010, 0.022, 0.018), 0.05, kind=WATER),
        flat("falling", (0.70, 0.82, 0.84), 0.10, kind=GLASS),
        flat("glow", (1.0, 1.0, 1.0), 1.0, kind=GLOWS),
        flat("glass", (0.85, 0.92, 0.90), 0.06, kind=GLASS),
        # Thin and clear, in windows and doors.
        flat("pane", (0.80, 0.88, 0.82), 0.04, kind=GLASS, relief=0.12),
        flat("bottle", (0.75, 0.85, 0.75), 0.05, kind=PLAIN),
        flat("mirror", (0.72, 0.74, 0.74), 0.04, kind=MIRROR),
        flat("mirror_ball", (0.82, 0.83, 0.85), 0.05, kind=MIRROR),
    ):
        all_of_them.add(it)
    return all_of_them
