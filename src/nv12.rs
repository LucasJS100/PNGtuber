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
        let (yp, uv) = out.split_at_mut(w * h);
        let [yr, yg, yb] = self.y;
        for (i, px) in rgba.chunks_exact(4).enumerate() {
            let v = (yr * px[0] as i32 + yg * px[1] as i32 + yb * px[2] as i32 + self.y_off) >> 16;
            yp[i] = v.clamp(0, 255) as u8;
        }
        let [br, bg, bb] = self.cb;
        let [rr, rg, rb] = self.cr;
        let stride = w * 4;
        for j in 0..h / 2 {
            let r0 = &rgba[(j * 2) * stride..(j * 2 + 1) * stride];
            let r1 = &rgba[(j * 2 + 1) * stride..(j * 2 + 2) * stride];
            let o = &mut uv[j * w..(j + 1) * w];
            for i in 0..w / 2 {
                let a = i * 8;
                let r = r0[a] as i32 + r0[a + 4] as i32 + r1[a] as i32 + r1[a + 4] as i32;
                let g = r0[a + 1] as i32 + r0[a + 5] as i32 + r1[a + 1] as i32 + r1[a + 5] as i32;
                let b = r0[a + 2] as i32 + r0[a + 6] as i32 + r1[a + 2] as i32 + r1[a + 6] as i32;
                // r,g,b são somas de 4 pixels -> divide por 4 junto com o >>16
                let u = ((br * r + bg * g + bb * b) >> 2) + (128 << 16) + 32768;
                let v = ((rr * r + rg * g + rb * b) >> 2) + (128 << 16) + 32768;
                o[i * 2] = (u >> 16).clamp(0, 255) as u8;
                o[i * 2 + 1] = (v >> 16).clamp(0, 255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
