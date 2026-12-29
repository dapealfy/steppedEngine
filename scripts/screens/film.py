"""Films what the adverts of the LED screens show: food from the banners (see
scripts/products/render.py) and vehicles of the game, as they are in its library.

    Blender -b -P scripts/screens/film.py -- [only N,N] [NAME ...]

The pictures go to assets/downloads/screens/clips/NAME. `only` makes just the pictures with
those numbers, to look at."""

import json
import math
import struct
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "products"))

import bpy
import numpy as np
from mathutils import Matrix, Vector

# Everything that builds the still lifes, without taking their pictures.
exec(compile((HERE.parent / "products" / "render.py").read_text().rsplit("\nmain()", 1)[0], "render.py", "exec"))

CLIPS = ROOT / "assets" / "downloads" / "screens" / "clips"
CARS = ROOT / "assets" / "library" / "cars.pack"
RATE = 25


def keep(thing, frame, *what):
    for it in what or ("location",):
        thing.keyframe_insert(it, frame=frame)


def look(eye, target, frame, lens=None, focus=None):
    """Where the camera is in one picture."""
    camera = bpy.context.scene.camera
    camera.location = eye
    way = (Vector(target) - camera.location).to_track_quat("-Z", "Y")
    camera.rotation_mode = "QUATERNION"
    before = camera.get("before")
    if before and Vector(before).dot(Vector(way)) < 0:
        way.negate()
    camera["before"] = list(way)
    camera.rotation_quaternion = way
    keep(camera, frame, "location", "rotation_quaternion")
    if lens:
        camera.data.lens = lens
        camera.data.keyframe_insert("lens", frame=frame)
    camera.data.dof.focus_distance = (Vector(focus or target) - camera.location).length
    camera.data.dof.keyframe_insert("focus_distance", frame=frame)


def open_set(size, samples, stop=None, clear_back=True, blur=False, exposure=-0.35):
    scene = bpy.context.scene
    scene.camera = link(bpy.data.objects.new("camera", bpy.data.cameras.new("camera")))
    if stop:
        scene.camera.data.dof.use_dof = True
        scene.camera.data.dof.aperture_fstop = stop / 10
    render = scene.render
    render.engine = "CYCLES"
    render.resolution_x, render.resolution_y = size
    render.resolution_percentage = 100
    render.fps = RATE
    render.film_transparent = clear_back
    render.image_settings.file_format = "PNG"
    render.image_settings.color_mode = "RGBA" if clear_back else "RGB"
    render.use_persistent_data = True
    render.use_motion_blur = blur
    render.motion_blur_shutter = 0.5
    cycles = scene.cycles
    cycles.device = "GPU"
    cycles.samples = samples
    cycles.use_adaptive_sampling = True
    cycles.use_denoising = True
    cycles.film_transparent_glass = True
    cycles.max_bounces, cycles.transparent_max_bounces, cycles.transmission_bounces, cycles.glossy_bounces = 6, 10, 6, 4
    scene.view_settings.view_transform = "Khronos PBR Neutral"
    scene.view_settings.exposure = exposure


# Food

LANDINGS = (0.30, 0.62, 0.94, 1.26, 1.58, 1.90, 2.22, 2.64)


