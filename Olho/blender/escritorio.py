import sys, os, random, math
sys.path.insert(0, os.path.dirname(__file__))
from lib import *

sc = reset()
H = 2.8

m, nt, p = mat("carpete")
co = tex_coord(nt)
n = nt.nodes.new("ShaderNodeTexNoise"); n.inputs["Scale"].default_value = 250
link(nt, co, n.inputs["Vector"])
c = color_ramp(nt, n.outputs["Fac"], [(0.3, (0.12, 0.14, 0.18)), (0.7, (0.22, 0.25, 0.30))])
link(nt, c, p.inputs["Base Color"]); p.inputs["Roughness"].default_value = 1.0
carpete = m
tecido = solid("divisoria", (0.42, 0.42, 0.44), 0.95)
perfil = solid("perfil", (0.6, 0.6, 0.62), 0.4, metal=0.5)
mesa = solid("mesa", (0.70, 0.66, 0.58), 0.5)
monitor = solid("monitor", (0.03, 0.03, 0.035), 0.3)
tela_on = emissive("tela", (0.35, 0.55, 0.9), 1.5)
parede = solid("parede", (0.75, 0.74, 0.70), 0.85)
forro = solid("forro", (0.80, 0.79, 0.74), 0.9)
luz = emissive("luz", (0.95, 0.98, 1.0), 6.0)
luz_off = solid("luz_off", (0.6, 0.6, 0.6), 0.4)
noite = emissive("janela", (0.04, 0.07, 0.16), 1.0)

plane("piso", (0, 10, 0), (30, 30), carpete)
plane("teto", (0, 10, H), (30, 30), forro, rot=(math.pi, 0, 0))
box("parede_fundo", (0, 24, H / 2), (30, 0.2, H), parede)
plane("janelas", (0, 23.88, 1.6), (26, 1.6), noite, rot=(math.pi / 2, 0, 0))
for xx in range(-13, 14, 2):
    box("caixilho", (xx, 23.85, 1.6), (0.08, 0.05, 1.6), perfil)

random.seed(9)
# cubículos 2,4 x 2,4 em grade, corredor central livre
for gx in (-8.4, -6.0, -3.6, 3.6, 6.0, 8.4):
    for gy in range(2, 22, 3):
        cx, cy = gx, gy
        hgt = 1.45
        box("div_frente", (cx, cy - 1.2, hgt / 2), (2.4, 0.06, hgt), tecido)
        box("div_lado", (cx - 1.2, cy, hgt / 2), (0.06, 2.4, hgt), tecido)
        box("topo", (cx, cy - 1.2, hgt), (2.42, 0.08, 0.03), perfil)
        box("mesa", (cx + 0.2, cy + 0.6, 0.74), (1.8, 0.7, 0.04), mesa)
        box("monitor", (cx + 0.2, cy + 0.75, 1.0), (0.55, 0.04, 0.34), monitor)
        if random.random() < 0.12:
            box("tela", (cx + 0.2, cy + 0.72, 1.0), (0.5, 0.01, 0.3), tela_on)
# luminárias: só metade acesa (fim do expediente)
for gx in range(-9, 10, 3):
    for gy in range(1, 23, 3):
        on = random.random() < 0.45 or (abs(gx) <= 1 and gy < 12)
        plane("luz", (gx, gy, H - 0.005), (0.6, 1.2), luz if on else luz_off, rot=(math.pi, 0, 0))
        if on:
            area_light((gx, gy, H - 0.02), (0.6, 1.2), 30, color=(0.95, 0.98, 1.0))

camera((0.2, -1.0, 1.65), (0.0, 20, 1.2), lens=20)
render(sys.argv[-1])
