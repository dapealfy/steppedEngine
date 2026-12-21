"""What render.py builds its still lifes from: a studio with lights and a
camera, materials, and shapes that are turned, bent and roughened. It runs
inside Blender. One unit is ten centimetres."""

import math
import random
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector, noise

ROOT = Path(__file__).resolve().parent.parent.parent
MODELS = ROOT / "assets" / "downloads" / "products"
TAU = math.tau


# The studio

def open_studio():
    preferences = bpy.context.preferences.addons["cycles"].preferences
    preferences.compute_device_type = "METAL"
    preferences.get_devices()
    for device in preferences.devices:
        device.use = device.type == "METAL"


def clear():
    for thing in list(bpy.data.objects):
        bpy.data.objects.remove(thing, do_unlink=True)
    for kind in (bpy.data.meshes, bpy.data.curves, bpy.data.materials, bpy.data.lights, bpy.data.cameras, bpy.data.images, bpy.data.worlds):
        for thing in list(kind):
            if thing.users == 0 or kind is not bpy.data.images:
                try:
                    kind.remove(thing)
                except (RuntimeError, ReferenceError):
                    pass


def light_up(strength=0.75, turn=0.0, hdri="studio_small_09", party=False):
    world = bpy.data.worlds.new("studio")
    bpy.context.scene.world = world
    world.use_nodes = True
    nodes, links = world.node_tree.nodes, world.node_tree.links
    nodes.clear()
    picture = nodes.new("ShaderNodeTexEnvironment")
    picture.image = bpy.data.images.load(str(MODELS / f"{hdri}.hdr"))
    place, turned = nodes.new("ShaderNodeTexCoord"), nodes.new("ShaderNodeMapping")
    turned.inputs["Rotation"].default_value[2] = turn
    back, out = nodes.new("ShaderNodeBackground"), nodes.new("ShaderNodeOutputWorld")
    back.inputs["Strength"].default_value = strength
    links.new(place.outputs["Generated"], turned.inputs["Vector"])
    links.new(turned.outputs["Vector"], picture.inputs["Vector"])
    if party:
        # Pink from one side, blue from the other, in patches.
        patches, colours, tint = nodes.new("ShaderNodeTexNoise"), nodes.new("ShaderNodeValToRGB"), nodes.new("ShaderNodeMix")
        patches.inputs["Scale"].default_value = 2.6
        stops = colours.color_ramp.elements
        while len(stops) < 5:
            stops.new(0.5)
        for stop, (at, colour) in zip(stops, ((0.30, (0.02, 0.01, 0.06)), (0.42, (1.0, 0.05, 0.45)), (0.50, (0.15, 0.03, 0.40)), (0.58, (0.03, 0.35, 1.0)), (0.70, (1.0, 0.75, 0.30)))):
            stop.position, stop.color = at, (*colour, 1)
        tint.data_type, tint.blend_type = "RGBA", "ADD"
        tint.inputs[0].default_value = 1.0
        slots = [it for it in tint.inputs if it.type == "RGBA"]
        links.new(place.outputs["Generated"], patches.inputs["Vector"])
        links.new(patches.outputs[0], colours.inputs[0])
        links.new(picture.outputs["Color"], slots[0])
        links.new(colours.outputs[0], slots[1])
        links.new([it for it in tint.outputs if it.type == "RGBA"][0], back.inputs["Color"])
    else:
        links.new(picture.outputs["Color"], back.inputs["Color"])
    links.new(back.outputs["Background"], out.inputs["Surface"])


def link(thing):
    bpy.context.scene.collection.objects.link(thing)
    return thing


def aim(thing, target):
    way = Vector(target) - thing.location
    thing.rotation_euler = way.to_track_quat("-Z", "Y").to_euler()


def lamp(place, target=(0, 0, 0.5), power=250, size=2.0, colour=(1, 1, 1)):
    data = bpy.data.lights.new("lamp", "AREA")
    data.energy, data.size, data.color = power, size, colour
    thing = link(bpy.data.objects.new("lamp", data))
    thing.location = place
    aim(thing, target)
    return thing


