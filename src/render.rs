//! Desenho do Olho Estelar (porte do canvas 2D da versão em HTML).
use crate::blit::{self, Mode};
use crate::config::Config;
use std::f32::consts::{PI, TAU};
use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, GradientStop, Paint, PathBuilder,
    Pixmap, PixmapPaint, Point, RadialGradient, Rect, Shader, SpreadMode, Stroke, LineCap, LineJoin,
    Transform,
};

// ---------------------------------------------------------------- utilidades
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed | 1)
    }
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 40) as f32) / ((1u64 << 24) as f32)
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + self.next() * (b - a)
    }
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba8(r, g, b, (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn stops(list: &[(f32, Color)]) -> Vec<GradientStop> {
    list.iter().map(|(p, c)| GradientStop::new(*p, *c)).collect()
}

fn radial(cx: f32, cy: f32, r: f32, list: &[(f32, Color)]) -> Option<Shader<'static>> {
    RadialGradient::new(
        Point::from_xy(cx, cy),
        0.0,
        Point::from_xy(cx, cy),
        r.max(0.5),
        stops(list),
        SpreadMode::Pad,
        Transform::identity(),
    )
}

/// Pixmap pré-multiplicado com mipmaps (para reduzir sem serrilhado).
pub struct Image {
    mips: Vec<Pixmap>,
}

fn halve(src: &Pixmap) -> Pixmap {
    let (w, h) = (src.width().max(2) / 2, src.height().max(2) / 2);
    let mut dst = Pixmap::new(w, h).unwrap();
    let sw = src.width() as usize;
    let s = src.data();
    let d = dst.data_mut();
    for y in 0..h as usize {
        for x in 0..w as usize {
            let i0 = ((y * 2) * sw + x * 2) * 4;
            let i1 = i0 + sw * 4;
            for c in 0..4 {
                let v = s[i0 + c] as u32 + s[i0 + 4 + c] as u32 + s[i1 + c] as u32 + s[i1 + 4 + c] as u32;
                d[(y * w as usize + x) * 4 + c] = ((v + 2) / 4) as u8;
            }
        }
    }
    dst
}

impl Image {
    pub fn new(base: Pixmap) -> Self {
        let mut mips = vec![base];
        while mips.last().unwrap().width() > 24 && mips.last().unwrap().height() > 24 {
            let h = halve(mips.last().unwrap());
            mips.push(h);
        }
        Image { mips }
    }
    pub fn from_png(bytes: &[u8]) -> Self {
        Self::new(Pixmap::decode_png(bytes).expect("png inválido"))
    }
    pub fn width(&self) -> u32 {
        self.mips[0].width()
    }
    pub fn height(&self) -> u32 {
        self.mips[0].height()
    }
    pub fn base(&self) -> &Pixmap {
        &self.mips[0]
    }
}

/// Uma camada da arte: imagem + posição/tamanho no espaço da arte.
pub struct Layer {
    pub img: Image,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

fn draw_image(dst: &mut Pixmap, img: &Image, x: f32, y: f32, w: f32, h: f32, ts: Transform, opacity: f32, blend: Mode) {
    if opacity <= 0.002 {
        return;
    }
    // escala na tela (pixels por unidade de arte)
    let det = (ts.sx * ts.sy - ts.kx * ts.ky).abs().sqrt();
    let need_w = w * det;
    let mut level = 0;
    while level + 1 < img.mips.len() && img.mips[level + 1].width() as f32 >= need_w * 1.0 {
        level += 1;
    }
    let m = &img.mips[level];
    let t = ts
        .pre_translate(x, y)
        .pre_scale(w / m.width() as f32, h / m.height() as f32);
    blit::draw(dst, m, t, opacity, blend);
}

impl Layer {
    fn draw(&self, dst: &mut Pixmap, ts: Transform, opacity: f32, blend: Mode) {
        draw_image(dst, &self.img, self.x, self.y, self.w, self.h, ts, opacity, blend);
    }
}

/// Soma (blend "lighter") um retângulo com cobertura parcial, direto nos pixels.
fn add_rect(p: &mut Pixmap, x: f32, y: f32, s: f32, c: [f32; 3], a: f32, additive: bool) {
    let (w, h) = (p.width() as i32, p.height() as i32);
    let (x1, y1) = (x + s, y + s);
    let (ix0, iy0) = (x.floor() as i32, y.floor() as i32);
    let (ix1, iy1) = (x1.ceil() as i32, y1.ceil() as i32);
    if ix1 <= 0 || iy1 <= 0 || ix0 >= w || iy0 >= h {
        return;
    }
    let d = p.data_mut();
    for py in iy0.max(0)..iy1.min(h) {
        let cy = ((py + 1) as f32).min(y1) - (py as f32).max(y);
        for px in ix0.max(0)..ix1.min(w) {
            let cx = ((px + 1) as f32).min(x1) - (px as f32).max(x);
            let k = (cx * cy * a).clamp(0.0, 1.0);
            if k <= 0.0 {
                continue;
            }
            let i = ((py * w + px) * 4) as usize;
            if additive {
                for ch in 0..3 {
                    d[i + ch] = (d[i + ch] as f32 + c[ch] * k).min(255.0) as u8;
                }
                d[i + 3] = (d[i + 3] as f32 + 255.0 * k).min(255.0) as u8;
            } else {
                for ch in 0..3 {
                    d[i + ch] = (d[i + ch] as f32 * (1.0 - k) + c[ch] * k) as u8;
                }
                d[i + 3] = (d[i + 3] as f32 * (1.0 - k) + 255.0 * k) as u8;
            }
        }
    }
}

fn box_blur_rgba(p: &mut Pixmap, r: usize, passes: usize) {
    if r == 0 {
        return;
    }
    let (w, h) = (p.width() as usize, p.height() as usize);
    let mut tmp = vec![0u8; w * h * 4];
    for _ in 0..passes {
        // horizontal
        {
            let src = p.data();
            for y in 0..h {
                for c in 0..4 {
                    let mut acc: u32 = 0;
                    let get = |x: isize| -> u32 {
                        if x < 0 || x >= w as isize { 0 } else { src[(y * w + x as usize) * 4 + c] as u32 }
                    };
                    for x in -(r as isize)..=(r as isize) {
                        acc += get(x);
                    }
                    let n = (2 * r + 1) as u32;
                    for x in 0..w {
                        tmp[(y * w + x) * 4 + c] = (acc / n) as u8;
                        acc += get(x as isize + r as isize + 1);
                        acc -= get(x as isize - r as isize);
                    }
                }
            }
        }
        // vertical
        {
            let dst = p.data_mut();
            for x in 0..w {
                for c in 0..4 {
                    let mut acc: u32 = 0;
                    let get = |y: isize| -> u32 {
                        if y < 0 || y >= h as isize { 0 } else { tmp[(y as usize * w + x) * 4 + c] as u32 }
                    };
                    for y in -(r as isize)..=(r as isize) {
                        acc += get(y);
                    }
                    let n = (2 * r + 1) as u32;
                    for y in 0..h {
                        dst[(y * w + x) * 4 + c] = (acc / n) as u8;
                        acc += get(y as isize + r as isize + 1);
                        acc -= get(y as isize - r as isize);
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- arte
pub struct Meta {
    pub w: f32,
    pub h: f32,
    pub iris_x: f32,
    pub iris_y: f32,
    pub pivot_x: f32,
    pub pivot_y: f32,
    pub star_cx: f32,
    pub star_cy: f32,
    pub star_r: f32,
}

pub const META: Meta = Meta {
    w: 564.0,
    h: 1279.0,
    iris_x: 243.6,
    iris_y: 261.0,
    pivot_x: 271.2,
    pivot_y: 381.6,
    star_cx: 264.0,
    star_cy: 265.2,
    star_r: 71.7044,
};

pub struct Art {
    cloak: Layer,
    star: Layer,
    white: Layer,
    rim: Layer,
    lid: Layer,
    clip: Layer,
    iris: Layer,
    glow: Layer,
    cloak_rim: Layer,
}

fn layer(bytes: &[u8], x: f32, y: f32, w: f32, h: f32) -> Layer {
    Layer { img: Image::from_png(bytes), x, y, w, h }
}

impl Art {
    pub fn load() -> Self {
        let cloak = layer(include_bytes!("../assets/cloak.png"), 109.2, 371.4, 277.2, 907.2);
        let star = layer(include_bytes!("../assets/star.png"), 30.6, 21.0, 444.0, 453.0);
        let white = layer(include_bytes!("../assets/white.png"), 220.2, 237.0, 103.8, 51.0);
        let rim = layer(include_bytes!("../assets/rim.png"), 223.8, 237.0, 99.0, 49.8);
        let lid = layer(include_bytes!("../assets/lid.png"), 204.0, 220.2, 136.2, 84.6);
        let clip = layer(include_bytes!("../assets/clip.png"), 220.2, 240.0, 103.8, 48.0);
        let iris = layer(include_bytes!("../assets/iris.png"), 0.0, 0.0, 48.0, 48.0);
        let glow = make_glow(&star);
        let cloak_rim = make_rim(&cloak);
        Art { cloak, star, white, rim, lid, clip, iris, glow, cloak_rim }
    }
}

/// Brilho de fala: a própria estrela desfocada (como no canvas: blur 14px, margem 40).
fn make_glow(star: &Layer) -> Layer {
    let k = star.img.width() as f32 / star.w; // pixels por unidade de arte
    let pad = 40.0;
    let pp = (pad * k).round() as i32;
    let mut p = Pixmap::new(star.img.width() + 2 * pp as u32, star.img.height() + 2 * pp as u32).unwrap();
    p.draw_pixmap(pp, pp, star.img.base().as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    let sigma = 14.0 * k;
    let r = ((sigma * sigma * 4.0 + 1.0).sqrt() / 2.0).round() as usize; // 3 passes ~ gaussiana
    box_blur_rgba(&mut p, r, 3);
    Layer { img: Image::new(p), x: star.x - pad, y: star.y - pad, w: star.w + 2.0 * pad, h: star.h + 2.0 * pad }
}

/// Luz de contorno no manto (borda iluminada de cima), calculada uma vez.
fn make_rim(cloak: &Layer) -> Layer {
    let k = cloak.img.width() as f32 / cloak.w;
    let pad = 12.0;
    let pp = (pad * k).round() as i32;
    let (cw, ch) = (cloak.img.width() as i32, cloak.img.height() as i32);
    let (w, h) = (cw + 2 * pp, ch + 2 * pp);
    let src = cloak.img.base().data();
    let alpha_at = |x: i32, y: i32| -> f32 {
        let (sx, sy) = (x - pp, y - pp);
        if sx < 0 || sy < 0 || sx >= cw || sy >= ch { 0.0 } else { src[((sy * cw + sx) * 4 + 3) as usize] as f32 / 255.0 }
    };
    let shifts: Vec<(i32, i32)> = (0..12)
        .map(|i| {
            let a = i as f32 * PI / 6.0;
            ((a.cos() * 9.0 * k).round() as i32, ((a.sin() * 9.0 + 4.0) * k).round() as i32)
        })
        .collect();
    let mut p = Pixmap::new(w as u32, h as u32).unwrap();
    {
        let d = p.data_mut();
        for y in 0..h {
            let fy = y as f32 / h as f32;
            // gradiente vertical da luz
            let (col, ga) = rim_grad(fy);
            for x in 0..w {
                let base = alpha_at(x, y);
                if base <= 0.0 {
                    continue;
                }
                let mut er = base;
                for (dx, dy) in &shifts {
                    er = er.min(alpha_at(x - dx, y - dy));
                    if er <= 0.0 {
                        break;
                    }
                }
                let edge = base * (1.0 - er);
                let a = edge * ga;
                if a <= 0.0 {
                    continue;
                }
                let i = ((y * w + x) * 4) as usize;
                d[i] = (col[0] * a) as u8;
                d[i + 1] = (col[1] * a) as u8;
                d[i + 2] = (col[2] * a) as u8;
                d[i + 3] = (255.0 * a) as u8;
            }
        }
    }
    box_blur_rgba(&mut p, (2.5 * k).round().max(1.0) as usize, 2);
    Layer { img: Image::new(p), x: cloak.x - pad, y: cloak.y - pad, w: cloak.w + 2.0 * pad, h: cloak.h + 2.0 * pad }
}

fn rim_grad(t: f32) -> ([f32; 3], f32) {
    let st: [(f32, [f32; 3], f32); 4] = [
        (0.0, [230.0, 210.0, 255.0], 1.0),
        (0.25, [190.0, 150.0, 255.0], 0.8),
        (0.6, [150.0, 110.0, 230.0], 0.25),
        (0.85, [150.0, 110.0, 230.0], 0.0),
    ];
    if t >= st[3].0 {
        return (st[3].1, 0.0);
    }
    for i in 0..3 {
        let (a, b) = (st[i], st[i + 1]);
        if t <= b.0 {
            let k = (t - a.0) / (b.0 - a.0);
            let c = [a.1[0] + (b.1[0] - a.1[0]) * k, a.1[1] + (b.1[1] - a.1[1]) * k, a.1[2] + (b.1[2] - a.1[2]) * k];
            return (c, a.2 + (b.2 - a.2) * k);
        }
    }
    (st[0].1, 1.0)
}

// ---------------------------------------------------------------- estado
struct Spark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max: f32,
    r: f32,
}
struct Star {
    x: f32,
    y: f32,
    r: f32,
    ph: f32,
    sp: f32,
}
struct Gal {
    r: f32,
    th: f32,
    y: f32,
    c: [f32; 3],
}
struct Warp {
    x: f32,
    y: f32,
    z: f32,
}

pub struct Renderer {
    pub w: u32,
    pub h: u32,
    pub frame: Pixmap,
    art: Art,
    eye_buf: Pixmap,
    rng: Rng,
    t: f32,
    // voz
    level: f32,
    talk_hold: f32,
    talking: bool,
    talk_amt: f32,
    hop: f32,
    bg_level: f32,
    pub meter: f32,
    // olho
    /// tempo desde o início da piscada (< 0 = sem piscar)
    blink_t: f32,
    /// (fechar, fechado, abrir) em segundos
    blink_dur: (f32, f32, f32),
    next_blink: f32,
    /// pálpebra: 0 aberta, 1 fechada (já com o AFK)
    lid_amt: f32,
    afk_lid: f32,
    look: (f32, f32),
    look_target: (f32, f32),
    next_look: f32,
    // câmera suavizada
    cam: [f32; 4],
    cam_yaw: f32,
    sparks: Vec<Spark>,
    stars: Vec<Star>,
    gal: Vec<Gal>,
    warp: Vec<Warp>,
    nebula_cache: Option<Pixmap>,
    nebula_tick: u32,
    spin: f32,
    shake: (f32, f32),
    bounce_ph: f32,
    float_amt: f32,
    look_cam: bool,
    warp_cache: Option<Pixmap>,
    warp_key: Option<(i32, i32)>,
    /// fundos de imagem disponíveis (nome, caminho)
    pub images: Vec<(String, std::path::PathBuf)>,
    img: Option<crate::imgbg::ImageBg>,
    pub img_error: Option<String>,
    /// entrada do quadro (controle/teclado/mouse) para as poses
    pub input: crate::pose::InputState,
    pub pose: crate::pose::PoseScene,
    sky: Option<crate::ceu::Sky>,
    est: Option<(String, crate::estetica::Estetica)>,
    /// modo AFK: olho fechado, solta o acessório, não reage à voz
    pub afk: bool,
    /// "Zzz" do AFK: (idade, semente)
    zs: Vec<(f32, f32)>,
    z_next: f32,
    /// tempo do aceno de tchau em andamento
    wave_t: Option<f32>,
}

const LIGHT: [u8; 3] = [255, 244, 200];

impl Renderer {
    pub fn new(w: u32, h: u32, cfg: &Config) -> Self {
        let art = Art::load();
        let eye_buf = Pixmap::new(art.clip.img.width(), art.clip.img.height()).unwrap();
        let mut rng = Rng::new(0x9e3779b97f4a7c15 ^ (w as u64) << 20);
        let stars = (0..160)
            .map(|_| Star { x: rng.next(), y: rng.next(), r: rng.next().powi(3) * 2.2 + 0.4, ph: rng.next() * TAU, sp: 0.6 + rng.next() * 1.6 })
            .collect();
        let gal = (0..4200)
            .map(|_| {
                let arm = (rng.next() * 3.0).floor();
                let r = rng.next().powf(1.6);
                let th = arm * (TAU / 3.0) + r * 5.5 + (rng.next() - 0.5) * (0.5 + (1.0 - r) * 0.6);
                let c = if r < 0.15 { [255.0, 235.0, 245.0] } else if r < 0.5 { [205.0, 160.0, 255.0] } else { [140.0, 95.0, 230.0] };
                Gal { r, th, y: (rng.next() - 0.5) * 0.06 * (1.0 - r), c }
            })
            .collect();
        let warp = (0..420).map(|_| Warp { x: rng.next() * 2.0 - 1.0, y: rng.next() * 2.0 - 1.0, z: rng.next() }).collect();
        let next_blink = 2.5 + rng.next() * 3.0;
        Renderer {
            w,
            h,
            frame: Pixmap::new(w, h).unwrap(),
            art,
            eye_buf,
            rng,
            t: 0.0,
            level: 0.0,
            talk_hold: 0.0,
            talking: false,
            talk_amt: 0.0,
            hop: 0.0,
            bg_level: 0.0,
            meter: 0.0,
            blink_t: -1.0,
            blink_dur: (0.07, 0.03, 0.12),
            next_blink,
            lid_amt: 0.0,
            afk_lid: 0.0,
            look: (0.0, 0.0),
            look_target: (0.0, 0.0),
            next_look: 2.0,
            cam: [cfg.zoom, cfg.foco, cfg.mover_x, cfg.mover_y],
            cam_yaw: 0.0,
            sparks: Vec::with_capacity(160),
            stars,
            gal,
            warp,
            nebula_cache: None,
            nebula_tick: 0,
            spin: 0.0,
            shake: (0.0, 0.0),
            bounce_ph: 0.0,
            float_amt: 0.0,
            look_cam: false,
            warp_cache: None,
            warp_key: None,
            images: Vec::new(),
            img: None,
            img_error: None,
            input: Default::default(),
            pose: crate::pose::PoseScene::new(),
            sky: None,
            est: None,
            afk: false,
            zs: Vec::new(),
            z_next: 0.0,
            wave_t: None,
        }
    }

    fn read_level(&mut self, dt: f32, rms: f32, fake: bool, cfg: &Config) {
        let mut v = rms * cfg.ganho;
        if fake {
            let r = self.rng.next();
            v = v.max(cfg.limiar + 0.2 + 0.45 * (self.t * 9.0).sin().abs() * (0.6 + 0.4 * r));
        }
        self.meter = v.clamp(0.0, 1.0);
        let gated = ((v - cfg.limiar) / (1.0 - cfg.limiar).max(0.05)).clamp(0.0, 1.0);
        let rate = if gated > self.level { 22.0 } else { 6.0 };
        self.level += (gated - self.level) * (1.0 - (-dt * rate).exp());
        if gated > 0.01 {
            self.talk_hold = 0.22;
        } else {
            self.talk_hold -= dt;
        }
        let was = self.talking;
        self.talking = self.talk_hold > 0.0;
        if self.talking && !was {
            self.hop = 1.0;
        }
        let tgt = if self.talking { 1.0 } else { 0.0 };
        self.talk_amt += (tgt - self.talk_amt) * (1.0 - (-dt * 8.0).exp());
    }

    /// Quanto a pálpebra está fechada agora (0 a 1).
    #[allow(dead_code)]
    pub fn lid(&self) -> f32 {
        self.lid_amt
    }

    fn start_blink(&mut self) {
        // cada piscada tem um ritmo um pouco diferente: fecha rápido, abre mais devagar
        self.blink_t = 0.0;
        self.blink_dur = (self.rng.range(0.05, 0.08), self.rng.range(0.015, 0.05), self.rng.range(0.09, 0.15));
    }

    fn update_eye(&mut self, dt: f32) {
        // ---- piscar natural
        self.next_blink -= dt * if self.talking { 1.5 } else { 1.0 }; // falando, pisca mais
        if self.next_blink <= 0.0 {
            self.start_blink();
            let r = self.rng.next();
            self.next_blink = if r < 0.16 {
                // piscada dupla
                self.rng.range(0.2, 0.3)
            } else {
                // intervalos irregulares: a maioria entre 2 e 5 s, às vezes bem mais longos
                let u = self.rng.next();
                1.6 + 2.2 * (-((1.0 - u).max(1e-3)).ln()) .min(4.0)
            };
        }
        let mut amt = 0.0;
        if self.blink_t >= 0.0 {
            self.blink_t += dt;
            let (c, h, o) = self.blink_dur;
            let t = self.blink_t;
            amt = if t < c {
                let x = t / c;
                x * x // acelera ao fechar
            } else if t < c + h {
                1.0
            } else if t < c + h + o {
                let x = (t - c - h) / o;
                1.0 - x * (2.0 - x) // desacelera ao abrir
            } else {
                self.blink_t = -1.0;
                0.0
            };
        }
        // AFK: fecha devagar, como quem pega no sono; ao voltar, abre rápido
        let tgt = if self.afk { 1.0 } else { 0.0 };
        let rate = if self.afk { 2.5 } else { 9.0 };
        self.afk_lid += (tgt - self.afk_lid) * (1.0 - (-dt * rate).exp());
        if self.afk_lid > 0.995 {
            self.afk_lid = 1.0;
        }
        self.lid_amt = amt.max(self.afk_lid);
        self.next_look -= dt;
        if self.next_look <= 0.0 {
            let r = self.rng.next();
            self.look_target = if r < 0.55 {
                (0.0, 0.0)
            } else if r < 0.85 {
                (self.rng.range(0.4, 0.75), self.rng.range(-0.2, 0.2))
            } else {
                (self.rng.range(0.9, 1.15), self.rng.range(-0.2, 0.15))
            };
            self.next_look = self.rng.range(1.2, 4.0);
            // olhar para outro lado às vezes vem junto com uma piscada
            if self.blink_t < 0.0 && self.rng.next() < 0.25 {
                self.start_blink();
            }
        }
        let k = 1.0 - (-dt * 16.0).exp();
        if self.look_cam && self.talking {
            self.look_target = (0.0, 0.0);
        }
        self.look.0 += (self.look_target.0 - self.look.0) * k;
        self.look.1 += (self.look_target.1 - self.look.1) * k;
    }

    fn update_sparks(&mut self, dt: f32, cfg: &Config) {
        if cfg.faiscas && self.level > 0.15 && self.sparks.len() < 140 {
            let n = (self.level * 4.0 + self.rng.next()).floor() as usize;
            for _ in 0..n {
                let a = self.rng.range(0.0, TAU);
                let sp = self.rng.range(100.0, 330.0) * (0.5 + self.level);
                let life = self.rng.range(0.5, 1.1);
                let r = self.rng.range(2.0, 5.0);
                self.sparks.push(Spark {
                    x: META.star_cx + a.cos() * META.star_r,
                    y: META.star_cy + a.sin() * META.star_r,
                    vx: a.cos() * sp,
                    vy: a.sin() * sp - 25.0,
                    life,
                    max: life,
                    r,
                });
            }
        }
        self.sparks.retain_mut(|p| {
            p.life -= dt;
            if p.life <= 0.0 {
                return false;
            }
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vx *= 0.97;
            p.vy *= 0.97;
            true
        });
    }

    /// Desenha um quadro. `rms` = volume bruto do microfone (0..1).
    pub fn render(&mut self, dt: f32, rms: f32, fake_talk: bool, cfg: &Config) {
        let dt = dt.min(0.05);
        self.t += dt;
        let (rms, fake_talk) = if self.afk { (0.0, false) } else { (rms, fake_talk) };
        self.read_level(dt, rms, fake_talk, cfg);
        self.look_cam = cfg.reacao == "olhar";
        self.update_eye(dt);
        self.update_sparks(dt, cfg);
        self.hop = (self.hop - dt * 4.5).max(0.0);

        let (w, h) = (self.w as f32, self.h as f32);
        let t = self.t;
        let sc = (h / META.h) * cfg.tamanho;
        let ox = w / 2.0 - (META.w / 2.0) * sc;
        // desce um pouco para o degradê da base do manto ficar fora da tela
        let oy = h - (META.h - 85.0) * sc;
        let hx = ox + META.star_cx * sc;
        let hy = oy + META.star_cy * sc;
        let kc = 1.0 - (-dt * 10.0).exp();
        let tgt = [cfg.zoom, cfg.foco, cfg.mover_x, cfg.mover_y];
        for i in 0..4 {
            self.cam[i] += (tgt[i] - self.cam[i]) * kc;
        }
        let [cz, cf, cx_, cy_] = self.cam;
        let mid_y = oy + META.h * sc * 0.5;
        let fx = w / 2.0 + (hx - w / 2.0) * cf;
        let fy = mid_y + (hy - mid_y) * cf;
        let sx = fx + (hx - fx) * cz + cx_ * w;
        let sy = fy + (hy - fy) * cz + cy_ * h;
        let yaw = if cfg.profundidade { (t * 0.37).sin() * 0.6 + (t * 0.23 + 2.0).sin() * 0.4 } else { 0.0 };
        self.cam_yaw = yaw;

        let target = self.level.min(1.0) * cfg.reacao_fundo;
        let rate = if target > self.bg_level { 3.0 } else { 1.5 };
        self.bg_level += (target - self.bg_level) * (1.0 - (-dt * rate).exp());

        self.draw_background(cfg, sx, sy, dt);

        let level = self.level;
        let breath = (t * 1.5).sin();
        let k = cfg.intensidade;
        let ta = self.talk_amt;
        let style = cfg.reacao.as_str();

        // ---- estilo de reação à voz
        let mut hop_y = 0.0f32;
        let mut body_y = 0.0f32;
        let mut head_dx = 0.0f32;
        let mut head_dy = -level * 6.0 * k;
        let mut hs = 1.0 + level * 0.025 * k;
        let mut tilt_extra = level * (t * 5.0).sin() * 0.012 * k;
        let mut eye_scale = 1.0f32;
        let mut cloak_sq = 0.0f32; // achatamento do manto (quicar)
        match style {
            "pulsar" => {
                hs = 1.0 + level * 0.14 * k + ta * 0.02;
                head_dy = -level * 3.0 * k;
                tilt_extra = 0.0;
            }
            "tremer" => {
                let amp = level * 7.0 * k;
                let tgt = (self.rng.range(-1.0, 1.0) * amp, self.rng.range(-1.0, 1.0) * amp);
                let kk = 1.0 - (-dt * 40.0).exp();
                self.shake.0 += (tgt.0 - self.shake.0) * kk;
                self.shake.1 += (tgt.1 - self.shake.1) * kk;
                head_dx = self.shake.0;
                head_dy = self.shake.1 - level * 3.0 * k;
                tilt_extra = self.shake.0 * 0.004;
                body_y = self.shake.1 * 0.25;
            }
            "quicar" => {
                self.bounce_ph += dt * (7.0 + level * 6.0);
                let b = self.bounce_ph.sin().abs();
                hop_y = b * (6.0 + level * 14.0) * k * ta;
                body_y = -hop_y * 0.55;
                cloak_sq = (1.0 - b) * 0.025 * k * ta;
            }
            "girar" => {
                self.spin += dt * (level * 5.0 + ta * 0.6) * k;
                head_dy = -level * 4.0 * k;
            }
            "flutuar" => {
                self.float_amt += (ta - self.float_amt) * (1.0 - (-dt * 2.5).exp());
                body_y = -self.float_amt * 28.0 * k - (t * 2.2).sin() * 4.0 * self.float_amt * k;
                head_dy = -level * 3.0 * k;
                tilt_extra = (t * 1.7).sin() * 0.02 * self.float_amt * k;
            }
            "olhar" => {
                eye_scale = 1.0 + (level * 0.35 + ta * 0.08) * k;
                hs = 1.0 + level * 0.03 * k;
            }
            _ => {
                hop_y = (self.hop * PI).sin() * 10.0 * k;
                body_y = -hop_y * 0.5;
            }
        }
        if style != "girar" {
            self.spin *= (1.0 - dt * 3.0).max(0.0); // volta devagar à posição normal
        }

        let base = Transform::identity()
            .pre_translate(fx + cx_ * w, fy + cy_ * h)
            .pre_scale(cz, cz)
            .pre_translate(-fx, -fy)
            .pre_translate(ox, oy)
            .pre_scale(sc, sc)
            .pre_translate(0.0, body_y);

        let head_y = breath * 2.2 - hop_y + head_dy;
        let tilt = ((t * 0.55).sin() * 0.6 + (t * 0.31 + 1.0).sin() * 0.4) * 0.012 + tilt_extra;
        let head = |shift: f32| {
            base.pre_translate(META.pivot_x + head_dx, META.pivot_y + head_y)
                .pre_rotate(tilt.to_degrees())
                .pre_scale(hs * (1.0 - yaw.abs() * 0.035), hs)
                .pre_translate(-META.pivot_x + yaw * shift, -META.pivot_y)
        };
        let spin = self.spin;
        let spun = |ts: Transform| {
            ts.pre_translate(META.star_cx, META.star_cy)
                .pre_rotate(spin.to_degrees())
                .pre_translate(-META.star_cx, -META.star_cy)
        };

        // cabeça (estrela) atrás do manto
        let h5 = head(5.0);
        let star_ts = spun(h5);
        if self.talk_amt > 0.01 {
            let a = (0.12 * self.talk_amt + level * 0.3 * k.min(1.5)).min(0.6);
            self.art.glow.draw(&mut self.frame, star_ts, a, Mode::Add);
        }
        if cfg.raios {
            self.draw_beams(star_ts);
        }
        self.art.star.draw(&mut self.frame, star_ts, 1.0, Mode::Over);
        self.draw_sparks(h5);

        // manto
        let cyb = self.art.cloak.y + self.art.cloak.h;
        let cl = base
            .pre_translate(META.pivot_x, cyb)
            .pre_scale(1.0 + breath * 0.002 + cloak_sq * 0.6, 1.0 + breath * 0.005 - cloak_sq)
            .pre_translate(-META.pivot_x - yaw * 2.0, -cyb);
        self.art.cloak.draw(&mut self.frame, cl, 1.0, Mode::Over);
        if cfg.contorno {
            self.art.cloak_rim.draw(&mut self.frame, cl, 0.8 + level * 0.2, Mode::Add);
        }

        // olho na frente
        let h16 = head(16.0);
        let (ecx, ecy) = (self.art.clip.x + self.art.clip.w / 2.0, self.art.clip.y + self.art.clip.h / 2.0);
        let eye_ts = h16.pre_translate(ecx, ecy).pre_scale(eye_scale, eye_scale).pre_translate(-ecx, -ecy);
        self.draw_eye(eye_ts);

        // acessório nas mãos (controle ou teclado), na frente do manto
        if cfg.pose != "nenhuma" {
            self.pose.draw(&mut self.frame, base, dt, &self.input, cfg, self.afk);
        }

        // tchau: mãozinha acenando ao lado da estrela
        if let Some(t) = self.wave_t.as_mut() {
            *t += dt;
            let tt = *t;
            if tt > crate::pose::WAVE_LEN {
                self.wave_t = None;
                self.pose.waving = false;
            } else {
                self.pose.waving = true;
                self.pose.draw_wave(&mut self.frame, h5, tt, (META.star_cx - 265.0, META.star_cy + 30.0), cfg);
            }
        }

        // AFK: "Zzz" subindo do lado da estrela
        self.draw_zzz(dt, h5);
    }

    /// Começa (ou recomeça) o aceno de tchau.
    pub fn wave(&mut self) {
        self.wave_t = Some(match self.wave_t {
            // apertou de novo no meio: continua acenando, sem sumir e voltar
            Some(t) if t > 0.35 && t < crate::pose::WAVE_LEN - 0.4 => 0.35,
            _ => 0.0,
        });
    }

    fn draw_zzz(&mut self, dt: f32, head: Transform) {
        const LIFE: f32 = 3.2;
        if self.afk {
            self.z_next -= dt;
            if self.z_next <= 0.0 {
                self.z_next = 1.05;
                let seed = self.rng.next();
                self.zs.push((0.0, seed));
            }
        } else {
            self.z_next = 0.6;
        }
        for z in &mut self.zs {
            z.0 += dt;
        }
        self.zs.retain(|z| z.0 < LIFE);
        let zs = self.zs.clone();
        for (age, seed) in zs {
            let p = age / LIFE;
            let alpha = (p / 0.15).min(1.0) * (1.0 - ((p - 0.6) / 0.4).clamp(0.0, 1.0));
            let sz = 34.0 + p * 44.0;
            let x = META.star_cx + 100.0 + p * 140.0 + (age * 2.2 + seed * 6.0).sin() * 10.0;
            let y = META.star_cy - 80.0 - p * 230.0;
            let rot = ((age * 1.6 + seed * 3.0).sin() * 0.18 - 0.12).to_degrees();
            let ts = head.pre_translate(x, y).pre_rotate(rot);
            let h = sz * 0.5;
            let mut pb = PathBuilder::new();
            pb.move_to(-h, -h);
            pb.line_to(h, -h);
            pb.line_to(-h, h);
            pb.line_to(h, h);
            let Some(path) = pb.finish() else { continue };
            // brilho por baixo + traço
            for (wid, col, a, blend) in [
                (sz * 0.42, [150u8, 110, 255], 0.30, BlendMode::Plus),
                (sz * 0.17, [240, 232, 255], 0.95, BlendMode::SourceOver),
            ] {
                let mut paint = Paint::default();
                paint.set_color_rgba8(col[0], col[1], col[2], (alpha * a * 255.0) as u8);
                paint.anti_alias = true;
                paint.blend_mode = blend;
                let stroke = Stroke { width: wid, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
                self.frame.stroke_path(&path, &paint, &stroke, ts, None);
            }
        }
    }

    fn draw_beams(&mut self, ts: Transform) {
        let a0 = 0.035 * self.talk_amt + self.level * 0.16;
        if a0 < 0.004 {
            return;
        }
        let (cx, cy, n) = (META.star_cx, META.star_cy, 9);
        let t = self.t;
        for i in 0..n {
            let fi = i as f32;
            let a = t * 0.05 + fi * (TAU / n as f32) + (fi * 3.7).sin() * 0.4;
            let len = (850.0 + (fi * 5.1).sin() * 260.0) * (1.0 + self.level * 0.35);
            let wd = 0.035 + (fi * 2.3).sin().abs() * 0.03;
            let alpha = a0 * (0.6 + 0.4 * (t * 0.8 + fi).sin());
            // os três cantos do raio, já em pixels da tela
            let mut p = [
                Point::from_xy(cx, cy),
                Point::from_xy(cx + (a - wd).cos() * len, cy + (a - wd).sin() * len),
                Point::from_xy(cx + (a + wd).cos() * len, cy + (a + wd).sin() * len),
            ];
            ts.map_points(&mut p);
            let [tip, l, r] = p.map(|p| (p.x, p.y));
            blit::beam(&mut self.frame, tip, l, r, LIGHT.map(|v| v as f32 * alpha));
        }
    }

    fn draw_sparks(&mut self, ts: Transform) {
        if self.sparks.is_empty() {
            return;
        }
        let mut paint = Paint { blend_mode: BlendMode::Plus, anti_alias: true, ..Default::default() };
        for p in &self.sparks {
            paint.set_color(rgba(LIGHT[0], LIGHT[1], LIGHT[2], (p.life / p.max) * 0.9));
            if let Some(path) = PathBuilder::from_circle(p.x, p.y, p.r) {
                self.frame.fill_path(&path, &paint, FillRule::Winding, ts, None);
            }
        }
    }

    fn draw_eye(&mut self, ts: Transform) {
        let art = &self.art;
        art.white.draw(&mut self.frame, ts, 1.0, Mode::Over);
        // íris recortada pelo formato do olho (no buffer em resolução real)
        let (c, ir) = (&art.clip, &art.iris);
        let er = art.clip.img.width() as f32 / c.w;
        self.eye_buf.fill(Color::TRANSPARENT);
        let ix = META.iris_x + self.look.0 * 27.0 - ir.w / 2.0 - c.x;
        let iy = META.iris_y + self.look.1 * 6.0 - ir.h / 2.0 - c.y;
        let it = Transform::from_scale(er, er)
            .pre_translate(ix, iy)
            .pre_scale(ir.w / ir.img.width() as f32, ir.h / ir.img.height() as f32);
        self.eye_buf.draw_pixmap(0, 0, ir.img.base().as_ref(), &PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() }, it, None);
        {
            let m = c.img.base().data();
            let d = self.eye_buf.data_mut();
            for i in (0..d.len()).step_by(4) {
                let a = m[i + 3] as u32;
                if a == 255 {
                    continue;
                }
                for k in 0..4 {
                    d[i + k] = ((d[i + k] as u32 * a + 127) / 255) as u8;
                }
            }
        }
        let eye = Image::new(self.eye_buf.clone());
        draw_image(&mut self.frame, &eye, c.x, c.y, c.w, c.h, ts, 1.0, Mode::Over);
        art.rim.draw(&mut self.frame, ts, 1.0, Mode::Over);
        if self.lid_amt > 0.02 {
            // a pálpebra desce de cima: a imagem da pálpebra fechada vai "esticando" para baixo
            let l = &art.lid;
            let a = self.lid_amt.min(1.0);
            if a > 0.97 {
                l.draw(&mut self.frame, ts, 1.0, Mode::Over);
            } else {
                // pálpebra descendo: mostra só a parte de baixo da imagem (com a borda dos cílios),
                // presa no topo do olho, como uma cortina descendo
                let src = &l.img.mips[0];
                let (sw, sh) = (src.width(), src.height());
                let rows = ((sh as f32 * a).round() as u32).clamp(1, sh);
                if let Some(mut part) = Pixmap::new(sw, rows) {
                    let off = ((sh - rows) * sw * 4) as usize;
                    part.data_mut().copy_from_slice(&src.data()[off..]);
                    let img = Image::new(part);
                    draw_image(&mut self.frame, &img, l.x, l.y, l.w, l.h * (rows as f32 / sh as f32), ts, 1.0, Mode::Over);
                }
            }
        }
    }

    // ------------------------------------------------------------ fundos
    fn fill(&mut self, c: Color) {
        self.frame.fill(c);
    }

    fn fill_shader(&mut self, sh: Shader, blend: BlendMode) {
        let r = Rect::from_xywh(0.0, 0.0, self.w as f32, self.h as f32).unwrap();
        self.fill_shader_rect(sh, blend, r);
    }

    /// Preenche só a área onde o gradiente aparece (bem mais barato que a tela toda).
    fn fill_shader_circle(&mut self, sh: Shader, blend: BlendMode, cx: f32, cy: f32, r: f32) {
        let (w, h) = (self.w as f32, self.h as f32);
        let x0 = (cx - r).max(0.0).floor();
        let y0 = (cy - r).max(0.0).floor();
        let x1 = (cx + r).min(w).ceil();
        let y1 = (cy + r).min(h).ceil();
        if let Some(rect) = Rect::from_ltrb(x0, y0, x1, y1) {
            self.fill_shader_rect(sh, blend, rect);
        }
    }

    fn fill_shader_rect(&mut self, sh: Shader, blend: BlendMode, r: Rect) {
        let paint = Paint { shader: sh, blend_mode: blend, anti_alias: false, ..Default::default() };
        self.frame.fill_rect(r, &paint, Transform::identity(), None);
    }

    fn vignette(&mut self) {
        let (w, h) = (self.w as f32, self.h as f32);
        let r1 = w.max(h) * 0.8;
        let r0 = w.min(h) * 0.25;
        if let Some(sh) = radial(w / 2.0, h * 0.48, r1, &[(r0 / r1, rgba(8, 3, 15, 0.0)), (1.0, rgba(8, 3, 15, 0.55))]) {
            self.fill_shader(sh, BlendMode::SourceOver);
        }
    }

    fn draw_background(&mut self, cfg: &Config, cx: f32, cy: f32, dt: f32) {
        match cfg.fundo.as_str() {
            "verde" => self.fill(Color::from_rgba8(0, 255, 0, 255)),
            "azul" => self.fill(Color::from_rgba8(0, 0, 255, 255)),
            "magenta" => self.fill(Color::from_rgba8(255, 0, 255, 255)),
            "escuro" => self.fill(Color::from_rgba8(0x16, 0x13, 0x0f, 255)),
            "roxo" => self.fill(Color::from_rgba8(0x24, 0x11, 0x3f, 255)),
            "cor" => {
                let c = cfg.custom_rgb();
                self.fill(Color::from_rgba8(c[0], c[1], c[2], 255))
            }
            f if f.starts_with("img:") => {
                if !self.bg_image(&f[4..], cfg) {
                    self.bg_galaxy(cx, cy);
                }
            }
            "hiperespaco" => self.bg_warp(cx, cy, dt),
            "nebulosa" => self.bg_nebula(),
            "ceu" => {
                let (w, h) = (self.w, self.h);
                let sky = self.sky.get_or_insert_with(|| crate::ceu::Sky::new(w, h));
                sky.draw(&mut self.frame, dt, self.bg_level);
            }
            f if crate::estetica::is_estetica(f) => {
                let (w, h) = (self.w, self.h);
                if self.est.as_ref().map(|e| e.0 != f).unwrap_or(true) {
                    self.est = crate::estetica::Estetica::new(f, w, h).map(|e| (f.to_string(), e));
                }
                if let Some((_, e)) = self.est.as_mut() {
                    e.draw(&mut self.frame, dt, self.bg_level);
                }
            }
            _ => self.bg_galaxy(cx, cy),
        }
    }

    /// Fundo de imagem; devolve false se não conseguiu carregar.
    fn bg_image(&mut self, name: &str, cfg: &Config) -> bool {
        let key = name.to_lowercase();
        if self.img.as_ref().map(|i| i.key != key).unwrap_or(true) {
            if self.img_error.as_ref().map(|e| e.starts_with(&format!("{key}:"))).unwrap_or(false) {
                return false; // já falhou com este nome; não tenta a cada quadro
            }
            let Some((_, path)) = self.images.iter().find(|(n, _)| n.to_lowercase() == key).cloned() else {
                self.img_error = Some(format!("{key}: imagem não encontrada na pasta fundos"));
                return false;
            };
            match crate::imgbg::ImageBg::load(&key, &path, self.w, self.h, cfg.imagem_escurecer) {
                Ok(i) => {
                    self.img = Some(i);
                    self.img_error = None;
                }
                Err(e) => {
                    self.img_error = Some(format!("{key}: {e}"));
                    return false;
                }
            }
        }
        let t = self.t;
        let lvl = self.bg_level;
        let Some(img) = self.img.as_mut() else { return false };
        img.set_darken(cfg.imagem_escurecer);
        img.draw(&mut self.frame, t, cfg.imagem_movimento);
        if cfg.imagem_granulado {
            img.grain(&mut self.frame, 1.0);
        }
        if lvl > 0.003 {
            // a voz "acende" o ambiente de leve, como luz fluorescente
            let a = (lvl * 0.22).min(0.2);
            let add = [(255.0 * a) as u8, (240.0 * a) as u8, (215.0 * a) as u8];
            crate::imgbg::ImageBg::brighten(&mut self.frame, add);
        }
        true
    }

    /// Esquece imagens que falharam (para tentar de novo após mudar a pasta).
    pub fn retry_images(&mut self) {
        self.img_error = None;
    }

    fn bg_galaxy(&mut self, cx: f32, cy: f32) {
        let (w, h, t) = (self.w as f32, self.h as f32, self.t);
        self.fill(Color::from_rgba8(7, 3, 13, 255));
        for s in &self.stars {
            let a = 0.25 + 0.4 * (t * s.sp + s.ph).sin().powi(2);
            add_rect(&mut self.frame, s.x * w, s.y * h, s.r * 0.8, [220.0, 210.0, 255.0], a, false);
        }
        let r = w.min(h) * 0.75;
        let rot_a = t * (0.05 + self.bg_level * 0.25);
        let tilt = 1.12 + self.cam_yaw * 0.05;
        if let Some(sh) = radial(cx, cy, r * 0.35, &[(0.0, rgba(255, 225, 245, 0.7)), (1.0, rgba(160, 100, 230, 0.0))]) {
            self.fill_shader_circle(sh, BlendMode::SourceOver, cx, cy, r * 0.35);
        }
        let (ct, st) = (tilt.cos(), tilt.sin());
        let unit = w.min(h) / 900.0;
        for p in &self.gal {
            let a = p.th + rot_a * (1.5 - p.r);
            let (x, z0, y0) = (a.cos() * p.r, a.sin() * p.r, p.y);
            let y = y0 * ct - z0 * st;
            let z = y0 * st + z0 * ct;
            let k = 3.0 / (3.0 + z);
            let sz = if z < 0.0 { 3.2 } else { 2.2 } * k * unit;
            add_rect(&mut self.frame, cx + x * r * k, cy + y * r * k, sz, p.c, 0.75, true);
        }
    }

    fn bg_warp(&mut self, cx: f32, cy: f32, dt: f32) {
        let (w, h) = (self.w as f32, self.h as f32);
        // o brilho de fundo só muda quando a cabeça anda alguns pixels: fica em cache
        let key = ((cx / 3.0).round() as i32, (cy / 3.0).round() as i32);
        if self.warp_key != Some(key) {
            self.fill(Color::from_rgba8(0x0b, 0x05, 0x14, 255));
            if let Some(sh) = radial(cx, cy, w.max(h) * 0.7, &[(0.0, rgba(90, 45, 150, 0.55)), (1.0, rgba(11, 5, 20, 0.0))]) {
                self.fill_shader(sh, BlendMode::SourceOver);
            }
            self.warp_cache = Some(self.frame.clone());
            self.warp_key = Some(key);
        } else if let Some(c) = &self.warp_cache {
            self.frame.data_mut().copy_from_slice(c.data());
        }
        let speed = 0.12 + self.bg_level * 0.9;
        let f = w.max(h) * 0.5 * 0.35;
        let lvl = self.bg_level;
        let mut paint = Paint { anti_alias: true, ..Default::default() };
        let mut stroke = Stroke { line_cap: LineCap::Round, ..Default::default() };
        for i in 0..self.warp.len() {
            let z0 = self.warp[i].z;
            self.warp[i].z -= dt * speed;
            if self.warp[i].z <= 0.02 {
                let (nx, ny) = (self.rng.next() * 2.0 - 1.0, self.rng.next() * 2.0 - 1.0);
                self.warp[i] = Warp { x: nx, y: ny, z: 1.0 };
                continue;
            }
            let s = &self.warp[i];
            let (x1, y1) = (cx + s.x / s.z * f, cy + s.y / s.z * f);
            let zz = (z0 + 0.02 + lvl * 0.05).min(1.0);
            let (x0, y0) = (cx + s.x / zz * f, cy + s.y / zz * f);
            let a = ((1.0 - s.z) * 1.4).min(1.0);
            paint.set_color(rgba(200, 170, 255, a));
            stroke.width = (1.0 - s.z) * 3.0 + 0.4;
            let mut pb = PathBuilder::new();
            pb.move_to(x0, y0);
            pb.line_to(x1 + 0.01, y1);
            if let Some(path) = pb.finish() {
                self.frame.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
            }
        }
    }

    fn bg_nebula(&mut self) {
        self.nebula_tick = self.nebula_tick.wrapping_add(1);
        if self.nebula_cache.is_none() || self.nebula_tick % 30 == 0 {
            self.nebula_base();
            self.nebula_cache = Some(self.frame.clone());
        } else if let Some(c) = &self.nebula_cache {
            self.frame.data_mut().copy_from_slice(c.data());
        }
        let (w, h, t) = (self.w as f32, self.h as f32, self.t);
        for s in &self.stars {
            let a = 0.3 + 0.7 * (0.5 + 0.5 * (t * s.sp + s.ph).sin());
            // pontinho redondo aproximado por um quadrado com a mesma área
            let d = s.r * 0.9 * 1.77;
            add_rect(&mut self.frame, s.x * w - d / 2.0, s.y * h - d / 2.0, d, [240.0, 225.0, 255.0], a, false);
        }
    }

    fn nebula_base(&mut self) {
        let (w, h, t) = (self.w as f32, self.h as f32, self.t);
        let d = w.max(h);
        self.fill(Color::from_rgba8(0x0e, 0x06, 0x19, 255));
        let blobs: [(f32, f32, f32, [u8; 3]); 4] = [
            (0.25, 0.3, 0.45, [150, 70, 220]),
            (0.75, 0.6, 0.5, [90, 50, 190]),
            (0.55, 0.2, 0.3, [210, 120, 240]),
            (0.2, 0.8, 0.35, [120, 60, 200]),
        ];
        for (bx, by, br, c) in blobs {
            let x = (bx + (t * 0.05 + bx * 9.0).sin() * 0.03) * w;
            let y = (by + (t * 0.04 + by * 7.0).cos() * 0.03) * h;
            if let Some(sh) = radial(x, y, br * d, &[(0.0, rgba(c[0], c[1], c[2], 0.35)), (1.0, rgba(c[0], c[1], c[2], 0.0))]) {
                self.fill_shader_circle(sh, BlendMode::Plus, x, y, br * d);
            }
        }
        self.vignette();
    }
}

#[cfg(test)]
mod perfil {
    use super::*;
    use std::time::Instant;

    /// Tempo de cada camada do personagem (cargo test --release camadas -- --ignored --nocapture).
    #[test]
    #[ignore = "medição de tempo, não é um teste"]
    fn camadas_do_personagem() {
        for (w, h) in [(1920u32, 1080u32), (1080, 1920)] {
            println!("== {w}x{h}");
            let cfg = Config::default();
            let mut r = Renderer::new(w, h, &cfg);
            r.level = 0.6;
            r.talk_amt = 1.0;
            let sc = h as f32 / META.h * 0.95 * 1.4;
            let ts = Transform::from_row(sc, 0.01, -0.01, sc, w as f32 / 2.0 - META.star_cx * sc, h as f32 * 0.4 - META.star_cy * sc);
            let mut medir = |nome: &str, f: &mut dyn FnMut(&mut Renderer)| {
                let t0 = Instant::now();
                for _ in 0..30 {
                    f(&mut r);
                }
                println!("{nome:10} {:6.2} ms", t0.elapsed().as_secs_f64() * 1000.0 / 30.0);
            };
            medir("brilho", &mut |r| r.art.glow.draw(&mut r.frame, ts, 0.3, Mode::Add));
            medir("raios", &mut |r| r.draw_beams(ts));
            medir("estrela", &mut |r| r.art.star.draw(&mut r.frame, ts, 1.0, Mode::Over));
            medir("manto", &mut |r| r.art.cloak.draw(&mut r.frame, ts, 1.0, Mode::Over));
            medir("contorno", &mut |r| r.art.cloak_rim.draw(&mut r.frame, ts, 0.9, Mode::Add));
            medir("olho", &mut |r| r.draw_eye(ts));
            medir("fundo liso", &mut |r| r.fill(Color::BLACK));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pose::Pad;

    /// Combinações extremas e aleatórias de tudo que o menu deixa mexer: nada pode derrubar o app.
    #[test]
    fn nenhuma_combinacao_quebra() {
        let mut fundos: Vec<String> = ["galaxia", "ceu", "hiperespaco", "nebulosa", "roxo", "verde", "cor", "img:nao existe"].map(String::from).to_vec();
        fundos.extend(crate::estetica::LIST.iter().map(|f| f.0.to_string()));
        let mut rng = Rng::new(11);
        for (n, fundo) in fundos.iter().enumerate() {
            let (w, h) = [(320, 240), (426, 240), (240, 426), (322, 1080), (1920, 240)][n % 5];
            for pose in [["nenhuma", "controle"], ["teclado", "auto"]][n / 5 % 2] {
                let mut cfg = Config { fundo: fundo.clone(), pose: pose.into(), ..Default::default() };
                let mut r = Renderer::new(w, h, &cfg);
                for i in 0..8 {
                    if i % 2 == 0 {
                        cfg.reacao = ["padrao", "pulsar", "tremer", "quicar", "girar", "flutuar", "olhar"][(rng.next() * 6.99) as usize].into();
                        cfg.zoom = rng.range(0.5, 4.0);
                        cfg.foco = rng.next();
                        (cfg.mover_x, cfg.mover_y) = (rng.range(-0.6, 0.6), rng.range(-0.6, 0.6));
                        cfg.tamanho = rng.range(0.2, 2.0);
                        cfg.intensidade = rng.range(0.2, 2.0);
                        for p in [&mut cfg.controle, &mut cfg.teclado] {
                            p.tamanho = rng.range(0.3, 2.5);
                            p.inclinacao = rng.range(0.0, 90.0);
                            p.giro = rng.range(-180.0, 180.0);
                        }
                        r.afk = rng.next() < 0.3;
                        r.wave();
                    }
                    r.input.keys = vec![(rng.next() * 90.0) as u16, 0xE048];
                    r.input.pad = Pad { connected: true, buttons: (rng.next() * 65535.0) as u16, lx: rng.range(-1.0, 1.0), rt: rng.next(), ..Default::default() };
                    r.input.mouse_dx = rng.range(-900.0, 900.0);
                    r.render(rng.range(0.0, 2.0), rng.next() * 0.3, false, &cfg);
                }
                assert!(r.frame.data().chunks_exact(4).all(|p| p[3] >= 250), "{fundo}/{pose}: quadro transparente");
            }
        }
    }

    /// Ampliar o personagem não pode fazer o acessório sumir.
    #[test]
    fn acessorio_nao_some_com_zoom() {
        for pose in ["controle", "teclado"] {
            for zoom in [1.0, 2.5, 4.0] {
                let mut cfg = Config { fundo: "roxo".into(), zoom, foco: 0.0, mover_y: if zoom > 2.0 { -0.5 } else { 0.0 }, ..Default::default() };
                (cfg.controle.tamanho, cfg.teclado.tamanho) = (1.5, 1.5);
                let mut quadro = |pose: &str| {
                    cfg.pose = pose.into();
                    let mut r = Renderer::new(1080, 1920, &cfg);
                    r.input.pad.connected = true;
                    for _ in 0..4 {
                        r.render(1.0 / 30.0, 0.0, false, &cfg);
                    }
                    r.frame
                };
                let (a, b) = (quadro(pose), quadro("nenhuma"));
                let dif = a.data().chunks(4).zip(b.data().chunks(4)).filter(|(x, y)| x != y).count();
                assert!(dif > 20_000, "{pose} com zoom {zoom}: só {dif} pixels");
            }
        }
    }
}
