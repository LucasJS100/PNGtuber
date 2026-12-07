# Controle 3D lilás (estilo "pro" com analógicos desencontrados), genérico, sem marca.
import sys, os, math
sys.path.insert(0, os.path.dirname(__file__))
from lib import *
import bpy, mathutils

EXPORT = bool(os.environ.get("EXPORT"))
def tag(o, p):
    o["part"] = p
    return o

sc = reset()
sc.render.film_transparent = True
sc.view_settings.view_transform = "Standard"
sc.view_settings.exposure = 0.0
sc.world.node_tree.nodes["Background"].inputs[0].default_value = (0.55, 0.52, 0.6, 1)
sc.world.node_tree.nodes["Background"].inputs[1].default_value = 0.22

lilas = solid("lilas", (0.30, 0.20, 0.62), 0.55, spec=0.35)        # corpo
lilas_bt = solid("lilas_bt", (0.27, 0.18, 0.55), 0.45, spec=0.4)    # botões
lilas_esc = solid("lilas_esc", (0.10, 0.05, 0.22), 0.5)             # contorno/letras
aceso = emissive("aceso", (0.80, 0.66, 1.0), 2.0)
cabo_m = solid("cabo", (0.45, 0.36, 0.72), 0.5)

root = bpy.data.objects.new("controle", None)
bpy.context.collection.objects.link(root)

def finish(o, bevel=0.0, seg=3, subd=0, smooth=True):
    if bevel:
        b = o.modifiers.new("b", "BEVEL"); b.width = bevel; b.segments = seg
    if subd:
        s = o.modifiers.new("s", "SUBSURF"); s.levels = subd; s.render_levels = subd
    if smooth:
        for p in o.data.polygons:
            p.use_smooth = True
    o.parent = root
    return o

def ell(name, loc, scale, mat_, rot=(0, 0, 0)):
    bpy.ops.mesh.primitive_uv_sphere_add(radius=1, location=loc, segments=40, ring_count=20)
    o = bpy.context.active_object
    o.name = name; o.scale = scale; o.rotation_euler = rot
    o.data.materials.append(mat_)
    return finish(o)

def cyl(name, loc, r, h, mat_, rot=(0, 0, 0), bev=0.35):
    bpy.ops.mesh.primitive_cylinder_add(radius=r, depth=h, location=loc, vertices=48, rotation=rot)
    o = bpy.context.active_object
    o.name = name
    o.data.materials.append(mat_)
    return finish(o, bevel=min(r, h) * bev, seg=3)

def label(text, loc, size, mat_):
    bpy.ops.object.text_add(location=loc)
    t = bpy.context.active_object
    t.data.body = text
    t.data.align_x = "CENTER"; t.data.align_y = "CENTER"
    t.data.size = size
    fp = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "Poppins-Medium.ttf")
    if os.path.exists(fp):
        t.data.font = bpy.data.fonts.load(fp)
    t.data.materials.append(mat_)
    t.parent = root
    return t

# ---- corpo: silhueta de controle "pro" (vista de cima) extrudada com bordas bem arredondadas
PX = 0.000517
def P(px, py):
    return ((px - 225) * PX, -(py - 235) * PX)
right = [(225,128),(300,124),(343,131),(370,156),(383,205),(388,258),(381,316),(368,357),(346,380),(319,377),(301,351),(286,312),(262,293),(225,289)]
pts = right[:-1] + [(450 - x, y) for (x, y) in reversed(right[1:])]
cd = bpy.data.curves.new("silhueta", "CURVE")
cd.dimensions = "2D"
cd.fill_mode = "BOTH"
cd.extrude = 0.0062
cd.bevel_depth = 0.0068
cd.bevel_resolution = 6
sp = cd.splines.new("BEZIER")
sp.bezier_points.add(len(pts) - 1)
for bp, (x, y) in zip(sp.bezier_points, pts):
    bp.co = (*P(x, y), 0)
    bp.handle_left_type = bp.handle_right_type = "AUTO"
sp.use_cyclic_u = True
corpo = bpy.data.objects.new("corpo", cd)
bpy.context.collection.objects.link(corpo)
corpo.data.materials.append(lilas)
corpo.parent = root
TOP = 0.0062 + 0.0068   # altura da face de cima