def usual_lights(warm=(1.0, 0.93, 0.84), cool=(0.86, 0.93, 1.0), rim=420, key=420):
    lamp((-3.2, -2.6, 4.2), power=key, size=2.2, colour=warm)
    lamp((3.6, 2.8, 3.4), power=rim, size=1.6, colour=cool)
    lamp((2.8, -3.6, 1.6), power=90, size=3.0)


def shadow_floor(z=0.0, size=30.0):
    floor = shape("floor", [(-size, -size, z), (size, -size, z), (size, size, z), (-size, size, z)], [(0, 1, 2, 3)], paint("floor", (0.8, 0.8, 0.8)), smooth=False)
    floor.is_shadow_catcher = True
    return floor


def shoot(path, eye, target, lens=70, stop=8.0, size=(768, 768), samples=96, focus=None, exposure=-0.35):
    scene = bpy.context.scene
    data = bpy.data.cameras.new("camera")
    camera = link(bpy.data.objects.new("camera", data))
    camera.location = eye
    aim(camera, target)
    data.lens = lens
    data.dof.use_dof = True
    data.dof.focus_distance = (Vector(focus or target) - Vector(eye)).length
    data.dof.aperture_fstop = stop / 10.0
    scene.camera = camera
    render = scene.render
    render.engine = "CYCLES"
    render.resolution_x, render.resolution_y = size
    render.resolution_percentage = 100
    render.film_transparent = True
    render.image_settings.file_format = "PNG"
    render.image_settings.color_mode = "RGBA"
    cycles = scene.cycles
    cycles.device = "GPU"
    cycles.samples = samples
    cycles.use_adaptive_sampling = True
    cycles.use_denoising = True
    cycles.film_transparent_glass = True
    cycles.max_bounces = 10
    cycles.transparent_max_bounces = 12
    cycles.transmission_bounces = 10
    cycles.glossy_bounces = 8
    view = scene.view_settings
    view.view_transform = "Khronos PBR Neutral"
    view.exposure = exposure
    render.filepath = str(path)
    bpy.ops.render.render(write_still=True)


# Materials

def paint(name, colour, rough=0.5, **more):
    """Keywords are inputs of the principled shader, with _ for spaces."""
    made = bpy.data.materials.new(name)
    made.use_nodes = True
    shader = shader_of(made)
    shader.inputs["Base Color"].default_value = (*colour, 1.0)
    shader.inputs["Roughness"].default_value = rough
    for key, value in more.items():
        slot = shader.inputs[key.replace("_", " ")]
        slot.default_value = (*value, 1.0) if isinstance(value, tuple) and len(value) == 3 and "Radius" not in key else value
    return made


def shader_of(material):
    return next(node for node in material.node_tree.nodes if node.type == "BSDF_PRINCIPLED")


def soft(colour, rough=0.45, deep=0.35, glow=(1.0, 0.45, 0.25), reach=0.08, **more):
    """Something that light goes a little way into, as fruit, cream and bread."""
    return paint("soft", colour, rough, Subsurface_Weight=deep, Subsurface_Radius=glow, Subsurface_Scale=reach, **more)