def film_burger():
    """Its parts fall onto each other, then it turns."""
    lower, upper = half_buns()
    put(lower, size=(1.06, 1.06, 1.0))
    layers = [[lower], [lettuce(0.33, 2)]]
    layers.append([put(slice_of("tomato", 0.27, 0.06), (0.24 * math.cos(a), 0.24 * math.sin(a), 0.37), (0.03, 0.02, a)) for a in (0.3, 2.4, 4.5)])
    layers.append([patty(0.40, seed=1)])
    layers.append([cheese(0.585, 0.35)])
    layers.append([patty(0.60, seed=2), cheese(0.785, 0.95)])
    pickle = slice_of("cucumber", 0.16, 0.04)
    pickles = [again(pickle, (0.33 * math.cos(a), 0.33 * math.sin(a), 0.82), (0.05, 0.05, a)) for a in (-1.9, -0.9, 0.4, 1.7, 2.9)]
    pickle.location = (0, 0, -50)
    sauce = soft((0.82, 0.20, 0.06), 0.2, 0.25, Coat_Weight=0.5)
    drops = []
    for index, a in enumerate((-1.75, -1.15, -0.5, -2.3, 0.6, 1.6, 2.6)):
        long, r = (0.16, 0.09, 0.13, 0.10, 0.14, 0.09, 0.12)[index], 0.575
        drops.append(tube([(0.40 * math.cos(a), 0.40 * math.sin(a), 0.86), (r * math.cos(a), r * math.sin(a), 0.86), (1.05 * r * math.cos(a), 1.05 * r * math.sin(a), 0.86 - long)], 0.034, sauce))
    layers.append([*pickles, *drops, lettuce(0.915, 5, 0.66)])
    put(upper, (0, 0, 0.93), (0.03, -0.03, 1.0), (1.10, 1.10, 1.12))
    bpy.context.view_layer.update()
    before = set(bpy.data.objects)
    seeds_on(upper, 90, 3, soft((0.93, 0.82, 0.58), 0.45, 0.3), low=0.55)
    layers.append([upper, *[it for it in everything_since(before) if it.location.z > -40]])
    whole = link(bpy.data.objects.new("whole", None))
    groups = []
    for things in layers:
        group = under(things)
        group.parent = whole
        groups.append(group)
    shadow_floor()
    usual_lights()
    light_up(0.75, 0.6)
    open_set((416, 416), 18, blur=True)
    count = 225
    for frame in range(count):
        t = frame / RATE
        squash = 0.0
        for group, landing in zip(groups, LANDINGS):
            left = (landing - t) / 0.42
            high = 3.2 * min(left, 1.0) * (2.0 - 0.6 * min(left, 1.0)) if left > 0 else 0.0
            group.location.z = high
            group.rotation_euler = (0.25 * high * 0.3, 0.18 * high * 0.3, 0.5 * high)
            keep(group, frame, "location", "rotation_euler")
            since = t - landing
            if since >= 0:
                squash += 0.055 * math.exp(-9 * since) * math.cos(26 * since)
        whole.scale = (1 + 0.5 * squash, 1 + 0.5 * squash, 1 - squash)
        keep(whole, frame, "scale")
        a = -0.35 + 0.16 * t
        look((5.4 * math.sin(a), -5.4 * math.cos(a), 1.75), (0, 0, 0.79), frame, lens=94)
    return count


def film_coffee():
    """The camera goes around the glass while a light moves over it."""
    global clear_glass
    # Clearer glass than on the banners, and a drink that looks lit from behind.
    usual = clear_glass
    clear_glass = lambda colour=(1, 1, 1), white=0.0, edge=0.36, rough=0.0: usual(colour, white, 0.5 * edge, rough)
    iced([(0.05, (0.96, 0.80, 0.58)), (0.30, (0.80, 0.44, 0.17)), (0.52, (0.34, 0.11, 0.026)), (0.82, (0.075, 0.020, 0.006))], lambda: coffee_beans(26, (0.0, -0.62), (0.62, 0.20)))
    clear_glass = usual
    for it in bpy.data.lights:
        it.energy *= 0.4
    for made in bpy.data.materials:
        if made.name.startswith("soft"):
            glowing(made, 0.5)
    sun = lamp((-4, -3, 3.0), (0, 0, 0.9), 130, 0.8, (1.0, 0.86, 0.66))
    light_up(0.6, 0.6)
    open_set((400, 400), 28, exposure=-0.45)
    # So slow that every picture may stay for two.
    count = 100
    for frame in range(count):
        t = 2 * frame / RATE
        a = -0.45 + 0.13 * t
        look((6.2 * math.sin(a), -6.2 * math.cos(a), 2.1 + 0.05 * t), (0.05, 0, 1.03), frame, lens=80)
        b = -1.2 + 0.30 * t
        sun.location = (5 * math.sin(b), -4 * math.cos(b), 3.0)
        aim(sun, (0, 0, 0.9))
        keep(sun, frame, "location", "rotation_euler")
    return count


def film_disco():
    how = disco()
    turning = under([it for it in bpy.data.objects if it.type == "MESH"])
    light_up(how["light"], 0.6, party=True)
    open_set((352, 352), 14)
    # Half a turn: with so many mirrors nobody sees it begin again.
    count = 75
    for frame in range(count):
        turning.rotation_euler = (0, 0, 0.5 * TAU * frame / count)
        keep(turning, frame, "rotation_euler")
        look(how["eye"], how["target"], frame, lens=how["lens"])
    return count


# Vehicles

def pack():
    """The index of the pack with the vehicles, and a function that reads a block of it."""
    file = open(CARS, "rb")
    file.seek(-8, 2)
    end = file.tell()
    long = struct.unpack("<Q", file.read(8))[0]
    file.seek(end - long)
    index = json.loads(file.read(long))

    def block(number):
        start, size = index["blocks"][number]
        file.seek(start)
        return file.read(size)

    return index["about"], block


