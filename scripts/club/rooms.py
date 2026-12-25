"""What one sees all around from the middle of each room, for everything polished to
mirror: mirrors, bottles, brass, black counters and the pond.

Every room has one picture of its whole surroundings, 512 by 256, and five smaller ones
that are ever more washed out, for things that are less polished. Matches `ROOMS` in
crates/assets/src/club.rs and `around_room` in club.wgsl."""

import math

import bpy
import numpy as np
from mathutils import Matrix, Vector

import look
from bake import OUT
from plan import VIEWS

WIDE, HIGH, LEVELS = 512, 256, 6
# The brightest light that a picture can show.
BRIGHTEST = 8.0


def everything(heap, library, told, samples=160):
    here = look.scene(samples, WIDE, HIGH)
    here.render.film_transparent = True
    here.render.image_settings.file_format, here.render.image_settings.color_depth = "OPEN_EXR", "32"
    here.render.image_settings.color_mode = "RGBA"
    here.view_settings.view_transform = "Raw"
    corners, faces, about = heap.joined()
    mesh = look.mesh_of("club", corners, faces, about)
    used = set(np.unique(about[:, 0]).tolist())
    for it in library.ordered():
        mesh.materials.append(look.surface(it) if it.number in used else None)
    here.collection.objects.link(bpy.data.objects.new("club", mesh))
    look.lamps(heap, {"lamps": (1, 1, 1)})
    world = bpy.data.worlds.new("night")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0, 0, 0, 1)
    here.world = world
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    here.collection.objects.link(camera)
    here.camera = camera
    around(camera)
    levels = [[] for _ in range(LEVELS)]
    lobes = [lobe(k) for k in range(2, LEVELS)]
    for number, view in enumerate(VIEWS):
        picture = taken(here, camera, view["eye"])
        told(f"room {number}: {picture[:, :, :3].mean():.3f} bright, {1 - picture[:, :, 3].mean():.0%} sky")
        smaller = halved(picture)
        levels[0].append(picture)
        levels[1].append(smaller)
        source = halved(smaller).reshape(-1, 4)
        for k, weights in enumerate(lobes, 2):
            levels[k].append((weights @ source).reshape(HIGH >> k, WIDE >> k, 4))
    # Level after level, and in each of them room after room.
    (OUT / "rooms.bin").write_bytes(b"".join(coded(np.stack(it)).tobytes() for it in levels))
    told(f"written: {len(VIEWS)} rooms")


def around(camera):
    """A camera that sees everything. Its picture begins and ends at -x, with +x in the
    middle and +y to the left of that."""
    camera.data.type, camera.data.panorama_type = "PANO", "EQUIRECTANGULAR"
    camera.data.clip_start = 0.02


def taken(here, camera, eye):
    """The picture from one place, with its rows from the top."""
    camera.matrix_world = Matrix.Translation(Vector(eye)) @ Matrix.Rotation(math.radians(-90), 4, "Z") @ Matrix.Rotation(math.radians(90), 4, "X")
    here.render.filepath = str(OUT / "room.exr")
    bpy.ops.render.render(write_still=True)
    image = bpy.data.images.load(here.render.filepath, check_existing=False)
    image.colorspace_settings.name = "Non-Color"
    pixels = np.empty(WIDE * HIGH * 4, np.float32)
    image.pixels.foreach_get(pixels)
    bpy.data.images.remove(image)
    (OUT / "room.exr").unlink()
    pixels = np.nan_to_num(pixels.reshape(HIGH, WIDE, 4)[::-1])
    return np.concatenate([np.clip(pixels[:, :, :3], 0, BRIGHTEST), np.clip(pixels[:, :, 3:], 0, 1)], axis=2)


def halved(picture):
    return 0.25 * (picture[::2, ::2] + picture[1::2, ::2] + picture[::2, 1::2] + picture[1::2, 1::2])


def ways(wide, high):
    """Which way each pixel looks, and how much of the sphere it covers."""
    turn = math.pi - 2 * math.pi * (np.arange(wide) + 0.5) / wide
    down = math.pi * (np.arange(high) + 0.5) / high
    turn, down = np.meshgrid(turn, down)
    way = np.stack([np.sin(down) * np.cos(turn), np.sin(down) * np.sin(turn), np.cos(down)], axis=2)
    return way.reshape(-1, 3).astype(np.float32), np.sin(down).ravel().astype(np.float32)


def lobe(level):
    """What each pixel of a level gathers from the picture of level 2 (GGX)."""
    rough = (level / (LEVELS - 1)) ** 1.5
    a = rough ** 2
    here, _ = ways(WIDE >> level, HIGH >> level)
    there, share = ways(WIDE >> 2, HIGH >> 2)
    cosine = np.clip(here @ there.T, -1, 1)
    middle = 0.5 + 0.5 * cosine
    weights = np.maximum(cosine, 0) * (a / (middle * (a * a - 1) + 1)) ** 2 * share
    return weights / weights.sum(1, keepdims=True)


def coded(picture):
    """Eight bits for each number: light as the root that GPUs undo by themselves, and how
    much of the sky is hidden as it is."""
    light = np.clip(picture[..., :3] / BRIGHTEST, 0, 1)
    light = np.where(light <= 0.0031308, 12.92 * light, 1.055 * np.maximum(light, 1e-9) ** (1 / 2.4) - 0.055)
    return np.round(255 * np.concatenate([light, picture[..., 3:]], axis=-1)).astype(np.uint8)
