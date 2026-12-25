"""Models that others have made, simplified for the club: which pieces of their files are
wanted, how many triangles may stay, and how they stand. Runs inside Blender. What comes
out is kept in a folder, because it takes a while."""

import hashlib
import json
import math
from pathlib import Path

import numpy as np

from kit import linear
from materials import DOWNLOADS, GLASS, GLOWS, HOLES, PLAIN, Material


class Part:
    def __init__(self, material, places, normals, pictures, faces):
        self.material, self.places, self.normals, self.pictures, self.faces = material, places, normals, pictures, faces


class Prop:
    def __init__(self, name, parts):
        self.name, self.parts = name, parts
        every = np.concatenate([it.places for it in parts])
        self.low, self.high = every.min(0), every.max(0)

    @property
    def size(self):
        return self.high - self.low

    def triangles(self):
        return sum(len(it.faces) for it in self.parts)


class Recipe:
    """What is taken from a file. `only` and `without` are pieces of names of its objects.
    `drop` are materials that are left out. It is turned to the left by `turn` degrees and
    its middle is put on the ground, or where `hold` says: its top, or its back."""

    def __init__(self, source, triangles, only=None, without=(), drop=(), turn=0, scale=1.0, hold="ground", side=512,
                 rough=1.0, tint=(1, 1, 1), kinds=None, metal=None, thin=None, picture=None):
        self.source, self.triangles, self.only = source, triangles, only
        self.without, self.drop, self.turn, self.scale, self.hold = without, drop, turn, scale, hold
        self.side, self.rough, self.tint, self.kinds, self.metal = side, rough, tint, kinds or {}, metal
        # Only every so many of its loose pieces stay, and those become larger.
        self.thin = thin
        self.picture = picture

    def key(self):
        about = [self.source, self.triangles, self.only, self.without, self.drop, self.turn, self.scale, self.hold, self.thin, 6]
        return hashlib.md5(json.dumps(about + ["flames 1"] * ("flame" in self.kinds)).encode()).hexdigest()[:12]


