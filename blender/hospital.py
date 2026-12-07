import sys, os, random, math
sys.path.insert(0, os.path.dirname(__file__))
from lib import *

sc = reset()
H, Wd, L = 2.8, 2.6, 36.0

m, nt, p = mat("piso")
co = tex_coord(nt)
br = nt.nodes.new("ShaderNodeTexBrick"); br.offset = 0.0
br.inputs["Scale"].default_value = 1.0; br.inputs["Mortar Size"].default_value = 0.004
br.inputs["Brick Width"].default_value = 0.6; br.inputs["Row Height"].default_value = 0.6
br.inputs["Color1"].default_value = (0.70, 0.74, 0.70, 1); br.inputs["Color2"].default_value = (0.64, 0.69, 0.65, 1)
br.inputs["Mortar"].default_value = (0.5, 0.52, 0.5, 1)
link(nt, co, br.inputs["Vector"]); link(nt, br.outputs["Color"], p.inputs["Base Color"])
p.inputs["Roughness"].default_value = 0.12
piso = m
parede = solid("parede", (0.62, 0.74, 0.66), 0.8)
parede_baixa = solid("parede_baixa", (0.40, 0.52, 0.46), 0.6)
corrimao = solid("corrimao", (0.85, 0.85, 0.82), 0.3)
porta = solid("porta", (0.80, 0.80, 0.76), 0.5)
visor = solid("visor", (0.05, 0.06, 0.06), 0.05)
forro = solid("forro", (0.82, 0.84, 0.80), 0.9)
luz = emissive("luz", (0.92, 1.0, 0.94), 7.0)
luz_fraca = emissive("luz_fraca", (0.92, 1.0, 0.94), 0.8)
maca = solid("maca", (0.80, 0.82, 0.84), 0.4, metal=0.6)
lencol = solid("lencol", (0.85, 0.88, 0.86), 0.9)
saida = emissive("saida", (0.2, 1.0, 0.35), 6.0)

plane("piso", (0, L / 2 - 2, 0), (Wd, L), piso)
plane("teto", (0, L / 2 - 2, H), (Wd, L), forro, rot=(math.pi, 0, 0))
for side in (-1, 1):
    x = side * Wd / 2
    box("parede", (x + side * 0.1, L / 2 - 2, H / 2), (0.2, L, H), parede)
    box("parede_baixa", (x - side * 0.004, L / 2 - 2, 0.45), (0.01, L, 0.9), parede_baixa)
    box("corrimao", (x - side * 0.07, L / 2 - 2, 0.92), (0.06, L, 0.08), corrimao)
box("fundo", (0, L - 2, H / 2), (Wd, 0.2, H), parede)
box("porta_dupla", (0, L - 2.11, 1.1), (1.6, 0.02, 2.2), porta)
for xx in (-0.4, 0.4):
    box("visor", (xx, L - 2.13, 1.5), (0.3, 0.01, 0.4), visor)
box("saida", (0, L - 2.15, 2.45), (0.5, 0.02, 0.18), saida)

random.seed(4)
y = 1.0
while y < L - 5:
    for side in (-1, 1):
        if random.random() < 0.7:
            x = side * (Wd / 2 - 0.02)
            box("porta", (x, y + (1.2 if side > 0 else 0), 1.05), (0.04, 1.1, 2.1), porta)
            box("visor", (x - side * 0.025, y + (1.2 if side > 0 else 0) + 0.25, 1.45), (0.01, 0.2, 0.5), visor)
    weak = random.random() < 0.2
    plane("luz", (0, y + 0.6, H - 0.005), (0.6, 1.2), luz_fraca if weak else luz, rot=(math.pi, 0, 0))
    if not weak:
        area_light((0, y + 0.6, H - 0.02), (0.6, 1.2), 38, color=(0.92, 1.0, 0.94))
    y += 3.0
# maca abandonada encostada na parede
box("maca", (-0.75, 9.0, 0.75), (0.65, 2.0, 0.08), maca)
box("lencol", (-0.75, 9.0, 0.81), (0.62, 1.9, 0.05), lencol)
for dx in (-0.28, 0.28):
    for dy in (-0.9, 0.9):
        box("perna", (-0.75 + dx, 9.0 + dy, 0.37), (0.04, 0.04, 0.74), maca)

camera((0.25, -1.4, 1.55), (-0.05, 20, 1.25), lens=24)
render(sys.argv[-1])
