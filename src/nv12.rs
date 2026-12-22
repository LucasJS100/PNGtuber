//! RGBA (pré-multiplicado, opaco) -> NV12, com matriz/faixa de cor configuráveis.
//! Aritmética em ponto fixo (16 bits) para ser rápido.

pub struct Converter {
    y: [i32; 3],
    cb: [i32; 3],
    cr: [i32; 3],
    y_off: i32,
}

impl Converter {
    pub fn new(matriz: &str, faixa: &str, saturacao: f32) -> Self {
        let (kr, kb) = if matriz == "601" { (0.299f32, 0.114f32) } else { (0.2126f32, 0.0722f32) };
        let kg = 1.0 - kr - kb;
        let (ys, yo, cs) = if faixa == "completa" { (255.0f32, 0.0f32, 255.0f32) } else { (219.0, 16.0, 224.0) };
        let s = 65536.0 / 255.0;
        let q = |v: f32| (v * s).round() as i32;
        let cbk = cs * saturacao / (2.0 * (1.0 - kb));
        let crk = cs * saturacao / (2.0 * (1.0 - kr));
        Converter {
            y: [q(ys * kr), q(ys * kg), q(ys * kb)],
            cb: [q(-kr * cbk), q(-kg * cbk), q((1.0 - kb) * cbk)],
            cr: [q((1.0 - kr) * crk), q(-kg * crk), q(-kb * crk)],
            y_off: (yo * 65536.0) as i32 + 32768,
        }
    }

    /// `rgba` tem w*h*4 bytes; `out` precisa de w*h*3/2 bytes. w e h pares.
    pub fn convert(&self, rgba: &[u8], w: usize, h: usize, out: &mut [u8]) {
        assert!(w % 2 == 0 && h % 2 == 0 && rgba.len() >= w * h * 4 && out.len() >= w * h * 3 / 2);
        // colunas feitas em blocos de 8 pixels; a sobra (se houver) vai pela conta comum
        #[cfg(target_arch = "x86_64")]
        let feitas = {
            // SAFETY: os tamanhos foram conferidos acima
            unsafe { self.sse2(rgba, w, h, out) };
            w / 8 * 8
        };
        #[cfg(not(target_arch = "x86_64"))]
        let feitas = 0;
        self.comum(rgba, w, h, out, feitas);
    }

    /// 8 pixels por vez. Os coeficientes vão com 14 bits (cabem em 16), então o resultado
    /// pode diferir da conta comum em 1 nível, por arredondamento.
    #[cfg(target_arch = "x86_64")]
    unsafe fn sse2(&self, rgba: &[u8], w: usize, h: usize, out: &mut [u8]) {
        use core::arch::x86_64::*;
        let par = |a: i32, b: i32| {
            let q = |v: i32| ((v + 2) >> 2) as i16 as u16 as u32;
            unsafe { _mm_set1_epi32((q(a) | q(b) << 16) as i32) }
        };
        unsafe {
            let baixo = _mm_set1_epi16(0xFF);
            // cada pixel vira dois pares de 16 bits: (r, b) e (g, a)
            let (yrb, yg) = (par(self.y[0], self.y[2]), par(self.y[1], 0));
            let (urb, ug) = (par(self.cb[0], self.cb[2]), par(self.cb[1], 0));
            let (vrb, vg) = (par(self.cr[0], self.cr[2]), par(self.cr[1], 0));
            let yo = _mm_set1_epi32(self.y_off >> 2);
            let co = _mm_set1_epi32((128 << 16) + 32768);
            let (yp, uv) = out.split_at_mut(w * h);
            for j in 0..h / 2 {
                for bx in 0..w / 8 {
                    let x = bx * 8;
                    // soma das duas linhas, separada em (r, b) e (g, a), 4 pixels por registrador
                    let mut rb = [_mm_setzero_si128(); 2];
                    let mut ga = rb;
                    for l in 0..2 {
                        let y = j * 2 + l;
                        let mut luz = rb;
                        for m in 0..2 {
                            let p = _mm_loadu_si128(rgba.as_ptr().add((y * w + x + m * 4) * 4) as *const __m128i);
                            let (a, b) = (_mm_and_si128(p, baixo), _mm_srli_epi16::<8>(p));
                            let s = _mm_add_epi32(_mm_madd_epi16(a, yrb), _mm_madd_epi16(b, yg));
                            luz[m] = _mm_srai_epi32::<14>(_mm_add_epi32(s, yo));
                            rb[m] = _mm_add_epi16(rb[m], a);
                            ga[m] = _mm_add_epi16(ga[m], b);
                        }
                        let v = _mm_packs_epi32(luz[0], luz[1]);
                        _mm_storel_epi64(yp.as_mut_ptr().add(y * w + x) as *mut __m128i, _mm_packus_epi16(v, v));
                    }
                    // junta os pixels vizinhos: 4 blocos de 2x2
                    let junta = |v: [__m128i; 2]| {
                        let (a, b) = (_mm_castsi128_ps(v[0]), _mm_castsi128_ps(v[1]));
                        _mm_add_epi16(_mm_castps_si128(_mm_shuffle_ps::<0x88>(a, b)), _mm_castps_si128(_mm_shuffle_ps::<0xDD>(a, b)))
                    };
                    let (rb, ga) = (junta(rb), junta(ga));
                    // soma de 4 pixels com 14 bits = média com 16 bits
                    let cor = |k1, k2| _mm_srai_epi32::<16>(_mm_add_epi32(_mm_add_epi32(_mm_madd_epi16(rb, k1), _mm_madd_epi16(ga, k2)), co));
                    let (u, v) = (cor(urb, ug), cor(vrb, vg));
                    let c = _mm_packs_epi32(_mm_unpacklo_epi32(u, v), _mm_unpackhi_epi32(u, v));
                    _mm_storel_epi64(uv.as_mut_ptr().add(j * w + x) as *mut __m128i, _mm_packus_epi16(c, c));
                }
            }
        }
    }

