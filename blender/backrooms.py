import sys, os, random, math
sys.path.insert(0, os.path.dirname(__file__))
from lib import *

sc = reset()
H = 2.7

# carpete úmido, bege amarronzado
m, nt, p = mat("carpete")
co = tex_coord(nt)
n = nt.nodes.new("ShaderNodeTexNoise"); n.inputs["Scale"].default_value = 1.2; n.inputs["Detail"].default_value = 6
link(nt, co, n.inputs["Vector"])
col = color_ramp(nt, n.outputs["Fac"], [(0.35, (0.36, 0.29, 0.16)), (0.55, (0.47, 0.39, 0.22)), (0.75, (0.52, 0.44, 0.26))])
link(nt, col, p.inputs["Base Color"])
p.inputs["Roughness"].default_value = 0.95
noise_bump(nt, p, scale=180, strength=0.35, coord=co, detail=4)
carpete = m

# papel de parede amarelo-mostarda com listras finas e manchas
m, nt, p = mat("papel")
co = tex_coord(nt)
wave = nt.nodes.new("ShaderNodeTexWave"); wave.wave_type = "BANDS"; wave.bands_direction = "X"
wave.inputs["Scale"].default_value = 9; wave.inputs["Distortion"].default_value = 0.0
link(nt, co, wave.inputs["Vector"])
stripes = color_ramp(nt, wave.outputs["Fac"], [(0.0, (0.50, 0.42, 0.13)), (0.5, (0.62, 0.53, 0.19)), (1.0, (0.50, 0.42, 0.13))])
stain = nt.nodes.new("ShaderNodeTexNoise"); stain.inputs["Scale"].default_value = 0.8; stain.inputs["Detail"].default_value = 8
link(nt, co, stain.inputs["Vector"])
sf = color_ramp(nt, stain.outputs["Fac"], [(0.45, (1, 1, 1)), (0.75, (0.72, 0.66, 0.5))])
mix = nt.nodes.new("ShaderNodeMix"); mix.data_type = "RGBA"; mix.blend_type = "MULTIPLY"
mix.inputs["Factor"].default_value = 1.0
link(nt, stripes, mix.inputs[6]); link(nt, sf, mix.inputs[7])
link(nt, mix.outputs[2], p.inputs["Base Color"])
p.inputs["Roughness"].default_value = 0.8
noise_bump(nt, p, scale=60, strength=0.08, coord=co)
papel = m

rodape = solid("rodape", (0.55, 0.48, 0.30), 0.5)

# forro de placas 0,6 m
m, nt, p = mat("forro")
co = tex_coord(nt)
br = nt.nodes.new("ShaderNodeTexBrick")
br.offset = 0.0; br.squash_frequency = 1
br.inputs["Scale"].default_value = 1.0
br.inputs["Mortar Size"].default_value = 0.012
br.inputs["Brick Width"].default_value = 0.6; br.inputs["Row Height"].default_value = 0.6
br.inputs["Color1"].default_value = (0.78, 0.76, 0.66, 1); br.inputs["Color2"].default_value = (0.74, 0.72, 0.62, 1)
br.inputs["Mortar"].default_value = (0.45, 0.43, 0.36, 1)
link(nt, co, br.inputs["Vector"])
link(nt, br.outputs["Color"], p.inputs["Base Color"])
p.inputs["Roughness"].default_value = 0.9
forro = m

luz = emissive("fluorescente", (1.0, 0.97, 0.86), 6.0)
luz_fraca = emissive("fluorescente_fraca", (1.0, 0.95, 0.8), 0.15 if os.environ.get("DARK") else 1.2)

plane("chao", (0, 8, 0), (24, 40), carpete)
plane("teto", (0, 8, H), (24, 40), forro, rot=(math.pi, 0, 0))

def wall(x0, y0, x1, y1, t=0.18):
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    lx, ly = abs(x1 - x0) or t, abs(y1 - y0) or t
    box("parede", (cx, cy, H / 2), (lx, ly, H), papel)
    box("rodape", (cx, cy, 0.05), (lx + 0.02, ly + 0.02, 0.1), rodape)

# labirinto: corredor central com aberturas irregulares dos dois lados
wall(-1.6, -2, -1.6, 2.0); wall(-1.6, 3.4, -1.6, 7.5); wall(-1.6, 9.0, -1.6, 16)
wall(1.6, -2, 1.6, 4.6); wall(1.6, 6.2, 1.6, 11.0); wall(1.6, 12.4, 1.6, 16)
wall(-1.6, 2.0, -4.5, 2.0); wall(-1.6, 3.4, -5.5, 3.4); wall(-4.5, 2.0, -4.5, -1)
wall(1.6, 4.6, 4.8, 4.6); wall(1.6, 6.2, 3.6, 6.2); wall(3.6, 6.2, 3.6, 9.5)
wall(-1.6, 7.5, -3.8, 7.5); wall(-1.6, 9.0, -6, 9.0); wall(-3.8, 7.5, -3.8, 5)
wall(1.6, 11.0, 5, 11.0); wall(1.6, 12.4, 4.0, 12.4)
wall(-1.6, 16, 1.6, 16); wall(-6, 9, -6, 14); wall(5, 11, 5, 4.6)
wall(-5.5, 3.4, -5.5, 6.5); wall(4.8, 4.6, 4.8, 1)

# painéis de luz em grade (alguns fracos, como lâmpadas falhando)
random.seed(3)
for gx in range(-3, 4):
    for gy in range(0, 8):
        x, y = gx * 2.4, gy * 2.4 - 0.6
        weak = random.random() < (0.55 if os.environ.get('DARK') else 0.12)
        plane("painel", (x, y, H - 0.005), (0.6, 1.2), luz_fraca if weak else luz, rot=(math.pi, 0, 0))
        if not weak:
            area_light((x, y, H - 0.02), (0.6, 1.2), 32, color=(1.0, 0.95, 0.82), rot=(0, 0, 0))

camera((0.25, -1.2, 1.55), (-0.1, 10, 1.35), lens=22)
render(sys.argv[-1])