def clear_glass(colour=(1, 1, 1), white=0.0, edge=0.36, rough=0.0):
    """Glass that does not bend what is behind it, since behind a picture
    without a background there is nothing. `white` makes ice of it."""
    made = bpy.data.materials.new("glass")
    made.use_nodes = True
    nodes, links = made.node_tree.nodes, made.node_tree.links
    nodes.clear()
    through, shine, facing, steep, mixed, out = (nodes.new(it) for it in ("ShaderNodeBsdfTransparent", "ShaderNodeBsdfAnisotropic", "ShaderNodeLayerWeight", "ShaderNodeMapRange", "ShaderNodeMixShader", "ShaderNodeOutputMaterial"))
    through.inputs["Color"].default_value = (*colour, 1)
    shine.inputs["Roughness"].default_value = rough
    facing.inputs["Blend"].default_value = edge
    steep.inputs["From Min"].default_value, steep.inputs["From Max"].default_value = 0.05, 1.0
    steep.inputs["To Min"].default_value, steep.inputs["To Max"].default_value = 0.04, 0.70
    links.new(facing.outputs["Facing"], steep.inputs["Value"])
    links.new(steep.outputs[0], mixed.inputs[0])
    links.new(shine.outputs[0], mixed.inputs[2])
    links.new(mixed.outputs[0], out.inputs["Surface"])
    if white:
        milky, cloud = nodes.new("ShaderNodeBsdfDiffuse"), nodes.new("ShaderNodeMixShader")
        milky.inputs["Color"].default_value = (0.90, 0.95, 1.0, 1)
        cloud.inputs[0].default_value = white
        links.new(through.outputs[0], cloud.inputs[1])
        links.new(milky.outputs[0], cloud.inputs[2])
        links.new(cloud.outputs[0], mixed.inputs[1])
        rough_, bump = nodes.new("ShaderNodeTexNoise"), nodes.new("ShaderNodeBump")
        rough_.inputs["Scale"].default_value = 5.0
        bump.inputs["Strength"].default_value = 0.35
        links.new(rough_.outputs[0], bump.inputs["Height"])
        links.new(bump.outputs[0], shine.inputs["Normal"])
    else:
        links.new(through.outputs[0], mixed.inputs[1])
    return made


def glowing(material, strength=0.3):
    """Lets a coloured drink look lit from behind."""
    shader = shader_of(material)
    source = shader.inputs["Base Color"].links
    if source:
        material.node_tree.links.new(source[0].from_socket, shader.inputs["Emission Color"])
    else:
        shader.inputs["Emission Color"].default_value = shader.inputs["Base Color"].default_value
    shader.inputs["Emission Strength"].default_value = strength
    return material


def ramp(material, stops, by="noise", scale=4.0, detail=6.0, twist=0.0, slot="Base Color", low=0.0, high=1.0):
    """Colours a material by noise, or by height from `low` to `high`."""
    nodes, links = material.node_tree.nodes, material.node_tree.links
    place = nodes.new("ShaderNodeTexCoord")
    colours = nodes.new("ShaderNodeValToRGB")
    elements = colours.color_ramp.elements
    while len(elements) < len(stops):
        elements.new(0.5)
    for element, (at, colour) in zip(elements, stops):
        element.position = at
        element.color = (*colour, 1.0) if len(colour) == 3 else colour
    rough = nodes.new("ShaderNodeTexNoise")
    rough.inputs["Scale"].default_value = scale
    rough.inputs["Detail"].default_value = detail
    links.new(place.outputs["Object"], rough.inputs["Vector"])
    if by == "noise":
        links.new(rough.outputs[0], colours.inputs[0])
    else:
        split, spread, add = nodes.new("ShaderNodeSeparateXYZ"), nodes.new("ShaderNodeMapRange"), nodes.new("ShaderNodeMath")
        links.new(place.outputs["Object"], split.inputs[0])
        links.new(split.outputs["Z"], spread.inputs["Value"])
        spread.inputs["From Min"].default_value, spread.inputs["From Max"].default_value = low, high
        shift = nodes.new("ShaderNodeMath")
        shift.operation = "MULTIPLY_ADD"
        shift.inputs[1].default_value, shift.inputs[2].default_value = twist, -0.5 * twist
        links.new(rough.outputs[0], shift.inputs[0])
        links.new(spread.outputs[0], add.inputs[0])
        links.new(shift.outputs[0], add.inputs[1])
        links.new(add.outputs[0], colours.inputs[0])
    links.new(colours.outputs[0], shader_of(material).inputs[slot])
    return material


def bumpy(material, scale=20.0, strength=0.3, detail=6.0, kind="ShaderNodeTexNoise"):
    nodes, links = material.node_tree.nodes, material.node_tree.links
    place, rough, bump = nodes.new("ShaderNodeTexCoord"), nodes.new(kind), nodes.new("ShaderNodeBump")
    rough.inputs["Scale"].default_value = scale
    if "Detail" in rough.inputs:
        rough.inputs["Detail"].default_value = detail
    bump.inputs["Strength"].default_value = strength
    bump.inputs["Distance"].default_value = 0.05
    links.new(place.outputs["Object"], rough.inputs["Vector"])
    links.new(rough.outputs[0], bump.inputs["Height"])
    links.new(bump.outputs[0], shader_of(material).inputs["Normal"])
    return material


