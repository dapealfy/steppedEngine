"""Works out how light falls in the club, and writes the club down for the game.

Cycles measures the light in every corner, on a fine grid over the large walls and floors,
and in the air of the rooms, for people and things that move. It does so twice: for the
lamps, and in one go for three kinds of light that change while one plays: the sky, and two
sets of lamps over the dance floor."""

import json
import math
import time

import bpy
import numpy as np

import kit as kits
import look
from materials import GLASS, GLOWS, HOLES, MIRROR, ROOT, SCREEN
from plan import VIEWS
from props import average

SIDE = 2048
OUT = ROOT / "assets" / "downloads" / "club"
SMALL = ROOT / "assets" / "town" / "club"
# The grid in the air: its first place, how far apart its places are, and how many.
AIR_LOW, AIR_STEP, AIR = np.array((-14.4, -1.5, 0.35)), np.array((0.9, 0.9, 0.85)), (33, 51, 16)
WAYS = np.array(((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)), float)


def everything(heap, library, told, samples=192):
    corners, faces, about = heap.joined()
    corners, owner, triangles, known = kits.welded(corners, faces, about)
    ordered = library.ordered()
    kinds = np.array([it.kind for it in ordered])
    told(f"{len(corners)} corners, {len(triangles)} triangles")
    counted(ordered, triangles, known, told)

    # Where each large patch lies in the light map.
    density = 40.0
    while True:
        sizes = [(math.ceil(w * density * math.sqrt(f)) + 1, math.ceil(h * density * math.sqrt(f)) + 1) for (w, h), f in zip(heap.patches, heap.finer)]
        spots = kits.pack(sizes, SIDE) if max(max(it) for it in sizes) < SIDE - 8 else None
        if spots:
            break
        density *= 0.97
    told(f"light map: {density:.1f} texels per metre, {sum(w * h for w, h in sizes) / SIDE ** 2:.0%} used")
    flat = owner[:, 2] >= 0
    texel = np.zeros((len(corners), 2))
    of = owner[flat, 2]
    extent, corner, size = np.array(heap.patches), np.array(spots, float), np.array(sizes, float)
    texel[flat] = corner[of] + corners[flat, 12:14] / extent[of] * size[of]

    # Everything else is measured in its corners, a little way into its faces.
    lit = ~np.isin(kinds[owner[:, 0]], (GLOWS, GLASS))
    own = np.flatnonzero(lit & ~flat)
    middles = corners[triangles, :3].mean(1)
    inner, count = np.zeros((len(corners), 3)), np.zeros(len(corners))
    for k in range(3):
        np.add.at(inner, triangles[:, k], middles)
        np.add.at(count, triangles[:, k], 1)
    inner = inner[own] / np.maximum(count[own], 1)[:, None] - corners[own, :3]
    far = np.maximum(np.linalg.norm(inner, axis=1), 1e-9)
    places = corners[own, :3] + inner / far[:, None] * np.minimum(0.25 * far, 0.02)[:, None] + corners[own, 3:6] * 0.004
    ways = corners[own, 3:6]
    ways = np.where(np.linalg.norm(ways, axis=1, keepdims=True) > 0.5, ways, (0.0, 0.0, 1.0))
    # Leaves let light through, and take it from both sides.
    leaves = kinds[owner[own, 0]] == HOLES
    ways = np.where((leaves & (ways[:, 2] < 0))[:, None], -ways, ways)
    key = np.concatenate([np.round(places * 160), np.round(ways * 5)], axis=1).astype(np.int64)
    key = np.ascontiguousarray(key).view(np.dtype((np.void, 48)))
    _, first, back = np.unique(key, return_index=True, return_inverse=True)
    back = back.ravel()
    places, ways = places[first], ways[first]
    air = np.stack(np.meshgrid(*[np.arange(it) for it in AIR], indexing="ij"), axis=-1).reshape(-1, 3) * AIR_STEP + AIR_LOW
    solid = buried(corners, triangles, known, kinds, air)
    told(f"measuring in {len(places)} corners and {len(air)} places in the air, of which {solid.sum()} are inside something")
    measured = np.concatenate([places, np.repeat(air, 6, 0)])
    towards = np.concatenate([ways, np.tile(WAYS, (len(air), 1))])

    # Two runs over the same places.
    scene = prepared(heap, library, ordered, kinds, corners, triangles, known, samples)
    patches = np.flatnonzero(flat[triangles[:, 0]] & lit[triangles[:, 0]])
    target, image, rows = measuring(scene, corners, triangles[patches], texel, measured, towards)
    results = []
    for name, groups, sky in (("lamps", {"lamps": (1, 1, 1)}, 0), ("sky and washes", {"wash_a": (0, 1, 0), "wash_b": (0, 0, 1)}, 1)):
        light = run(scene, heap, target, image, groups, sky)
        # A GPU that runs out of memory hands back black pictures without a word.
        dots = light[SIDE:].reshape(-1, 3)[: len(measured)]
        bright = float((dots.max(1) > 1e-5).mean())
        told(f"{name} done, {bright:.0%} of all places have light")
        # The sky and the dance floor only light a part of the rooms.
        if bright < (0.2 if sky else 0.6):
            raise RuntimeError(f"only {bright:.0%} of all places have light of the {name}: the GPU gave up. Close what else needs memory, and try again.")
        results.append(light)
    maps = cleaned([it[:SIDE] for it in results], sizes, spots)
    dots = [it[SIDE:].reshape(-1, 3)[: len(measured)].copy() for it in results]
    for it in dots:
        it[: len(places)] = evened(places, ways, it[: len(places)])
    told("noise taken out")

    # How much of the open sky is left, for a surface that faces that way.
    def open_sky(n):
        return 0.5 + 0.5 * n[:, 2] + 0.16 * (0.5 - 0.5 * n[:, 2])

    normals = np.zeros((len(sizes), 3))
    normals[of] = corners[flat, 3:6]
    for (w, h), (x, y), n in zip(sizes, spots, normals):
        maps[1][y - 2:y + h + 2, x - 2:x + w + 2, 0] /= max(open_sky(n[None])[0], 0.12)
    dots[1][:, 0] /= np.maximum(open_sky(towards), 0.12)

    light = np.zeros((len(corners), 6))
    light[own, :3], light[own, 3:] = dots[0][: len(places)][back], dots[1][: len(places)][back]
    kept = [it[len(places):].reshape(*AIR, 6, 3) for it in dots]
    kept = [filled(it, solid.reshape(AIR)) for it in kept]
    write(heap, ordered, corners, owner, triangles, known, texel, flat, light, maps, kept, told)


