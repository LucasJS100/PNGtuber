import sys, os, random, math
sys.path.insert(0, os.path.dirname(__file__))
from lib import *

sc = reset()
H = 2.8

# linóleo salpicado
m, nt, p = mat("linoleo")
co = tex_coord(nt)
n = nt.nodes.new("ShaderNodeTexNoise"); n.inputs["Scale"].default_value = 60
link(nt, co, n.inputs["Vector"])
c = color_ramp(nt, n.outputs["Fac"], [(0.45, (0.62, 0.60, 0.55)), (0.55, (0.70, 0.68, 0.62))])
link(nt, c, p.inputs["Base Color"]); p.inputs["Roughness"].default_value = 0.25
piso = m
parede = solid("parede", (0.68, 0.74, 0.72), 0.85)
rodape = solid("rodape", (0.25, 0.30, 0.30), 0.6)
assento = solid("assento", (0.08, 0.28, 0.55), 0.35)
ferro = solid("ferro", (0.55, 0.56, 0.58), 0.3, metal=1.0)
balcao = solid("balcao", (0.60, 0.55, 0.48), 0.5)
tv = solid("tv", (0.02, 0.02, 0.02), 0.15)
relogio = solid("relogio", (0.95, 0.95, 0.93), 0.4)
preto = solid("preto", (0.02, 0.02, 0.02), 0.5)
forro = solid("forro", (0.82, 0.82, 0.78), 0.9)
luz = emissive("luz", (0.95, 1.0, 0.95), 6.0)
porta = solid("porta", (0.55, 0.62, 0.62), 0.5)

plane("piso", (0, 4, 0), (10, 14), piso)
plane("teto", (0, 4, H), (10, 14), forro, rot=(math.pi, 0, 0))
for x in (-5, 5):
    box("parede", (x, 4, H / 2), (0.2, 14, H), parede)
    box("rodape", (x - math.copysign(0.11, x), 4, 0.06), (0.02, 14, 0.12), rodape)
box("parede_fundo", (0, 11, H / 2), (10, 0.2, H), parede)
box("porta", (3.2, 10.88, 1.05), (1.0, 0.05, 2.1), porta)
# balcão de recepção e TV desligada
box("balcao", (-2.5, 9.6, 0.55), (3.0, 0.7, 1.1), balcao)
box("tv", (0.6, 10.87, 2.0), (1.3, 0.06, 0.75), tv)
bpy.ops.mesh.primitive_cylinder_add(radius=0.22, depth=0.04, location=(-1.4, 10.88, 2.25), rotation=(math.pi / 2, 0, 0))
bpy.context.active_object.data.materials.append(relogio)
box("ponteiro", (-1.4, 10.84, 2.3), (0.015, 0.01, 0.12), preto)

# fileiras de cadeiras conjugadas
def cadeira(x, y, rot=0):
    box("assento", (x, y, 0.45), (0.5, 0.46, 0.05), assento)
    box("encosto", (x, y + 0.24 * (1 if rot == 0 else -1), 0.75), (0.5, 0.04, 0.5), assento)
for row in range(3):
    y = 2.0 + row * 2.2
    for i in range(7):
        x = -2.6 + i * 0.56
        cadeira(x, y)
    box("barra", (-2.6 + 3 * 0.56, y, 0.4), (7 * 0.56, 0.06, 0.04), ferro)
    for lx in (-2.8, 1.0):
        box("perna", (lx, y, 0.2), (0.05, 0.4, 0.4), ferro)
# fileira encostada na parede direita
for i in range(8):
    box("assento", (4.55, 1.0 + i * 0.56, 0.45), (0.46, 0.5, 0.05), assento)
    box("encosto", (4.8, 1.0 + i * 0.56, 0.75), (0.04, 0.5, 0.5), assento)

for gx in (-2.4, 0.0, 2.4):
    for gy in (1.5, 4.5, 7.5, 10.0):
        plane("luz", (gx, gy, H - 0.005), (0.6, 1.2), luz, rot=(math.pi, 0, 0))
        area_light((gx, gy, H - 0.02), (0.6, 1.2), 26, color=(0.95, 1.0, 0.95))

camera((-3.6, -2.0, 1.7), (1.5, 9, 1.0), lens=20)
render(sys.argv[-1])