def page_of(block, about, number):
    """The colours of a page as a picture that Blender opens. It cannot read them the way the
    game packs them, but the Python that draws the adverts can."""
    path = CLIPS / f"cars-{number}.png"
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        side = 2048
        head = struct.pack("<4s7I44x", b"DDS ", 124, 0x81007, side, side, side * side, 0, 1)
        head += struct.pack("<2I4s5I", 32, 4, b"DX10", 0, 0, 0, 0, 0) + struct.pack("<5I", 0x1000, 0, 0, 0, 0)
        head += struct.pack("<5I", 99, 3, 0, 1, 0)
        packed = path.with_suffix(".dds")
        packed.write_bytes(head + block(about["pages"][number][0])[: side * side])
        subprocess.run(["/usr/bin/python3", "-c", "import sys; from PIL import Image; Image.open(sys.argv[1]).convert('RGB').save(sys.argv[2])", str(packed), str(path)], check=True)
        packed.unlink()
    return bpy.data.images.load(str(path), check_existing=True)


CORNER = np.dtype([("place", "<f4", 3), ("normal", "<i2", 4), ("uv", "<u2", 2), ("tint", "u1", 4), ("look", "u1", 4)])
PAINT, PLAIN, GLASS, HEAD, TAIL, BACK, BLINK = range(7)


def linear(it):
    it = np.asarray(it, np.float64)
    return np.where(it <= 0.04045, it / 12.92, ((it + 0.055) / 1.055) ** 2.4)


def stuff(kind, page, colour, flakes, about, block, tinted):
    """What a surface is made of. Its colour, roughness and how much of a metal it is are in
    the corners of the model."""
    if kind == PAINT:
        made = paint("paint", colour, 0.32, Metallic=flakes, Coat_Weight=1.0, Coat_Roughness=0.03)
        return made
    if kind == GLASS:
        return clear_glass((0.16, 0.18, 0.20) if tinted else (0.8, 0.85, 0.85), edge=0.5)
    glow = {HEAD: ((0.86, 0.93, 1.0), 5.0), TAIL: ((1.0, 0.012, 0.008), 1.6)}.get(kind)
    made = paint("stuff", (0.5, 0.5, 0.5), 0.4)
    nodes, links, shader = made.node_tree.nodes, made.node_tree.links, shader_of(made)
    tint, look_ = nodes.new("ShaderNodeVertexColor"), nodes.new("ShaderNodeVertexColor")
    tint.layer_name, look_.layer_name = "tint", "look"
    source = tint.outputs["Color"]
    if page != 255:
        image, mixed = nodes.new("ShaderNodeTexImage"), nodes.new("ShaderNodeMix")
        image.image = page_of(block, about, page)
        mixed.data_type, mixed.blend_type = "RGBA", "MULTIPLY"
        mixed.inputs[0].default_value = 1.0
        slots = [it for it in mixed.inputs if it.type == "RGBA"]
        links.new(source, slots[0])
        links.new(image.outputs["Color"], slots[1])
        source = [it for it in mixed.outputs if it.type == "RGBA"][0]
    links.new(source, shader.inputs["Base Color"])
    apart = nodes.new("ShaderNodeSeparateColor")
    links.new(look_.outputs["Color"], apart.inputs[0])
    links.new(apart.outputs[0], shader.inputs["Roughness"])
    links.new(apart.outputs[1], shader.inputs["Metallic"])
    if glow:
        shader.inputs["Emission Color"].default_value = (*glow[0], 1)
        shader.inputs["Emission Strength"].default_value = glow[1]
    return made


