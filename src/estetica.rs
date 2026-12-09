//! Fundos de estética da internet: Frutiger Aero, dreamcore, weirdcore e webcore (5 de cada).
//! O fundo é calculado pixel a pixel numa imagem pequena (barato) e depois ampliado para a
//! câmera; bolhas, olhos, janelas e outros objetos são desenhados por cima dessa imagem.
use std::f32::consts::{PI, TAU};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};

/// Ordem interna dos fundos (o número de cada um é a posição aqui).
const IDS: [&str; 20] = [
    "aero_bolhas", "aero_aquario", "aero_aurora", "dream_nuvens", "dream_campo", "dream_portas",
    "weird_olhos", "weird_xadrez", "weird_tv", "web_desktop", "web_estrelas", "web_vapor",
    "aero_gotas", "aero_ondas", "dream_piscina", "dream_arcoiris", "weird_corredor", "weird_espiral",
    "web_coracoes", "web_erro",
];

/// (código, nome no menu), agrupados por estilo
pub const LIST: [(&str, &str); 20] = [
    ("aero_bolhas", "Frutiger Aero: bolhas"),
    ("aero_aquario", "Frutiger Aero: aquário"),
    ("aero_aurora", "Frutiger Aero: aurora"),
    ("aero_gotas", "Frutiger Aero: gotas no vidro"),
    ("aero_ondas", "Frutiger Aero: ondas de luz"),
    ("dream_nuvens", "Dreamcore: nuvens pastel"),
    ("dream_campo", "Dreamcore: campo de flores"),
    ("dream_portas", "Dreamcore: portas no céu"),
    ("dream_piscina", "Dreamcore: piscina vazia"),
    ("dream_arcoiris", "Dreamcore: arco-íris e balões"),
    ("weird_olhos", "Weirdcore: olhos"),
    ("weird_xadrez", "Weirdcore: xadrez sem fim"),
    ("weird_tv", "Weirdcore: TV fora do ar"),
    ("weird_corredor", "Weirdcore: corredor amarelo"),
    ("weird_espiral", "Weirdcore: espiral"),
    ("web_desktop", "Webcore: desktop antigo"),
    ("web_estrelas", "Webcore: página de estrelas"),
    ("web_vapor", "Webcore: vaporwave"),
    ("web_coracoes", "Webcore: corações pixelados"),
    ("web_erro", "Webcore: cascata de erros"),
];

/// Fundos de webcore (imagem interna menor e ampliação pixelada).
fn is_web(kind: usize) -> bool {
    matches!(kind, 9 | 10 | 11 | 18 | 19)
}

pub fn is_estetica(id: &str) -> bool {
    IDS.contains(&id)
}

fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ s.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

fn vnoise(x: f32, y: f32, s: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - xi as f32, y - yi as f32);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = hash(xi, yi, s);
    let b = hash(xi + 1, yi, s);
    let c = hash(xi, yi + 1, s);
    let d = hash(xi + 1, yi + 1, s);
    a + (b - a) * ux + (c - a) * uy + (a - b - c + d) * ux * uy
}

fn fbm(x: f32, y: f32, s: u32) -> f32 {
    vnoise(x, y, s) * 0.55 + vnoise(x * 2.1, y * 2.1, s + 1) * 0.3 + vnoise(x * 4.3, y * 4.3, s + 2) * 0.15
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn rgb(r: u8, g: u8, b: u8) -> [f32; 3] {
    [r as f32, g as f32, b as f32]
}

/// Cor do arco-íris (h de 0 a 1).
fn hue(h: f32) -> [f32; 3] {
    let f = |n: f32| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        255.0 * (1.0 - (k.min(4.0 - k).clamp(0.0, 1.0)))
    };
    [f(5.0), f(3.0), f(1.0)]
}

fn col(c: [f32; 3], a: f32) -> Color {
    Color::from_rgba8(c[0].clamp(0.0, 255.0) as u8, c[1].clamp(0.0, 255.0) as u8, c[2].clamp(0.0, 255.0) as u8, (a.clamp(0.0, 1.0) * 255.0) as u8)
}

