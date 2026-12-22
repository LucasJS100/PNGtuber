//! Mini renderizador 3D em software para os acessórios (controle, teclado, mouse e mãos).
//! Modelos vêm do Blender (formato OP3D, embutido no exe). Sombreamento por vértice,
//! z-buffer, superamostragem 2x2 e brilho (bloom) só nas partes que emitem luz.
use tiny_skia::Pixmap;

pub type V3 = [f32; 3];

#[inline]
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
#[inline]
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
pub fn mul(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
#[inline]
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[inline]
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
#[inline]
pub fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}
#[inline]
pub fn norm(a: V3) -> V3 {
    let l = len(a);
    if l > 1e-12 { mul(a, 1.0 / l) } else { [0.0, 0.0, 1.0] }
}
#[inline]
pub fn lerp(a: V3, b: V3, t: f32) -> V3 {
    add(a, mul(sub(b, a), t))
}

/// Rotação 3x3 (linhas) + translação.
#[derive(Clone, Copy, Debug)]
pub struct Xf {
    pub r: [V3; 3],
    pub t: V3,
}
impl Xf {
    pub const ID: Xf = Xf { r: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], t: [0.0; 3] };
    pub fn tr(t: V3) -> Xf {
        Xf { t, ..Xf::ID }
    }
    pub fn rx(a: f32) -> Xf {
        let (s, c) = a.sin_cos();
        Xf { r: [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]], t: [0.0; 3] }
    }
    pub fn ry(a: f32) -> Xf {
        let (s, c) = a.sin_cos();
        Xf { r: [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]], t: [0.0; 3] }
    }
    pub fn rz(a: f32) -> Xf {
        let (s, c) = a.sin_cos();
        Xf { r: [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]], t: [0.0; 3] }
    }
    #[inline]
    pub fn rot(&self, v: V3) -> V3 {
        [dot(self.r[0], v), dot(self.r[1], v), dot(self.r[2], v)]
    }
    #[inline]
    pub fn apply(&self, v: V3) -> V3 {
        add(self.rot(v), self.t)
    }
    /// self ∘ o (aplica `o` primeiro)
    pub fn then_after(&self, o: &Xf) -> Xf {
        let mut r = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                r[i][j] = self.r[i][0] * o.r[0][j] + self.r[i][1] * o.r[1][j] + self.r[i][2] * o.r[2][j];
            }
        }
        Xf { r, t: self.apply(o.t) }
    }
    /// Rotação em torno de um ponto.
    pub fn about(rot: Xf, p: V3) -> Xf {
        Xf::tr(p).then_after(&rot).then_after(&Xf::tr(mul(p, -1.0)))
    }
}

#[derive(Clone, Debug)]
pub struct Mat {
    pub name: String,
    /// 0 sólido, 1 emissivo, 2 mão (emissão nas bordas)
    pub kind: u8,
    pub base: V3,
    pub emit: V3,
    pub s1: f32,
    pub s2: f32,
    pub rough: f32,
    pub lit: i16,
}

#[derive(Clone, Default)]
pub struct Mesh {
    pub pos: Vec<V3>,
    pub nrm: Vec<V3>,
    pub mat: Vec<u8>,
    pub idx: Vec<u32>,
}

pub struct Part {
    pub name: String,
    pub mesh: Mesh,
    pub min: V3,
    pub max: V3,
}
impl Part {
    pub fn top(&self) -> V3 {
        [(self.min[0] + self.max[0]) * 0.5, (self.min[1] + self.max[1]) * 0.5, self.max[2]]
    }
    pub fn bottom(&self) -> V3 {
        [(self.min[0] + self.max[0]) * 0.5, (self.min[1] + self.max[1]) * 0.5, self.min[2]]
    }
    pub fn center(&self) -> V3 {
        mul(add(self.min, self.max), 0.5)
    }
}

pub struct Model {
    pub mats: Vec<Mat>,
    pub anchors: Vec<(String, V3)>,
    pub parts: Vec<Part>,
}

