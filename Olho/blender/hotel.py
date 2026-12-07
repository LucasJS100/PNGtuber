import sys, os, random, math
sys.path.insert(0, os.path.dirname(__file__))
from lib import *

sc = reset()
H, Wd, L = 2.6, 2.2, 34.0

# carpete com losangos vermelho/vinho e bordas douradas
m, nt, p = mat("carpete")
co = tex_coord(nt)
mp = nt.nodes.new("ShaderNodeMapping"); mp.inputs["Rotation"].default_value[2] = math.radians(45)
link(nt, co, mp.inputs["Vector"])
ck = nt.nodes.new("ShaderNodeTexChecker"); ck.inputs["Scale"].default_value = 4.0
ck.inputs["Color1"].default_value = (0.30, 0.04, 0.05, 1); ck.inputs["Color2"].default_value = (0.20, 0.025, 0.035, 1)
link(nt, mp.outputs[0], ck.inputs["Vector"])
n = nt.nodes.new("ShaderNodeTexNoise"); n.inputs["Scale"].default_value = 300; link(nt, co, n.inputs["Vector"])
mix = nt.nodes.new("ShaderNodeMix"); mix.data_type = "RGBA"; mix.blend_type = "MULTIPLY"; mix.inputs["Factor"].default_value = 0.35
link(nt, ck.outputs["Color"], mix.inputs[6]); link(nt, n.outputs["Color"], mix.inputs[7])
link(nt, mix.outputs[2], p.inputs["Base Color"])
p.inputs["Roughness"].default_value = 0.95
carpete = m
dourado = solid("borda", (0.55, 0.38, 0.12), 0.8)

parede = solid("parede", (0.78, 0.70, 0.55), 0.7)
lambri = solid("lambri", (0.22, 0.12, 0.06), 0.45)
porta = solid("porta", (0.16, 0.08, 0.04), 0.4)
batente = solid("batente", (0.85, 0.80, 0.70), 0.5)
teto = solid("teto", (0.85, 0.82, 0.75), 0.9)
metal = solid("macaneta", (0.8, 0.65, 0.3), 0.25, metal=1.0)
arandela = emissive("arandela", (1.0, 0.78, 0.5), 12.0)
spot = emissive("spot", (1.0, 0.85, 0.6), 20.0)

plane("chao", (0, L / 2 - 2, 0), (Wd, L), carpete)
for x in (-Wd / 2 + 0.12, Wd / 2 - 0.12):
    plane("borda", (x, L / 2 - 2, 0.002), (0.06, L), dourado)
plane("teto", (0, L / 2 - 2, H), (Wd, L), teto, rot=(math.pi, 0, 0))

for side in (-1, 1):
    x = side * Wd / 2
    box("parede", (x + side * 0.1, L / 2 - 2, H / 2), (0.2, L, H), parede)
    box("lambri", (x - side * 0.005, L / 2 - 2, 0.45), (0.02, L, 0.9), lambri)
    box("friso", (x - side * 0.012, L / 2 - 2, 0.91), (0.03, L, 0.03), batente)
box("fundo", (0, L - 2, H / 2), (Wd + 0.4, 0.2, H), parede)
box("porta_fim", (0, L - 2.11, 1.05), (0.95, 0.02, 2.1), porta)

# portas alternadas, arandelas entre elas, spots no teto
y = 1.2
i = 0
while y < L - 4:
    for side in (-1, 1):
        x = side * (Wd / 2 - 0.015)
        yy = y + (1.5 if side > 0 else 0)
        box("batente", (x, yy, 1.08), (0.03, 1.1, 2.2), batente)
        box("porta", (x - side * 0.012, yy, 1.05), (0.03, 0.92, 2.1), porta)
        box("macaneta", (x - side * 0.04, yy + 0.35, 1.0), (0.04, 0.12, 0.03), metal)
        # arandela
        sy = yy + 1.6
        if sy < L - 3:
            box("arandela", (x - side * 0.06, sy, 1.75), (0.08, 0.16, 0.26), arandela)
            point_light((x - side * 0.25, sy, 1.75), 18, color=(1.0, 0.72, 0.45), radius=0.08)
    plane("spot", (0, y + 0.7, H - 0.005), (0.18, 0.18), spot, rot=(math.pi, 0, 0))
    area_light((0, y + 0.7, H - 0.02), (0.25, 0.25), 25, color=(1.0, 0.82, 0.58), shape="DISK")
    y += 3.0
    i += 1

camera((0.0, -1.3, 1.55), (0.0, 20, 1.3), lens=26)
render(sys.argv[-1])