/// Amplia `src` para o tamanho de `dst` (bilinear em ponto fixo, ou pixelado).
fn upscale(src: &Pixmap, dst: &mut Pixmap, nearest: bool) {
    let (sw, sh) = (src.width() as usize, src.height() as usize);
    let (dw, dh) = (dst.width() as usize, dst.height() as usize);
    let s = src.data();
    // para cada coluna: pixel da esquerda e peso (0..256)
    let cols: Vec<(usize, u32)> = (0..dw)
        .map(|x| {
            let fx = ((x as f32 + 0.5) * sw as f32 / dw as f32 - 0.5).clamp(0.0, (sw - 1) as f32);
            let x0 = (fx.floor() as usize).min(sw - 2);
            let wgt = if nearest { if fx - x0 as f32 >= 0.5 { 256 } else { 0 } } else { ((fx - x0 as f32) * 256.0) as u32 };
            (x0, wgt)
        })
        .collect();
    let mut row = vec![0u32; sw * 3];
    let d = dst.data_mut();
    for y in 0..dh {
        let fy = ((y as f32 + 0.5) * sh as f32 / dh as f32 - 0.5).clamp(0.0, (sh - 1) as f32);
        let y0 = (fy.floor() as usize).min(sh - 2);
        let wy = if nearest { if fy - y0 as f32 >= 0.5 { 256 } else { 0 } } else { ((fy - y0 as f32) * 256.0) as u32 };
        // mistura as duas linhas da imagem pequena uma vez por linha
        for x in 0..sw {
            let a = (y0 * sw + x) * 4;
            let b = a + sw * 4;
            for c in 0..3 {
                row[x * 3 + c] = s[a + c] as u32 * (256 - wy) + s[b + c] as u32 * wy;
            }
        }
        let o = y * dw * 4;
        for (x, &(x0, wx)) in cols.iter().enumerate() {
            let i = o + x * 4;
            for c in 0..3 {
                let v = row[x0 * 3 + c] * (256 - wx) + row[(x0 + 1) * 3 + c] * wx;
                d[i + c] = (v >> 16) as u8;
            }
            d[i + 3] = 255;
        }
    }
}

pub struct Estetica {
    kind: usize,
    small: Pixmap,
    /// pontos fixos (posição, tamanho, fase) usados pelos objetos de cada estilo
    seeds: Vec<[f32; 4]>,
    t: f32,
    frame_no: u32,
}

impl Estetica {
    pub fn new(id: &str, w: u32, h: u32) -> Option<Estetica> {
        let kind = IDS.iter().position(|k| *k == id)?;
        // imagem interna pequena: ~480 px no lado maior (webcore fica ainda mais "pixelado")
        let base = if is_web(kind) { 320.0 } else { 400.0 };
        let k = (w.max(h) as f32 / base).max(1.0);
        let (sw, sh) = (((w as f32 / k).round() as u32).max(16), ((h as f32 / k).round() as u32).max(16));
        let seeds = (0..40).map(|i| [hash(i, 1, 7), hash(i, 2, 7), hash(i, 3, 7), hash(i, 4, 7)]).collect();
        Some(Estetica { kind, small: Pixmap::new(sw, sh)?, seeds, t: 0.0, frame_no: 0 })
    }

    pub fn draw(&mut self, frame: &mut Pixmap, dt: f32, level: f32) {
        self.t += dt;
        self.frame_no = self.frame_no.wrapping_add(1);
        self.shade(level);
        self.objects(level);
        let nearest = self.kind == 8 || is_web(self.kind); // webcore e TV ficam pixelados de propósito
        upscale(&self.small, frame, nearest);
    }

