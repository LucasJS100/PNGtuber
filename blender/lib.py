# Ajudantes para montar as cenas liminares no Blender (Cycles, CPU).
import bpy, math, random, sys, os


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.samples = int(os.environ.get("SAMPLES", "64"))
    sc.cycles.use_denoising = False
    try:
        sc.cycles.denoiser = "OPENIMAGEDENOISE"
    except Exception:
        pass
    sc.cycles.max_bounces = 6
    sc.cycles.diffuse_bounces = 4
    sc.cycles.glossy_bounces = 3
    sc.cycles.transmission_bounces = 6
    sc.cycles.caustics_reflective = False
    sc.cycles.caustics_refractive = False
    sc.cycles.light_sampling_threshold = 0.01
    sc.cycles.sample_clamp_indirect = 4.0
    w = int(os.environ.get("W", "1920"))
    h = int(os.environ.get("H", "1080"))
    sc.render.resolution_x, sc.render.resolution_y = w, h
    sc.render.resolution_percentage = 100
    sc.view_settings.view_transform = "Filmic" if "Filmic" in [i.identifier for i in sc.view_settings.bl_rna.properties["view_transform"].enum_items] else "AgX"
    sc.view_settings.look = "None"
    sc.view_settings.exposure = float(os.environ.get("EXPO", "-0.3"))
    world = bpy.data.worlds.new("W")
    sc.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.0
    random.seed(7)
    return sc


def mat(name):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    return m, nt, nt.nodes["Principled BSDF"]


def link(nt, a, b):
    nt.links.new(a, b)


def solid(name, color, rough=0.6, spec=0.3, metal=0.0):
    m, nt, p = mat(name)
    p.inputs["Base Color"].default_value = (*color, 1)
    p.inputs["Roughness"].default_value = rough
    p.inputs["Metallic"].default_value = metal
    try:
        p.inputs["Specular IOR Level"].default_value = spec
    except KeyError:
        pass
    return m


def emissive(name, color, strength):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    em = nt.nodes.new("ShaderNodeEmission")
    em.inputs["Color"].default_value = (*color, 1)
    em.inputs["Strength"].default_value = strength
    link(nt, em.outputs[0], out.inputs[0])
    return m


def tex_coord(nt, kind="Object"):
    tc = nt.nodes.new("ShaderNodeTexCoord")
    return tc.outputs[kind]


def noise_bump(nt, p, scale=40.0, strength=0.15, coord=None, detail=8.0):
    n = nt.nodes.new("ShaderNodeTexNoise")
    n.inputs["Scale"].default_value = scale
    n.inputs["Detail"].default_value = detail
    if coord is not None:
        link(nt, coord, n.inputs["Vector"])
    b = nt.nodes.new("ShaderNodeBump")
    b.inputs["Strength"].default_value = strength
    link(nt, n.outputs["Fac"], b.inputs["Height"])
    link(nt, b.outputs["Normal"], p.inputs["Normal"])
    return n


def color_ramp(nt, fac, stops):
    cr = nt.nodes.new("ShaderNodeValToRGB")
    els = cr.color_ramp.elements
    els[0].position, els[0].color = stops[0][0], (*stops[0][1], 1)
    els[1].position, els[1].color = stops[-1][0], (*stops[-1][1], 1)
    for pos, col in stops[1:-1]:
        e = els.new(pos)
        e.color = (*col, 1)
    link(nt, fac, cr.inputs["Fac"])
    return cr.outputs["Color"]


def box(name, loc, size, material, rot=(0, 0, 0)):
    bpy.ops.mesh.primitive_cube_add(size=1, location=loc, rotation=rot)
    o = bpy.context.active_object
    o.name = name
    o.scale = size
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    o.data.materials.append(material)
    return o


def plane(name, loc, size, material, rot=(0, 0, 0)):
    bpy.ops.mesh.primitive_plane_add(size=1, location=loc, rotation=rot)
    o = bpy.context.active_object
    o.name = name
    o.scale = (size[0], size[1], 1)
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    o.data.materials.append(material)
    return o


def area_light(loc, size, energy, color=(1, 1, 1), rot=(0, 0, 0), shape="RECTANGLE"):
    ld = bpy.data.lights.new("A", "AREA")
    ld.shape = shape
    if shape == "RECTANGLE":
        ld.size, ld.size_y = size
    else:
        ld.size = size[0]
    ld.energy = energy
    ld.color = color
    o = bpy.data.objects.new("A", ld)
    try:
        o.visible_camera = False
    except Exception:
        pass
    o.location = loc
    o.rotation_euler = rot
    bpy.context.collection.objects.link(o)
    return o


def point_light(loc, energy, color=(1, 1, 1), radius=0.1):
    ld = bpy.data.lights.new("P", "POINT")
    ld.energy = energy
    ld.color = color
    ld.shadow_soft_size = radius
    o = bpy.data.objects.new("P", ld)
    o.location = loc
    bpy.context.collection.objects.link(o)
    return o


def camera(loc, look_at, lens=24.0):
    cd = bpy.data.cameras.new("C")
    cd.lens = lens
    o = bpy.data.objects.new("C", cd)
    o.location = loc
    bpy.context.collection.objects.link(o)
    bpy.context.scene.camera = o
    import mathutils
    d = mathutils.Vector(look_at) - mathutils.Vector(loc)
    o.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()
    return o


def render(path):
    sc = bpy.context.scene
    sc.render.image_settings.file_format = "PNG"
    sc.render.image_settings.color_mode = "RGBA" if sc.render.film_transparent else "RGB"
    sc.render.filepath = path
    bpy.ops.render.render(write_still=True)