R = Recipe
RECIPES = {
    # Seats.
    "bar_stool": R("bar_chair_round_01", 1300, scale=1.06),
    "metal_stool": R("metal_stool_01", 1100, scale=0.88),
    "wood_chair": R("painted_wooden_chair_01", 724),
    "dining_chair": R("dining_chair_02", 2200, side=512),
    "chesterfield": R("sofa_02", 2728, side=1024, tint=(1.1, 0.72, 0.52)),
    "grand_sofa": R("sofa_03", 4200, side=1024, kinds={"fringe": HOLES}),
    "red_sofa": R("Sofa_01", 3000, side=1024, tint=(0.72, 0.075, 0.075)),
    "arm_chair": R("ArmChair_01", 3000, side=512),
    "green_chair": R("GreenChair_01", 2800, side=512),
    "club_chair": R("mid_century_lounge_chair", 3200, side=512),
    "modern_chair": R("modern_arm_chair_01", 2600, side=512),
    "ottoman": R("Ottoman_01", 1500),
    "barber_chair": R("BarberShopChair_01", 3400, side=512),
    "chinese_armchair": R("chinese_armchair", 1900),
    "chinese_sofa": R("chinese_sofa", 704),
    "chinese_stool": R("chinese_stool", 900),
    "bench": R("painted_wooden_bench", 630),
    "garden_table": R("outdoor_table_chair_set_01", 1300, only=["_table"]),
    "garden_chair": R("outdoor_table_chair_set_01", 1700, only=["_chair_01"]),
    # Tables and cabinets.
    "round_table": R("round_wooden_table_01", 1700, scale=0.78),
    "cafe_table": R("round_wooden_table_02", 1200),
    "side_table": R("side_table_tall_01", 1100),
    "tea_table": R("chinese_tea_table", 1400),
    "console_table": R("chinese_console_table", 2400, scale=1.2),
    "commode": R("chinese_commode", 3000, side=1024, scale=0.55),
    "coffee_table": R("gothic_coffee_table", 3000, side=512),
    "barrel": R("wine_barrel_01", 1300),
    "chinese_cabinet": R("chinese_cabinet", 3400, side=1024),
    "gothic_cabinet": R("GothicCabinet_01", 3600, side=1024),
    "tall_cabinet": R("painted_wooden_cabinet_02", 900),
    "drawers": R("vintage_wooden_drawer_01", 1800),
    "bookshelf": R("wooden_bookshelf_worn", 1600),
    "screen": R("chinese_screen_panels", 700),
    # Lamps.
    "chandelier": R("Chandelier_01", 5200, hold="top", kinds={"lamps": GLOWS}),
    "glass_chandelier": R("Chandelier_02", 4600, hold="top", kinds={"bulb": GLOWS}),
    "candle_chandelier": R("Chandelier_03", 5200, hold="top", kinds={"glass": GLOWS}),
    "chinese_lamp": R("chinese_chandelier", 2300, hold="top"),
    "lantern_ring": R("lantern_chandelier_01", 2600, hold="top", drop=("_glass",), kinds={"lamp_": PLAIN, "_lamp": GLOWS}),
    "ship_lamp": R("hanging_industrial_lamp", 1900, hold="top", drop=("glass",)),
    "wall_lamp": R("industrial_wall_lamp", 1300, hold="back", kinds={"glass": GLOWS}),
    "sconce": R("industrial_wall_sconce", 1500, hold="back", kinds={"bulb": GLOWS}),
    "pipe_lamp": R("industrial_pipe_lamp", 1700, drop=("glass",)),
    "street_lamp": R("street_lamp_01", 3000, side=512, kinds={"glass": GLOWS, "bulb": GLOWS}),
    "gooseneck": R("street_lamp_02", 2400, hold="back", kinds={"glass": GLOWS, "bulb": GLOWS}),
    "oil_lamp": R("vintage_oil_lamp", 1500, drop=("glass",), kinds={"flame": GLOWS}),
    "wood_lantern": R("wooden_lantern_01", 1500, kinds={"glass": GLOWS}),
    "brass_lantern": R("Lantern_01", 2200, kinds={"glass": GLOWS}),
    "candles": R("brass_candleholders", 1900, only=["_02"], kinds={"flame": GLOWS}),
    "tall_candles": R("brass_candleholders", 3000, only=["_03"], kinds={"flame": GLOWS}),
    # Things that stand about.
    "television": R("Television_01", 1500),
    "small_television": R("television_02", 1500),
    "boombox": R("boombox", 2000),
    "projector": R("filmstrip_projector_8mm", 4200),
    "grandfather_clock": R("vintage_grandfather_clock_01", 2600, drop=("glass",)),
    "cash_register": R("CashRegister_01", 3000, drop=("glass",)),
    "payphone": R("korean_public_payphone_01", 3400),
    "telephone_clock": R("vintage_telephone_wall_clock", 2600, hold="back", drop=("glass",)),
    "suitcase": R("vintage_suitcase", 1500, only=["_01"]),
    "suitcase_2": R("vintage_suitcase", 1500, only=["_02"]),
    "horse_head": R("horse_head", 2000, scale=1.5),
    "lion_head": R("lion_head", 2600),
    "bull_head": R("bull_head", 2200, scale=1.5),
    "bust": R("marble_bust_01", 2400),
    "cat_statue": R("concrete_cat_statue", 1700, scale=1.5),
    "gold_frame": R("fancy_picture_frame_01", 700, hold="back", drop=("canvas",)),
    "rich_frame": R("fancy_picture_frame_02", 2200, hold="back", drop=("canvas",)),
    "plain_frame": R("hanging_picture_frame_03", 1300, hold="back", drop=("glass", "artwork")),
    "mirror": R("ornate_mirror_01", 1600, hold="back"),
    "goblet": R("brass_goblets", 520, only=["_01"]),
    "pan": R("brass_pan_01", 600, hold="handle"),
    "pot": R("brass_pot_01", 700),
    "low_pot": R("brass_pot_02", 600),
    "tall_vase": R("brass_vase_01", 1400),
    "brass_vase": R("brass_vase_02", 900),
    "ceramic_vase": R("ceramic_vase_01", 900),
    "blue_vase": R("ceramic_vase_02", 900),
    "green_vase": R("ceramic_vase_04", 900),
    "antique_vase": R("antique_ceramic_vase_01", 1000),
    "crate": R("wooden_crate_01", 900),
    "fan": R("ceiling_fan", 1700, hold="top"),
    "castle_door_left": R("large_castle_door", 1500, only=["_left"]),
    "castle_door_right": R("large_castle_door", 1500, only=["_right"]),
    # Plants.
    "ficus": R("potted_plant_01", 2800, without=("pebbles", "_pot"), side=1024, kinds={"leaves": HOLES}, thin=2),
    "bush": R("potted_plant_02", 2000, without=("dirt",), side=1024, kinds={"leaves": HOLES}),
    "fern": R("fern_02", 900, only=["fern_02_b"], side=1024, kinds={"fern_02": HOLES}),
    "calathea": R("calathea_orbifolia_01", 1300, only=["_01_a"], side=1024, kinds={"calathea": HOLES}),
    "anthurium": R("anthurium_botany_01", 1100, only=["_01_b"], side=1024, kinds={"anthurium": HOLES}),
    "pachira": R("pachira_aquatica_01", 3600, only=["_d"], side=1024, kinds={"leaves": HOLES}),
}