def picture(name, rough=0.3, folder="made", **more):
    made = paint(name, (1, 1, 1), rough, **more)
    nodes, links = made.node_tree.nodes, made.node_tree.links
    image = nodes.new("ShaderNodeTexImage")
    path = MODELS / folder / f"{name}.png" if folder else Path(name)
    image.image = bpy.data.images.load(str(path))
    links.new(image.outputs[0], shader_of(made).inputs["Base Color"])
    return made


# Shapes

def shape(name, corners, faces, material=None, smooth=True, uvs=None):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(it) for it in corners], [], faces)
    if uvs:
        layer = mesh.uv_layers.new()
        for loop in mesh.loops:
            layer.data[loop.index].uv = uvs[loop.vertex_index]
    if smooth:
        mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
    if material:
        mesh.materials.append(material)
    mesh.update()
    return link(bpy.data.objects.new(name, mesh))


def tidy(thing):
    """Joins corners at the same place, and lets every face look outwards."""
    work = bmesh.new()
    work.from_mesh(thing.data)
    bmesh.ops.remove_doubles(work, verts=work.verts, dist=1e-5)
    bmesh.ops.recalc_face_normals(work, faces=work.faces)
    work.to_mesh(thing.data)
    work.free()
    return thing


def lathe(profile, material=None, steps=96, name="lathe"):
    corners, faces, count = [], [], len(profile)
    for step in range(steps):
        a = TAU * step / steps
        corners += [(r * math.cos(a), r * math.sin(a), z) for r, z in profile]
    for step in range(steps):
        for row in range(count - 1):
            a, b = step * count + row, (step + 1) % steps * count + row
            faces.append((a, b, b + 1, a + 1))
    return tidy(shape(name, corners, faces, material))


def ball(radius=0.5, material=None, detail=4, name="ball"):
    mesh = bpy.data.meshes.new(name)
    work = bmesh.new()
    bmesh.ops.create_icosphere(work, subdivisions=detail, radius=radius)
    work.to_mesh(mesh)
    work.free()
    mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
    if material:
        mesh.materials.append(material)
    return link(bpy.data.objects.new(name, mesh))


def box(size, material=None, bevel=0.03, name="box"):
    mesh = bpy.data.meshes.new(name)
    work = bmesh.new()
    bmesh.ops.create_cube(work, size=1.0)
    bmesh.ops.scale(work, vec=size, verts=work.verts)
    if bevel:
        bmesh.ops.bevel(work, geom=work.edges[:], offset=bevel, segments=4, profile=0.5, affect="EDGES")
    work.to_mesh(mesh)
    work.free()
    mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
    if material:
        mesh.materials.append(material)
    return link(bpy.data.objects.new(name, mesh))


def tube(places, radius, material=None, name="tube", closed=False):
    curve = bpy.data.curves.new(name, "CURVE")
    curve.dimensions = "3D"
    curve.bevel_depth, curve.bevel_resolution, curve.use_fill_caps = radius, 5, True
    line = curve.splines.new("NURBS")
    line.points.add(len(places) - 1)
    for point, place in zip(line.points, places):
        point.co = (*place, 1.0)
    line.order_u, line.use_endpoint_u, line.use_cyclic_u = min(4, len(places)), True, closed
    curve.resolution_u = 6
    if material:
        curve.materials.append(material)
    return link(bpy.data.objects.new(name, curve))


