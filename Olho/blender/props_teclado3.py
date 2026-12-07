# Teclado Ajazz AK820 Pro (75% ANSI, 81 teclas, tela 0,85" + knob), branco, + mouse,
# com mão esquerda no teclado e mão direita no mouse (que vai ao teclado quando precisa).
# EXPORT=1: exporta peças animáveis para o app (teclas por scancode, mouse, palmas, knob).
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
sc.world.node_tree.nodes["Background"].inputs[0].default_value = (0.5, 0.48, 0.55, 1)
sc.world.node_tree.nodes["Background"].inputs[1].default_value = 0.16

caixa = solid("caixa", (0.78, 0.78, 0.80), 0.45)
tecla = solid("tecla", (0.86, 0.86, 0.88), 0.5)
mod = solid("tecla_mod", (0.70, 0.70, 0.74), 0.5)
legenda = solid("legenda", (0.10, 0.10, 0.13), 0.6)
acesa = emissive("acesa", (0.66, 0.50, 1.0), 1.15)
legenda_acesa = solid("legenda_acesa", (0.08, 0.05, 0.14), 0.5)
knobm = solid("knob", (0.62, 0.62, 0.66), 0.25)
moldura = solid("moldura", (0.05, 0.05, 0.07), 0.3)
tela = emissive("tela", (0.42, 0.30, 0.85), 0.9)
mousem = solid("mouse", (0.84, 0.84, 0.86), 0.4)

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

root = bpy.data.objects.new("teclado", None)
bpy.context.collection.objects.link(root)

def rounded(o, w, seg=2, subd=1):
    b = o.modifiers.new("b", "BEVEL"); b.width = w; b.segments = seg
    if subd:
        s = o.modifiers.new("s", "SUBSURF"); s.levels = subd; s.render_levels = subd
    for p in o.data.polygons:
        p.use_smooth = True
    o.parent = root
    return o

PU = 0.01905            # passo de uma tecla (19,05 mm)
CAP = PU - 0.0019       # tecla
KW = 16 * PU
FGAP = 0.2 * PU         # espaço entre a fileira F e o resto
KH = 6 * PU + FGAP
M = "m"  # tecla modificadora (cor mais escura)
# (legenda, largura em unidades, scancode, estilo)  estilo: "" normal, "m" modificadora, "a" destaque
F = [("Esc",1,0x01,"a"),(None,0.25,0,""),("F1",1,0x3B,M),("F2",1,0x3C,M),("F3",1,0x3D,M),("F4",1,0x3E,M),(None,0.25,0,""),
     ("F5",1,0x3F,""),("F6",1,0x40,""),("F7",1,0x41,""),("F8",1,0x42,""),(None,0.25,0,""),
     ("F9",1,0x43,M),("F10",1,0x44,M),("F11",1,0x57,M),("F12",1,0x58,M),(None,0.25,0,"")]
layout = [
    [("`",1,0x29,""),("1",1,0x02,""),("2",1,0x03,""),("3",1,0x04,""),("4",1,0x05,""),("5",1,0x06,""),("6",1,0x07,""),("7",1,0x08,""),("8",1,0x09,""),("9",1,0x0A,""),("0",1,0x0B,""),("-",1,0x0C,""),("=",1,0x0D,""),("Backspace",2,0x0E,M),("Del",1,0xE053,M)],
    [("Tab",1.5,0x0F,M),("Q",1,0x10,""),("W",1,0x11,""),("E",1,0x12,""),("R",1,0x13,""),("T",1,0x14,""),("Y",1,0x15,""),("U",1,0x16,""),("I",1,0x17,""),("O",1,0x18,""),("P",1,0x19,""),("[",1,0x1A,""),("]",1,0x1B,""),("\\",1.5,0x2B,M),("PgUp",1,0xE049,M)],
    [("Caps",1.75,0x3A,M),("A",1,0x1E,""),("S",1,0x1F,""),("D",1,0x20,""),("F",1,0x21,""),("G",1,0x22,""),("H",1,0x23,""),("J",1,0x24,""),("K",1,0x25,""),("L",1,0x26,""),(";",1,0x27,""),("'",1,0x28,""),("Enter",2.25,0x1C,"a"),("PgDn",1,0xE051,M)],
    [("Shift",2.25,0x2A,M),("Z",1,0x2C,""),("X",1,0x2D,""),("C",1,0x2E,""),("V",1,0x2F,""),("B",1,0x30,""),("N",1,0x31,""),("M",1,0x32,""),(",",1,0x33,""),(".",1,0x34,""),("/",1,0x35,""),("Shift",1.75,0x36,M),("↑",1,0xE048,M),("End",1,0xE04F,M)],
    [("Ctrl",1.25,0x1D,M),("Win",1.25,0xE05B,M),("Alt",1.25,0x38,M),("",6.25,0x39,""),("Alt",1,0xE038,M),("Fn",1,0,M),("Ctrl",1,0xE01D,M),("←",1,0xE04B,M),("↓",1,0xE050,M),("→",1,0xE04D,M)],
]
LIT = {} if EXPORT else {"W": 1, "A": 1}
OX = -(KW + 0.075) / 2
OY = KH / 2
def K(x, y, z):
    return (x + OX, y + OY, z)