def pictures_of(folder):
    """What each material of a file looks like."""
    file = json.loads((folder / "model.gltf").read_text())

    def path(texture):
        if texture is None:
            return None
        return folder / file["images"][file["textures"][texture["index"]]["source"]]["uri"]

    found = {}
    for it in file["materials"]:
        surface = it.get("pbrMetallicRoughness", {})
        arm = path(surface.get("metallicRoughnessTexture"))
        found[it["name"]] = dict(
            colour=path(surface.get("baseColorTexture")), normal=path(it.get("normalTexture")), arm=arm,
            factor=surface.get("baseColorFactor", [1, 1, 1, 1])[:3], mode=it.get("alphaMode", "OPAQUE"),
            rough=surface.get("roughnessFactor", 1.0), metal=surface.get("metallicFactor", 1.0) if arm is None or "arm" in arm.name else 0.0,
        )
    return found


def load(name, library, kept):
    """A prop, simplified, with its materials added to the library."""
    import bpy

    recipe = RECIPES[name]
    folder = DOWNLOADS / recipe.source
    file = Path(kept) / f"{name}-{recipe.key()}.npz"
    if not file.exists():
        pieces = simplify(bpy, folder / "model.gltf", recipe)
        file.parent.mkdir(parents=True, exist_ok=True)
        flat_ = {}
        for k, (material, places, normals, uvs, faces) in enumerate(pieces):
            flat_.update({f"n{k}": np.array(material), f"p{k}": places.astype(np.float32), f"m{k}": normals.astype(np.float32), f"u{k}": uvs.astype(np.float32), f"f{k}": faces.astype(np.int32)})
        np.savez_compressed(file, **flat_)
    held = np.load(file)
    known = pictures_of(folder)
    parts = []
    k = 0
    while f"n{k}" in held:
        source = str(held[f"n{k}"])
        about = known.get(source)
        kind = {"MASK": HOLES, "BLEND": HOLES}.get(about["mode"], PLAIN)
        if "glass" in source:
            kind = GLASS
        for part, as_ in recipe.kinds.items():
            if part in source:
                kind = as_
        own = f"{recipe.source}/{source}/{'-'.join(f'{it:g}' for it in recipe.tint)}"
        if about["colour"] is None or kind in (GLOWS, GLASS):
            colour = tuple(about["factor"]) if about["colour"] is None else (1, 1, 1)
            material = Material(own, colour, None, None, 1.0, kind=kind, rough=0.3 if kind == GLASS else about["rough"], metal=0.0, repeats=False)
        else:
            holes = folder / "alpha.png"
            material = Material(own, about["colour"], about["normal"], about["arm"], 1.0, kind=kind, tint=recipe.tint, side=recipe.side,
                                repeats=False, rough=recipe.rough, metal=recipe.metal if recipe.metal is not None else (None if about["metal"] else 0.0))
            material.alpha = holes if kind == HOLES and holes.exists() else None
        library.add(material)
        parts.append(Part(own, held[f"p{k}"].astype(np.float64), held[f"m{k}"].astype(np.float64), held[f"u{k}"].astype(np.float64), held[f"f{k}"].astype(np.int64)))
        k += 1
    return Prop(name, parts)


