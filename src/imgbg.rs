//! Fundos de imagem (pasta "fundos"): carrega png/jpg, amplia/reduz com Lanczos3
//! para cobrir a tela (com margem para o movimento lento), nitidez leve quando amplia,
//! escurecimento opcional e granulado de filme barato (tile de ruído).
use std::path::{Path, PathBuf};
use tiny_skia::Pixmap;

pub const MARGIN: f32 = 1.06; // 6% a mais para poder "passear"

pub fn list(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| {
                    matches!(
                        p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
                        Some("png") | Some("jpg") | Some("jpeg")
                    )
                })
                .filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(|s| (s.to_string(), p.clone())))
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    v
}

/// Decodifica para RGBA8 (não pré-multiplicado).
fn decode(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let is_png = bytes.starts_with(&[0x89, b'P', b'N', b'G']);
    if is_png {
        let p = Pixmap::decode_png(&bytes).map_err(|e| format!("png: {e}"))?;
        // tiny-skia devolve pré-multiplicado; fundos são opacos, então serve direto
        Ok((p.width(), p.height(), p.take()))
    } else {
        use zune_jpeg::zune_core::{colorspace::ColorSpace, options::DecoderOptions};
        let opts = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
        let mut d = zune_jpeg::JpegDecoder::new_with_options(&bytes[..], opts);
        let px = d.decode().map_err(|e| format!("jpg: {e:?}"))?;
        let info = d.info().ok_or("jpg sem cabeçalho")?;
        Ok((info.width as u32, info.height as u32, px))
    }
}

fn resize_cover(w: u32, h: u32, src: Vec<u8>, tw: u32, th: u32) -> Result<Vec<u8>, String> {
    use fast_image_resize as fr;
    let src_img = fr::images::Image::from_vec_u8(w, h, src, fr::PixelType::U8x4).map_err(|e| e.to_string())?;
    let mut dst = fr::images::Image::new(tw, th, fr::PixelType::U8x4);
    let opts = fr::ResizeOptions::new()
        .resize_alg(fr::ResizeAlg::Convolution(fr::FilterType::Lanczos3))
        .fit_into_destination(Some((0.5, 0.5)));
    fr::Resizer::new().resize(&src_img, &mut dst, &opts).map_err(|e| e.to_string())?;
    Ok(dst.into_vec())
}

/// Máscara de nitidez simples (raio 1) — usada só quando a imagem foi ampliada.
fn sharpen(px: &mut [u8], w: usize, h: usize, amount: f32) {
    let src = px.to_vec();
    let k = (amount * 256.0) as i32;
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let i = (y * w + x) * 4;
            for c in 0..3 {
                let s = |dx: isize, dy: isize| src[(((y as isize + dy) as usize) * w + (x as isize + dx) as usize) * 4 + c] as i32;
                let blur = (s(-1, 0) + s(1, 0) + s(0, -1) + s(0, 1) + 4 * s(0, 0)) / 8;
                let v = s(0, 0) + ((s(0, 0) - blur) * k >> 8);
                px[i + c] = v.clamp(0, 255) as u8;
            }
            px[i + 3] = 255;
        }
    }
}

pub struct ImageBg {
    pub key: String,
    original: Vec<u8>, // já redimensionada, sem escurecer
    pub pix: Pixmap,   // pronta para desenhar (escurecida)
    darken: f32,
    noise: Vec<i8>,
    seed: u32,
}

const NT: usize = 128;