def slice_of(name, radius=0.3, thick=0.05, side=None, **more):
    """A round slice with a picture of its inside on both faces."""
    steps = 64
    corners, faces, uvs = [], [], []
    for z in (0.5 * thick, -0.5 * thick):
        corners.append((0, 0, z))
        uvs.append((0.5, 0.5))
        for ring in (0.94, 1.0):
            for step in range(steps):
                a = TAU * step / steps
                lower = 0.18 * thick if ring == 1.0 else 0.0
                corners.append((radius * ring * math.cos(a), radius * ring * math.sin(a), z - math.copysign(lower, z)))
                uvs.append((0.5 + 0.49 * ring * math.cos(a), 0.5 + 0.49 * ring * math.sin(a)))
    half = 1 + 2 * steps
    for start, flip in ((0, False), (half, True)):
        for step in range(steps):
            after = (step + 1) % steps
            inner = (start, start + 1 + step, start + 1 + after)
            outer = (start + 1 + step, start + 1 + steps + step, start + 1 + steps + after, start + 1 + after)
            faces += [inner[::-1] if flip else inner, outer[::-1] if flip else outer]
    for step in range(steps):
        after = (step + 1) % steps
        faces.append((1 + steps + step, half + 1 + steps + step, half + 1 + steps + after, 1 + steps + after))
    more = {"Subsurface_Weight": 0.25, "Subsurface_Scale": 0.04, "Coat_Weight": 0.5, "Coat_Roughness": 0.08, **more}
    return shape(name, corners, faces, picture(name, 0.25, **more), uvs=uvs)


def roughen(thing, change):
    """Moves every corner: `change` gets its place and which way is out."""
    mesh = thing.data
    normals = [corner.normal.copy() for corner in mesh.vertices]
    for corner, normal in zip(mesh.vertices, normals):
        corner.co = change(corner.co.copy(), normal)
    mesh.update()
    return thing


def wild(place, scale=1.0, octaves=4):
    return noise.fractal(place * scale, 1.0, 2.0, octaves)


def put(thing, place=(0, 0, 0), turn=(0, 0, 0), size=1.0):
    thing.location = place
    thing.rotation_euler = turn
    thing.scale = (size, size, size) if isinstance(size, (int, float)) else size
    return thing


def again(thing, place, turn=(0, 0, 0), size=1.0):
    """Another one of the same shape."""
    return put(link(bpy.data.objects.new(thing.name, thing.data)), place, turn, size)


def under(things, place=(0, 0, 0), turn=(0, 0, 0), size=1.0):
    """Moves several things together."""
    root = link(bpy.data.objects.new("group", None))
    for thing in things:
        if thing.parent is None:
            thing.parent = root
    return put(root, place, turn, size)


def everything_since(before):
    return [thing for thing in bpy.data.objects if thing not in before]