def vehicle(name, colour, flakes, tinted=True):
    """One of the game, its nose towards -y, with a wheel of its own for each that turns.
    Returns the size that the pack says it has, and its wheels."""
    about, block = pack()
    entry = next(it for it in about["cars"] if it["name"] == name)
    corners = np.frombuffer(block(entry["corners"]), CORNER)
    indices = np.frombuffer(block(entry["indices"]), "<u4").reshape(-1, 3)
    # From the frame of a car (z ahead, y up, x to its left) to Blender's.
    places = np.stack([corners["place"][:, 0], -corners["place"][:, 2], corners["place"][:, 1]], 1)
    normals = corners["normal"][:, :3].astype(np.float64) / 32767
    normals = np.stack([normals[:, 0], -normals[:, 2], normals[:, 1]], 1)
    shared, wheels, made = {}, [], []
    for part in entry["parts"]:
        faces = indices[part["first"] // 3 : (part["first"] + part["count"]) // 3]
        # Blender does not survive faces with two corners at one place.
        faces = faces[(faces[:, 0] != faces[:, 1]) & (faces[:, 1] != faces[:, 2]) & (faces[:, 0] != faces[:, 2])]
        middle = np.zeros(3)
        wheel = isinstance(part["role"], dict) and "Wheel" in part["role"]
        if part["role"] == "Lid":
            continue
        if wheel:
            low, high = np.array(part["low"]), np.array(part["high"])
            at = 0.5 * (low + high)
            middle = np.array([at[0], -at[2], at[1]])
        used, where = np.unique(faces, return_inverse=True)
        mesh = bpy.data.meshes.new(str(part["role"]))
        mesh.from_pydata((places[used] - middle).tolist(), [], where.reshape(-1, 3).tolist())
        keys = [tuple(it) for it in np.stack([corners["look"][used][:, 0], corners["tint"][used][:, 3]], 1).tolist()]
        slots = {}
        first = where.reshape(-1, 3)[:, 0]
        for number, polygon in enumerate(mesh.polygons):
            key = keys[first[number]]
            if key not in slots:
                if key not in shared:
                    shared[key] = stuff(*key, colour, flakes, about, block, tinted)
                slots[key] = len(slots)
                mesh.materials.append(shared[key])
            polygon.material_index = slots[key]
        uv = mesh.uv_layers.new()
        loops = np.zeros(len(mesh.loops), np.int64)
        mesh.loops.foreach_get("vertex_index", loops)
        both = corners["uv"][used].astype(np.float64) / 65535
        both[:, 1] = 1 - both[:, 1]
        uv.data.foreach_set("uv", both[loops].ravel())
        tint = mesh.color_attributes.new("tint", "FLOAT_COLOR", "POINT")
        shown = np.ones((len(used), 4))
        shown[:, :3] = linear(corners["tint"][used][:, :3] / 255)
        tint.data.foreach_set("color", shown.ravel())
        look_ = mesh.color_attributes.new("look", "FLOAT_COLOR", "POINT")
        shown = np.ones((len(used), 4))
        shown[:, 0], shown[:, 1] = corners["look"][used][:, 2] / 255, corners["look"][used][:, 3] / 255
        look_.data.foreach_set("color", shown.ravel())
        mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
        mesh.update()
        mesh.normals_split_custom_set_from_vertices(normals[used].tolist())
        thing = link(bpy.data.objects.new(mesh.name, mesh))
        thing.location = middle
        made.append(thing)
        if wheel:
            wheels.append(thing)
    size = entry["size"]
    ground = -min(it["low"][1] for it in entry["parts"] if isinstance(it["role"], dict) and "Wheel" in it["role"])
    return under(made, (0, 0, ground)), size, wheels


def strip(place, target, long, wide, power, colour=(1, 1, 1)):
    """A long lamp, as in the studios where cars are filmed."""
    data = bpy.data.lights.new("strip", "AREA")
    data.shape, data.size, data.size_y, data.energy, data.color = "RECTANGLE", long, wide, power, colour
    thing = link(bpy.data.objects.new("strip", data))
    thing.location = place
    aim(thing, target)
    return thing


STREGA_CUTS = (3.0, 5.4, 7.8)


def film_strega():
    """Four shots of a fast car in a dark hall: its lamps, its flank, its back, and all of it."""
    car, size, wheels = vehicle("Verrani Strega", (0.62, 0.012, 0.008), 0.55)
    floor = shape("floor", [(-30, -30, 0), (30, -30, 0), (30, 30, 0), (-30, 30, 0)], [(0, 1, 2, 3)], paint("floor", (0.012, 0.012, 0.014), 0.16), smooth=False)
    world = bpy.data.worlds.new("dark")
    bpy.context.scene.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.004, 0.005, 0.008, 1)
    above = strip((0, 0, 4.2), (0, 0, 0), 5.0, 0.5, 260, (0.92, 0.96, 1.0))
    left = strip((-4.5, 0, 1.9), (0, 0, 0.5), 6.0, 0.35, 150, (0.75, 0.86, 1.0))
    right = strip((4.5, 0, 1.9), (0, 0, 0.5), 6.0, 0.35, 150, (1.0, 0.72, 0.52))
    behind = strip((0, 6.0, 2.4), (0, 0, 0.5), 5.0, 0.4, 220, (0.8, 0.88, 1.0))
    open_set((640, 320), 18, clear_back=False, exposure=0.35)
    count = 300
    for frame in range(count):
        t = frame / RATE
        if t < STREGA_CUTS[0]:
            # Along the nose, close, while the light comes over it.
            u = t / STREGA_CUTS[0]
            look((1.75 - 0.9 * u, -3.7, 0.62 + 0.10 * u), (0.42 - 0.25 * u, -1.7, 0.60), frame, lens=58)
            sweep, bright = -3.4 + 5.0 * u, 0.25 + 0.75 * u
        elif t < STREGA_CUTS[1]:
            u = (t - STREGA_CUTS[0]) / (STREGA_CUTS[1] - STREGA_CUTS[0])
            look((4.6, -1.7 + 2.6 * u, 0.85), (0.4, -1.1 + 2.2 * u, 0.62), frame, lens=50)
            sweep, bright = -2.5 + 5 * u, 0.9
        elif t < STREGA_CUTS[2]:
            u = (t - STREGA_CUTS[1]) / (STREGA_CUTS[2] - STREGA_CUTS[1])
            look((-2.6 + 1.1 * u, 4.6, 1.15), (-0.2, 1.4, 0.70), frame, lens=48)
            sweep, bright = 3.0 - 4 * u, 0.9
        else:
            u = (t - STREGA_CUTS[2]) / (count / RATE - STREGA_CUTS[2])
            a = -0.62 + 0.42 * (1 - (1 - u) ** 2)
            look((8.6 * math.sin(a), -8.6 * math.cos(a), 1.35), (0, 0, 0.30), frame, lens=52)
            sweep, bright = -3.0 + 4.0 * (1 - (1 - u) ** 2), 1.0
        above.location.y = sweep
        above.data.energy = 260 * bright
        keep(above, frame, "location")
        above.data.keyframe_insert("energy", frame=frame)
        for wheel in wheels:
            wheel.rotation_euler.x = 0.0
    # Between two shots nothing is on its way from one to the other.
    still(bpy.context.scene.camera)
    return count


