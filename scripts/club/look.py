"""Pictures of the club made by Blender, with the real materials and lamps. They are for
judging the design, and not used by the game."""

import math

import bpy
import numpy as np
from mathutils import Matrix, Vector

from materials import GLASS, GLOWS, HOLES, MIRROR, PLAIN, SCREEN, VELVET


def scene(samples, wide=880, high=550):
    """An empty scene that Cycles renders on the graphics chip."""
    for it in list(bpy.data.objects):
        bpy.data.objects.remove(it, do_unlink=True)
    here = bpy.context.scene
    here.render.engine = "CYCLES"
    chips = bpy.context.preferences.addons["cycles"].preferences
    chips.compute_device_type = "METAL"
    chips.get_devices()
    for it in chips.devices:
        it.use = it.type == "METAL"
    here.cycles.device = "GPU"
    here.cycles.samples = samples
    here.cycles.use_denoising = True
    here.cycles.adaptive_threshold = 0.06
    here.cycles.max_bounces = 6
    here.cycles.diffuse_bounces = 4
    here.cycles.glossy_bounces = 3
    here.cycles.transparent_max_bounces = 16
    here.cycles.sample_clamp_indirect = 4.0
    here.cycles.use_light_tree = True
    here.render.resolution_x, here.render.resolution_y = wide, high
    here.view_settings.view_transform = "Standard"
    here.render.use_persistent_data = True
    return here


def mesh_of(name, corners, faces, about, uv=True):
    """A mesh from the heap's corners and faces."""
    mesh = bpy.data.meshes.new(name)
    triangle = faces[:, 2] == faces[:, 3]
    counts = np.where(triangle, 3, 4)
    loops = faces.ravel()[~np.stack([np.zeros_like(triangle)] * 3 + [triangle], axis=1).ravel()]
    mesh.vertices.add(len(corners))
    mesh.vertices.foreach_set("co", corners[:, :3].astype(np.float32).ravel())
    mesh.loops.add(len(loops))
    mesh.loops.foreach_set("vertex_index", loops.astype(np.int32))
    mesh.polygons.add(len(faces))
    mesh.polygons.foreach_set("loop_start", np.concatenate([[0], np.cumsum(counts)[:-1]]).astype(np.int32))
    mesh.polygons.foreach_set("material_index", about[:, 0].astype(np.int32))
    mesh.polygons.foreach_set("use_smooth", np.ones(len(faces), bool))
    if uv:
        layer = mesh.uv_layers.new(name="picture")
        layer.data.foreach_set("uv", corners[loops, 6:8].astype(np.float32).ravel())
        tint = mesh.color_attributes.new("tint", "FLOAT_COLOR", "POINT")
        tint.data.foreach_set("color", corners[:, 8:12].astype(np.float32).ravel())
    mesh.update(calc_edges=True)
    mesh.normals_split_custom_set_from_vertices(corners[:, 3:6].astype(np.float32))
    return mesh


def surface(it):
    """A material of Blender that looks like one of the club's."""
    m = bpy.data.materials.new(it.name[-60:])
    m.use_nodes = True
    tree = m.node_tree
    tree.nodes.clear()
    new, link = tree.nodes.new, tree.links.new
    out = new("ShaderNodeOutputMaterial")
    vertex = new("ShaderNodeVertexColor")
    vertex.layer_name = "tint"

    def times(a, b):
        mix = new("ShaderNodeMix")
        mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
        mix.clamp_result = False
        mix.inputs["Factor"].default_value = 1.0
        for socket, value in ((mix.inputs[6], a), (mix.inputs[7], b)):
            if isinstance(value, tuple):
                socket.default_value = (*value, 1)
            else:
                link(value, socket)
        return mix.outputs[2]

    picture = None
    if isinstance(it.colour, tuple):
        colour = times(tuple(np.array(it.colour) * it.tint), vertex.outputs["Color"])
    else:
        picture = new("ShaderNodeTexImage")
        picture.image = bpy.data.images.load(str(it.colour), check_existing=True)
        if it.kind == SCREEN:
            # Only the first picture of its sheet, which is at the top left.
            place, part = new("ShaderNodeUVMap"), new("ShaderNodeMapping")
            part.inputs["Scale"].default_value = (1 / it.rough, 1 / it.metal, 1)
            part.inputs["Location"].default_value = (0, 1 - 1 / it.metal, 0)
            link(place.outputs[0], part.inputs[0])
            link(part.outputs[0], picture.inputs[0])
        colour = times(times(picture.outputs["Color"], tuple(it.tint)), vertex.outputs["Color"])

    def seen(strength):
        """Shines at the camera and in mirrors, but does not light the room."""
        path = new("ShaderNodeLightPath")
        either = new("ShaderNodeMath")
        either.operation = "MAXIMUM"
        link(path.outputs["Is Camera Ray"], either.inputs[0])
        link(path.outputs["Is Glossy Ray"], either.inputs[1])
        own = new("ShaderNodeMath")
        own.operation = "MULTIPLY"
        link(either.outputs[0], own.inputs[0])
        if isinstance(strength, float):
            own.inputs[1].default_value = strength
        else:
            link(strength, own.inputs[1])
        light = new("ShaderNodeEmission")
        link(colour, light.inputs["Color"])
        link(own.outputs[0], light.inputs["Strength"])
        return light

    m.cycles.emission_sampling = "NONE"
    if it.kind == GLOWS:
        link(seen(1.0).outputs[0], out.inputs[0])
        return m
    if it.kind == SCREEN:
        link(seen(vertex.outputs["Alpha"]).outputs[0], out.inputs[0])
        return m
    if it.kind == GLASS:
        clear, shine, mix = new("ShaderNodeBsdfTransparent"), new("ShaderNodeBsdfGlossy"), new("ShaderNodeMixShader")
        link(colour, clear.inputs["Color"])
        shine.inputs["Roughness"].default_value = 0.05
        edge = new("ShaderNodeFresnel")
        link(edge.outputs[0], mix.inputs[0])
        link(clear.outputs[0], mix.inputs[1])
        link(shine.outputs[0], mix.inputs[2])
        link(mix.outputs[0], out.inputs[0])
        return m
    body = new("ShaderNodeBsdfPrincipled")
    link(colour, body.inputs["Base Color"])
    body.inputs["Roughness"].default_value = min(it.rough, 1.0)
    body.inputs["Metallic"].default_value = 1.0 if it.kind == MIRROR else (it.metal or 0.0)
    if it.kind == VELVET:
        body.inputs["Sheen Weight"].default_value = 0.6
    if it.arm is not None and it.repeats:
        arm, split = new("ShaderNodeTexImage"), new("ShaderNodeSeparateColor")
        arm.image = bpy.data.images.load(str(it.arm), check_existing=True)
        arm.image.colorspace_settings.name = "Non-Color"
        link(arm.outputs["Color"], split.inputs[0])
        rough = new("ShaderNodeMath")
        rough.operation = "MULTIPLY"
        rough.inputs[1].default_value = it.rough
        link(split.outputs[1], rough.inputs[0])
        link(rough.outputs[0], body.inputs["Roughness"])
        if it.metal is None:
            link(split.outputs[2], body.inputs["Metallic"])
    if it.normal is not None and it.repeats:
        relief, bent = new("ShaderNodeTexImage"), new("ShaderNodeNormalMap")
        relief.image = bpy.data.images.load(str(it.normal), check_existing=True)
        relief.image.colorspace_settings.name = "Non-Color"
        link(relief.outputs["Color"], bent.inputs["Color"])
        bent.inputs["Strength"].default_value = it.relief
        link(bent.outputs[0], body.inputs["Normal"])
    end = body.outputs[0]
    if it.kind == HOLES and picture is not None:
        path = getattr(it, "alpha", None)
        clear, mix = new("ShaderNodeBsdfTransparent"), new("ShaderNodeMixShader")
        if path is not None:
            holes = new("ShaderNodeTexImage")
            holes.image = bpy.data.images.load(str(path), check_existing=True)
            holes.image.colorspace_settings.name = "Non-Color"
            link(holes.outputs["Color"], mix.inputs[0])
        else:
            link(picture.outputs["Alpha"], mix.inputs[0])
        link(clear.outputs[0], mix.inputs[1])
        link(end, mix.inputs[2])
        end = mix.outputs[0]
    link(end, out.inputs[0])
    return m