def load(name, only=None):
    """A scan, ten times as large, standing on the ground around the middle."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(MODELS / name / f"{name}.gltf"))
    new = everything_since(before)
    if only:
        for thing in new:
            if only not in thing.name:
                bpy.data.objects.remove(thing, do_unlink=True)
        new = everything_since(before)
    bpy.context.view_layer.update()
    places = [thing.matrix_world @ Vector(it) for thing in new if thing.type == "MESH" for it in thing.bound_box]
    low = Vector(min(it[k] for it in places) for k in range(3))
    high = Vector(max(it[k] for it in places) for k in range(3))
    middle = Vector((0.5 * (low.x + high.x), 0.5 * (low.y + high.y), low.z))
    for thing in new:
        if thing.parent is None:
            thing.matrix_world = Matrix.Scale(10.0, 4) @ Matrix.Translation(-middle) @ thing.matrix_world
    bpy.context.view_layer.update()
    root = link(bpy.data.objects.new(name, None))
    for thing in new:
        if thing.parent is None:
            kept = thing.matrix_world.copy()
            thing.parent = root
            thing.matrix_world = kept
    return root


def mesh_of(root):
    return next(it for it in [root, *root.children_recursive] if it.type == "MESH")


def leaf(length=0.5, wide=0.3, material=None, curl=0.5, fold=0.25, name="leaf"):
    """A pointed leaf that bends over, from its stalk along y."""
    rows, columns = 18, 9
    corners, faces, uvs = [], [], []
    for row in range(rows + 1):
        t = row / rows
        half = 0.5 * wide * math.sin(math.pi * min(t * 0.94 + 0.04, 1.0)) ** 0.75 * (1.0 - 0.25 * t)
        for column in range(columns + 1):
            s = column / columns * 2 - 1
            wave = 0.02 * length * math.sin(t * 19 + s * 2) * abs(s)
            corners.append((s * half, t * length * (1 - 0.15 * curl * t), abs(s) * half * fold * 2 - curl * length * 0.5 * t * t + wave))
            uvs.append((0.5 + 0.5 * s, t))
    for row in range(rows):
        for column in range(columns):
            a = row * (columns + 1) + column
            faces.append((a, a + 1, a + columns + 2, a + columns + 1))
    return shape(name, corners, faces, material, uvs=uvs)


def scattered(count, seed, reach, least=0.0):
    """Places on a disc, not too close to each other."""
    dice = random.Random(seed)
    found = []
    tries = 0
    while len(found) < count and tries < 60 * count:
        tries += 1
        a, r = dice.uniform(0, TAU), reach * math.sqrt(dice.random())
        place = Vector((r * math.cos(a), r * math.sin(a)))
        if all((place - other).length > least for other in found):
            found.append(place)
    return found


def facing(way):
    """How to turn something whose own axis is z so that it points this way."""
    return Vector(way).to_track_quat("Z", "Y").to_euler()


def letters(text, material, font="Poppins-ExtraBold", size=1.0, deep=0.10, round_=0.07, spacing=1.0):
    curve = bpy.data.curves.new("letters", "FONT")
    curve.body = text
    curve.font = bpy.data.fonts.load(str(ROOT / "assets" / "downloads" / "fonts" / f"{font}.ttf"))
    curve.size, curve.extrude, curve.bevel_depth, curve.bevel_resolution = size, deep, round_, 6
    curve.offset = -0.55 * round_
    curve.space_character = spacing
    curve.align_x, curve.align_y = "CENTER", "BOTTOM_BASELINE"
    curve.materials.append(material)
    return put(link(bpy.data.objects.new("letters", curve)), turn=(math.pi / 2, 0, 0))


def slab(outline, thick, material, bevel=0.03, name="slab"):
    """A flat shape with this outline (x, z), standing up and facing -y, with
    round edges."""
    curve = bpy.data.curves.new(name, "CURVE")
    curve.dimensions, curve.fill_mode = "2D", "BOTH"
    curve.extrude, curve.bevel_depth, curve.bevel_resolution = 0.5 * thick - bevel, bevel, 5
    curve.offset = -bevel
    line = curve.splines.new("POLY")
    line.points.add(len(outline) - 1)
    for point, (x, y) in zip(line.points, outline):
        point.co = (x, y, 0, 1)
    line.use_cyclic_u, line.use_smooth = True, True
    curve.materials.append(material)
    flat = bpy.data.objects.new(name, curve)
    link(flat)
    bpy.context.view_layer.update()
    mesh = bpy.data.meshes.new_from_object(flat.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bpy.data.objects.remove(flat, do_unlink=True)
    mesh.transform(Matrix.Rotation(math.pi / 2, 4, "X"))
    thing = link(bpy.data.objects.new(name, mesh))
    normals = thing.modifiers.new("normals", "WEIGHTED_NORMAL")
    normals.keep_sharp = False
    return thing


def round_outline(wide, tall, corner, steps=10, top=None):
    """A rectangle with round corners around the middle. `top` rounds the upper
    ones differently."""
    points = []
    for index, (sx, sy) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1))):
        r = top if top and sy > 0 else corner
        for step in range(steps + 1):
            a = math.pi / 2 * (index + step / steps)
            points.append((sx * (0.5 * wide - r) + r * math.cos(a), sy * (0.5 * tall - r) + r * math.sin(a)))
    return points


def strew(first, count, seed, x, y, size, above=0.0, from_=8.0):
    """Lets small things fall on whatever is there."""
    dice = random.Random(seed)
    first.location = (0, 0, -50)
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    found = []
    for _ in range(count):
        at = Vector((dice.uniform(*x), dice.uniform(*y), from_))
        hit, place, normal, *_ = bpy.context.scene.ray_cast(graph, at, Vector((0, 0, -1)), distance=from_ + 1)
        if hit and place.z > above:
            found.append((place, normal))
    for place, normal in found:
        s = dice.uniform(*size)
        again(first, place + normal * 0.3 * s, [dice.uniform(0, 3) for _ in range(3)], (s, s, s))