    /// Fundo pixel a pixel.
    fn shade(&mut self, level: f32) {
        let (w, h) = (self.small.width() as usize, self.small.height() as usize);
        let aspect = w as f32 / h as f32;
        let t = self.t;
        let kind = self.kind;
        let fno = self.frame_no;
        let d = self.small.data_mut();
        for y in 0..h {
            let v = y as f32 / (h - 1) as f32;
            for x in 0..w {
                let u = x as f32 / (w - 1) as f32;
                let ua = u * aspect;
                let c = match kind {
                    // ---- Frutiger Aero
                    0 => {
                        let mut c = mix(rgb(30, 120, 225), rgb(175, 228, 255), smooth(0.0, 0.75, v));
                        let sun = (-(((u - 0.82) * aspect).powi(2) + (v - 0.12).powi(2)) * 14.0).exp();
                        c = mix(c, rgb(255, 255, 240), sun * 0.8);
                        let cl = smooth(0.55, 0.75, fbm(ua * 2.5 + t * 0.015, v * 5.0, 3)) * (1.0 - smooth(0.4, 0.65, v));
                        c = mix(c, rgb(255, 255, 255), cl * 0.85);
                        let hill = 0.76 + 0.05 * (u * 3.2 + 0.6).sin() + 0.02 * (u * 7.0).sin();
                        if v > hill {
                            let g = (v - hill) / (1.0 - hill);
                            let mut gc = mix(rgb(120, 215, 70), rgb(25, 120, 35), g);
                            gc = mix(gc, rgb(225, 255, 190), (1.0 - smooth(0.0, 0.12, g)) * 0.6);
                            c = gc;
                        }
                        c
                    }
                    1 => {
                        let mut c = mix(rgb(140, 240, 245), rgb(0, 60, 125), smooth(0.0, 1.0, v));
                        let ray = (((u * 7.0 + v * 2.5) + (t * 0.25).sin() * 0.6).sin().max(0.0)).powi(6) * (1.0 - v);
                        c = mix(c, rgb(235, 255, 255), ray * 0.35);
                        let ca = (vnoise(ua * 9.0 + t * 0.4, v * 9.0 - t * 0.3, 5) - 0.5).abs();
                        c = mix(c, rgb(240, 255, 255), smooth(0.06, 0.0, ca) * (1.0 - smooth(0.0, 0.45, v)) * 0.5);
                        let sand = 0.9 + 0.02 * (u * 5.0).sin();
                        if v > sand {
                            c = mix(rgb(230, 215, 160), rgb(190, 170, 120), (v - sand) * 8.0);
                        }
                        c
                    }
                    2 => {
                        let mut c = mix(rgb(0, 140, 170), rgb(160, 225, 90), smooth(0.0, 1.0, u * 0.6 + v * 0.6));
                        for k in 0..3 {
                            let kf = k as f32;
                            let yc = 0.3 + 0.22 * kf + 0.07 * (u * 3.5 + t * 0.35 + kf * 2.0).sin();
                            let band = (-((v - yc) / 0.035).powi(2)).exp();
                            c = mix(c, rgb(255, 255, 255), band * 0.45);
                        }
                        c = mix(c, rgb(255, 255, 255), (1.0 - v) * 0.15 + level * 0.1);
                        c
                    }
                    // ---- dreamcore
                    3 => {
                        let mut c = mix(rgb(255, 190, 222), rgb(205, 190, 255), smooth(0.0, 0.6, v));
                        c = mix(c, rgb(255, 220, 200), smooth(0.6, 1.0, v));
                        let n = fbm(ua * 2.0 + t * 0.01, v * 3.0, 11);
                        c = mix(c, rgb(255, 250, 255), smooth(0.5, 0.68, n) * 0.95);
                        c
                    }
                    4 => {
                        let mut c = mix(rgb(170, 210, 255), rgb(255, 205, 230), smooth(0.0, 0.62, v));
                        let n = fbm(ua * 2.5 + t * 0.008, v * 4.0, 21);
                        c = mix(c, rgb(255, 255, 255), smooth(0.58, 0.72, n) * (1.0 - smooth(0.3, 0.6, v)));
                        let field = 0.62 + 0.03 * (u * 4.0).sin();
                        if v > field {
                            let g = (v - field) / (1.0 - field);
                            c = mix(rgb(185, 235, 170), rgb(120, 190, 120), g);
                            c = mix(c, rgb(210, 245, 190), vnoise(ua * 30.0, v * 40.0, 4) * 0.3);
                        }
                        c
                    }
                    5 => {
                        let mut c = mix(rgb(215, 200, 255), rgb(255, 235, 250), smooth(0.0, 1.0, v));
                        let n = fbm(ua * 1.6 - t * 0.008, v * 2.5, 31);
                        c = mix(c, rgb(255, 255, 255), smooth(0.52, 0.7, n) * 0.9);
                        c
                    }
                    // ---- weirdcore
                    6 => {
                        let mut c = mix(rgb(120, 125, 105), rgb(60, 62, 55), v);
                        c = mix(c, rgb(170, 175, 150), fbm(ua * 3.0, v * 3.0 + t * 0.02, 41) * 0.35);
                        let g = hash(x as i32, y as i32, fno / 2) - 0.5;
                        [c[0] + g * 18.0, c[1] + g * 18.0, c[2] + g * 18.0]
                    }
                    7 => {
                        let hz = 0.42;
                        let mut c;
                        if v < hz {
                            c = mix(rgb(245, 240, 200), rgb(255, 252, 235), v / hz);
                        } else {
                            let z = 1.0 / (v - hz + 0.001);
                            let px = (u - 0.5) * z * 0.5;
                            let pz = z * 0.5 + t * 0.6;
                            let even = ((px.floor() + pz.floor()) as i32) & 1 == 0;
                            c = if even { rgb(30, 30, 30) } else { rgb(235, 235, 225) };
                            c = mix(c, rgb(250, 248, 225), smooth(0.25, 0.0, v - hz));
                        }
                        let vig = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt();
                        c = mix(c, rgb(0, 0, 0), smooth(0.35, 0.8, vig) * 0.7);
                        c
                    }
                    8 => {
                        let n = hash(x as i32, y as i32, fno);
                        let bar = smooth(0.08, 0.0, ((v - (t * 0.18).fract()) * 1.0).abs());
                        let line = if y % 2 == 0 { 0.82 } else { 1.0 };
                        let g = (n * 200.0 + 30.0 + bar * 70.0) * line;
                        [g * 1.02, g * 0.92, g * 1.0]
                    }
                    // ---- webcore
                    9 => {
                        let grid = if x % 8 == 0 && y % 8 == 0 { 25.0 } else { 0.0 };
                        [0.0 + grid, 128.0 + grid, 128.0 + grid]
                    }
                    10 => {
                        let mut c = mix(rgb(0, 0, 25), rgb(15, 0, 50), v);
                        let (cx, cy) = (x as i32 / 6, y as i32 / 6);
                        let r = hash(cx, cy, 3);
                        if r > 0.93 && x % 6 == 3 && y % 6 == 3 {
                            let tw = 0.5 + 0.5 * (t * 3.0 + r * 40.0).sin();
                            c = mix(c, rgb(255, 255, 255), tw);
                        }
                        if v > 0.88 {
                            c = hue((u * 2.0 - t * 0.3).rem_euclid(1.0));
                        } else if v > 0.86 {
                            let stripe = ((x as f32 + t * 30.0) as i32 / 6) & 1 == 0;
                            c = if stripe { rgb(255, 220, 0) } else { rgb(20, 20, 20) };
                        }
                        c
                    }
                    11 => {
                        let hz = 0.6;
                        let mut c;
                        if v < hz {
                            c = mix(rgb(40, 10, 80), rgb(255, 110, 180), smooth(0.0, hz, v));
                            let (dx, dy) = ((u - 0.5) * aspect, v - 0.42);
                            let r = (dx * dx + dy * dy).sqrt();
                            if r < 0.2 {
                                let stripe = v > 0.42 && ((v - 0.42) * 60.0).fract() < 0.35 + (v - 0.42) * 2.0;
                                if !stripe {
                                    c = mix(rgb(255, 230, 90), rgb(255, 60, 140), smooth(0.25, 0.6, v));
                                }
                            }
                        } else {
                            let z = 1.0 / (v - hz + 0.001);
                            let px = (u - 0.5) * z;
                            let pz = z + t * 1.5;
                            let fx = (px * 1.2).rem_euclid(1.0);
                            let fz = (pz * 0.6).rem_euclid(1.0);
                            let (lx, lz) = (fx.min(1.0 - fx), fz.min(1.0 - fz));
                            let line = smooth(0.06, 0.0, lx.min(lz) / z.sqrt());
                            c = mix(rgb(25, 0, 45), rgb(255, 60, 220), line);
                        }
                        c
                    }
                    // ---- novos: Frutiger Aero
                    12 => {
                        let mut c = mix(rgb(150, 230, 120), rgb(20, 150, 160), smooth(0.0, 1.0, v * 0.7 + u * 0.4));
                        let streak = (-(((u - v * 0.6 - 0.2) * 6.0).powi(2))).exp();
                        c = mix(c, rgb(255, 255, 255), streak * 0.3);
                        c = mix(c, rgb(255, 255, 255), (1.0 - smooth(0.0, 0.35, v)) * 0.25);
                        c
                    }
                    13 => {
                        let mut c = mix(rgb(0, 40, 120), rgb(40, 170, 230), smooth(0.0, 1.0, v));
                        for k in 0..4 {
                            let kf = k as f32;
                            let yc = 0.45 + 0.1 * kf + 0.12 * (u * (2.0 + kf * 0.6) + t * (0.3 + kf * 0.07) + kf).sin();
                            let d = v - yc;
                            let band = (-(d / (0.05 + 0.02 * kf)).powi(2)).exp();
                            let edge = (-(d / 0.006).powi(2)).exp();
                            c = mix(c, mix(rgb(120, 230, 255), rgb(170, 255, 160), kf / 3.0), band * 0.35);
                            c = mix(c, rgb(255, 255, 255), edge * 0.7);
                        }
                        c = mix(c, rgb(255, 255, 255), level * 0.08);
                        c
                    }
                    // ---- novos: dreamcore
                    14 => {
                        let wl = 0.5;
                        if v < wl {
                            // parede de azulejos
                            let (tx, ty) = ((ua * 14.0).rem_euclid(1.0), (v * 14.0 / aspect * aspect).rem_euclid(1.0));
                            let grout = tx < 0.06 || ty < 0.06;
                            let mut c = if grout { rgb(170, 200, 210) } else { rgb(225, 245, 250) };
                            c = mix(c, rgb(255, 255, 255), (1.0 - v / wl) * 0.3);
                            c
                        } else {
                            // água com azulejos no fundo e reflexos de luz
                            let z = 1.0 / (v - wl + 0.05);
                            let px = (u - 0.5) * z * 2.0;
                            let pz = z * 1.5;
                            let (tx, tz) = (px.rem_euclid(1.0), pz.rem_euclid(1.0));
                            let grout = tx < 0.07 || tz < 0.07;
                            let mut c = if grout { rgb(60, 170, 200) } else { rgb(110, 215, 235) };
                            let ca = (vnoise(px * 2.0 + t * 0.5, pz * 2.0 - t * 0.4, 9) - 0.5).abs();
                            c = mix(c, rgb(235, 255, 255), smooth(0.05, 0.0, ca) * 0.7);
                            c = mix(c, rgb(200, 245, 255), smooth(0.08, 0.0, v - wl) * 0.8);
                            c
                        }
                    }
                    15 => {
                        let mut c = mix(rgb(170, 215, 255), rgb(255, 220, 235), smooth(0.0, 1.0, v));
                        let (dx, dy) = ((u - 0.5) * aspect, v - 1.05);
                        let r = (dx * dx + dy * dy).sqrt();
                        let band = smooth(0.62, 0.66, r) * (1.0 - smooth(0.86, 0.9, r));
                        if band > 0.0 {
                            let hcol = hue(((0.88 - r) / 0.24 * 0.75).clamp(0.0, 0.8));
                            c = mix(c, mix(hcol, rgb(255, 255, 255), 0.45), band * 0.8);
                        }
                        let n = fbm(ua * 2.0 + t * 0.012, v * 3.0, 51);
                        c = mix(c, rgb(255, 255, 255), smooth(0.56, 0.7, n) * 0.95);
                        c
                    }
                    // ---- novos: weirdcore
                    16 => {
                        let (dx, dy) = (u - 0.5, v - 0.5);
                        let flick = if hash(fno as i32 / 3, 0, 77) > 0.96 { 0.55 } else { 1.0 };
                        let mut c;
                        let z;
                        if dy.abs() > dx.abs() * 0.75 {
                            z = 0.35 / dy.abs().max(0.001);
                            let px = dx * z * 2.0;
                            if dy < 0.0 {
                                // teto com luminárias
                                let (lx, lz) = ((px * 0.8 + 0.5).rem_euclid(1.0), (z * 0.5).rem_euclid(1.0));
                                let lamp = lx > 0.3 && lx < 0.7 && lz > 0.2 && lz < 0.6;
                                c = if lamp { rgb(255, 255, 235) } else { rgb(225, 215, 160) };
                                if !lamp && ((px * 0.8).rem_euclid(1.0) < 0.04 || (z * 0.5).rem_euclid(1.0) < 0.04) {
                                    c = rgb(190, 180, 130);
                                }
                            } else {
                                c = mix(rgb(165, 140, 75), rgb(135, 115, 60), vnoise(px * 8.0, z * 8.0, 61));
                            }
                        } else {
                            z = 0.27 / dx.abs().max(0.001);
                            let pz = z;
                            let stripe = (pz * 3.0).rem_euclid(1.0) < 0.5;
                            c = if stripe { rgb(225, 205, 120) } else { rgb(210, 190, 105) };
                            let py = dy * z * 2.0;
                            if py > 0.85 {
                                c = rgb(170, 150, 85);
                            }
                            let door = (pz * 0.25 + 0.3).rem_euclid(1.0) < 0.08 && py > -0.6;
                            if door {
                                c = rgb(120, 100, 55);
                            }
                        }
                        c = mix(c, rgb(110, 95, 45), smooth(2.0, 9.0, z));
                        [c[0] * flick, c[1] * flick, c[2] * flick]
                    }
                    17 => {
                        let (dx, dy) = ((u - 0.5) * aspect, v - 0.5);
                        let r = (dx * dx + dy * dy).sqrt();
                        let a = dy.atan2(dx);
                        let sp = (a / TAU * 4.0 + r * 9.0 - t * 0.5).rem_euclid(1.0);
                        let b = smooth(0.42, 0.5, sp) * (1.0 - smooth(0.92, 1.0, sp));
                        let mut c = mix(rgb(15, 15, 20), rgb(235, 232, 225), b);
                        let red = smooth(0.5, 0.0, r) * (0.5 + 0.5 * (t * 0.7).sin()).powi(4);
                        c = mix(c, rgb(170, 20, 30), red * 0.5);
                        let g = hash(x as i32, y as i32, fno / 2) - 0.5;
                        c = mix(c, rgb(0, 0, 0), smooth(0.3, 0.9, r) * 0.6);
                        [c[0] + g * 22.0, c[1] + g * 22.0, c[2] + g * 22.0]
                    }
                    // ---- novos: webcore
                    18 => {
                        const HEART: [u8; 6] = [0b0110110, 0b1111111, 0b1111111, 0b0111110, 0b0011100, 0b0001000];
                        let ox = (x as f32 + t * 12.0) as i32;
                        let oy = (y as f32 + t * 8.0) as i32;
                        let (cx, cy) = (ox.div_euclid(12), oy.div_euclid(12));
                        let check = (cx + cy) & 1 == 0;
                        let mut c = if check { rgb(255, 182, 214) } else { rgb(255, 205, 228) };
                        let (hx, hy) = (ox.rem_euclid(12) - 2, oy.rem_euclid(12) - 3);
                        if (0..7).contains(&hx) && (0..6).contains(&hy) && HEART[hy as usize] >> (6 - hx) & 1 == 1 {
                            c = if check { rgb(255, 60, 140) } else { rgb(230, 30, 90) };
                        }
                        c
                    }
                    19 => {
                        let grid = if x % 8 == 0 && y % 8 == 0 { 25.0 } else { 0.0 };
                        [grid, 128.0 + grid, 128.0 + grid]
                    }
                    _ => [0.0, 0.0, 0.0],
                };
                let i = (y * w + x) * 4;
                d[i] = c[0].clamp(0.0, 255.0) as u8;
                d[i + 1] = c[1].clamp(0.0, 255.0) as u8;
                d[i + 2] = c[2].clamp(0.0, 255.0) as u8;
                d[i + 3] = 255;
            }
        }
    }

