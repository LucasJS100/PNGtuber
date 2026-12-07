import sys, os, random, math
sys.path.insert(0, os.path.dirname(__file__))
from lib import *

sc = reset()
H, L = 4.2, 60.0

def azulejo(name, c1, c2):
    m, nt, p = mat(name)
    co = tex_coord(nt)
    sep = nt.nodes.new("ShaderNodeSeparateXYZ"); link(nt, co, sep.inputs[0])
    comb = nt.nodes.new("ShaderNodeCombineXYZ")
    link(nt, sep.outputs[1], comb.inputs[0]); link(nt, sep.outputs[2], comb.inputs[1])
    br = nt.nodes.new("ShaderNodeTexBrick")
    br.inputs["Scale"].default_value = 1.0; br.inputs["Mortar Size"].default_value = 0.006
    br.inputs["Brick Width"].default_value = 0.3; br.inputs["Row Height"].default_value = 0.15
    br.inputs["Color1"].default_value = (*c1, 1); br.inputs["Color2"].default_value = (*c2, 1)
    br.inputs["Mortar"].default_value = (0.5, 0.5, 0.48, 1)
    link(nt, comb.outputs[0], br.inputs["Vector"]); link(nt, br.outputs["Color"], p.inputs["Base Color"])
    p.inputs["Roughness"].default_value = 0.2
    return m

parede = azulejo("azulejo", (0.86, 0.86, 0.82), (0.82, 0.82, 0.78))
faixa = azulejo("faixa", (0.10, 0.45, 0.30), (0.09, 0.40, 0.27))
m, nt, p = mat("plataforma")
co = tex_coord(nt)
n = nt.nodes.new("ShaderNodeTexNoise"); n.inputs["Scale"].default_value = 3; n.inputs["Detail"].default_value = 10
link(nt, co, n.inputs["Vector"])
c = color_ramp(nt, n.outputs["Fac"], [(0.3, (0.30, 0.30, 0.29)), (0.7, (0.42, 0.42, 0.40))])
link(nt, c, p.inputs["Base Color"]); p.inputs["Roughness"].default_value = 0.4
plataforma = m
amarelo = solid("borda", (0.8, 0.62, 0.05), 0.6)
trilho_m = solid("trilho", (0.4, 0.38, 0.36), 0.3, metal=1.0)
fosso = solid("fosso", (0.05, 0.05, 0.05), 0.9)
dormente = solid("dormente", (0.18, 0.14, 0.10), 0.9)
pilar = solid("pilar", (0.86, 0.86, 0.82), 0.4)
banco = solid("banco", (0.55, 0.40, 0.22), 0.5)
teto = solid("teto", (0.35, 0.36, 0.36), 0.9)
luz = emissive("luz", (1.0, 0.95, 0.85), 9.0)
placa = solid("placa", (0.08, 0.10, 0.18), 0.5)

box("plataforma_corpo", (2.5, L / 2 - 4, 0.5), (5.0, L, 1.0), plataforma)
box("borda", (0.05, L / 2 - 4, 1.001), (0.4, L, 0.002), amarelo)
plane("fosso", (-2.2, L / 2 - 4, 0), (4.4, L), fosso)
for tx in (-1.5, -2.9):
    box("trilho", (tx, L / 2 - 4, 0.12), (0.08, L, 0.12), trilho_m)
for yy in range(-4, int(L) - 4, 1):
    box("dormente", (-2.2, yy, 0.04), (2.6, 0.25, 0.08), dormente)
box("parede_trilho", (-4.5, L / 2 - 4, H / 2), (0.2, L, H), parede)
box("parede_plat", (5.1, L / 2 - 4, H / 2), (0.2, L, H), parede)
for x, s in ((-4.39, 1), (4.99, -1)):
    box("faixa", (x, L / 2 - 4, 2.6), (0.02, L, 0.35), faixa)
plane("teto", (0.3, L / 2 - 4, H), (9.6, L), teto, rot=(math.pi, 0, 0))
# túnel escuro no fim
box("fim", (0.3, L - 4, H / 2), (9.6, 0.2, H), fosso)

for yy in range(0, int(L) - 8, 6):
    box("pilar", (3.6, yy, H / 2), (0.45, 0.45, H), pilar)
    box("banco", (4.6, yy + 3, 1.45), (0.45, 1.8, 0.06), banco)
    plane("luz", (1.5, yy + 1.5, H - 0.01), (0.25, 2.4), luz, rot=(math.pi, 0, 0))
    area_light((1.5, yy + 1.5, H - 0.03), (0.25, 2.4), 70, color=(1.0, 0.95, 0.85))
    plane("luz2", (-2.2, yy + 1.5, H - 0.01), (0.2, 1.2), luz, rot=(math.pi, 0, 0))
    area_light((-2.2, yy + 1.5, H - 0.03), (0.2, 1.2), 25, color=(1.0, 0.95, 0.85))
    box("placa", (4.99, yy + 1.5, 2.2), (0.03, 1.6, 0.45), placa)

camera((2.2, -3.0, 2.65), (0.5, 30, 1.6), lens=20)
render(sys.argv[-1])
