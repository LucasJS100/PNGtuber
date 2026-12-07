import sys, os, random, math
sys.path.insert(0, os.path.dirname(__file__))
from lib import *

sc = reset()
H, Wd, L = 3.0, 3.0, 30.0

# piso de vinil quadriculado (bege e cinza), com brilho
m, nt, p = mat("piso")
co = tex_coord(nt)
ck = nt.nodes.new("ShaderNodeTexChecker"); ck.inputs["Scale"].default_value = 1.0
ck.inputs["Color1"].default_value = (0.72, 0.70, 0.64, 1); ck.inputs["Color2"].default_value = (0.42, 0.42, 0.42, 1)
mp = nt.nodes.new("ShaderNodeMapping"); mp.inputs["Scale"].default_value = (1.67, 1.67, 1.67)
link(nt, co, mp.inputs["Vector"]); link(nt, mp.outputs[0], ck.inputs["Vector"])
link(nt, ck.outputs["Color"], p.inputs["Base Color"])
p.inputs["Roughness"].default_value = 0.18
piso = m

parede = solid("parede", (0.80, 0.80, 0.74), 0.8)
faixa = solid("faixa", (0.55, 0.12, 0.10), 0.6)
teto = solid("teto", (0.85, 0.85, 0.80), 0.9)
armario = solid("armario", (0.12, 0.25, 0.45), 0.35, metal=0.6)
fresta = solid("fresta", (0.03, 0.05, 0.08), 0.5)
tubo = emissive("tubo", (0.95, 1.0, 0.95), 10.0)
janela = emissive("janela", (0.85, 0.92, 1.0), 4.0)
caixilho = solid("caixilho", (0.25, 0.25, 0.25), 0.5)

plane("piso", (0, L / 2 - 2, 0), (Wd, L), piso)
plane("teto", (0, L / 2 - 2, H), (Wd, L), teto, rot=(math.pi, 0, 0))
for side in (-1, 1):
    x = side * Wd / 2
    box("parede", (x + side * 0.1, L / 2 - 2, H / 2), (0.2, L, H), parede)
    box("faixa", (x - side * 0.002, L / 2 - 2, 1.0), (0.01, L, 0.08), faixa)
# fundo com janela grande clara
box("fundo_b", (0, L - 2, 0.5), (Wd, 0.2, 1.0), parede)
box("fundo_t", (0, L - 2, H - 0.3), (Wd, 0.2, 0.6), parede)
plane("janela", (0, L - 1.95, 1.6), (Wd, 1.2), janela, rot=(math.pi / 2, 0, 0))
for xx in (-0.75, 0.0, 0.75):
    box("caixilho", (xx, L - 2.05, 1.6), (0.05, 0.05, 1.2), caixilho)
area_light((0, L - 2.3, 1.6), (Wd, 1.2), 400, color=(0.85, 0.92, 1.0), rot=(-math.pi / 2, 0, 0))

# fileiras de armários dos dois lados
y = 0.0
while y < L - 4:
    for side in (-1, 1):
        x = side * (Wd / 2 - 0.25)
        box("armario", (x, y, 0.95), (0.5, 0.38, 1.9), armario)
        box("fresta", (x - side * 0.251, y + 0.19, 0.95), (0.005, 0.01, 1.9), fresta)
        for k in range(4):
            box("ventil", (x - side * 0.251, y, 1.65 - k * 0.04), (0.004, 0.22, 0.012), fresta)
    y += 0.4
    if int(y / 0.4) % 9 == 0:
        y += 1.2  # vão de porta entre blocos

# luminárias
for yy in range(0, int(L) - 3, 3):
    plane("tubo", (0, yy + 0.5, H - 0.01), (0.25, 1.2), tubo, rot=(math.pi, 0, 0))
    area_light((0, yy + 0.5, H - 0.03), (0.25, 1.2), 55, color=(0.95, 1.0, 0.95))

camera((0.3, -1.3, 1.5), (-0.1, 20, 1.25), lens=22)
render(sys.argv[-1])