struct Rd<'a>(&'a [u8], usize);
impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> &'a [u8] {
        let s = &self.0[self.1..self.1 + n];
        self.1 += n;
        s
    }
    fn u8(&mut self) -> u8 {
        self.take(1)[0]
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.take(2).try_into().unwrap())
    }
    fn i16(&mut self) -> i16 {
        i16::from_le_bytes(self.take(2).try_into().unwrap())
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.take(4).try_into().unwrap())
    }
    fn f32(&mut self) -> f32 {
        f32::from_le_bytes(self.take(4).try_into().unwrap())
    }
    fn v3(&mut self) -> V3 {
        [self.f32(), self.f32(), self.f32()]
    }
    fn s(&mut self) -> String {
        let n = self.u8() as usize;
        String::from_utf8_lossy(self.take(n)).into_owned()
    }
}

impl Model {
    pub fn parse(b: &[u8]) -> Model {
        assert_eq!(&b[0..4], b"OP3D");
        let mut r = Rd(b, 4);
        let _ver = r.u32();
        let qs = r.f32() / 32767.0;
        let nm = r.u32();
        let mut mats = Vec::new();
        for _ in 0..nm {
            let name = r.s();
            let kind = r.u8();
            let base = r.v3();
            let emit = r.v3();
            let (s1, s2, rough) = (r.f32(), r.f32(), r.f32());
            let lit = r.i16();
            mats.push(Mat { name, kind, base, emit, s1, s2, rough, lit });
        }
        let na = r.u32();
        let anchors = (0..na).map(|_| (r.s(), r.v3())).collect();
        let np = r.u32();
        let mut parts = Vec::new();
        for _ in 0..np {
            let name = r.s();
            let nv = r.u32() as usize;
            let ni = r.u32() as usize;
            let mut m = Mesh { pos: Vec::with_capacity(nv), nrm: Vec::with_capacity(nv), mat: Vec::with_capacity(nv), idx: Vec::with_capacity(ni) };
            let (mut mn, mut mx) = ([f32::MAX; 3], [f32::MIN; 3]);
            for _ in 0..nv {
                let p = [r.i16() as f32 * qs, r.i16() as f32 * qs, r.i16() as f32 * qs];
                let n = r.take(3);
                let n = norm([n[0] as i8 as f32, n[1] as i8 as f32, n[2] as i8 as f32]);
                for k in 0..3 {
                    mn[k] = mn[k].min(p[k]);
                    mx[k] = mx[k].max(p[k]);
                }
                m.pos.push(p);
                m.nrm.push(n);
                m.mat.push(r.u8());
            }
            if nv < 65536 {
                for _ in 0..ni {
                    m.idx.push(r.u16() as u32);
                }
            } else {
                for _ in 0..ni {
                    m.idx.push(r.u32());
                }
            }
            parts.push(Part { name, mesh: m, min: mn, max: mx });
        }
        Model { mats, anchors, parts }
    }
    pub fn part(&self, name: &str) -> Option<usize> {
        self.parts.iter().position(|p| p.name == name)
    }
    pub fn anchor(&self, name: &str) -> V3 {
        self.anchors.iter().find(|a| a.0 == name).map(|a| a.1).unwrap_or([0.0; 3])
    }
    pub fn mat(&self, name: &str) -> u8 {
        self.mats.iter().position(|m| m.name == name).unwrap_or(0) as u8
    }
}