impl ImageBg {
    pub fn load(key: &str, path: &Path, w: u32, h: u32, darken: f32) -> Result<Self, String> {
        let (iw, ih, rgba) = decode(path)?;
        let (tw, th) = (((w as f32) * MARGIN).ceil() as u32, ((h as f32) * MARGIN).ceil() as u32);
        let scale = (tw as f32 / iw as f32).max(th as f32 / ih as f32);
        let mut px = resize_cover(iw, ih, rgba, tw, th)?;
        for a in px.chunks_exact_mut(4) {
            a[3] = 255; // fundo sempre opaco
        }
        if scale > 1.3 {
            sharpen(&mut px, tw as usize, th as usize, (0.25 + (scale - 1.3) * 0.15).min(0.6));
        }
        let mut s = 0x1234_5678u32;
        let noise = (0..NT * NT)
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 17;
                s ^= s << 5;
                // distribuição ~triangular entre -12 e 12
                (((s & 0xff) as i32 + ((s >> 8) & 0xff) as i32 - 255) / 21) as i8
            })
            .collect();
        let mut bg = ImageBg { key: key.into(), original: px, pix: Pixmap::new(tw, th).unwrap(), darken: -1.0, noise, seed: 1 };
        bg.set_darken(darken);
        Ok(bg)
    }

    pub fn set_darken(&mut self, d: f32) {
        if (d - self.darken).abs() < 0.004 {
            return;
        }
        self.darken = d;
        let k = ((1.0 - d) * 256.0) as u32;
        let dst = self.pix.data_mut();
        for (o, s) in dst.chunks_exact_mut(4).zip(self.original.chunks_exact(4)) {
            o[0] = ((s[0] as u32 * k) >> 8) as u8;
            o[1] = ((s[1] as u32 * k) >> 8) as u8;
            o[2] = ((s[2] as u32 * k) >> 8) as u8;
            o[3] = 255;
        }
    }

    /// Desenha no quadro. `drift` liga o movimento lento; `t` em segundos.
    pub fn draw(&self, frame: &mut Pixmap, t: f32, drift: bool) {
        let (fw, fh) = (frame.width() as f32, frame.height() as f32);
        let (mx, my) = (self.pix.width() as f32 - fw, self.pix.height() as f32 - fh);
        if drift {
            let ox = (0.5 + 0.5 * (t * 0.045).sin()) * mx;
            let oy = (0.5 + 0.5 * (t * 0.031 + 1.3).cos()) * my;
            // deslocamento sub-pixel: os pesos são iguais para a imagem toda, então cada linha
            // vira duas misturas simples de bytes (vertical e horizontal), em 16 bits
            let (ix, iy) = (ox.floor() as usize, oy.floor() as usize);
            let (fx, fy) = (((ox - ix as f32) * 256.0) as u16, ((oy - iy as f32) * 256.0) as u16);
            let mix = |o: &mut [u8], a: &[u8], b: &[u8], f: u16| {
                for ((o, a), b) in o.iter_mut().zip(a).zip(b) {
                    *o = ((*a as u16 * (256 - f) + *b as u16 * f + 128) >> 8) as u8;
                }
            };
            let (sw, sh) = (self.pix.width() as usize, self.pix.height() as usize);
            let src = self.pix.data();
            let n = frame.width() as usize * 4;
            // na borda direita não existe vizinho: usa o próprio pixel (o peso dele já é zero)
            let dx = if ix * 4 + n < sw * 4 { 4 } else { 0 };
            let mut linha = vec![0u8; n + dx];
            for (y, o) in frame.data_mut().chunks_exact_mut(n).enumerate() {
                let i0 = ((iy + y) * sw + ix) * 4;
                let i1 = ((iy + y + 1).min(sh - 1) * sw + ix) * 4;
                mix(&mut linha, &src[i0..i0 + n + dx], &src[i1..i1 + n + dx], fy);
                mix(o, &linha, &linha[dx..], fx);
            }
        } else {
            // recorte central, cópia direta (mais barato)
            let (x0, y0) = ((mx / 2.0) as usize, (my / 2.0) as usize);
            let sw = self.pix.width() as usize * 4;
            let fwb = frame.width() as usize * 4;
            let src = self.pix.data();
            let fh_px = frame.height() as usize;
            let dst = frame.data_mut();
            for y in 0..fh_px {
                let s0 = (y0 + y) * sw + x0 * 4;
                dst[y * fwb..(y + 1) * fwb].copy_from_slice(&src[s0..s0 + fwb]);
            }
        }
    }

    /// Clareia o quadro inteiro (luz "acendendo" com a voz).
    pub fn brighten(frame: &mut Pixmap, add: [u8; 3]) {
        // blocos de 16 pixels: o compilador soma 16 bytes por vez
        let mut soma = [0u8; 64];
        for px in soma.chunks_exact_mut(4) {
            px[..3].copy_from_slice(&add);
        }
        for bloco in frame.data_mut().chunks_mut(64) {
            for (v, s) in bloco.iter_mut().zip(&soma) {
                *v = v.saturating_add(*s);
            }
        }
    }

    /// Granulado de filme: soma um ladrilho de ruído com deslocamento aleatório.
    pub fn grain(&mut self, frame: &mut Pixmap, strength: f32) {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let (ox, oy) = ((self.seed >> 8) as usize % NT, (self.seed >> 20) as usize % NT);
        let k = (strength * 256.0) as i32;
        let w = frame.width() as usize;
        let d = frame.data_mut();
        // ruído da linha já na força certa e repetido nos 3 canais (alfa = 0)
        let mut row_n = [0i16; NT * 4];
        for (y, line) in d.chunks_exact_mut(w * 4).enumerate() {
            let nr = &self.noise[((y + oy) % NT) * NT..((y + oy) % NT) * NT + NT];
            for (i, v) in row_n.chunks_exact_mut(4).enumerate() {
                let n = ((nr[(i + ox) % NT] as i32 * k) >> 8) as i16;
                v[..3].copy_from_slice(&[n; 3]);
            }
            for bloco in line.chunks_mut(NT * 4) {
                for (v, n) in bloco.iter_mut().zip(&row_n) {
                    *v = (*v as i16 + n).clamp(0, 255) as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Com o deslocamento chegando na borda da imagem, o desenho não pode ler além do fim da linha
    /// (era o erro "index out of bounds … imgbg.rs:152" que derrubava o app com fundo de imagem).
    #[test]
    fn drift_na_borda_nao_estoura() {
        for (iw, ih) in [(64u32, 40u32), (70, 36), (64, 36), (65, 37)] {
            let bg = ImageBg { key: String::new(), original: vec![0; (iw * ih * 4) as usize], pix: Pixmap::new(iw, ih).unwrap(), darken: 0.0, noise: vec![0; NT * NT], seed: 1 };
            let mut frame = Pixmap::new(64, 36).unwrap();
            for i in 0..2000 {
                bg.draw(&mut frame, i as f32 * 0.37, true);
            }
        }
    }

    fn fundo(w: u32, h: u32) -> ImageBg {
        let (tw, th) = (((w as f32) * MARGIN).ceil() as u32, ((h as f32) * MARGIN).ceil() as u32);
        let original: Vec<u8> = (0..tw * th).flat_map(|i| [(i % tw * 7) as u8, (i / tw * 5) as u8, (i * 3) as u8, 255]).collect();
        let mut b = ImageBg { key: "t".into(), original, pix: Pixmap::new(tw, th).unwrap(), darken: -1.0, noise: vec![5; NT * NT], seed: 1 };
        b.set_darken(0.0);
        b
    }

    /// O passeio encosta na borda da imagem de tempos em tempos (foi o que derrubava o app).
    #[test]
    fn movimento_nunca_passa_da_borda() {
        for (w, h) in [(1920, 1080), (322, 240), (240, 426)] {
            let bg = fundo(w, h);
            let mut f = Pixmap::new(w, h).unwrap();
            // instantes em que o seno vale exatamente 1 (borda direita) e o cosseno 1 (borda de baixo)
            let passo = if w == 1920 { 97.0 } else { 0.5 };
            let bordas = [std::f32::consts::FRAC_PI_2 / 0.045, (std::f32::consts::TAU - 1.3) / 0.031];
            for t in bordas.into_iter().chain((0..1200).map(|i| i as f32 * passo).take(if w == 1920 { 40 } else { 1200 })) {
                bg.draw(&mut f, t, true);
            }
            assert!(f.data().chunks_exact(4).all(|p| p[3] == 255));
        }
    }

    /// Granulado e clarear mexem só na cor, nunca no alfa, e não estouram.
    #[test]
    fn granulado_e_clarear() {
        let mut bg = fundo(322, 240);
        let mut f = Pixmap::new(322, 240).unwrap();
        f.fill(tiny_skia::Color::from_rgba8(252, 100, 0, 255));
        bg.grain(&mut f, 1.0);
        assert!(f.data().chunks_exact(4).all(|p| p == [255, 105, 5, 255]));
        ImageBg::brighten(&mut f, [10, 10, 1]);
        assert!(f.data().chunks_exact(4).all(|p| p == [255, 115, 6, 255]));
    }
}