def counted(ordered, triangles, known, told):
    """Where the triangles go."""
    rooms = "street garden bar lounge stairs hall mirrors cinema velvet roof shell".split()
    told("triangles by room: " + ", ".join(f"{rooms[r]} {int((known[:, 1] == r).sum() / 1000)}k" for r in range(len(rooms))))
    told("by size: " + ", ".join(f"{int((known[:, 3] == r).sum() / 1000)}k" for r in range(4)))
    sums = np.bincount(known[:, 0], minlength=len(ordered))
    told("by material: " + ", ".join(f"{ordered[k].name.split('/')[0]} {sums[k] / 1000:.0f}k" for k in np.argsort(-sums)[:26]))


def buried(corners, triangles, known, kinds, air):
    """Which places in the air are inside walls or furniture: most ways lead to a back."""
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree

    firm = triangles[(known[:, 2] >= 0) | (known[:, 3] == 0) & ~np.isin(kinds[known[:, 0]], (GLOWS, GLASS, HOLES))]
    used, back = np.unique(firm, return_inverse=True)
    tree = BVHTree.FromPolygons([Vector(it) for it in corners[used, :3]], back.reshape(-1, 3).tolist())
    ways = [Vector(it).normalized() for it in ((1, 0.13, 0.11), (-1, 0.09, 0.17), (0.12, 1, -0.13), (0.07, -1, 0.15), (0.11, 0.05, 1), (0.16, -0.12, -1), (0.7, 0.7, 0.2), (-0.7, -0.6, 0.3))]
    inside = np.zeros(len(air), bool)
    for k, at in enumerate(air):
        at = Vector(at)
        backs = 0
        for way in ways:
            _, normal, _, _ = tree.ray_cast(at, way)
            backs += normal is not None and normal.dot(way) > 0
        inside[k] = backs >= 4
    return inside


