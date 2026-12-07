import sys, os, random, math
sys.path.insert(0, os.path.dirname(__file__))
from lib import *

sc = reset()
NIGHT = bool(os.environ.get("NIGHT"))
H = 3.6

def tiles(name, c1, c2, mortar, size=0.1, rough=0.12):
    m, nt, p = mat(name)
    co = tex_coord(nt)
    br = nt.nodes.new("ShaderNodeTexBrick")
    br.offset = 0.0
    br.inputs["Scale"].default_value = 1.0
    br.inputs["Mortar Size"].default_value = size * 0.06
    br.inputs["Brick Width"].default_value = size
    br.inputs["Row Height"].default_value = size
    br.inputs["Color1"].default_value = (*c1, 1)
    br.inputs["Color2"].default_value = (*c2, 1)
    br.inputs["Mortar"].default_value = (*mortar, 1)
    mp = nt.nodes.new("ShaderNodeMapping")
    link(nt, co, mp.inputs["Vector"])
    # projeção que funciona em paredes (usa X+Y e Z)
    sep = nt.nodes.new("ShaderNodeSeparateXYZ"); link(nt, co, sep.inputs[0])
    add = nt.nodes.new("ShaderNodeMath"); add.operation = "ADD"
    link(nt, sep.outputs[0], add.inputs[0]); link(nt, sep.outputs[1], add.inputs[1])
    comb = nt.nodes.new("ShaderNodeCombineXYZ")
    link(nt, add.outputs[0], comb.inputs[0]); link(nt, sep.outputs[2], comb.inputs[1])
    link(nt, comb.outputs[0], br.inputs["Vector"])
    link(nt, br.outputs["Color"], p.inputs["Base Color"])
    p.inputs["Roughness"].default_value = rough
    b = nt.nodes.new("ShaderNodeBump"); b.inputs["Strength"].default_value = 0.25
    link(nt, br.outputs["Fac"], b.inputs["Height"]); link(nt, b.outputs["Normal"], p.inputs["Normal"])
    return m

def tiles_floor(name, c1, c2, mortar, size=0.1):
    m, nt, p = mat(name)
    co = tex_coord(nt)
    br = nt.nodes.new("ShaderNodeTexBrick")
    br.offset = 0.0
    br.inputs["Scale"].default_value = 1.0
    br.inputs["Mortar Size"].default_value = size * 0.06
    br.inputs["Brick Width"].default_value = size
    br.inputs["Row Height"].default_value = size
    br.inputs["Color1"].default_value = (*c1, 1)
    br.inputs["Color2"].default_value = (*c2, 1)
    br.inputs["Mortar"].default_value = (*mortar, 1)
    link(nt, co, br.inputs["Vector"])
    link(nt, br.outputs["Color"], p.inputs["Base Color"])
    p.inputs["Roughness"].default_value = 0.1
    return m

parede = tiles("azulejo", (0.88, 0.92, 0.93), (0.82, 0.88, 0.9), (0.7, 0.75, 0.77))
chao = tiles_floor("chao", (0.88, 0.92, 0.93), (0.84, 0.9, 0.92), (0.7, 0.75, 0.77))
fundo = tiles_floor("fundo_piscina", (0.45, 0.78, 0.86), (0.4, 0.72, 0.82), (0.6, 0.8, 0.85))

m, nt, p = mat("agua")
p.inputs["Base Color"].default_value = (0.75, 0.95, 1.0, 1)
p.inputs["Roughness"].default_value = 0.02
p.inputs["IOR"].default_value = 1.33
try:
    p.inputs["Transmission Weight"].default_value = 1.0
except KeyError:
    p.inputs["Transmission"].default_value = 1.0
noise_bump(nt, p, scale=1.2, strength=0.035, detail=2)
agua = m

ceu = emissive("claraboia", (0.25, 0.35, 0.7), 0.6) if NIGHT else emissive("claraboia", (0.92, 0.97, 1.0), 6.0)

# piso em volta + piscina rebaixada no centro
plane("chao_esq", (-3.2, 8, 0), (2.4, 30), chao)
plane("chao_dir", (3.2, 8, 0), (2.4, 30), chao)
plane("chao_fim", (0, 22.5, 0), (8, 1), chao)
plane("fundo", (0, 8, -1.2), (4.0, 30), fundo)
box("borda_e", (-2.0, 8, -0.6), (0.02, 30, 1.2), fundo)
box("borda_d", (2.0, 8, -0.6), (0.02, 30, 1.2), fundo)
w_ = plane("agua", (0, 8, -0.12), (4.0, 30), agua)
w_.visible_shadow = False

# paredes com arcos (aberturas retangulares com topo arredondado imitado por blocos)
def wall_x(x, y0, y1):
    box("parede", (x, (y0 + y1) / 2, H / 2), (0.3, y1 - y0, H), parede)

for side in (-4.4, 4.4):
    y = -2.0
    while y < 22:
        wall_x(side, y, y + 2.2)       # pilar/parede
        box("verga", (side, y + 3.1, H - 0.5), (0.3, 1.8, 1.0), parede)  # verga sobre a abertura
        y += 4.0
box("fundo_parede", (0, 23, H / 2), (9, 0.3, H), parede)
# salas além das aberturas, iluminadas
for side in (-7.5, 7.5):
    plane("chao_sala", (side, 8, 0), (6, 30), chao)
    box("parede_sala", (side * 1.45, 8, H / 2), (0.3, 30, H), parede)
    plane("teto_sala", (side, 8, H), (6, 30), parede, rot=(math.pi, 0, 0))

# teto contínuo com claraboias quadradas logo abaixo
plane("teto", (0, 10, H), (9, 26), parede, rot=(math.pi, 0, 0))
y = -1.0
while y < 22:
    plane("claraboia", (0, y + 2.25, H - 0.01), (2.2, 1.5), ceu, rot=(math.pi, 0, 0))
    area_light((0, y + 2.25, H - 0.03), (2.2, 1.5), 6 if NIGHT else 110, color=(0.5, 0.6, 1.0) if NIGHT else (0.92, 0.97, 1.0))
    y += 3.0
for side in (-7.5, 7.5):
    for yy in range(0, 22, 4):
        area_light((side, yy, H - 0.05), (2.0, 2.0), 8 if NIGHT else 120, color=(0.6, 0.7, 1.0) if NIGHT else (0.95, 0.98, 1.0))

if NIGHT:
    for yy in range(0, 22, 3):
        for x in (-1.6, 1.6):
            point_light((x, yy, -1.0), 60, color=(0.3, 0.85, 1.0), radius=0.15)
camera((-0.9, -1.4, 1.25), (0.3, 14, 0.55), lens=20)
render(sys.argv[-1])