# ombros (bumpers) e gatilhos atrás
for s_ in (-1, 1):
    bx_, by_ = P(225 + s_ * 78, 121)
    tag(finish(box("bumper", (bx_, by_, TOP - 0.004), (0.046, 0.009, 0.009), lilas_bt), bevel=0.0042, seg=3, subd=1), "rb" if s_ > 0 else "lb")
    tx_, ty_ = P(225 + s_ * 82, 112)
    trg = finish(box("gatilho", (tx_, ty_, -0.004), (0.032, 0.013, 0.018), lilas_bt), bevel=0.0055, seg=3, subd=1)
    tag(trg, "rt" if s_ > 0 else "lt")
    if s_ > 0 and not EXPORT:
        trg.location.z -= 0.006
        trg.data.materials[0] = aceso

# ---- analógicos desencontrados, topo côncavo
def stick(name, px, py, tilt=(0, 0), active=False):
    x, y = P(px, py)
    cyl(name + "_aro", (x, y, TOP + 0.0004), 0.0152, 0.0026, lilas_esc, bev=0.4)
    if EXPORT:
        tilt = (0, 0)
    st = tag(cyl(name, (x, y, TOP + 0.0055), 0.0122, 0.0082, lilas_bt), name)
    st.rotation_euler = (math.radians(tilt[0]), math.radians(tilt[1]), 0)
    top = cyl(name + "_topo", (x + tilt[1] * 0.0002, y - tilt[0] * 0.0002, TOP + 0.0098), 0.0098, 0.0012, aceso if active else lilas)
    top.rotation_euler = st.rotation_euler
    tag(top, name)
stick("stick_l", 131, 197, tilt=(-14, -12))
stick("stick_r", 282, 262)

# ---- direcional em cruz com contorno
dx, dy = P(172, 262)
for i, (sx_, sy_) in enumerate(((0.025, 0.0082), (0.0082, 0.025))):
    e = i * 0.00015  # evita faces sobrepostas
    finish(box("dpad_borda", (dx, dy, TOP + 0.0004 + e), (sx_ + 0.0028, sy_ + 0.0028, 0.0024), lilas_esc), bevel=0.0012, seg=2)
    tag(finish(box("dpad", (dx, dy, TOP + 0.0018 + e), (sx_, sy_, 0.0034), lilas_bt), bevel=0.0012, seg=2), "dpad")

# ---- botões de ação com letras (A aceso, levemente afundado)
for lab, px, py in (("Y", 345, 170), ("X", 318, 197), ("B", 372, 197), ("A", 345, 224)):
    x, y = P(px, py)
    lit = lab == "A" and not EXPORT
    z = TOP + 0.0018 - (0.0012 if lit else 0)
    tag(cyl("botao_" + lab, (x, y, z), 0.0062, 0.0042, aceso if lit else lilas_bt), "btn_" + lab)
    tag(label(lab, (x, y, z + 0.0024), 0.0064, lilas_esc), "btn_" + lab)

# ---- botões do meio (sem logo)
for nm_, px, py in (("back", 196, 163), ("start", 254, 163), ("", 205, 192), ("", 245, 192)):
    x, y = P(px, py)
    o_ = cyl("meio", (x, y, TOP + 0.0006), 0.0045, 0.0022, lilas_bt)
    if nm_:
        tag(o_, nm_)
x, y = P(225, 156)
cyl("central_aro", (x, y, TOP + 0.0003), 0.0062, 0.0016, aceso)
cyl("central", (x, y, TOP + 0.0011), 0.0049, 0.0018, lilas_bt)
x, y = P(225, 196)
cyl("ponto", (x, y, TOP + 0.0002), 0.0011, 0.001, lilas_esc)

# ---- cabo saindo de cima do controle
bpy.ops.curve.primitive_bezier_curve_add(location=(0, 0, 0))
cv = bpy.context.active_object
sp = cv.data.splines[0]
sp.bezier_points[0].co = (0, 0.056, 0.006)
sp.bezier_points[0].handle_left = (0, 0.045, 0.006)
sp.bezier_points[0].handle_right = (0, 0.075, 0.006)
sp.bezier_points[1].co = (0.004, 0.10, -0.05)
sp.bezier_points[1].handle_left = (0.0, 0.1, -0.01)
sp.bezier_points[1].handle_right = (0.006, 0.17, -0.09)
cv.data.bevel_depth = 0.0022
cv.data.bevel_resolution = 4
cv.data.materials.append(cabo_m)
cv.parent = root

