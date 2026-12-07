import sys, os, random, math
sys.path.insert(0, os.path.dirname(__file__))
from lib import *

sc = reset()
H = 2.5

def concreto(name, base, scale=3.0, rough=0.85, stains=True):
    m, nt, p = mat(name)
    co = tex_coord(nt)
    n = nt.nodes.new("ShaderNodeTexNoise"); n.inputs["Scale"].default_value = scale; n.inputs["Detail"].default_value = 10
    link(nt, co, n.inputs["Vector"])
    c = color_ramp(nt, n.outputs["Fac"], [(0.3, tuple(v * 0.7 for v in base)), (0.5, base), (0.7, tuple(min(1, v * 1.12) for v in base))])
    link(nt, c, p.inputs["Base Color"])
    p.inputs["Roughness"].default_value = rough
    noise_bump(nt, p, scale=120, strength=0.12, coord=co)
    return m

piso = concreto("piso", (0.30, 0.31, 0.30), scale=1.5, rough=0.55)
teto = concreto("teto", (0.42, 0.42, 0.40), scale=4)
pilar = concreto("pilar", (0.50, 0.50, 0.48), scale=6)
faixa_amarela = solid("faixa_amarela", (0.75, 0.55, 0.05), 0.6)
branco = solid("faixa_branca", (0.8, 0.8, 0.78), 0.6)
tubo = emissive("tubo", (0.85, 1.0, 0.9), 14.0)
tubo_off = solid("tubo_apagado", (0.5, 0.52, 0.5), 0.4)
saida = emissive("saida", (0.1, 1.0, 0.3), 8.0)

plane("piso", (0, 20, 0), (40, 60), piso)
plane("teto", (0, 20, H), (40, 60), teto, rot=(math.pi, 0, 0))

# pilares em grade, faixa amarela na base
for gx in (-7.5, -2.5, 2.5, 7.5):
    for gy in range(0, 45, 6):
        box("pilar", (gx, gy, H / 2), (0.6, 0.6, H), pilar)
        box("faixa", (gx, gy, 0.35), (0.62, 0.62, 0.3), faixa_amarela)
# vigas
for gy in range(0, 45, 6):
    box("viga", (0, gy, H - 0.2), (40, 0.4, 0.4), teto)

# vagas: linhas brancas dos dois lados do corredor central
for gy in range(-2, 44, 2):
    for side in (-1, 1):
        box("linha", (side * 5.0, gy + 1.0, 0.002), (5.0, 0.1, 0.004), branco)
for side in (-1, 1):
    box("linha_long", (side * 2.6, 21, 0.002), (0.12, 46, 0.004), faixa_amarela)

# luminárias tubulares no corredor (algumas apagadas)
random.seed(11)
for gy in range(1, 45, 3):
    off = random.random() < 0.18
    for x in (-1.0, 1.0):
        bpy.ops.mesh.primitive_cylinder_add(radius=0.03, depth=1.2, location=(x, gy, H - 0.45), rotation=(0, math.pi / 2, 0))
        o = bpy.context.active_object
        o.data.materials.append(tubo_off if off else tubo)
        if not off:
            area_light((x, gy, H - 0.5), (1.2, 0.1), 30, color=(0.85, 1.0, 0.9))
# placa de saída
box("saida", (0, 44.5, H - 0.7), (0.9, 0.05, 0.3), saida)
point_light((0, 44.0, H - 0.7), 6, color=(0.2, 1.0, 0.4), radius=0.2)

camera((0.4, -1.5, 1.45), (-0.2, 30, 1.1), lens=22)
render(sys.argv[-1])
