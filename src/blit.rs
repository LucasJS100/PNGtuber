//! Desenho rápido de imagens giradas/ampliadas (bilinear, em inteiros).
//! O personagem é feito de camadas grandes e em boa parte transparentes. O desenhador genérico
//! do tiny-skia calcula cada pixel em ponto flutuante, até os vazios; aqui os 4 canais são
//! misturados de uma vez dentro de um u64 e os pixels vazios são pulados.
use tiny_skia::{Pixmap, Transform};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    /// por cima (alfa normal)
    Over,
    /// soma (brilhos)
    Add,
}

const LANES: u64 = 0x00FF_00FF_00FF_00FF;
const HALF: u64 = 0x0080_0080_0080_0080;

/// RGBA em 4 faixas de 16 bits.
#[inline(always)]
fn spread(p: &[u8; 4]) -> u64 {
    let v = u32::from_le_bytes(*p) as u64;
    let v = (v | (v << 16)) & 0x0000_FFFF_0000_FFFF;
    (v | (v << 8)) & LANES
}

#[inline(always)]
fn pack(v: u64) -> [u8; 4] {
    let v = (v | (v >> 8)) & 0x0000_FFFF_0000_FFFF;
    ((v | (v >> 16)) as u32).to_le_bytes()
}

/// a + (b - a) * f/256 em cada faixa (255*256 + 128 cabe em 16 bits).
#[inline(always)]
fn lerp(a: u64, b: u64, f: u64) -> u64 {
    ((a * (256 - f) + b * f + HALF) >> 8) & LANES
}

/// Trecho de 0..n em que 0 <= p + d*i < lim.
fn clip(p: f64, d: f64, lim: f64, n: f64) -> (f64, f64) {
    if d.abs() < 1e-12 {
        return if p >= 0.0 && p < lim { (0.0, n) } else { (0.0, 0.0) };
    }
    let (a, b) = (-p / d, (lim - p) / d);
    (a.min(b).max(0.0), a.max(b).min(n))
}

