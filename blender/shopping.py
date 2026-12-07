import sys, os, random, math
sys.path.insert(0, os.path.dirname(__file__))
from lib import *

sc = reset()
H, Wd, L = 5.0, 9.0, 50.0

# piso de porcelanato grande e brilhante
m, nt, p = mat("piso")
co = tex_coord(nt)
br = nt.nodes.new("ShaderNodeTexBrick"); br.offset = 0.0
br.inputs["Scale"].default_value = 1.0; br.inputs["Mortar Size"].default_value = 0.008
br.inputs["Brick Width"].default_value = 1.0; br.inputs["Row Height"].default_value = 1.0
br.inputs["Color1"].default_value = (0.80, 0.76, 0.68, 1); br.inputs["Color2"].default_value = (0.74, 0.70, 0.62, 1)
br.inputs["Mortar"].default_value = (0.55, 0.52, 0.46, 1)
link(nt, co, br.inputs["Vector"]); link(nt, br.outputs["Color"], p.inputs["Base Color"])
p.inputs["Roughness"].default_value = 0.08
piso = m

parede = solid("parede", (0.86, 0.84, 0.80), 0.8)
vidro = solid("vitrine", (0.02, 0.025, 0.03), 0.05, spec=0.8)
# grade de enrolar (portas de loja fechadas)
m, nt, p = mat("grade")
co = tex_coord(nt)
wv = nt.nodes.new("ShaderNodeTexWave"); wv.wave_type = "BANDS"; wv.bands_direction = "Z"
wv.inputs["Scale"].default_value = 18
link(nt, co, wv.inputs["Vector"])
gc = color_ramp(nt, wv.outputs["Fac"], [(0.0, (0.35, 0.36, 0.37)), (0.5, (0.62, 0.63, 0.64)), (1.0, (0.35, 0.36, 0.37))])
link(nt, gc, p.inputs["Base Color"]); p.inputs["Metallic"].default_value = 0.8; p.inputs["Roughness"].default_value = 0.35
grade = m
letreiro = emissive("letreiro", (0.95, 0.93, 0.88), 2.0)
letreiro_off = solid("letreiro_off", (0.2, 0.2, 0.2), 0.5)
vaso = solid("vaso", (0.30, 0.28, 0.26), 0.6)
folha = solid("folha", (0.08, 0.22, 0.08), 0.7)
banco = solid("banco", (0.45, 0.30, 0.18), 0.5)
claraboia = emissive("claraboia", (0.85, 0.92, 1.0), 3.5)

plane("piso", (0, L / 2 - 3, 0), (Wd + 8, L), piso)
plane("teto_e", (-4.0, L / 2 - 3, H), (5.0, L), parede, rot=(math.pi, 0, 0))
plane("teto_d", (4.0, L / 2 - 3, H), (5.0, L), parede, rot=(math.pi, 0, 0))
for sx in (-1.5, 1.5):
    box("viga_claraboia", (sx, L / 2 - 3, H + 0.15), (0.08, L, 0.3), parede)
plane("claraboia", (0, L / 2 - 3, H + 0.3), (3.0, L), claraboia, rot=(math.pi, 0, 0))
for side in (-1, 1):
    box("faixa_teto", (side * 1.55, L / 2 - 3, H + 0.15), (0.1, L, 0.3), parede)
for yy in range(0, int(L) - 6, 4):
    area_light((0, yy, H + 0.2), (3.0, 4.0), 260, color=(0.85, 0.92, 1.0))

random.seed(5)
y = -2.0
while y < L - 6:
    lw = random.choice([5.0, 6.0, 7.0])
    for side in (-1, 1):
        x = side * (Wd / 2 + 0.1)
        fechada = random.random() < 0.6
        box("loja", (x, y + lw / 2, 1.6), (0.06, lw - 0.6, 3.2), grade if fechada else vidro)
        box("pilar", (x, y + 0.15, H / 2), (0.5, 0.3, H), parede)
        box("sobre", (x, y + lw / 2, 3.9), (0.4, lw, 1.6), parede)
        box("letreiro", (x - side * 0.21, y + lw / 2, 3.75), (0.02, lw * 0.6, 0.5), letreiro if random.random() < 0.5 else letreiro_off)
    if random.random() < 0.6:
        bx = random.choice([-2.2, 2.2])
        bpy.ops.mesh.primitive_cylinder_add(radius=0.45, depth=0.6, location=(bx, y + 2.5, 0.3))
        bpy.context.active_object.data.materials.append(vaso)
        bpy.ops.mesh.primitive_ico_sphere_add(radius=0.6, subdivisions=2, location=(bx, y + 2.5, 1.0))
        bpy.context.active_object.data.materials.append(folha)
    else:
        box("banco", (random.choice([-2.0, 2.0]), y + 2.5, 0.42), (0.5, 1.8, 0.08), banco)
    y += lw

camera((0.6, -3.5, 1.6), (-0.3, 30, 1.9), lens=22)
render(sys.argv[-1])
