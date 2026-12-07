//! Fundo "Céu": azul com nuvens fofas (cúmulos) que passam devagar e um leve granulado de foto.
//! As nuvens são geradas uma vez (ruído fractal que se repete na horizontal) e só deslizam.
use tiny_skia::Pixmap;

fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ s.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

/// Ruído de valor que repete a cada `per` células na horizontal.
fn vnoise(x: f32, y: f32, per: i32, s: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - xi as f32, y - yi as f32);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let w = |i: i32| i.rem_euclid(per);
    let a = hash(w(xi), yi, s);
    let b = hash(w(xi + 1), yi, s);
    let c = hash(w(xi), yi + 1, s);
    let d = hash(w(xi + 1), yi + 1, s);
    a + (b - a) * ux + (c - a) * uy + (a - b - c + d) * ux * uy
}

fn fbm(x: f32, y: f32, per: i32, s: u32) -> f32 {
    let (mut v, mut amp, mut f, mut tot) = (0.0, 0.5, 1.0, 0.0);
    for o in 0..5 {
        v += amp * vnoise(x * f, y * f, per * f as i32, s + o);
        tot += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    v / tot
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub struct Sky {
    grad: Pixmap,
    /// nuvens em resolução cheia (2 telas de largura), RGBA pré-multiplicado
    clouds: Vec<u8>,
    tw: usize,
    grain: Vec<i16>,
    off: f32,
    tick: u32,
}

impl Sky {
    pub fn new(w: u32, h: u32) -> Sky {
        // degradê do céu (escuro em cima, mais claro embaixo)
        let mut grad = Pixmap::new(w, h).unwrap();
        {
            let d = grad.data_mut();
            for y in 0..h {
                let t = y as f32 / (h - 1) as f32;
                let top = [24.0, 48.0, 150.0];
                let bot = [78.0, 118.0, 205.0];
                let k = t.powf(1.3);
                let c = [top[0] + (bot[0] - top[0]) * k, top[1] + (bot[1] - top[1]) * k, top[2] + (bot[2] - top[2]) * k];
                for x in 0..w {
                    // leve vinheta, como uma foto
                    let fx = x as f32 / w as f32 - 0.5;
                    let fy = t - 0.5;
                    let v = 1.0 - (fx * fx + fy * fy) * 0.35;
                    let i = ((y * w + x) * 4) as usize;
                    d[i] = (c[0] * v) as u8;
                    d[i + 1] = (c[1] * v) as u8;
                    d[i + 2] = (c[2] * v) as u8;
                    d[i + 3] = 255;
                }
            }
        }
        // nuvens em meia resolução, largura = 2 telas (repete sem emenda na horizontal)
        let (cw, ch) = (w as usize, (h / 2) as usize);
        let mut dens = vec![0.0f32; cw * ch];
        let mut seed = 1u32;
        let mut rnd = || {
            seed = seed.wrapping_add(1);
            hash(seed as i32, 77, 11)
        };
        let su = ch as f32 / 360.0; // escala para outras resoluções
        // fileiras de nuvens: grandes no alto, menores e mais juntas perto do horizonte
        let mut yb = 0.20f32;
        while yb < 1.02 {
            let pers = 1.0 - (yb - 0.2) * 0.62; // perspectiva
            let n = (7.0 + (1.0 - pers) * 12.0) as i32;
            for _ in 0..n {
                let cx = rnd() * cw as f32;
                let base = (yb + (rnd() - 0.5) * 0.08) * ch as f32;
                let cwid = (30.0 + rnd() * rnd() * 150.0) * pers * su;
                let puffs = (10.0 + cwid / (pers * su) * 0.35 + rnd() * 10.0) as i32;
                for _ in 0..puffs {
                    let r = (3.5 + rnd() * rnd() * 13.0) * pers * su;
                    let px = cx + (rnd() - 0.5) * cwid;
                    // centro mais alto no meio da nuvem: forma de "couve-flor" com base reta
                    let mid = 1.0 - ((px - cx) / (cwid * 0.5 + 1.0)).abs().min(1.0);
                    let py = base - r * (0.35 + 0.9 * rnd()) - mid * (cwid * 0.18 + r * 0.6) * rnd().sqrt();
                    let rr = (r * 2.2) as i32;
                    for yy in (py as i32 - rr).max(0)..(py as i32 + rr).min(ch as i32) {
                        // base achatada: nada abaixo da linha de base
                        let flat = smooth(base + r * 0.3, base - r * 0.25, yy as f32);
                        if flat <= 0.0 {
                            continue;
                        }
                        for xx in (px as i32 - rr)..(px as i32 + rr) {
                            let dx = xx as f32 - px;
                            let dy = yy as f32 - py;
                            let g = (-(dx * dx + dy * dy) / (r * r)).exp() * flat;
                            let xw = xx.rem_euclid(cw as i32) as usize;
                            dens[yy as usize * cw + xw] += g;
                        }
                    }
                }
            }
            yb += 0.11 * pers + 0.03;
        }
        let mut clouds = Pixmap::new(cw as u32, ch as u32).unwrap();
        {
            let cells = 40;
            let sc = cells as f32 / cw as f32;
            let at = |x: i32, y: i32| -> f32 {
                let y = y.clamp(0, ch as i32 - 1) as usize;
                dens[y * cw + x.rem_euclid(cw as i32) as usize]
            };
            let d = clouds.data_mut();
            for y in 0..ch {
                for x in 0..cw {
                    if dens[y * cw + x] < 0.01 && at(x as i32 + 8, y as i32) < 0.01 && at(x as i32 - 8, y as i32) < 0.01 && at(x as i32, y as i32 + 8) < 0.01 && at(x as i32, y as i32 - 8) < 0.01 {
                        continue;
                    }
                    // contorno "couve-flor": distorce onde a densidade é lida
                    let s2 = sc * 3.5;
                    let wx = (fbm(x as f32 * s2, y as f32 * s2, cells * 7 / 2, 31) - 0.5) * 16.0 * su;
                    let wy = (fbm(x as f32 * s2 + 9.0, y as f32 * s2, cells * 7 / 2, 47) - 0.5) * 16.0 * su;
                    let (fx_, fy_) = (x as f32 + wx, y as f32 + wy);
                    let (ix, iy) = (fx_.floor(), fy_.floor());
                    let (tx, ty) = (fx_ - ix, fy_ - iy);
                    let (ix, iy) = (ix as i32, iy as i32);
                    let v0 = (at(ix, iy) * (1.0 - tx) + at(ix + 1, iy) * tx) * (1.0 - ty) + (at(ix, iy + 1) * (1.0 - tx) + at(ix + 1, iy + 1) * tx) * ty;
                    // detalhe fofo nas bordas
                    let det = fbm(x as f32 * sc, y as f32 * sc * 1.2, cells, 5) - 0.5;
                    let fine = fbm(x as f32 * sc * 3.0, y as f32 * sc * 3.0, cells * 3, 9) - 0.5;
                    let v = v0.min(1.2) + det * 0.75 + fine * 0.38;
                    let a = smooth(0.36, 0.66, v) * 0.97;
                    if a <= 0.002 {
                        continue;
                    }
                    // luz de cima: topo das bolhas claro, base da nuvem acinzentada
                    let up = at(x as i32 - 2, y as i32 - 5);
                    let dn = at(x as i32 + 1, y as i32 + 5);
                    let lit = (0.66 + 0.25 * (dn.min(1.2) - up.min(1.2)) + det * 0.9 + fine * 1.1).clamp(0.0, 1.0);
                    let b = 0.72 + 0.28 * lit;
                    let sh = 1.0 - lit;
                    let col = [250.0 * b - 55.0 * sh, 250.0 * b - 45.0 * sh, 252.0 * b - 15.0 * sh];
                    let i = (y * cw + x) * 4;
                    d[i] = (col[0].clamp(0.0, 255.0) * a) as u8;
                    d[i + 1] = (col[1].clamp(0.0, 255.0) * a) as u8;
                    d[i + 2] = (col[2].clamp(0.0, 255.0) * a) as u8;
                    d[i + 3] = (a * 255.0) as u8;
                }
            }
        }
        // amplia para a resolução cheia uma vez só (bilinear, repetindo na horizontal)
        let (tw, th) = (cw * 2, h as usize);
        let mut full = vec![0u8; tw * th * 4];
        {
            let src = clouds.data();
            for y in 0..th {
                let sy = ((y as f32 + 0.5) / 2.0 - 0.5).max(0.0);
                let y0 = (sy as usize).min(ch - 1);
                let y1 = (y0 + 1).min(ch - 1);
                let fy = sy - y0 as f32;
                for x in 0..tw {
                    let sx = (x as f32 + 0.5) / 2.0 - 0.5;
                    let x0f = sx.floor();
                    let fx = sx - x0f;
                    let x0 = (x0f as i32).rem_euclid(cw as i32) as usize;
                    let x1 = (x0 + 1) % cw;
                    let o = (y * tw + x) * 4;
                    for k in 0..4 {
                        let a = src[(y0 * cw + x0) * 4 + k] as f32;
                        let b2 = src[(y0 * cw + x1) * 4 + k] as f32;
                        let c = src[(y1 * cw + x0) * 4 + k] as f32;
                        let d = src[(y1 * cw + x1) * 4 + k] as f32;
                        let v = (a + (b2 - a) * fx) * (1.0 - fy) + (c + (d - c) * fx) * fy;
                        full[o + k] = (v + 0.5) as u8;
                    }
                }
            }
        }
        // granulado (ladrilho 256x256)
        let grain = (0..256 * 256).map(|i| ((hash(i as i32, 99, 3) - 0.5) * 2.0 * 15.0) as i16).collect();
        Sky { grad, clouds: full, tw, grain, off: 0.0, tick: 0 }
    }

    pub fn draw(&mut self, frame: &mut Pixmap, dt: f32, level: f32) {
        let (w, h) = (frame.width() as usize, frame.height() as usize);
        let tw = self.tw;
        // desliza devagar, um pouco mais quando você fala
        self.off = (self.off + dt * (9.0 + level * 18.0)).rem_euclid(tw as f32);
        let xi = self.off.floor() as usize;
        let fr = ((self.off - xi as f32) * 256.0) as u32;
        self.tick = self.tick.wrapping_add(1);
        let ox = (hash(self.tick as i32, 1, 5) * 256.0) as usize;
        let oy = (hash(self.tick as i32, 2, 5) * 256.0) as usize;
        let g = self.grad.data();
        let cl = &self.clouds;
        let d = frame.data_mut();
        for y in 0..h.min(self.grad.height() as usize) {
            let grow = ((y + oy) & 255) * 256;
            let crow = y * tw;
            let mut sx = xi;
            for x in 0..w {
                let o = (y * w + x) * 4;
                let sx1 = if sx + 1 == tw { 0 } else { sx + 1 };
                let s0 = (crow + sx) * 4;
                let s1 = (crow + sx1) * 4;
                sx = sx1;
                let n = self.grain[grow + ((x + ox) & 255)] as i32;
                let (a0, a1) = (cl[s0 + 3] as u32, cl[s1 + 3] as u32);
                if a0 | a1 == 0 {
                    d[o] = (g[o] as i32 + n).clamp(0, 255) as u8;
                    d[o + 1] = (g[o + 1] as i32 + n).clamp(0, 255) as u8;
                    d[o + 2] = (g[o + 2] as i32 + n).clamp(0, 255) as u8;
                    d[o + 3] = 255;
                    continue;
                }
                let a = (a0 * (256 - fr) + a1 * fr) >> 8;
                for k in 0..3 {
                    let c = (cl[s0 + k] as u32 * (256 - fr) + cl[s1 + k] as u32 * fr) >> 8;
                    let v = c + ((g[o + k] as u32 * (255 - a)) >> 8);
                    d[o + k] = (v as i32 + n).clamp(0, 255) as u8;
                }
                d[o + 3] = 255;
            }
        }
    }
}