def row_y(r):  # r = 0 fileira F, 1..5 resto (pode ser fracionário)
    return -(r * PU + (FGAP if r >= 0.999 else r * FGAP)) - PU / 2 + OY
def col_x(u):
    return u * PU + OX

rounded(box("caixa", K(KW / 2, -KH / 2, -0.0075), (KW + 0.014, KH + 0.014, 0.017), caixa), 0.005, 3, 1)
pos = {}
FONT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "Poppins-Medium.ttf")
font = bpy.data.fonts.load(FONT) if os.path.exists(FONT) else None
ARROWF = next((f for f in ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", "C:/Windows/Fonts/seguisym.ttf") if os.path.exists(f)), "")
def key(lab, x, w, r, code, style):
    y = row_y(r)
    lit = lab in LIT
    mat = acesa if lit else (mod if style == M else (acesa if style == "a" and not EXPORT and False else tecla))
    if style == "a":
        mat = acesa if lit else solid("tecla_destaque", (0.58, 0.46, 0.92), 0.5) if "tecla_destaque" not in bpy.data.materials else bpy.data.materials["tecla_destaque"]
    k = box("tecla", (x + w / 2 + OX, y, 0.004 - (0.0025 if lit else 0)), (w - 0.0019, CAP, 0.008), mat)
    rounded(k, 0.0022, 2, 0 if EXPORT else 1)
    pn = "k_%X" % code if code else None
    if pn:
        tag(k, pn)
    if lab:
        bpy.ops.object.text_add(location=(x + w / 2 + OX, y, 0.0084 - (0.0025 if lit else 0)))
        t = bpy.context.active_object
        t.data.body = lab
        t.data.align_x = "CENTER"; t.data.align_y = "CENTER"
        t.data.size = 0.0072 if len(lab) == 1 else (0.0046 if len(lab) <= 3 else 0.0036)
        t.data.resolution_u = 3
        if lab in ("←", "↑", "→", "↓") and os.path.exists(ARROWF):
            t.data.font = bpy.data.fonts.load(ARROWF, check_existing=True)
        elif font:
            t.data.font = font
        t.data.materials.append(legenda_acesa if lit else legenda)
        t.parent = root
        if pn:
            tag(t, pn)
    pos[(lab, r)] = (x + w / 2 + OX, y)

x = 0.0
for lab, wu, code, st in F:
    w = wu * PU
    if lab is not None:
        key(lab, x, w, 0, code, st)
    x += w
# tela 0,85" e knob no canto superior direito
sx = x + 0.01 * 0
tw_ = 1.0 * PU
rounded(box("moldura", (sx + tw_ / 2 + OX, row_y(0), 0.0015), (tw_ - 0.001, PU - 0.001, 0.003), moldura), 0.0012, 2, 0)
tl = box("tela", (sx + tw_ / 2 + OX, row_y(0), 0.0032), (tw_ - 0.004, PU - 0.005, 0.0004), tela)
tl.parent = root
tag(tl, "tela")
x = sx + tw_
bpy.ops.mesh.primitive_cylinder_add(vertices=40, radius=PU * 0.42, depth=0.012, location=(x + PU / 2 + OX, row_y(0), 0.006))
kb_ = bpy.context.active_object
kb_.data.materials.append(knobm)
rounded(kb_, 0.0012, 2, 0)
tag(kb_, "knob")
# marca no knob (para ver o giro)
mk = box("marca", (x + PU / 2 + OX, row_y(0) + PU * 0.25, 0.0121), (0.0012, PU * 0.25, 0.0006), moldura)
mk.parent = root
tag(mk, "knob")
for r, row in enumerate(layout, start=1):
    x = 0.0
    for lab, wu, code, st in row:
        w = wu * PU
        key(lab, x, w, r, code, st)
        x += w

# ---- metaballs
def mball(name, part):
    mb = bpy.data.metaballs.new(name)
    mb.resolution = 0.0012; mb.render_resolution = 0.0008; mb.threshold = 0.6
    o = bpy.data.objects.new(name, mb)
    bpy.context.collection.objects.link(o)
    o.data.materials.append(mao)
    o.parent = root
    if part:
        tag(o, part)
    return mb
KR = 1.9
def seg(mb, p0, p1, r):
    p0, p1 = mathutils.Vector(p0), mathutils.Vector(p1)
    d = p1 - p0
    e = mb.elements.new(type="CAPSULE")
    e.co = (p0 + p1) / 2; e.radius = r * KR; e.size_x = max(d.length / 2, 1e-5); e.stiffness = 2.0
    e.rotation = mathutils.Vector((1, 0, 0)).rotation_difference(d.normalized() if d.length > 1e-6 else mathutils.Vector((1, 0, 0)))
def chain(mb, pts, r0, r1):
    n = len(pts) - 1
    for i in range(n):
        seg(mb, pts[i], pts[i + 1], r0 + (r1 - r0) * (i + 0.5) / n)

PZ = 0.026
def palm(name, part, cx, knuckles):
    pm = mball(name, part)
    seg(pm, (col_x(cx - 0.9), row_y(5.25), PZ), (col_x(cx + 0.9), row_y(5.25), PZ + 0.001), 0.0115)
    seg(pm, (col_x(cx - 0.6), row_y(5.85), PZ - 0.002), (col_x(cx + 0.6), row_y(5.85), PZ - 0.001), 0.0115)
    pc = (col_x(cx), row_y(5.5), PZ)
    for k, p in knuckles.items():
        seg(pm, ((p[0] + pc[0]) / 2, (p[1] + pc[1]) / 2, PZ), p, 0.0058 if not k.startswith("kn_thumb") else 0.0072)
    return pc

# mão esquerda (WASD): mindinho Shift, anelar A, médio W, indicador D, polegar espaço
kl = {
    "kn_pinky": (col_x(1.75), row_y(4.55), PZ - 0.002),
    "kn_ring": (col_x(2.5), row_y(4.35), PZ + 0.001),
    "kn_middle": (col_x(3.3), row_y(4.3), PZ + 0.002),
    "kn_index": (col_x(4.1), row_y(4.4), PZ + 0.001),
    "kn_thumb": (col_x(4.55), row_y(5.4), PZ - 0.004),
}
pl = palm("palma", "palma", 3.1, kl)
# mão direita no teclado (J K L ;) — no app ela vem do mouse quando precisa
kr = {
    "kn_index_r": (col_x(8.3), row_y(4.4), PZ + 0.001),
    "kn_middle_r": (col_x(9.25), row_y(4.3), PZ + 0.002),
    "kn_ring_r": (col_x(10.15), row_y(4.35), PZ + 0.001),
    "kn_pinky_r": (col_x(10.95), row_y(4.55), PZ - 0.002),
    "kn_thumb_r": (col_x(7.65), row_y(5.4), PZ - 0.004),
}
pr = palm("palmad", "palma_d", 9.6, kr)

if not EXPORT:
    fm = mball("dedos", None)
    homes = {"kn_pinky": ("Shift", 4), "kn_ring": ("A", 3), "kn_middle": ("W", 2), "kn_index": ("D", 3), "kn_thumb": ("", 5)}
    for k, (lab, r) in homes.items():
        kx, ky, kz = kl[k]
        tx, ty = pos[(lab, r)] if lab else (col_x(5.6), row_y(5))
        press = 0.0025 if lab in LIT else 0
        tip = (tx, ty, 0.0115 - press)
        mid = ((kx + tx) / 2, (ky + ty) / 2, max(kz, tip[2]) + 0.008)
        chain(fm, [(kx, ky, kz), mid, tip], 0.0056, 0.0048)

# ---- mouse (peças: mouse, mouse_bl, mouse_br, mouse_roda, mouse_mao, mouse_dedo_l/r)
mx, my = KW + 0.055 + OX, -KH / 2 + OY - 0.01
bpy.ops.mesh.primitive_uv_sphere_add(radius=1, location=(mx, my, 0.006), segments=40, ring_count=20)
body = bpy.context.active_object
body.scale = (0.019, 0.030, 0.011)
body.data.materials.append(mousem)
for p in body.data.polygons:
    p.use_smooth = True
body.parent = root
tag(body, "mouse")
for s_, nm_ in ((-1, "mouse_bl"), (1, "mouse_br")):
    bt = box(nm_, (mx + s_ * 0.0068, my + 0.0165, 0.0148), (0.0118, 0.021, 0.0028), mousem,
             rot=(math.radians(-14), math.radians(s_ * 10), 0))
    rounded(bt, 0.0012, 2, 1)
    tag(bt, nm_)
whl = box("roda", (mx, my + 0.017, 0.0158), (0.0028, 0.008, 0.005), mod)
rounded(whl, 0.0012, 2, 1)
tag(whl, "mouse_roda")
mm = mball("mmao", "mouse_mao")
seg(mm, (mx - 0.002, my - 0.022, 0.020), (mx, my - 0.006, 0.0215), 0.013)
chain(mm, [(mx - 0.013, my - 0.004, 0.017), (mx - 0.021, my + 0.006, 0.010), (mx - 0.022, my + 0.016, 0.006)], 0.0055, 0.0047)
chain(mm, [(mx + 0.011, my - 0.006, 0.019), (mx + 0.018, my + 0.006, 0.014), (mx + 0.019, my + 0.016, 0.008)], 0.0048, 0.0042)
for s_, nm_ in ((-1, "mouse_dedo_l"), (1, "mouse_dedo_r")):
    dm = mball("md" + nm_[-1], nm_)
    x0 = mx + s_ * 0.0062
    chain(dm, [(x0, my - 0.006, 0.0215), (x0 + s_ * 0.0005, my + 0.010, 0.0215), (x0 + s_ * 0.0008, my + 0.022, 0.0175)], 0.0052, 0.0046)

if EXPORT:
    from exporter import export
    an = dict(kl)
    an.update(kr)
    an["palm"] = pl
    an["palm_r"] = pr
    an["mouse_palm"] = (mx - 0.001, my - 0.014, 0.021)
    an["split"] = ((pos[("G", 3)][0] + pos[("H", 3)][0]) / 2, 0, 0)
    an["knob_c"] = (col_x(15.5), row_y(0), 0.006)
    export(root, sys.argv[-1], {"tecla": "acesa", "tecla_mod": "acesa", "tecla_destaque": "acesa", "legenda": "legenda_acesa", "mouse": "acesa", "tela": "acesa"}, an)
    sys.exit(0)

incl = float(os.environ.get("INCL", "35"))
root.rotation_euler = (math.radians(-incl), 0, math.radians(180 + float(os.environ.get("GIRO", "0"))))
area_light((0.0, -0.25, 0.35), (0.3, 0.3), 2.2, color=(1.0, 0.97, 0.92), rot=(math.radians(35), 0, 0))
area_light((0.0, 0.3, 0.05), (0.3, 0.1), 0.6, color=(0.7, 0.5, 1.0), rot=(math.radians(-85), 0, 0))
camera((0.0, -0.95, 0.28), (0.0, 0.0, -0.01), lens=70)
render(sys.argv[-1])