def still(*things):
    """Lets every picture show exactly what was set for it."""
    for thing in things:
        for data in (thing, thing.data):
            moves = data.animation_data.action if data.animation_data else None
            for curve in curves_of(moves) if moves else ():
                for key in curve.keyframe_points:
                    key.interpolation = "CONSTANT"


def curves_of(action):
    if hasattr(action, "fcurves"):
        return list(action.fcurves)
    return [curve for layer in action.layers for part in layer.strips for bag in part.channelbags for curve in bag.fcurves]


def film_lebah():
    """A scooter on its way, from the side. It is as long as its wheels turn whole times."""
    group, size, wheels = vehicle("Suryaka Lebah", (0.86, 0.84, 0.78), 0.0)
    group.rotation_euler = (0, 0, -math.pi / 2)
    shadow_floor()
    lamp((-3.0, -4.0, 4.0), (0, 0, 0.6), 210, 1.4, (1.0, 0.95, 0.88))
    lamp((3.5, 2.5, 3.0), (0, 0, 0.6), 260, 1.2, (1.0, 0.80, 0.6))
    light_up(0.5, 0.6)
    open_set((464, 464), 18, blur=True)
    count = 75
    for frame in range(-1, count + 1):
        for wheel in wheels:
            wheel.rotation_euler = (TAU * 10.0 * frame / count, 0, 0)
            keep(wheel, frame, "rotation_euler")
        a = 0.30 * math.sin(TAU * frame / count) - 0.25
        look((6.0 * math.sin(a), -6.0 * math.cos(a), 1.25), (0.0, 0, 0.62), frame, lens=92)
    return count


FILMS = dict(burger=film_burger, coffee=film_coffee, disco=film_disco, strega=film_strega, lebah=film_lebah)


def film():
    wanted = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    only = None
    if wanted[:1] == ["only"]:
        only, wanted = [int(it) for it in wanted[1].split(",")], wanted[2:]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    open_studio()
    for name in wanted or FILMS:
        clear()
        count = FILMS[name]()
        scene = bpy.context.scene
        folder = CLIPS / name
        folder.mkdir(parents=True, exist_ok=True)
        if only is not None:
            for number in only:
                scene.frame_set(number)
                scene.render.filepath = str(folder / f"look-{number:04}")
                bpy.ops.render.render(write_still=True)
            continue
        for old in folder.glob("*.png"):
            old.unlink()
        scene.frame_start, scene.frame_end = 0, count - 1
        scene.render.filepath = str(folder / "")  + "/"
        bpy.ops.render.render(animation=True)
        print("FILMED", name, count, flush=True)


film()