/// Desenha `src` (pré-multiplicada) em `dst`. `ts` leva pixels de `src` para pixels de `dst`.
pub fn draw(dst: &mut Pixmap, src: &Pixmap, ts: Transform, opacity: f32, mode: Mode) {
    let op = (opacity.clamp(0.0, 1.0) * 256.0).round() as u64;
    let (sw, sh) = (src.width() as usize, src.height() as usize);
    let (dw, dh) = (dst.width() as usize, dst.height() as usize);
    let (a, b, c, d) = (ts.sx as f64, ts.ky as f64, ts.kx as f64, ts.sy as f64);
    let det = a * d - b * c;
    if op == 0 || !det.is_finite() || det.abs() < 1e-9 || !ts.tx.is_finite() || !ts.ty.is_finite() {
        return;
    }
    // inversa: pixel da tela -> pixel da imagem
    let (ux, uy, vx, vy) = (d / det, -c / det, -b / det, a / det);
    // linhas da tela que a imagem alcança
    let ys = [0.0, sw as f64 * b, sh as f64 * d, sw as f64 * b + sh as f64 * d].map(|y| y + ts.ty as f64);
    let y0 = ys.iter().cloned().fold(f64::MAX, f64::min).floor().clamp(0.0, dh as f64) as usize;
    let y1 = ys.iter().cloned().fold(f64::MIN, f64::max).ceil().clamp(0.0, dh as f64) as usize;
    let (sp, _) = src.data().as_chunks::<4>();
    let (dp, _) = dst.data_mut().as_chunks_mut::<4>();
    // ponto fixo com 24 bits de fração; o meio pixel já entra descontado
    const FR: u32 = 24;
    const ONE: f64 = (1u64 << FR) as f64;
    let (sux, svx) = ((ux * ONE).round() as i64, (vx * ONE).round() as i64);
    let (mx, my) = ((sw - 1) as i64, (sh - 1) as i64);
    for y in y0..y1 {
        let (px, py) = (0.5 - ts.tx as f64, y as f64 + 0.5 - ts.ty as f64);
        let (u, v) = (px * ux + py * uy, px * vx + py * vy);
        let (a0, a1) = clip(u, ux, sw as f64, dw as f64);
        let (b0, b1) = clip(v, vx, sh as f64, dw as f64);
        let (x0, x1) = (a0.max(b0).ceil() as usize, a1.min(b1).ceil() as usize);
        if x0 >= x1 {
            continue;
        }
        let mut fu = ((u + ux * x0 as f64 - 0.5) * ONE) as i64;
        let mut fv = ((v + vx * x0 as f64 - 0.5) * ONE) as i64;
        let row = &mut dp[y * dw + x0..y * dw + x1];
        #[cfg(target_arch = "x86_64")]
        {
            // miolo da imagem: todos os vizinhos existem, dá para usar SSE2 (todo x64 tem)
            let n = row.len() as i64;
            let dentro = |p: i64, s: i64, m: i64| {
                let q = p + s * (n - 1);
                p.min(q) >= 0 && (p.max(q) >> FR) < m
            };
            if dentro(fu, sux, mx) && dentro(fv, svx, my) {
                // SAFETY: `dentro` garante 0 <= iu < sw-1 e 0 <= iv < sh-1 na linha toda
                unsafe { sse2::row(row, sp, sw, (fu, fv), (sux, svx), op as i16, mode) };
                continue;
            }
        }
        for o in row {
            let (iu, iv) = (fu >> FR, fv >> FR);
            let (wu, wv) = ((fu >> (FR - 8)) as u64 & 255, (fv >> (FR - 8)) as u64 & 255);
            fu += sux;
            fv += svx;
            // os vizinhos nunca passam da borda da imagem
            let (c0, c1) = (iu.clamp(0, mx) as usize, (iu + 1).clamp(0, mx) as usize);
            let (r0, r1) = (iv.clamp(0, my) as usize * sw, (iv + 1).clamp(0, my) as usize * sw);
            let (p00, p10, p01, p11) = (&sp[r0 + c0], &sp[r0 + c1], &sp[r1 + c0], &sp[r1 + c1]);
            if u32::from_le_bytes(*p00) | u32::from_le_bytes(*p10) | u32::from_le_bytes(*p01) | u32::from_le_bytes(*p11) == 0 {
                continue;
            }
            let mut s = lerp(lerp(spread(p00), spread(p01), wv), lerp(spread(p10), spread(p11), wv), wu);
            if op < 256 {
                s = ((s * op + HALF) >> 8) & LANES;
            }
            match mode {
                Mode::Over => {
                    let inv = 255 - (s >> 48);
                    if inv > 0 {
                        // divisão por 255 arredondada
                        let t = spread(o) * inv + HALF;
                        s += ((t + ((t >> 8) & LANES)) >> 8) & LANES;
                    }
                    *o = pack(s);
                }
                Mode::Add => {
                    let q = pack(s);
                    for k in 0..4 {
                        o[k] = o[k].saturating_add(q[k]);
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "x86_64")]
mod sse2 {
    use super::Mode;
    use core::arch::x86_64::*;

    /// Mesma conta do laço comum, com os 4 canais num registrador só.
    /// SAFETY: quem chama garante que (iu, iv) e (iu+1, iv+1) ficam dentro da imagem na linha toda.
    pub unsafe fn row(row: &mut [[u8; 4]], sp: &[[u8; 4]], sw: usize, (mut fu, mut fv): (i64, i64), (su, sv): (i64, i64), op: i16, mode: Mode) {
        unsafe {
            let zero = _mm_setzero_si128();
            let half = _mm_set1_epi16(128);
            let vop = _mm_set1_epi16(op);
            for o in row {
                let i = (fv >> 24) as usize * sw + (fu >> 24) as usize;
                let (wu, wv) = ((fu >> 16) as i16 & 255, (fv >> 16) as i16 & 255);
                fu += su;
                fv += sv;
                debug_assert!(i + sw + 1 < sp.len());
                let r0 = _mm_loadl_epi64(sp.as_ptr().add(i) as *const __m128i);
                let r1 = _mm_loadl_epi64(sp.as_ptr().add(i + sw) as *const __m128i);
                if _mm_cvtsi128_si64(_mm_or_si128(r0, r1)) == 0 {
                    continue;
                }
                // vertical (os dois pixels juntos), depois horizontal
                let a = _mm_mullo_epi16(_mm_unpacklo_epi8(r0, zero), _mm_set1_epi16(256 - wv));
                let b = _mm_mullo_epi16(_mm_unpacklo_epi8(r1, zero), _mm_set1_epi16(wv));
                let v = _mm_srli_epi16::<8>(_mm_add_epi16(_mm_add_epi16(a, b), half));
                let l = _mm_mullo_epi16(v, _mm_set1_epi16(256 - wu));
                let r = _mm_mullo_epi16(_mm_unpackhi_epi64(v, v), _mm_set1_epi16(wu));
                let mut s = _mm_srli_epi16::<8>(_mm_add_epi16(_mm_add_epi16(l, r), half));
                if op < 256 {
                    s = _mm_srli_epi16::<8>(_mm_add_epi16(_mm_mullo_epi16(s, vop), half));
                }
                let d = _mm_cvtsi32_si128(i32::from_le_bytes(*o));
                let q = match mode {
                    Mode::Over => {
                        let inv = 255 - _mm_extract_epi16::<3>(s) as i16;
                        if inv > 0 {
                            // divisão por 255 arredondada
                            let t = _mm_add_epi16(_mm_mullo_epi16(_mm_unpacklo_epi8(d, zero), _mm_set1_epi16(inv)), half);
                            s = _mm_add_epi16(s, _mm_srli_epi16::<8>(_mm_add_epi16(t, _mm_srli_epi16::<8>(t))));
                        }
                        _mm_packus_epi16(s, s)
                    }
                    Mode::Add => _mm_adds_epu8(d, _mm_packus_epi16(s, s)),
                };
                *o = _mm_cvtsi128_si32(q).to_le_bytes();
            }
        }
    }
}

/// Raio de luz: triângulo com ponta em `tip`, somado à imagem, que apaga até a base `l`-`r`.
/// `cor` já multiplicada pela força (0 a 255).
pub fn beam(dst: &mut Pixmap, tip: (f32, f32), l: (f32, f32), r: (f32, f32), cor: [f32; 3]) {
    let (w, h) = (dst.width() as usize, dst.height() as usize);
    let y0 = tip.1.min(l.1).min(r.1).floor().clamp(0.0, h as f32) as usize;
    let y1 = tip.1.max(l.1).max(r.1).ceil().clamp(0.0, h as f32) as usize;
    let mid = ((l.0 + r.0) / 2.0 - tip.0, (l.1 + r.1) / 2.0 - tip.1);
    let len2 = mid.0 * mid.0 + mid.1 * mid.1;
    if !len2.is_finite() || len2 < 1.0 {
        return;
    }
    // distância (em pixels, positiva por dentro) até cada lado, e fração do comprimento
    let side = |p: (f32, f32), s: f32| {
        let (dx, dy) = (p.0 - tip.0, p.1 - tip.1);
        let n = dx.hypot(dy).max(1e-3);
        (-dy / n * s, dx / n * s)
    };
    let s = if (l.0 - tip.0) * mid.1 - (l.1 - tip.1) * mid.0 >= 0.0 { 1.0 } else { -1.0 };
    let (nl, nr) = (side(l, s), side(r, -s));
    let g = (mid.0 / len2, mid.1 / len2);
    let (dp, _) = dst.data_mut().as_chunks_mut::<4>();
    for y in y0..y1 {
        let qy = y as f32 + 0.5 - tip.1;
        // trecho da linha em que as três contas são positivas
        let (mut a, mut b) = (0.0f64, w as f64);
        for (nx, ny, extra) in [(nl.0, nl.1, 0.5), (nr.0, nr.1, 0.5), (g.0, g.1, 0.0), (-g.0, -g.1, 1.0)] {
            let p = (nx * (0.5 - tip.0) + ny * qy + extra) as f64;
            let (c, d) = clip(p, nx as f64, f64::MAX, w as f64);
            a = a.max(c);
            b = b.min(d);
        }
        let (x0, x1) = (a.floor() as usize, b.ceil() as usize);
        if x0 >= x1 {
            continue;
        }
        for (i, o) in dp[y * w + x0..y * w + x1].iter_mut().enumerate() {
            let qx = (x0 + i) as f32 + 0.5 - tip.0;
            let e0 = (nl.0 * qx + nl.1 * qy + 0.5).clamp(0.0, 1.0);
            let e1 = (nr.0 * qx + nr.1 * qy + 0.5).clamp(0.0, 1.0);
            let t = g.0 * qx + g.1 * qy;
            let k = if t < 0.0 { 0.0 } else { (1.0 - t).max(0.0) } * (e0 + e1 - 1.0).max(0.0);
            for c in 0..3 {
                o[c] = (o[c] as f32 + cor[c] * k + 0.5).min(255.0) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::{BlendMode, FilterQuality, PixmapPaint};

    fn disco(w: u32, h: u32) -> Pixmap {
        let mut p = Pixmap::new(w, h).unwrap();
        for (i, px) in p.data_mut().chunks_exact_mut(4).enumerate() {
            let (x, y) = ((i as u32 % w) as f32 / w as f32 - 0.5, (i as u32 / w) as f32 / h as f32 - 0.5);
            let a = ((0.5 - x.hypot(y)) * 4.0).clamp(0.0, 1.0);
            px.copy_from_slice(&[(250.0 * a) as u8, (120.0 * a) as u8, ((x + 0.5) * 255.0 * a) as u8, (255.0 * a) as u8]);
        }
        p
    }

    /// O resultado tem de ser igual ao do tiny-skia, a não ser por arredondamento.
    #[test]
    fn igual_ao_tiny_skia() {
        let src = disco(120, 90);
        for ts in [Transform::from_row(2.3, 0.2, -0.2, 2.3, 30.4, -20.7), Transform::from_row(0.8, 0.0, 0.0, 0.8, 100.2, 40.9), Transform::from_row(0.0, 1.5, -1.5, 0.0, 250.0, 10.0)] {
            for (mode, bm) in [(Mode::Over, BlendMode::SourceOver), (Mode::Add, BlendMode::Plus)] {
                for op in [1.0, 0.4] {
                    let mut a = Pixmap::new(320, 200).unwrap();
                    a.fill(tiny_skia::Color::from_rgba8(36, 17, 63, 255));
                    let mut b = a.clone();
                    draw(&mut a, &src, ts, op, mode);
                    b.draw_pixmap(0, 0, src.as_ref(), &PixmapPaint { opacity: op, blend_mode: bm, quality: FilterQuality::Bilinear }, ts, None);
                    // até 3 níveis é arredondamento; na borda da imagem, um ou outro pixel pode cair
                    // do outro lado de um limite inteiro
                    let fora = a.data().chunks(4).zip(b.data().chunks(4)).filter(|(x, y)| (0..4).any(|c| x[c].abs_diff(y[c]) > 3)).count();
                    assert!(fora <= 2, "{ts:?} {mode:?} {op}: {fora} pixels diferentes");
                }
            }
        }
    }

    /// Fora da tela, enorme, minúscula, espelhada ou inválida: nunca pode quebrar.
    #[test]
    fn nenhuma_posicao_quebra() {
        let mut rng = crate::render::Rng::new(7);
        for (sw, sh) in [(1, 1), (1, 9), (64, 48), (5, 200)] {
            let src = disco(sw, sh);
            let mut dst = Pixmap::new(97, 61).unwrap();
            for _ in 0..4000 {
                let e = 10f32.powf(rng.range(-3.0, 2.5));
                let ang = rng.range(0.0, 7.0);
                let f = if rng.next() < 0.5 { -1.0 } else { 1.0 };
                let ts = Transform::from_row(e * ang.cos(), e * ang.sin(), -e * ang.sin() * f, e * ang.cos() * f, rng.range(-300.0, 300.0), rng.range(-300.0, 300.0));
                draw(&mut dst, &src, ts, rng.next(), if f > 0.0 { Mode::Over } else { Mode::Add });
                let mut p = || (rng.range(-300.0, 300.0), rng.range(-300.0, 300.0));
                let (a, b, c) = (p(), p(), p());
                beam(&mut dst, a, b, c, [30.0, 20.0, 10.0]);
            }
            for v in [0.0, f32::NAN, f32::INFINITY, 1e30] {
                draw(&mut dst, &src, Transform::from_row(v, 0.0, 0.0, v, v, 3.0), 1.0, Mode::Over);
                beam(&mut dst, (v, 1.0), (3.0, v), (9.0, 9.0), [30.0; 3]);
            }
        }
    }
}
