//! Sons curtos do AFK (ligar, desligar e o bipe enquanto está AFK).
//! Os sons são gerados pelo próprio app (sem arquivos) e tocam pela saída de som padrão do Windows.

/// Qual som tocar.
#[derive(Clone, Copy)]
pub enum Som {
    Liga,
    Desliga,
    Bipe,
}

/// Notas (frequência em Hz, duração em s) de cada som.
fn notas(s: Som) -> &'static [(f32, f32)] {
    match s {
        Som::Liga => &[(660.0, 0.09), (990.0, 0.14)],
        Som::Desliga => &[(990.0, 0.09), (560.0, 0.16)],
        Som::Bipe => &[(1320.0, 0.06)],
    }
}

/// WAV (16 bits, mono, 22050 Hz) com as notas, cada uma com entrada e saída suaves (sem estalo).
pub fn wav(s: Som, volume: f32) -> Vec<u8> {
    const SR: u32 = 22050;
    let amp = 0.6 * volume.clamp(0.0, 1.0) * i16::MAX as f32;
    let mut pcm: Vec<i16> = Vec::new();
    for &(f, dur) in notas(s) {
        let n = (dur * SR as f32) as usize;
        let fade = (0.012 * SR as f32) as usize;
        for i in 0..n {
            let env = (i.min(n - 1 - i) as f32 / fade as f32).min(1.0);
            let t = i as f32 / SR as f32;
            // seno com um pouco da oitava: soa mais "sino" e menos apito
            let v = (std::f32::consts::TAU * f * t).sin() * 0.8 + (std::f32::consts::TAU * 2.0 * f * t).sin() * 0.2;
            pcm.push((v * env * amp) as i16);
        }
    }
    let data = (pcm.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // mono
    b.extend_from_slice(&SR.to_le_bytes());
    b.extend_from_slice(&(SR * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for v in pcm {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::sync::Mutex;
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

    // o Windows lê o som da memória enquanto toca: os sons ficam guardados aqui
    static CACHE: Mutex<Option<(u32, [Vec<u8>; 3])>> = Mutex::new(None);

    pub fn tocar(s: Som, volume: f32) {
        let key = (volume.clamp(0.0, 1.0) * 1000.0) as u32;
        let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if g.as_ref().map(|c| c.0) != Some(key) {
            // volume mudou: para o que estiver tocando antes de trocar a memória
            unsafe { PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0) };
            *g = Some((key, [wav(Som::Liga, volume), wav(Som::Desliga, volume), wav(Som::Bipe, volume)]));
        }
        let buf = &g.as_ref().unwrap().1[s as usize];
        unsafe { PlaySoundW(buf.as_ptr() as *const u16, std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn tocar(_s: Som, _volume: f32) {}
}

/// Toca o som sem travar o app (volume de 0 a 1).
pub fn tocar(s: Som, volume: f32) {
    if volume > 0.0 {
        imp::tocar(s, volume);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wav_valido() {
        for s in [Som::Liga, Som::Desliga, Som::Bipe] {
            let b = wav(s, 0.5);
            assert_eq!(&b[0..4], b"RIFF");
            let data = u32::from_le_bytes(b[40..44].try_into().unwrap()) as usize;
            assert_eq!(b.len(), 44 + data);
            assert!(data > 1000);
        }
    }
}