def prepared(heap, library, ordered, kinds, corners, triangles, known, samples):
    """The club in plain colours, as light sees it."""
    scene = look.scene(samples)
    scene.cycles.use_adaptive_sampling = False
    scene.cycles.use_denoising = False
    scene.cycles.max_bounces = scene.cycles.diffuse_bounces = 5
    scene.cycles.sample_clamp_indirect = 2.0
    scene.cycles.caustics_reflective = scene.cycles.caustics_refractive = False
    scene.render.use_persistent_data = False
    seen = ~np.isin(kinds[known[:, 0]], (GLOWS, GLASS))
    faces = np.concatenate([triangles[seen], triangles[seen][:, 2:3]], axis=1)
    used, back = np.unique(faces, return_inverse=True)
    mesh = look.mesh_of("club", corners[used], back.reshape(faces.shape), known[seen], uv=False)
    tint = mesh.color_attributes.new("tint", "FLOAT_COLOR", "POINT")
    tints = corners[used, 8:12].astype(np.float32)
    tints[:, 3] = 1
    tint.data.foreach_set("color", tints.ravel())
    needed = set(np.unique(known[seen, 0]).tolist())
    for it in ordered:
        if it.number not in needed:
            mesh.materials.append(None)
            continue
        colour = np.clip(average(it), 0.0, 0.85)
        if it.kind == MIRROR:
            colour = np.array((0.4, 0.4, 0.4))
        if it.kind == SCREEN:
            colour = np.array((0.05, 0.05, 0.05))
        it.thrown = colour
        m = bpy.data.materials.new(f"plain {it.number}")
        m.use_nodes = True
        tree = m.node_tree
        tree.nodes.clear()
        out, body, vertex, mix = (tree.nodes.new(kind) for kind in ("ShaderNodeOutputMaterial", "ShaderNodeBsdfDiffuse", "ShaderNodeVertexColor", "ShaderNodeMix"))
        vertex.layer_name = "tint"
        mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
        mix.clamp_result = True
        mix.inputs["Factor"].default_value = 1.0
        mix.inputs[6].default_value = (*colour, 1)
        tree.links.new(vertex.outputs["Color"], mix.inputs[7])
        grey = tree.nodes.new("ShaderNodeRGBToBW")
        grey.name = "grey"
        tree.links.new(mix.outputs[2], grey.inputs[0])
        tree.links.new(mix.outputs[2], body.inputs["Color"])
        end = body.outputs[0]
        if it.kind == HOLES:
            clear, half = tree.nodes.new("ShaderNodeBsdfTransparent"), tree.nodes.new("ShaderNodeMixShader")
            half.inputs[0].default_value = 0.55
            tree.links.new(clear.outputs[0], half.inputs[1])
            tree.links.new(end, half.inputs[2])
            end = half.outputs[0]
        tree.links.new(end, out.inputs[0])
        mesh.materials.append(m)
    scene.collection.objects.link(bpy.data.objects.new("club", mesh))
    ground = bpy.data.meshes.new("ground")
    ground.from_pydata([(-90, -90, -0.01), (90, -90, -0.01), (90, 120, -0.01), (-90, 120, -0.01)], [], [(0, 1, 2, 3)])
    earth = bpy.data.materials.new("ground")
    earth.use_nodes = True
    earth.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.16, 0.16, 0.16, 1)
    earth.node_tree.nodes["Principled BSDF"].inputs["Specular IOR Level"].default_value = 0.0
    ground.materials.append(earth)
    scene.collection.objects.link(bpy.data.objects.new("ground", ground))
    return scene