def simplify(bpy, path, recipe):
    """Reads a file and takes away what nobody misses."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    new = [it for it in bpy.data.objects if it not in before]
    wanted = []
    for it in new:
        if it.type != "MESH":
            continue
        if recipe.only and not any(part in it.name for part in recipe.only):
            continue
        if any(part in it.name for part in recipe.without):
            continue
        wanted.append(it)
    if recipe.thin:
        for it in wanted:
            if "leaves" in it.name:
                thin(bpy, it, recipe.thin)
    graph = bpy.context.evaluated_depsgraph_get()
    total = sum(sum(len(face.vertices) - 2 for face in it.data.polygons) for it in wanted)
    share = min(1.0, recipe.triangles / max(total, 1))
    spin = math.radians(recipe.turn)
    turn = np.array([[math.cos(spin), -math.sin(spin), 0], [math.sin(spin), math.cos(spin), 0], [0, 0, 1]])
    pieces = {}
    for it in wanted:
        for name, spots in cards(it).items():
            pieces.setdefault(name, []).extend(flame(*spot) for spot in spots)
        bpy.context.view_layer.objects.active = it
        if share < 1:
            # Corners that lie on each other keep pieces from tearing apart.
            weld = it.modifiers.new("weld", "WELD")
            weld.merge_threshold = 0.00005
            less = it.modifiers.new("less", "DECIMATE")
            less.ratio = share
            less.use_collapse_triangulate = True
        graph.update()
        seen = it.evaluated_get(graph)
        mesh = seen.to_mesh()
        mesh.calc_loop_triangles()
        count = len(mesh.loop_triangles)
        if not count:
            seen.to_mesh_clear()
            continue
        loops = np.zeros(count * 3, dtype=np.int64)
        mesh.loop_triangles.foreach_get("loops", loops)
        material = np.zeros(count, dtype=np.int64)
        mesh.loop_triangles.foreach_get("material_index", material)
        corner = np.zeros(len(mesh.loops), dtype=np.int64)
        mesh.loops.foreach_get("vertex_index", corner)
        places = np.zeros(len(mesh.vertices) * 3)
        mesh.vertices.foreach_get("co", places)
        normals = np.zeros(len(mesh.loops) * 3)
        mesh.corner_normals.foreach_get("vector", normals)
        uvs = np.zeros(len(mesh.loops) * 2)
        if mesh.uv_layers.active:
            mesh.uv_layers.active.data.foreach_get("uv", uvs)
        matrix = np.array(it.matrix_world)
        places = places.reshape(-1, 3) @ matrix[:3, :3].T + matrix[:3, 3]
        normals = normals.reshape(-1, 3) @ np.linalg.inv(matrix[:3, :3])
        normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-9)
        uvs = uvs.reshape(-1, 2)
        for number in np.unique(material):
            slot = it.material_slots[number].material if number < len(it.material_slots) else None
            name = slot.name if slot else ""
            # Blender numbers those that it has met before.
            base = name[:-4] if len(name) > 4 and name[-4] == "." and name[-3:].isdigit() and name not in recipe.kinds else name
            if any(part in base for part in recipe.drop) or "flame" in base:
                continue
            mine = loops.reshape(-1, 3)[material == number]
            used, back = np.unique(mine, return_inverse=True)
            pieces.setdefault(base, []).append((places[corner[used]], normals[used], uvs[used], back.reshape(-1, 3)))
        seen.to_mesh_clear()
    for it in new:
        bpy.data.objects.remove(it, do_unlink=True)
    for block in (bpy.data.meshes, bpy.data.materials, bpy.data.images):
        for it in list(block):
            if not it.users:
                block.remove(it)
    joined = []
    for name, group in pieces.items():
        shift, faces = 0, []
        for it in group:
            faces.append(it[3] + shift)
            shift += len(it[0])
        joined.append([name, np.concatenate([it[0] for it in group]), np.concatenate([it[1] for it in group]), np.concatenate([it[2] for it in group]), np.concatenate(faces)])
    if not joined:
        raise SystemExit(f"nothing is left of {path}")
    every = np.concatenate([it[1] for it in joined])
    low, high = every.min(0), every.max(0)
    middle = 0.5 * (low + high)
    at = {"ground": (middle[0], middle[1], low[2]), "top": (middle[0], middle[1], high[2]), "back": (middle[0], high[1], middle[2]), "handle": (middle[0], high[1], low[2])}[recipe.hold]
    for it in joined:
        it[1] = ((it[1] - at) * recipe.scale) @ turn.T
        it[2] = it[2] @ turn.T
    return joined


def cards(it):
    """Where a model has flames, which are pictures on cards that cross each other: their
    middles, and where they begin and end, for each material."""
    matrix = np.array(it.matrix_world)
    found = {}
    for face in it.data.polygons:
        slot = it.material_slots[face.material_index].material if face.material_index < len(it.material_slots) else None
        if slot is None or "flame" not in slot.name:
            continue
        places = np.array([it.data.vertices[k].co[:] for k in face.vertices]) @ matrix[:3, :3].T + matrix[:3, 3]
        low, high = places.min(0), places.max(0)
        x, y = 0.5 * (low + high)[:2]
        spots = found.setdefault(slot.name.split(".")[0], [])
        if not any(math.hypot(x - other[0], y - other[1]) < 0.01 for other in spots):
            spots.append((x, y, low[2], high[2]))
    return found


def flame(x, y, low, high, sides=8):
    """A flame of wax or oil: narrow at its foot, and pointed. Its picture says how far up
    each corner is."""
    up = np.array([0.0, 0.07, 0.16, 0.28, 0.42, 0.58, 0.76, 0.90, 1.0])
    wide = np.array([0.16, 0.50, 0.80, 1.0, 0.95, 0.72, 0.40, 0.17, 0.0])
    tall = 1.2 * (high - low)
    angles = np.arange(sides) * 2 * math.pi / sides
    ring = np.stack([np.cos(angles), np.sin(angles)], axis=1)
    slopes = np.gradient(0.17 * wide, up)
    places, normals, uvs = [], [], []
    for t, r, s in zip(up, wide, slopes):
        places.append(np.column_stack([np.array((x, y)) + 0.17 * tall * r * ring, np.full(sides, low + tall * t)]))
        n = np.column_stack([ring, np.full(sides, -s)])
        normals.append(n / np.linalg.norm(n, axis=1, keepdims=True))
        uvs.append(np.column_stack([np.zeros(sides), np.full(sides, t)]))
    faces = []
    for k in range(len(up) - 1):
        for i in range(sides):
            j = (i + 1) % sides
            faces.append((k * sides + i, k * sides + j, (k + 1) * sides + j))
            if k < len(up) - 2:
                faces.append((k * sides + i, (k + 1) * sides + j, (k + 1) * sides + i))
    return np.concatenate(places), np.concatenate(normals), np.concatenate(uvs), np.array(faces)


def thin(bpy, it, keep):
    """Leaves out loose pieces, as leaves are, and makes the others larger."""
    import bmesh

    mesh = bmesh.new()
    mesh.from_mesh(it.data)
    mesh.verts.ensure_lookup_table()
    seen, islands = set(), []
    for v in mesh.verts:
        if v.index in seen:
            continue
        stack, island = [v], []
        seen.add(v.index)
        while stack:
            here = stack.pop()
            island.append(here)
            for edge in here.link_edges:
                other = edge.other_vert(here)
                if other.index not in seen:
                    seen.add(other.index)
                    stack.append(other)
        islands.append(island)
    if len(islands) > 12:
        gone = []
        for k, island in enumerate(islands):
            if k % keep:
                gone += island
                continue
            middle = sum((v.co for v in island), island[0].co * 0) / len(island)
            for v in island:
                v.co = middle + (v.co - middle) * (1 + 0.28 * (keep - 1))
        bmesh.ops.delete(mesh, geom=gone, context="VERTS")
    mesh.to_mesh(it.data)
    mesh.free()


def sits(prop, cache={}):
    """Where people sit on a model whose front looks to -y: the middle of their hips on
    each seat, and where their left and their right arm can rest, if anywhere: how far
    from the middle, and how high above the seat. Then the same for the top of the back
    beside them: how high above the seat, and how far behind the hips. All of it is found
    by feeling from above where the seat ends, where its back begins, and what is beside
    it."""
    if prop.name in cache:
        return cache[prop.name]
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree

    places, faces, first = [], [], 0
    for part in prop.parts:
        places.append(part.places)
        faces += (np.asarray(part.faces) + first).tolist()
        first += len(part.places)
    tree = BVHTree.FromPolygons([Vector(it) for it in np.concatenate(places)], faces)
    wide = prop.high[0] - prop.low[0]
    middle = 0.5 * (prop.low[0] + prop.high[0])

    def top(x, y):
        hit = tree.ray_cast(Vector((x, y, 3.0)), Vector((0, 0, -1)))[0]
        return hit.z if hit else 0.0

    def rest(x, y, level, way):
        """The arm of a chair at one side of a seat."""
        felt = []
        for ahead in (0.10, 0.18, 0.26):
            outward = np.arange(0.18, 0.60, 0.015)
            fits = np.array([0.09 < top(x + way * it, y - ahead) - level < 0.42 for it in outward])
            if fits.any():
                first = int(np.argmax(fits))
                # What is broad is only used where it begins.
                run = [it for it, fit in zip(outward[first : first + 9], fits[first : first + 9]) if fit]
                felt.append((float(np.mean(run)), float(np.median([top(x + way * it, y - ahead) - level for it in run]))))
        return np.median(felt, 0).round(3).tolist() if len(felt) > 1 else None

    def ridge(x, y, level, way):
        """The top of the back, or of the cushions in front of it, at one side of a seat, as
        far as an arm reaches."""
        felt = []
        for outward in np.arange(0.30, 0.68, 0.06):
            behind = np.arange(0.10, 0.37, 0.02)
            tops = np.array([top(x + way * outward, y + it) - level for it in behind])
            # In the middle of what is about as high as its highest place.
            felt.append((float(tops.max()), float(np.mean(behind[tops > tops.max() - 0.02]))))
        felt = np.array(felt)
        high, behind = np.median(felt[-3:], 0)
        even = felt[:, 0].min() > high - 0.12 and felt[:, 0].max() < high + 0.05
        return [round(float(high), 3), round(float(behind), 3)] if even and high > 0.2 else None

    found = []
    for x in (0.0,) if wide < 1.2 else (-0.23 * wide, 0.23 * wide) if wide < 2.0 else (-0.3 * wide, 0.0, 0.3 * wide):
        ys = np.arange(prop.low[1] + 0.03, prop.high[1], 0.02)
        tops = []
        for y in ys:
            tops.append(top(x + middle, y))
        tops = np.array(tops)
        seat = np.flatnonzero((tops > 0.27) & (tops < 0.92 if len(ys) < 24 else tops < 0.62))
        if not len(seat):
            continue
        front = seat[0]
        level = float(np.median(tops[seat[: max(1, len(seat) // 2)]]))
        behind = np.flatnonzero(tops[front:] > level + 0.17)
        back = ys[front + behind[0]] if len(behind) else ys[seat[-1]] + 0.06
        # On a deep seat they sit so far ahead that their knees are in front of it.
        at = (x + middle, float(min(back - 0.17, ys[front] + 0.32)), level)
        arms = [rest(*at, 1), rest(*at, -1)]
        found.append((at, arms, [None if arm else ridge(*at, way) for arm, way in zip(arms, (1, -1))]))
    cache[prop.name] = found
    return found


def average(material, cache={}):
    """The colour that a material throws around, in linear light."""
    import bpy

    if material.albedo is not None:
        return np.asarray(material.albedo, float)
    if isinstance(material.colour, tuple):
        return np.asarray(material.colour, float) * material.tint
    path = str(material.colour)
    if path not in cache:
        image = bpy.data.images.load(path)
        image.scale(16, 16)
        pixels = np.array(image.pixels[:]).reshape(-1, 4)
        cache[path] = linear(pixels[:, :3]).mean(0)
        bpy.data.images.remove(image)
    return np.clip(cache[path] * material.tint, 0, 0.9)