/// Cápsula (cilindro cônico com pontas arredondadas) — dedos e polegares feitos na hora.
pub fn capsule(out: &mut Mesh, p0: V3, p1: V3, r0: f32, r1: f32, mat: u8) {
    const SIDES: usize = 12;
    let ax = sub(p1, p0);
    let l = len(ax);
    let a = if l > 1e-6 { mul(ax, 1.0 / l) } else { [0.0, 0.0, 1.0] };
    let tmp = if a[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
    let b = norm(cross(a, tmp));
    let c = cross(a, b);
    // anéis: (centro, raio, componente axial da normal)
    let mut rings: Vec<(V3, f32, f32)> = Vec::with_capacity(10);
    for k in 0..=3 {
        let th = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::FRAC_PI_2 / 3.0;
        rings.push((add(p0, mul(a, th.sin() * r0)), th.cos() * r0, th.sin()));
    }
    for k in 0..=3 {
        let th = k as f32 * std::f32::consts::FRAC_PI_2 / 3.0;
        rings.push((add(p1, mul(a, th.sin() * r1)), th.cos() * r1, th.sin()));
    }
    let base = out.pos.len() as u32;
    for (cen, rad, na) in &rings {
        let nr = (1.0 - na * na).max(0.0).sqrt();
        for s in 0..SIDES {
            let ang = s as f32 / SIDES as f32 * std::f32::consts::TAU;
            let dir = add(mul(b, ang.cos()), mul(c, ang.sin()));
            out.pos.push(add(*cen, mul(dir, *rad)));
            out.nrm.push(norm(add(mul(dir, nr), mul(a, *na))));
            out.mat.push(mat);
        }
    }
    for ri in 0..rings.len() - 1 {
        for s in 0..SIDES {
            let s2 = (s + 1) % SIDES;
            let i0 = base + (ri * SIDES + s) as u32;
            let i1 = base + (ri * SIDES + s2) as u32;
            let i2 = base + ((ri + 1) * SIDES + s) as u32;
            let i3 = base + ((ri + 1) * SIDES + s2) as u32;
            out.idx.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
        }
    }
}

/// Superelipsoide (bloco arredondado) com afinamento: centro `c`, semi-eixos `r`,
/// expoentes `e` (horizontal, vertical; menor = mais quadrado) e `taper` (largura em cima ÷ embaixo).
#[allow(dead_code)]
pub fn blob(out: &mut Mesh, xf: &Xf, r: V3, e: (f32, f32), taper: f32, mat: u8) {
    const NU: usize = 20;
    const NV: usize = 14;
    let sp = |w: f32, ex: f32| w.signum() * w.abs().powf(ex);
    let f = |u: f32, v: f32| -> V3 {
        let (su, cu) = u.sin_cos();
        let (sv, cv) = v.sin_cos();
        let z = r[2] * sp(sv, e.1);
        let k = 1.0 + (taper - 1.0) * (z / r[2] + 1.0) * 0.5;
        [r[0] * k * sp(cv, e.1) * sp(cu, e.0), r[1] * sp(cv, e.1) * sp(su, e.0), z]
    };
    let base = out.pos.len() as u32;
    let pi = std::f32::consts::PI;
    for j in 0..=NV {
        let v = -pi / 2.0 + pi * j as f32 / NV as f32;
        let vc = v.clamp(-pi / 2.0 + 1e-3, pi / 2.0 - 1e-3);
        for i in 0..NU {
            let u = std::f32::consts::TAU * i as f32 / NU as f32;
            let p = f(u, vc);
            let h = 1e-3;
            let du = sub(f(u + h, vc), f(u - h, vc));
            let dv = sub(f(u, (vc + h).min(pi / 2.0)), f(u, (vc - h).max(-pi / 2.0)));
            let mut n = norm(cross(du, dv));
            if dot(n, p) < 0.0 {
                n = mul(n, -1.0);
            }
            if j == 0 {
                n = [0.0, 0.0, -1.0];
            } else if j == NV {
                n = [0.0, 0.0, 1.0];
            }
            out.pos.push(xf.apply(p));
            out.nrm.push(xf.rot(n));
            out.mat.push(mat);
        }
    }
    for j in 0..NV {
        for i in 0..NU {
            let i2 = (i + 1) % NU;
            let a = base + (j * NU + i) as u32;
            let b = base + (j * NU + i2) as u32;
            let c = base + ((j + 1) * NU + i) as u32;
            let d = base + ((j + 1) * NU + i2) as u32;
            out.idx.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
}

pub enum Src<'a> {
    Part(usize),
    Mesh(&'a Mesh),
}

pub struct Item<'a> {
    pub src: Src<'a>,
    pub xf: Xf,
    pub lit: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    /// graus: quanto a face de cima vira para a câmera
    pub incl: f32,
    /// graus: giro em torno do eixo vertical (0 = virado para o personagem)
    pub giro: f32,
    /// pixels por metro (na distância da câmera)
    pub ppm: f32,
    /// força do brilho
    pub glow: f32,
}

/// Resultado: imagem do objeto e do brilho, com a posição (na imagem) da origem do modelo.
pub struct Out {
    pub img: Pixmap,
    pub glow: Option<Pixmap>,
    pub origin: (f32, f32),
    /// quanto ampliar ao desenhar (1, a não ser que o objeto seja grande demais)
    pub scale: f32,
}

const SS: usize = 2;
const CAM_D: f32 = 0.75;
/// limite do desenho 3D (amostras, já com o 2x2 da suavização). O maior caso comum, câmera
/// 1080x1920, usa 1,7 milhão; acima disso um quadro só passaria de 100 ms.
const MAX_AMOSTRAS: usize = 1_800_000;

pub struct Raster {
    depth: Vec<f32>,
    /// triângulo visível em cada amostra (só vale onde `depth` foi escrita)
    id: Vec<u32>,
    tris: Vec<[u32; 3]>,
    sv: Vec<V3>,
    vc: Vec<[f32; 3]>,
    ve: Vec<[f32; 3]>,
    lut: Vec<u8>,
}

impl Raster {
    pub fn new() -> Self {
        let lut = (0..4096)
            .map(|i| {
                let v = i as f32 / 4095.0;
                let s = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
                (s * 255.0 + 0.5) as u8
            })
            .collect();
        Raster { depth: vec![], id: vec![], tris: vec![], sv: vec![], vc: vec![], ve: vec![], lut }
    }

    #[inline]
    fn srgb(&self, v: f32) -> u8 {
        self.lut[((v.clamp(0.0, 1.0)) * 4095.0) as usize]
    }

    pub fn render(&mut self, model: &Model, items: &[Item], v: &View) -> Option<Out> {
        // mundo: gira 180°+giro (de frente ao personagem) e inclina a face de cima para a câmera
        let world = Xf::rx(v.incl.to_radians()).then_after(&Xf::rz((180.0 + v.giro).to_radians()));
        let eye: V3 = [0.0, -CAM_D, CAM_D * 0.293];
        let f = norm(sub([0.0, 0.0, -0.01], eye));
        let rgt = norm(cross(f, [0.0, 0.0, 1.0]));
        let up = cross(rgt, f);
        let fpx = v.ppm * CAM_D * SS as f32;
        let proj = |p: V3| -> V3 {
            let d = sub(p, eye);
            let z = dot(d, f).max(0.05);
            [fpx * dot(d, rgt) / z, -fpx * dot(d, up) / z, z]
        };
        // luzes (no mundo, fixas em relação à câmera)
        let lk = norm([0.0, -0.58, 0.81]);
        let lf = norm([0.0, 0.9, 0.45]);
        let key = [0.80, 0.78, 0.76];
        let fill = [0.20, 0.15, 0.32];
        let amb = [0.15, 0.14, 0.19];

        // ---- vértices: tela + cor por vértice
        self.sv.clear();
        self.vc.clear();
        self.ve.clear();
        let mut ranges = Vec::with_capacity(items.len());
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for it in items {
            let m = match it.src {
                Src::Part(i) => &model.parts[i].mesh,
                Src::Mesh(m) => m,
            };
            let start = self.sv.len();
            let xf = world.then_after(&it.xf);
            for i in 0..m.pos.len() {
                let p = xf.apply(m.pos[i]);
                let s = proj(p);
                x0 = x0.min(s[0]);
                y0 = y0.min(s[1]);
                x1 = x1.max(s[0]);
                y1 = y1.max(s[1]);
                self.sv.push(s);
                let n = xf.rot(m.nrm[i]);
                let mut mi = m.mat[i] as usize;
                if it.lit && model.mats[mi].lit >= 0 {
                    mi = model.mats[mi].lit as usize;
                }
                let mt = &model.mats[mi];
                let vdir = norm(sub(eye, p));
                let (c, e) = shade(mt, n, vdir, lk, lf, key, fill, amb);
                self.vc.push(c);
                self.ve.push(e);
            }
            ranges.push((start, m));
        }
        if x0 > x1 {
            return None;
        }
        let pad = (14.0 * SS as f32 * (v.ppm / 1200.0).clamp(0.5, 3.0)).ceil() + 2.0;
        let ox = (x0 - pad).floor();
        let oy = (y0 - pad).floor();
        let mut w = ((x1 + pad).ceil() - ox) as usize;
        let mut h = ((y1 + pad).ceil() - oy) as usize;
        w = w.div_ceil(SS * 2) * SS * 2;
        h = h.div_ceil(SS * 2) * SS * 2;
        if w * h > MAX_AMOSTRAS {
            // grande demais (zoom alto): desenha menor e amplia, em vez de sumir com o objeto
            let k = ((MAX_AMOSTRAS as f32 / (w * h) as f32).sqrt() * 0.95).min(0.95);
            if !k.is_finite() || v.ppm * k < 1.0 {
                return None;
            }
            let mut o = self.render(model, items, &View { ppm: v.ppm * k, ..*v })?;
            o.scale /= k;
            o.origin = (o.origin.0 / k, o.origin.1 / k);
            return Some(o);
        }
        let n = w * h;
        self.depth.clear();
        self.depth.resize(n, f32::MAX);
        // o triângulo só é lido onde a profundidade foi escrita: não precisa zerar
        if self.id.len() < n {
            self.id.resize(n, 0);
        }
        self.tris.clear();

        // ---- rasterização
        for (start, m) in &ranges {
            for t in m.idx.chunks_exact(3) {
                self.tri([0, 1, 2].map(|k| *start as u32 + t[k]), ox, oy, w, h);
            }
        }

        // ---- resolve 2x2 -> 1x (a cor é calculada só aqui, só do que ficou visível)
        let (fw, fh) = (w / SS, h / SS);
        let mut img = Pixmap::new(fw as u32, fh as u32)?;
        let mut emis = vec![[0.0f32; 3]; fw * fh];
        {
            let d = img.data_mut();
            let inv = 1.0 / (SS * SS) as f32;
            let mut ult = (u32::MAX, [0usize; 3], Bari::new([0.0; 3], [0.0; 3], [0.0; 3], 0.0, 0.0));
            for y in 0..fh {
                for x in 0..fw {
                    let mut acc = [0.0f32; 3];
                    let mut ea = [0.0f32; 3];
                    let mut cov = 0.0f32;
                    for sy in 0..SS {
                        let row = (y * SS + sy) * w + x * SS;
                        for sx in 0..SS {
                            let i = row + sx;
                            if self.depth[i] < f32::MAX {
                                // vizinhas quase sempre são do mesmo triângulo
                                if self.id[i] != ult.0 {
                                    let t = self.tris[self.id[i] as usize].map(|v| v as usize);
                                    ult = (self.id[i], t, Bari::new(self.sv[t[0]], self.sv[t[1]], self.sv[t[2]], ox, oy));
                                }
                                let [ta, tb, tc] = ult.1;
                                let (px, py) = ((x * SS + sx) as f32 + 0.5, (y * SS + sy) as f32 + 0.5);
                                let (w0, w1, w2) = ult.2.at(px, py);
                                let (ca, cb, cc) = (self.vc[ta], self.vc[tb], self.vc[tc]);
                                let (e0, e1, e2) = (self.ve[ta], self.ve[tb], self.ve[tc]);
                                for k in 0..3 {
                                    acc[k] += w0 * ca[k] + w1 * cb[k] + w2 * cc[k];
                                    ea[k] += w0 * e0[k] + w1 * e1[k] + w2 * e2[k];
                                }
                                cov += 1.0;
                            }
                        }
                    }
                    if cov == 0.0 {
                        continue;
                    }
                    let a = cov * inv;
                    let o = (y * fw + x) * 4;
                    let ic = 1.0 / cov;
                    d[o] = (self.srgb(acc[0] * ic) as f32 * a + 0.5) as u8;
                    d[o + 1] = (self.srgb(acc[1] * ic) as f32 * a + 0.5) as u8;
                    d[o + 2] = (self.srgb(acc[2] * ic) as f32 * a + 0.5) as u8;
                    d[o + 3] = (a * 255.0 + 0.5) as u8;
                    emis[y * fw + x] = [ea[0] * inv, ea[1] * inv, ea[2] * inv];
                }
            }
        }

        // ---- brilho: emissão em meia resolução, borrada
        let glow = if v.glow > 0.01 { self.make_glow(&emis, fw, fh, v) } else { None };
        // origem do modelo (0,0,0) na imagem final
        let o = proj(world.apply([0.0; 3]));
        Some(Out { img, glow, origin: ((o[0] - ox) / SS as f32, (o[1] - oy) / SS as f32), scale: 1.0 })
    }

    fn make_glow(&self, emis: &[[f32; 3]], fw: usize, fh: usize, v: &View) -> Option<Pixmap> {
        let (gw, gh) = (fw / 2, fh / 2);
        if gw == 0 || gh == 0 {
            return None;
        }
        let mut g = vec![[0.0f32; 3]; gw * gh];
        let mut any = false;
        for y in 0..gh {
            for x in 0..gw {
                let mut s = [0.0f32; 3];
                for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                    let e = emis[(y * 2 + dy) * fw + x * 2 + dx];
                    s[0] += e[0];
                    s[1] += e[1];
                    s[2] += e[2];
                }
                if s[0] + s[1] + s[2] > 0.0 {
                    any = true;
                }
                g[y * gw + x] = [s[0] * 0.25, s[1] * 0.25, s[2] * 0.25];
            }
        }
        if !any {
            return None;
        }
        let r = ((v.ppm / 1200.0) * 3.0).clamp(1.0, 8.0) as usize;
        blur3(&mut g, gw, gh, r);
        blur3(&mut g, gw, gh, r);
        blur3(&mut g, gw, gh, r);
        let mut p = Pixmap::new(gw as u32, gh as u32)?;
        let d = p.data_mut();
        for (i, e) in g.iter().enumerate() {
            let k = v.glow;
            let c = [self.srgb(e[0] * k), self.srgb(e[1] * k), self.srgb(e[2] * k)];
            let a = c[0].max(c[1]).max(c[2]);
            d[i * 4] = c[0];
            d[i * 4 + 1] = c[1];
            d[i * 4 + 2] = c[2];
            d[i * 4 + 3] = a;
        }
        Some(p)
    }

    /// Marca as amostras em que este triângulo é o mais próximo da câmera.
    #[inline]
    fn tri(&mut self, t: [u32; 3], ox: f32, oy: f32, w: usize, h: usize) {
        let [pa, pb, pc] = t.map(|v| self.sv[v as usize]);
        let bar = Bari::new(pa, pb, pc, ox, oy);
        let Bari { ax, ay, bx, by, cx, cy, area, .. } = bar;
        // y da tela para baixo: faces da frente têm área negativa
        if area >= -1e-6 {
            return;
        }
        let minx = ax.min(bx).min(cx).floor().max(0.0) as usize;
        let maxx = (ax.max(bx).max(cx).ceil() as usize).min(w - 1);
        let miny = ay.min(by).min(cy).floor().max(0.0) as usize;
        let maxy = (ay.max(by).max(cy).ceil() as usize).min(h - 1);
        if minx > maxx || miny > maxy {
            return;
        }
        let id = self.tris.len() as u32;
        self.tris.push(t);
        // cada lado do triângulo cruza a linha num x; o trecho entre eles basta (com 1 pixel de
        // folga: quem decide se o pixel está dentro continua sendo a conta exata abaixo)
        let lados = [(bx, by, cx, cy), (cx, cy, ax, ay), (ax, ay, bx, by)];
        for y in miny..=maxy {
            let py = y as f32 + 0.5;
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for (x0, y0, x1, y1) in lados {
                if (y0 <= py) != (y1 <= py) {
                    let x = x0 + (x1 - x0) * ((py - y0) / (y1 - y0));
                    lo = lo.min(x);
                    hi = hi.max(x);
                }
            }
            if lo > hi {
                continue;
            }
            let (xa, xb) = (minx.max((lo - 1.5).max(0.0) as usize), maxx.min((hi + 1.0).max(0.0) as usize));
            if xa > xb {
                continue;
            }
            let r = y * w + xa..y * w + xb + 1;
            // sem desvios dentro do laço: o compilador faz 4 amostras por vez
            let xa = xa as i32;
            for (i, (d, o)) in self.depth[r.clone()].iter_mut().zip(&mut self.id[r]).enumerate() {
                let (w0, w1, w2) = bar.at((xa + i as i32) as f32 + 0.5, py);
                let z = w0 * pa[2] + w1 * pb[2] + w2 * pc[2];
                let ok = (w0 >= 0.0) & (w1 >= 0.0) & (w2 >= 0.0) & (z < *d);
                *d = if ok { z } else { *d };
                *o = if ok { id } else { *o };
            }
        }
    }
}

/// Triângulo na tela e os pesos de cada canto (coordenadas baricêntricas) num ponto.
#[derive(Clone, Copy)]
struct Bari {
    ax: f32,
    ay: f32,
    bx: f32,
    by: f32,
    cx: f32,
    cy: f32,
    area: f32,
    ia: f32,
}

impl Bari {
    #[inline(always)]
    fn new(pa: V3, pb: V3, pc: V3, ox: f32, oy: f32) -> Self {
        let (ax, ay) = (pa[0] - ox, pa[1] - oy);
        let (bx, by) = (pb[0] - ox, pb[1] - oy);
        let (cx, cy) = (pc[0] - ox, pc[1] - oy);
        let area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
        Bari { ax, ay, bx, by, cx, cy, area, ia: 1.0 / area }
    }
    #[inline(always)]
    fn at(&self, px: f32, py: f32) -> (f32, f32, f32) {
        let w0 = ((self.bx - px) * (self.cy - py) - (self.by - py) * (self.cx - px)) * self.ia;
        let w1 = ((self.cx - px) * (self.ay - py) - (self.cy - py) * (self.ax - px)) * self.ia;
        (w0, w1, 1.0 - w0 - w1)
    }
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn shade(mt: &Mat, n: V3, vdir: V3, lk: V3, lf: V3, key: V3, fill: V3, amb: V3) -> ([f32; 3], [f32; 3]) {
    match mt.kind {
        1 => {
            let e = mul(mt.emit, mt.s1);
            (e, e)
        }
        _ => {
            let dk = dot(n, lk).max(0.0);
            let df = dot(n, lf).max(0.0);
            let hv = norm(add(lk, vdir));
            let shin = 4.0 + (1.0 - mt.rough).powi(2) * 90.0;
            let sp = dot(n, hv).max(0.0).powf(shin) * 0.22 * (1.0 - mt.rough * 0.6);
            let mut c = [0.0f32; 3];
            for k in 0..3 {
                c[k] = mt.base[k] * (amb[k] + key[k] * dk + fill[k] * df) + sp * key[k];
            }
            if mt.kind == 3 {
                // "estrela": miolo claro que brilha sozinho + borda amarela, como o personagem
                let lit = (amb[0] + key[0] * dk * 0.9 + fill[0] * df).min(1.4);
                let facing = (1.0 - dot(n, vdir).abs()).clamp(0.0, 1.0).powf(1.6);
                let mut c2 = [0.0f32; 3];
                let mut g = [0.0f32; 3];
                for k in 0..3 {
                    c2[k] = mt.base[k] * (mt.s1 + 0.40 * lit) + mt.emit[k] * mt.s2 * facing + sp * 0.25;
                    g[k] = mt.base[k] * 0.18 + mt.emit[k] * mt.s2 * (0.35 + facing * 1.2);
                }
                return (c2, g);
            }
            if mt.kind == 2 {
                let facing = (1.0 - dot(n, vdir).abs()).clamp(0.0, 1.0).powf(1.3);
                let s = mt.s1 + (mt.s2 - mt.s1) * facing;
                let e = mul(mt.emit, s);
                for k in 0..3 {
                    c[k] = c[k] * 0.55 + e[k] * 0.8;
                }
                (c, mul(e, 0.45))
            } else {
                (c, [0.0; 3])
            }
        }
    }
}

/// Desfoque de caixa separável (uma passada).
fn blur3(g: &mut [[f32; 3]], w: usize, h: usize, r: usize) {
    let mut tmp = vec![[0.0f32; 3]; w.max(h)];
    let k = 1.0 / (2 * r + 1) as f32;
    for y in 0..h {
        let row = &mut g[y * w..(y + 1) * w];
        let mut s = [0.0f32; 3];
        for i in 0..=r.min(w - 1) {
            for c in 0..3 {
                s[c] += row[i][c];
            }
        }
        for x in 0..w {
            tmp[x] = [s[0] * k, s[1] * k, s[2] * k];
            let add_i = x + r + 1;
            if add_i < w {
                for c in 0..3 {
                    s[c] += row[add_i][c];
                }
            }
            if x >= r {
                for c in 0..3 {
                    s[c] -= row[x - r][c];
                }
            }
        }
        row.copy_from_slice(&tmp[..w]);
    }
    for x in 0..w {
        let mut s = [0.0f32; 3];
        for i in 0..=r.min(h - 1) {
            for c in 0..3 {
                s[c] += g[i * w + x][c];
            }
        }
        for y in 0..h {
            tmp[y] = [s[0] * k, s[1] * k, s[2] * k];
            let add_i = y + r + 1;
            if add_i < h {
                for c in 0..3 {
                    s[c] += g[add_i * w + x][c];
                }
            }
            if y >= r {
                for c in 0..3 {
                    s[c] -= g[(y - r) * w + x][c];
                }
            }
        }
        for y in 0..h {
            g[y * w + x] = tmp[y];
        }
    }
}