def measuring(scene, corners, triangles, texel, places, ways):
    """What Cycles bakes onto: the large patches again, just in front of themselves, and a
    tiny triangle for every other place. No ray ever meets them."""
    rows = math.ceil(len(places) / SIDE)
    high = SIDE + rows
    used, back = np.unique(triangles, return_inverse=True)
    points = corners[used, :3] + corners[used, 3:6] * 0.004
    normals = corners[used, 3:6]
    uv = texel[used] / (SIDE, high)
    # One texel each, whose middle is the middle of its triangle.
    n = len(places)
    first = np.cross(ways, np.where(np.abs(ways[:, 2:3]) < 0.9, (0.0, 0.0, 1.0), (1.0, 0.0, 0.0)))
    first /= np.linalg.norm(first, axis=1, keepdims=True)
    second = np.cross(ways, first)
    k = np.arange(n)
    middle = np.stack([k % SIDE + 0.5, SIDE + k // SIDE + 0.5], axis=1)
    small = 0.0015
    tiny, where = [], []
    for angle in (90, 210, 330):
        c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
        tiny.append(places + small * (c * first + s * second))
        where.append((middle + 0.86 * np.array((c, s))) / (SIDE, high))
    points = np.concatenate([points, np.stack(tiny, axis=1).reshape(-1, 3)])
    normals = np.concatenate([normals, np.repeat(ways, 3, 0)])
    uv = np.concatenate([uv, np.stack(where, axis=1).reshape(-1, 2)])
    faces = np.concatenate([back.reshape(-1, 3), np.arange(3 * n).reshape(-1, 3) + len(used)])
    mesh = bpy.data.meshes.new("measured")
    mesh.vertices.add(len(points))
    mesh.vertices.foreach_set("co", points.astype(np.float32).ravel())
    mesh.loops.add(faces.size)
    mesh.loops.foreach_set("vertex_index", faces.astype(np.int32).ravel())
    mesh.polygons.add(len(faces))
    mesh.polygons.foreach_set("loop_start", np.arange(0, faces.size, 3, dtype=np.int32))
    mesh.polygons.foreach_set("use_smooth", np.ones(len(faces), bool))
    layer = mesh.uv_layers.new(name="light")
    layer.data.foreach_set("uv", uv[faces.ravel()].astype(np.float32).ravel())
    mesh.update(calc_edges=True)
    mesh.normals_split_custom_set_from_vertices(normals.astype(np.float32))
    own = bpy.data.objects.new("measured", mesh)
    scene.collection.objects.link(own)
    for ray in ("diffuse", "glossy", "transmission", "volume_scatter", "shadow"):
        setattr(own, f"visible_{ray}", False)
    image = bpy.data.images.new("light", SIDE, high, alpha=False, float_buffer=True)
    image.colorspace_settings.name = "Non-Color"
    m = bpy.data.materials.new("measured")
    m.use_nodes = True
    tree = m.node_tree
    tree.nodes.clear()
    out, body, picture = (tree.nodes.new(kind) for kind in ("ShaderNodeOutputMaterial", "ShaderNodeBsdfDiffuse", "ShaderNodeTexImage"))
    body.inputs["Color"].default_value = (0.8, 0.8, 0.8, 1)
    picture.image = image
    tree.links.new(body.outputs[0], out.inputs[0])
    tree.nodes.active = picture
    mesh.materials.append(m)
    return own, image, rows


def run(scene, heap, target, image, groups, sky):
    """One bake, with some of the lamps, and with or without the sky, which counts as red."""
    lamps = look.lamps(heap, groups)
    world = bpy.data.worlds.new("sky")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (sky, 0, 0, 1)
    scene.world = world
    # Three lights in three colours must not mix.
    for m in bpy.data.materials:
        if m.use_nodes and "grey" in m.node_tree.nodes:
            tree = m.node_tree
            body = next(it for it in tree.nodes if it.bl_idname == "ShaderNodeBsdfDiffuse")
            source = tree.nodes["grey"].outputs[0] if sky else tree.nodes["grey"].inputs[0].links[0].from_socket
            tree.links.new(source, body.inputs["Color"])
    bpy.ops.object.select_all(action="DESELECT")
    target.select_set(True)
    bpy.context.view_layer.objects.active = target
    bpy.ops.object.bake(type="DIFFUSE", pass_filter={"DIRECT", "INDIRECT"}, margin=2, margin_type="EXTEND", use_clear=True, target="IMAGE_TEXTURES", uv_layer="light")
    wide, high = image.size
    pixels = np.empty(wide * high * 4, np.float32)
    image.pixels.foreach_get(pixels)
    for it in lamps:
        light = it.data
        bpy.data.objects.remove(it, do_unlink=True)
        bpy.data.lights.remove(light)
    return np.nan_to_num(pixels.reshape(high, wide, 4)[:, :, :3]).astype(np.float64)


def denoised(pictures):
    """Takes the noise out of pictures of one size, with the denoiser that Blender brings
    along: it leaves the edges of shadows where they are."""
    high, wide = pictures[0].shape[:2]
    scene = bpy.data.scenes.new("denoiser")
    camera = bpy.data.objects.new("nobody", bpy.data.cameras.new("nobody"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 1
    scene.render.resolution_x, scene.render.resolution_y, scene.render.resolution_percentage = wide, high, 100
    scene.render.image_settings.file_format, scene.render.image_settings.color_depth = "OPEN_EXR", "32"
    scene.view_settings.view_transform = "Raw"
    source = bpy.data.images.new("noisy", wide, high, alpha=False, float_buffer=True)
    source.colorspace_settings.name = "Non-Color"
    tree = bpy.data.node_groups.new("denoiser", "CompositorNodeTree")
    tree.interface.new_socket(name="Image", in_out="OUTPUT", socket_type="NodeSocketColor")
    scene.compositing_node_group = tree
    noisy, clean, out = (tree.nodes.new(kind) for kind in ("CompositorNodeImage", "CompositorNodeDenoise", "NodeGroupOutput"))
    noisy.image = source
    tree.links.new(noisy.outputs[0], clean.inputs[0])
    tree.links.new(clean.outputs[0], out.inputs[0])
    results = []
    for picture in pictures:
        pixels = np.ones((high, wide, 4), np.float32)
        pixels[:, :, :3] = picture
        source.pixels.foreach_set(pixels.ravel())
        source.update()
        scene.render.filepath = str(OUT / "denoised.exr")
        bpy.ops.render.render(write_still=True, scene=scene.name)
        done = bpy.data.images.load(scene.render.filepath, check_existing=False)
        done.colorspace_settings.name = "Non-Color"
        flat = np.empty(pixels.size, np.float32)
        done.pixels.foreach_get(flat)
        results.append(np.maximum(flat.reshape(high, wide, 4)[:, :, :3], 0.0).astype(np.float64))
        bpy.data.images.remove(done)
        (OUT / "denoised.exr").unlink()
    bpy.data.scenes.remove(scene)
    return results


def cleaned(maps, sizes, spots):
    """The light map without its noise. Patches first grow into the gaps between them, so
    that none of them darkens the next one's edge, and the three lights in the second map
    are cleaned one by one, as they have nothing to do with each other."""
    used = np.zeros((SIDE, SIDE), bool)
    for (w, h), (x, y) in zip(sizes, spots):
        used[y - 2:y + h + 2, x - 2:x + w + 2] = True
    grown = []
    for picture in maps:
        picture, known = np.where(used[:, :, None], picture, 0.0), used.copy()
        for _ in range(12):
            total, count = np.zeros_like(picture), np.zeros(known.shape)
            for axis in (0, 1):
                for way in (-1, 1):
                    there = np.roll(known, way, axis)
                    total += np.roll(picture, way, axis) * there[:, :, None]
                    count += there
            new = ~known & (count > 0)
            picture[new] = total[new] / count[new][:, None]
            known |= new
        grown.append(picture)
    alone = [np.repeat(grown[1][:, :, k : k + 1], 3, 2) for k in range(3)]
    first, *others = denoised([grown[0], *alone])
    return [first, np.stack([it[:, :, 0] for it in others], 2)]


def evened(places, ways, light, reaches=(0.30, 0.15, 0.07), enough=12, rounds=8):
    """Averages what corners have measured that lie close together and face the same way,
    over boxes that lie a little differently every time. Where only a few are that close,
    as on a door, those further away help."""
    dice = np.random.default_rng(5)
    result = np.zeros_like(light)
    for reach in reaches:
        total, crowd = np.zeros_like(light), np.zeros(len(light))
        for _ in range(rounds):
            box = np.floor(places / reach + dice.random(3)).astype(np.int64) + 4096
            side = np.floor(ways * 1.4 + dice.random(3)).astype(np.int64) + 4
            key = ((box[:, 0] << 13 | box[:, 1]) << 13 | box[:, 2]) << 9 | side[:, 0] << 6 | side[:, 1] << 3 | side[:, 2]
            _, back = np.unique(key, return_inverse=True)
            back = back.ravel()
            count = np.bincount(back)
            crowd += count[back]
            for k in range(light.shape[1]):
                total[:, k] += (np.bincount(back, light[:, k]) / count)[back]
        share = 1.0 if reach == reaches[0] else np.minimum(crowd / rounds / enough, 1.0)[:, None]
        result += (total / rounds - result) * share
    return result


def filled(air, solid):
    """Places inside walls take over what their neighbours have."""
    air = air.copy()
    known = ~solid
    for _ in range(6):
        if known.all():
            break
        total, count = np.zeros_like(air), np.zeros(known.shape)
        for axis in range(3):
            for way in (-1, 1):
                there = np.roll(air, way, axis)
                fine = np.roll(known, way, axis).copy()
                edge = [slice(None)] * 3
                edge[axis] = 0 if way > 0 else -1
                fine[tuple(edge)] = False
                total += there * fine[..., None, None]
                count += fine
        new = ~known & (count > 0)
        air[new] = total[new] / count[new][:, None, None]
        known |= new
    return air


def write(heap, ordered, corners, owner, triangles, known, texel, flat, light, maps, air, told):
    OUT.mkdir(parents=True, exist_ok=True)
    blobs, about = [], {}

    def keep(name, array):
        about[name] = dict(offset=sum(len(it) for it in blobs), length=array.nbytes, shape=list(array.shape), kind=str(array.dtype))
        blobs.append(array.tobytes())

    # Every picture is kept once, however many materials it has.
    pictures, table = [], []
    for it in ordered:
        number = -1
        if not isinstance(it.colour, tuple) and it.kind not in (GLOWS, GLASS):
            alpha = getattr(it, "alpha", None)
            own = [str(p.relative_to(ROOT)) if p is not None else None for p in (it.colour, alpha, it.normal, it.arm)] + [it.side, bool(it.kind == HOLES)]
            if own not in pictures:
                pictures.append(own)
            number = pictures.index(own)
        table.append(dict(name=it.name, picture=number, kind=it.kind, rough=it.rough, metal=-1.0 if it.metal is None else it.metal, relief=it.relief))
    tints = corners[:, 8:12].copy()
    for it in ordered:
        mine = owner[:, 0] == it.number
        colour = np.array(it.tint, float) * (np.array(it.colour) if isinstance(it.colour, tuple) else 1.0)
        tints[mine, :3] *= colour
    # Small groups of triangles: those of one room, near each other, of one size.
    kinds = np.array([it.kind for it in ordered])
    step = np.where(kinds[known[:, 0]] == GLASS, 2, np.where(kinds[known[:, 0]] == HOLES, 1, 0))
    middle = corners[triangles, :3].mean(1)
    cell = np.floor((middle + (14, 2, 0)) / (5.0, 5.0, 4.7)).astype(np.int64).clip(0, 15)
    order = np.lexsort((known[:, 0], cell[:, 2], cell[:, 1], cell[:, 0], known[:, 3], known[:, 1], step))
    key = np.stack([step, known[:, 1], known[:, 3], cell[:, 0], cell[:, 1], cell[:, 2]], axis=1)[order]
    starts = np.flatnonzero(np.any(np.diff(key, axis=0, prepend=-1), axis=1))
    ends = np.append(starts[1:], len(order))
    triangles = triangles[order]
    chunks = []
    for a, b in zip(starts, ends):
        used = corners[triangles[a:b].ravel(), :3]
        chunks.append(dict(step=int(key[a, 0]), room=int(key[a, 1]), size=int(key[a, 2]), first=int(a * 3), count=int((b - a) * 3), low=used.min(0).round(3).tolist(), high=used.max(0).round(3).tolist()))
    # Corners in the order in which they are first used.
    ordering, first = np.unique(triangles.ravel(), return_index=True)
    sequence = ordering[np.argsort(first)]
    new = np.zeros(len(corners), np.int64)
    new[sequence] = np.arange(len(sequence))
    keep("indices", new[triangles].astype(np.uint32))
    c = corners[sequence]
    keep("corners", np.concatenate([c[:, :8], tints[sequence], texel[sequence] / SIDE, light[sequence]], axis=1).astype(np.float32))
    keep("owners", np.stack([owner[sequence, 0], owner[sequence, 1], flat[sequence].astype(np.int64)], axis=1).astype(np.uint16))
    keep("lamps", maps[0].astype(np.float32))
    keep("others", maps[1].astype(np.float32))
    keep("air_lamps", air[0].astype(np.float32))
    keep("air_others", air[1].astype(np.float32))
    about.update(side=SIDE, materials=table, pictures=pictures, chunks=chunks, air=dict(low=AIR_LOW.tolist(), step=AIR_STEP.tolist(), count=list(AIR)))
    (OUT / "club.bin").write_bytes(b"".join(blobs))
    (OUT / "club.json").write_text(json.dumps(about))
    small(heap)
    told(f"written: {len(sequence)} corners, {len(triangles)} triangles, {len(chunks)} groups, {len(pictures)} pictures, {sum(len(it) for it in blobs) / 1e6:.0f} MB")


def small(heap):
    """What the town and the game need to know: what one bumps into, lamps and places."""
    solids = []
    for it in heap.solids:
        turn, at, scale = np.array(it["turn"]), np.array(it["at"]), it["scale"]
        if it["kind"] == "roof":
            places = np.array(it["places"], float)
        else:
            (x0, y0, z0), (x1, y1, z1) = it["low"], it["high"]
            if it["kind"] == "ramp":
                # Its upper side rises from front to back.
                places = np.array([(x0, y0, z0), (x1, y0, z0), (x1, y1, z1), (x0, y1, z1), (x0, y0, z0 - 0.12), (x1, y0, z0 - 0.12), (x1, y1, z1 - 0.12), (x0, y1, z1 - 0.12)], float)
            else:
                places = np.array([(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1), (x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0)], float)
        places = places * scale @ turn.T + at
        # One sees through railings, and what one walks up is not what the steps look like.
        plain = it["colour"] is not None and it["kind"] != "ramp" and it["look"] != "rail"
        solids.append(dict(places=places.round(3).tolist(), colour=[round(float(c), 3) for c in it["colour"]] if plain else None, look=it["look"], soft=it["soft"]))
    lamps = []
    for it in heap.lamps:
        if it["group"] == "lamps":
            lamps.append(dict(at=[round(float(v), 3) for v in it["at"]], colour=[round(float(v), 3) for v in it["colour"]], power=round(it["power"], 2), room=it["room"]))
            if it["aim"] is not None:
                # Which way it shines, and the cosine of how far to the side.
                lamps[-1].update(way=[round(float(v), 3) for v in it["aim"]], cone=round(math.cos(math.radians(0.5 * it["cone"])), 3) if it["size"] is None else 0.0)
    data = dict(solids=solids, lamps=lamps, palms=[[round(float(v), 3) for v in it] for it in heap.palms], heads=[[round(float(v), 3) for v in it] for it in heap.heads],
                beams=[{k: np.round(v, 3).tolist() if not isinstance(v, float) else v for k, v in it.items()} for it in heap.beams], places=heap.places,
                gates=[dict(rooms=it["rooms"], places=np.round(it["places"], 3).tolist()) for it in heap.gates], spaces=heap.spaces, views=VIEWS, mirrors=heap.mirrors)
    SMALL.mkdir(parents=True, exist_ok=True)
    (SMALL / "club.json").write_text(json.dumps(data, separators=(",", ":")))