# ---- mãos brilhantes (metaball: palma + dedos fundidos num formato orgânico)
def hand_mat():
    m = bpy.data.materials.new("mao"); m.use_nodes = True
    nt = m.node_tree; nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bs = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bs.inputs["Base Color"].default_value = (1.0, 0.85, 0.55, 1)
    bs.inputs["Roughness"].default_value = 0.6
    bs.inputs["Emission Color"].default_value = (1.0, 0.86, 0.58, 1)
    lw = nt.nodes.new("ShaderNodeLayerWeight"); lw.inputs[0].default_value = 0.35
    mr = nt.nodes.new("ShaderNodeMapRange")
    mr.inputs["To Min"].default_value = 0.12; mr.inputs["To Max"].default_value = 0.75
    link(nt, lw.outputs["Facing"], mr.inputs["Value"])
    link(nt, mr.outputs["Result"], bs.inputs["Emission Strength"])
    link(nt, bs.outputs[0], out.inputs[0])
    return m
mao = hand_mat()
mb = bpy.data.metaballs.new("maos")
mb.resolution = 0.0012; mb.render_resolution = 0.0007; mb.threshold = 0.6
K = 1.9  # raio de influência -> espessura visível
def seg(p0, p1, r):
    p0, p1 = mathutils.Vector(p0), mathutils.Vector(p1)
    d = p1 - p0
    e = mb.elements.new(type="CAPSULE")
    e.co = (p0 + p1) / 2; e.radius = r * K; e.size_x = d.length / 2; e.stiffness = 2.0
    e.rotation = mathutils.Vector((1, 0, 0)).rotation_difference(d.normalized())
def chain(pts, r0, r1):
    n = len(pts) - 1
    for i in range(n):
        seg(pts[i], pts[i + 1], r0 + (r1 - r0) * (i + 0.5) / n)
for s in (-1, 1):
    X = lambda x: s * x
    # palma por baixo/fora da alça
    seg((X(0.072), -0.048, -0.024), (X(0.068), -0.070, -0.025), 0.016)
    # médio, anelar, mindinho: envolvem a alça por baixo e aparecem na borda de dentro
    for i, y in enumerate((-0.046, -0.059, -0.071)):
        r = 0.0062 - i * 0.0005
        chain([(X(0.082), y, -0.020), (X(0.068), y - 0.002, -0.026), (X(0.052), y - 0.003, -0.020), (X(0.044), y - 0.003, -0.010)], r, r * 0.85)
    # indicador pela lateral até o gatilho
    tz = -0.010 if s > 0 else -0.004
    chain([(X(0.082), -0.040, -0.017), (X(0.091), -0.008, -0.010), (X(0.090), 0.030, -0.007), (X(0.080), 0.058, tz)], 0.0052, 0.0044)
    # polegar: base na palma, sobe por dentro da alça, dobra no nó e pousa no controle
    if s > 0:
        tx, ty = P(345, 224); tip = (tx + 0.002, ty - 0.004, TOP + 0.0072)
    else:
        tx, ty = P(131, 197); tip = (tx, ty - 0.003, TOP + 0.0145)
    if not EXPORT:
        chain([(X(0.074), -0.058, -0.010), (X(0.064), -0.046, TOP + 0.002), (X(0.061), -0.028, TOP + 0.0075), tip], 0.0082, 0.0064)
maos = bpy.data.objects.new("maos", mb)
bpy.context.collection.objects.link(maos)
maos.data.materials.append(mao)
maos.parent = root
tag(maos, "maos")

# segurado na frente: alças para o jogador (+Y), face inclinada para ele
if EXPORT:
    from exporter import export
    an = {"top": (0, 0, TOP)}
    for s, k in ((-1, "l"), (1, "r")):
        an["thumb_%s0" % k] = (s * 0.074, -0.058, -0.010)
        an["thumb_%s1" % k] = (s * 0.064, -0.046, TOP + 0.002)
    export(root, sys.argv[-1], {"lilas_bt": "aceso", "lilas": "aceso"}, an)
    sys.exit(0)
root.rotation_euler = (0, 0, 0) if os.environ.get("TOPVIEW") else (math.radians(-38), 0, math.radians(180))

area_light((0.0, -0.25, 0.35), (0.3, 0.3), 1.7, color=(1.0, 0.98, 0.95), rot=(math.radians(35), 0, 0))
area_light((0.0, 0.3, 0.15), (0.3, 0.1), 1.2, color=(0.8, 0.7, 1.0), rot=(math.radians(-70), 0, 0))
camera((0.0, -0.75, 0.22), (0.0, 0.0, -0.01), lens=70) if not os.environ.get("TOPVIEW") else camera((0.0, -0.0001, 0.6), (0.0, 0.0, 0.0), lens=70)
render(sys.argv[-1])