    /// Conta de referência, a partir da coluna `x0` (par).
    fn comum(&self, rgba: &[u8], w: usize, h: usize, out: &mut [u8], x0: usize) {
        if x0 >= w {
            return;
        }
        let (yp, uv) = out.split_at_mut(w * h);
        let [yr, yg, yb] = self.y;
        for (o, l) in yp.chunks_exact_mut(w).zip(rgba.chunks_exact(w * 4)) {
            for (o, px) in o[x0..].iter_mut().zip(l[x0 * 4..].as_chunks::<4>().0) {
                let v = (yr * px[0] as i32 + yg * px[1] as i32 + yb * px[2] as i32 + self.y_off) >> 16;
                *o = v.clamp(0, 255) as u8;
            }
        }
        let [br, bg, bb] = self.cb;
        let [rr, rg, rb] = self.cr;
        let stride = w * 4;
        for j in 0..h / 2 {
            let r0 = &rgba[(j * 2) * stride + x0 * 4..(j * 2 + 1) * stride];
            let r1 = &rgba[(j * 2 + 1) * stride + x0 * 4..(j * 2 + 2) * stride];
            let o = &mut uv[j * w + x0..(j + 1) * w];
            // blocos de 2x2 pixels
            for ((o, a), b) in o.as_chunks_mut::<2>().0.iter_mut().zip(r0.as_chunks::<8>().0).zip(r1.as_chunks::<8>().0) {
                let soma = |c: usize| a[c] as i32 + a[c + 4] as i32 + b[c] as i32 + b[c + 4] as i32;
                let (r, g, b) = (soma(0), soma(1), soma(2));
                // r,g,b são somas de 4 pixels -> divide por 4 junto com o >>16
                let u = ((br * r + bg * g + bb * b) >> 2) + (128 << 16) + 32768;
                let v = ((rr * r + rg * g + rb * b) >> 2) + (128 << 16) + 32768;
                o[0] = (u >> 16).clamp(0, 255) as u8;
                o[1] = (v >> 16).clamp(0, 255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// O caminho rápido e a conta de referência têm de dar o mesmo, a 1 nível de distância.
    #[test]
    fn rapido_igual_ao_comum() {
        let mut rng = crate::render::Rng::new(3);
        for (w, h) in [(320, 4), (326, 6), (2, 2), (1080, 2)] {
            let mut px: Vec<u8> = (0..w * h * 4).map(|_| (rng.next() * 256.0) as u8).collect();
            // extremos: tudo 0 ou 255
            px.iter_mut().step_by(3).for_each(|v| *v = if *v > 127 { 255 } else { 0 });
            for m in ["709", "601"] {
                for f in ["limitada", "completa"] {
                    for s in [0.0, 1.0, 2.0] {
                        let c = Converter::new(m, f, s);
                        let mut a = vec![7u8; w * h * 3 / 2];
                        let mut b = a.clone();
                        c.convert(&px, w, h, &mut a);
                        c.comum(&px, w, h, &mut b, 0);
                        let pior = a.iter().zip(&b).map(|(x, y)| x.abs_diff(*y)).max().unwrap();
                        assert!(pior <= 1, "{w}x{h} {m} {f} {s}: diferença {pior}");
                    }
                }
            }
        }
    }

    #[test]
    fn roundtrip_709_limited() {
        let c = Converter::new("709", "limitada", 1.0);
        for col in [[230u8, 200, 40], [255, 255, 255], [10, 5, 30], [120, 60, 200], [0, 0, 0]] {
            let mut px = Vec::new();
            for _ in 0..4 {
                px.extend_from_slice(&[col[0], col[1], col[2], 255]);
            }
            let mut out = [0u8; 6];
            c.convert(&px, 2, 2, &mut out);
            let (y, u, v) = ((out[0] as f32 - 16.0) / 219.0, (out[4] as f32 - 128.0) / 224.0, (out[5] as f32 - 128.0) / 224.0);
            let (kr, kb) = (0.2126f32, 0.0722f32);
            let r = y + 2.0 * (1.0 - kr) * v;
            let b = y + 2.0 * (1.0 - kb) * u;
            let g = (y - kr * r - kb * b) / (1.0 - kr - kb);
            for (got, want) in [r, g, b].iter().zip(col) {
                assert!((got * 255.0 - want as f32).abs() < 2.5, "{col:?} -> {:?}", [r * 255.0, g * 255.0, b * 255.0]);
            }
        }
    }
}