def lamps(heap, groups):
    """Lamps of some groups. `groups` says how bright each is, and in what colour."""
    made = []
    for k, it in enumerate(heap.lamps):
        if it["group"] not in groups:
            continue
        kind = "AREA" if it["size"] else "SPOT" if it["aim"] else "POINT"
        light = bpy.data.lights.new(f"lamp {k}", kind)
        colour = np.array(it["colour"]) * groups[it["group"]]
        most = max(colour.max(), 1e-9)
        light.color = tuple(colour / most)
        light.energy = it["power"] * most
        if kind == "AREA":
            light.shape = "RECTANGLE"
            light.size, light.size_y = it["size"]
        else:
            light.shadow_soft_size = max(it["radius"], 0.01)
        if kind == "SPOT":
            light.spot_size, light.spot_blend = math.radians(it["cone"]), it["blend"]
        own = bpy.data.objects.new(light.name, light)
        if it["aim"]:
            back = -Vector(it["aim"]).normalized()
            along = Vector(it["along"])
            side = (along - back * along.dot(back))
            if side.length < 1e-4:
                side = back.orthogonal()
            side.normalize()
            up = back.cross(side)
            own.matrix_world = Matrix((( side.x, up.x, back.x, it["at"][0]), (side.y, up.y, back.y, it["at"][1]), (side.z, up.z, back.z, it["at"][2]), (0, 0, 0, 1)))
        else:
            own.location = it["at"]
        own.visible_camera = False
        own.visible_glossy = False
        bpy.context.scene.collection.objects.link(own)
        made.append(own)
    return made


def look(heap, library, views, told):
    here = scene(48)
    corners, faces, about = heap.joined()
    mesh = mesh_of("club", corners, faces, about)
    used = set(np.unique(about[:, 0]).tolist())
    for it in library.ordered():
        mesh.materials.append(surface(it) if it.number in used else None)
    own = bpy.data.objects.new("club", mesh)
    here.collection.objects.link(own)
    lamps(heap, {"lamps": (1, 1, 1), "wash_a": (8.0, 1.2, 5.0), "wash_b": (1.5, 2.5, 9.0)})
    # The ground around it, and the last light of the day.
    ground = bpy.data.meshes.new("ground")
    ground.from_pydata([(-60, -60, 0), (60, -60, 0), (60, 80, 0), (-60, 80, 0)], [], [(0, 1, 2, 3)])
    here.collection.objects.link(bpy.data.objects.new("ground", ground))
    world = bpy.data.worlds.new("dusk")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.030, 0.045, 0.085, 1)
    here.world = world
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    here.collection.objects.link(camera)
    here.camera = camera
    camera.data.clip_start = 0.02
    for out, eye, target in views:
        eye, target = (Vector([float(it) for it in at.split(",")]) for at in (eye, target))
        camera.location = eye
        camera.rotation_euler = (target - eye).to_track_quat("-Z", "Y").to_euler()
        camera.data.angle = math.radians(82)
        here.render.filepath = out
        bpy.ops.render.render(write_still=True)
        told(f"{out}")