    /// Objetos por cima: bolhas, flores, portas, olhos, janelas…
    fn objects(&mut self, level: f32) {
        let (w, h) = (self.small.width() as f32, self.small.height() as f32);
        let t = self.t;
        let seeds = self.seeds.clone();
        let p = &mut self.small;
        let circle = |p: &mut Pixmap, x: f32, y: f32, r: f32, c: Color| {
            if let Some(path) = PathBuilder::from_circle(x, y, r.max(0.3)) {
                let mut paint = Paint::default();
                paint.set_color(c);
                paint.anti_alias = true;
                p.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
            }
        };
        let ring = |p: &mut Pixmap, x: f32, y: f32, r: f32, wdt: f32, c: Color| {
            if let Some(path) = PathBuilder::from_circle(x, y, r.max(0.3)) {
                let mut paint = Paint::default();
                paint.set_color(c);
                paint.anti_alias = true;
                p.stroke_path(&path, &paint, &Stroke { width: wdt, ..Default::default() }, Transform::identity(), None);
            }
        };
        let rect = |p: &mut Pixmap, x: f32, y: f32, rw: f32, rh: f32, c: Color| {
            if let Some(r) = Rect::from_xywh(x, y, rw.max(0.5), rh.max(0.5)) {
                let mut paint = Paint::default();
                paint.set_color(c);
                p.fill_rect(r, &paint, Transform::identity(), None);
            }
        };
        // bolha brilhante (Frutiger Aero)
        let bubble = |p: &mut Pixmap, x: f32, y: f32, r: f32| {
            circle(p, x, y, r, col(rgb(255, 255, 255), 0.10));
            ring(p, x, y, r, (r * 0.08).max(0.6), col(rgb(255, 255, 255), 0.6));
            circle(p, x - r * 0.35, y - r * 0.38, r * 0.28, col(rgb(255, 255, 255), 0.75));
            circle(p, x + r * 0.4, y + r * 0.42, r * 0.1, col(rgb(255, 255, 255), 0.4));
        };
        let s = h / 270.0; // tamanhos pensados para 270 px de altura
        match self.kind {
            12 => {
                // gotas escorrendo no vidro
                for sd in seeds.iter() {
                    let r = (2.0 + sd[2] * 6.0) * s;
                    let slide = if sd[3] > 0.7 { (t * (3.0 + sd[3] * 6.0) * s) % (h + r * 4.0) } else { 0.0 };
                    let y = (sd[1] * h + slide) % (h + r * 2.0);
                    let x = sd[0] * w;
                    if slide > 0.0 {
                        rect(p, x - r * 0.3, y - r * 6.0, r * 0.6, r * 6.0, col(rgb(255, 255, 255), 0.12));
                    }
                    bubble(p, x, y, r);
                }
            }
            13 | 2 => {
                for sd in seeds.iter().take(22) {
                    let tw = (0.5 + 0.5 * (t * (1.0 + sd[3] * 2.0) + sd[2] * TAU).sin()).powi(3);
                    let (x, y) = (sd[0] * w, sd[1] * h * 0.85);
                    let r = (1.5 + sd[2] * 3.5) * s * tw;
                    rect(p, x - r, y - 0.4 * s, r * 2.0, 0.8 * s, col(rgb(255, 255, 255), tw));
                    rect(p, x - 0.4 * s, y - r, 0.8 * s, r * 2.0, col(rgb(255, 255, 255), tw));
                }
            }
            15 => {
                // balões subindo devagar
                for sd in seeds.iter().take(9) {
                    let r = (7.0 + sd[2] * 6.0) * s;
                    let span = h + r * 6.0;
                    let y = h + r * 2.0 - ((t * (5.0 + sd[3] * 5.0) * s * (1.0 + level) + sd[1] * span) % span);
                    let x = sd[0] * w + (t * 0.5 + sd[2] * 9.0).sin() * 5.0 * s;
                    let c = mix(hue(sd[3]), rgb(255, 255, 255), 0.45);
                    rect(p, x - 0.3 * s, y + r * 1.15, 0.6 * s, r * 2.5, col(rgb(255, 255, 255), 0.8));
                    let mut pb = PathBuilder::new();
                    pb.push_oval(Rect::from_xywh(x - r, y - r * 1.2, r * 2.0, r * 2.4).unwrap());
                    if let Some(path) = pb.finish() {
                        let mut paint = Paint::default();
                        paint.set_color(col(c, 1.0));
                        paint.anti_alias = true;
                        p.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
                    }
                    circle(p, x - r * 0.35, y - r * 0.5, r * 0.25, col(rgb(255, 255, 255), 0.7));
                }
            }
            18 => {
                for sd in seeds.iter().take(14) {
                    let tw = (0.5 + 0.5 * (t * 2.5 + sd[2] * TAU).sin()).powi(2);
                    let (x, y, r) = (sd[0] * w, sd[1] * h, (2.0 + sd[3] * 3.0) * s * tw);
                    rect(p, x - r, y - 0.5 * s, r * 2.0, 1.0 * s, col(rgb(255, 255, 255), tw));
                    rect(p, x - 0.5 * s, y - r, 1.0 * s, r * 2.0, col(rgb(255, 255, 255), tw));
                }
            }
            19 => {
                // janelas de erro aparecendo em cascata, recomeçando de outro lugar
                let s = s * 1.8;
                let n_max = 16;
                let step = t * 3.0;
                let cyc = (step / n_max as f32) as i32;
                let n = (step as i32 % n_max) + 1;
                let ww = 78.0 * s;
                let wh = 40.0 * s;
                let x0 = hash(cyc, 1, 3) * (w - ww - n_max as f32 * 7.0 * s).max(1.0);
                let y0 = hash(cyc, 2, 3) * (h - wh - n_max as f32 * 6.0 * s).max(1.0);
                let tb = (9.0 * s).max(3.0);
                for i in 0..n {
                    let (x, y) = (x0 + i as f32 * 7.0 * s, y0 + i as f32 * 6.0 * s);
                    rect(p, x, y, ww, wh, col(rgb(192, 192, 192), 1.0));
                    rect(p, x + 1.5 * s, y + 1.5 * s, ww - 3.0 * s, tb, col(rgb(0, 0, 128), 1.0));
                    rect(p, x + ww - tb, y + 2.5 * s, tb - 3.0 * s, tb - 2.0 * s, col(rgb(192, 192, 192), 1.0));
                    circle(p, x + 12.0 * s, y + tb + 12.0 * s, 6.5 * s, col(rgb(220, 0, 0), 1.0));
                    rect(p, x + 9.0 * s, y + tb + 11.0 * s, 6.0 * s, 2.0 * s, col(rgb(255, 255, 255), 1.0));
                    rect(p, x + 24.0 * s, y + tb + 7.0 * s, 40.0 * s, 2.0 * s, col(rgb(40, 40, 40), 1.0));
                    rect(p, x + 24.0 * s, y + tb + 12.0 * s, 28.0 * s, 2.0 * s, col(rgb(40, 40, 40), 1.0));
                    rect(p, x + ww * 0.5 - 10.0 * s, y + wh - 9.0 * s, 20.0 * s, 6.5 * s, col(rgb(225, 225, 225), 1.0));
                }
            }
            0 | 1 => {
                let n = if self.kind == 0 { 16 } else { 26 };
                for (i, sd) in seeds.iter().take(n).enumerate() {
                    let r = if self.kind == 0 { (6.0 + sd[2] * 18.0) * s } else { (2.0 + sd[2] * 7.0) * s };
                    let speed = (8.0 + sd[3] * 14.0) * s * (1.0 + level);
                    let span = h + r * 4.0;
                    let y = h + r * 2.0 - ((t * speed + sd[1] * span) % span);
                    let x = sd[0] * w + (t * 0.8 + i as f32).sin() * 6.0 * s;
                    bubble(p, x, y, r);
                }
            }
            3 => {
                for sd in seeds.iter().take(24) {
                    let tw = 0.3 + 0.7 * (0.5 + 0.5 * (t * 1.5 + sd[2] * TAU).sin());
                    circle(p, sd[0] * w, sd[1] * h * 0.7, (0.8 + sd[3] * 1.2) * s, col(rgb(255, 255, 255), tw));
                }
            }
            4 => {
                // flores no campo (balançam) e pétalas voando
                for sd in &seeds {
                    let y = h * (0.66 + sd[1] * 0.32);
                    let depth = (y / h - 0.62) * 3.0;
                    let x = sd[0] * w + (t * 1.2 + sd[2] * 9.0).sin() * 1.5 * s;
                    let r = (1.2 + depth * 2.5) * s;
                    let pet = if sd[3] > 0.5 { rgb(255, 255, 255) } else { rgb(255, 215, 235) };
                    for k in 0..5 {
                        let a = k as f32 / 5.0 * TAU;
                        circle(p, x + a.cos() * r, y + a.sin() * r, r * 0.75, col(pet, 0.95));
                    }
                    circle(p, x, y, r * 0.6, col(rgb(255, 210, 60), 1.0));
                }
                for sd in seeds.iter().take(10) {
                    let x = ((sd[0] + t * 0.03 * (0.5 + sd[3])) % 1.1) * w;
                    let y = sd[1] * h * 0.6 + (t + sd[2] * 6.0).sin() * 8.0 * s;
                    circle(p, x, y, 1.6 * s, col(rgb(255, 200, 225), 0.85));
                }
            }
            5 => {
                // portas brancas flutuando, com luz saindo delas
                for (i, sd) in seeds.iter().take(4).enumerate() {
                    let dw = (34.0 + sd[2] * 16.0) * s;
                    let dh = dw * 1.9;
                    let x = (0.12 + i as f32 * 0.25 + sd[0] * 0.06) * w;
                    let y = h * (0.12 + sd[1] * 0.3) + (t * 0.6 + i as f32 * 1.7).sin() * 6.0 * s;
                    rect(p, x - 2.0 * s, y - 2.0 * s, dw + 4.0 * s, dh + 4.0 * s, col(rgb(255, 255, 255), 1.0));
                    rect(p, x, y, dw, dh, col(rgb(255, 250, 215), 1.0));
                    rect(p, x + dw * 0.15, y + dh * 0.1, dw * 0.7, dh * 0.85, col(rgb(255, 255, 240), 0.9));
                    circle(p, x + dw * 0.5, y + dh * 0.5, dw * (0.9 + level * 0.4), col(rgb(255, 255, 230), 0.12));
                }
            }
            6 => {
                // olhos que piscam e seguem um ponto que passeia
                let (lx, ly) = (w * (0.5 + 0.35 * (t * 0.23).sin()), h * (0.5 + 0.3 * (t * 0.31).cos()));
                for (i, sd) in seeds.iter().take(9).enumerate() {
                    let ex = (0.1 + (i % 5) as f32 * 0.2 + sd[0] * 0.05) * w;
                    let ey = (0.2 + (i / 5) as f32 * 0.45 + sd[1] * 0.15) * h + (t * 0.4 + i as f32).sin() * 3.0 * s;
                    let r = (12.0 + sd[2] * 10.0) * s;
                    let cyc = (t * 0.35 + sd[3] * 7.0) % 4.0;
                    let open = if cyc < 0.25 { (cyc / 0.125 - 1.0).abs() } else { 1.0 };
                    let mut pb = PathBuilder::new();
                    pb.push_oval(Rect::from_xywh(ex - r, ey - r * 0.55 * open, r * 2.0, (r * 1.1 * open).max(0.5)).unwrap());
                    if let Some(path) = pb.finish() {
                        let mut paint = Paint::default();
                        paint.set_color(col(rgb(240, 238, 228), 1.0));
                        paint.anti_alias = true;
                        p.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
                    }
                    if open > 0.4 {
                        let (dx, dy) = (lx - ex, ly - ey);
                        let dl = (dx * dx + dy * dy).sqrt().max(1.0);
                        let (ix, iy) = (ex + dx / dl * r * 0.35, ey + dy / dl * r * 0.2);
                        circle(p, ix, iy, r * 0.42 * open, col(rgb(90, 55, 40), 1.0));
                        circle(p, ix, iy, r * 0.2 * open, col(rgb(10, 10, 10), 1.0));
                        circle(p, ix - r * 0.12, iy - r * 0.12, r * 0.07, col(rgb(255, 255, 255), 0.9));
                    }
                }
            }
            9 => {
                // janelas antigas quicando pela tela
                for (i, sd) in seeds.iter().take(5).enumerate() {
                    let ww = (60.0 + sd[2] * 50.0) * s;
                    let wh = ww * 0.65;
                    let bounce = |pos: f32, span: f32| {
                        let m = pos % (2.0 * span);
                        if m > span { 2.0 * span - m } else { m }
                    };
                    let x = bounce(sd[0] * 400.0 + t * (10.0 + sd[3] * 10.0) * s, (w - ww).max(1.0));
                    let y = bounce(sd[1] * 400.0 + t * (7.0 + sd[0] * 8.0) * s, (h - wh).max(1.0));
                    let (hue_c, tb) = (i as f32 * 0.17, (9.0 * s).max(3.0));
                    rect(p, x + 2.0 * s, y + 2.0 * s, ww, wh, col(rgb(0, 0, 0), 0.5));
                    rect(p, x, y, ww, wh, col(rgb(192, 192, 192), 1.0));
                    rect(p, x + 1.5 * s, y + 1.5 * s, ww - 3.0 * s, tb, col(mix(rgb(0, 0, 128), hue(hue_c), 0.25), 1.0));
                    rect(p, x + ww - tb, y + 2.5 * s, tb - 3.0 * s, tb - 2.0 * s, col(rgb(192, 192, 192), 1.0));
                    rect(p, x + 3.0 * s, y + tb + 3.5 * s, ww - 6.0 * s, wh - tb - 6.5 * s, col(rgb(255, 255, 255), 1.0));
                    for l in 0..3 {
                        let lw = (ww - 14.0 * s) * (0.5 + 0.4 * hash(i as i32, l, 9));
                        rect(p, x + 6.0 * s, y + tb + (7.0 + l as f32 * 6.0) * s, lw, 2.0 * s, col(rgb(120, 120, 120), 1.0));
                    }
                }
            }
            10 => {
                // "cometa" de cursor passando
                let x = (t * 40.0 * s) % (w + 60.0) - 30.0;
                let y = h * 0.35 + (t * 0.7).sin() * 20.0 * s;
                for k in 0..8 {
                    circle(p, x - k as f32 * 3.0 * s, y, (2.5 - k as f32 * 0.25) * s, col(hue(k as f32 / 8.0 + t * 0.2), 0.9));
                }
            }
            _ => {}
        }
        let _ = PI;
    }
}
