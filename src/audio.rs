//! Microfone (WASAPI via cpal): guarda o volume RMS das últimas ~1024 amostras.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

pub struct Mic {
    _stream: cpal::Stream,
    pub name: String,
    /// conta os blocos de áudio recebidos (se parar de subir, o microfone caiu)
    pub beats: Arc<AtomicU32>,
    /// último erro informado pelo driver (só para o log; nem todo erro derruba o áudio)
    pub last_err: Arc<std::sync::Mutex<Option<String>>>,
}

const WIN: usize = 1024;

struct Rms {
    ring: [f32; WIN],
    pos: usize,
    sum: f64,
    out: Arc<AtomicU32>,
    beats: Arc<AtomicU32>,
}

impl Rms {
    fn push(&mut self, v: f32) {
        let sq = v * v;
        self.sum += sq as f64 - self.ring[self.pos] as f64;
        self.ring[self.pos] = sq;
        self.pos = (self.pos + 1) % WIN;
    }
    fn publish(&mut self) {
        if self.pos == 0 {
            // recalcula a soma de vez em quando para não acumular erro
            self.sum = self.ring.iter().map(|&x| x as f64).sum();
        }
        let rms = (self.sum.max(0.0) / WIN as f64).sqrt() as f32;
        self.out.store(rms.to_bits(), Ordering::Relaxed);
    }
}

fn build<T>(
    dev: &cpal::Device,
    cfg: cpal::StreamConfig,
    out: Arc<AtomicU32>,
    beats: Arc<AtomicU32>,
    last_err: Arc<std::sync::Mutex<Option<String>>>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + Send + 'static,
    f32: FromSample<T>,
{
    let ch = cfg.channels.max(1) as usize;
    let mut st = Rms { ring: [0.0; WIN], pos: 0, sum: 0.0, out, beats };
    dev.build_input_stream::<T, _, _>(
        cfg,
        move |data: &[T], _| {
            for frame in data.chunks(ch) {
                // usa o canal mais alto (microfones mono em interface estéreo)
                let mut m = 0.0f32;
                for s in frame {
                    let v: f32 = s.to_sample::<f32>();
                    if v.abs() > m.abs() {
                        m = v;
                    }
                }
                st.push(m);
            }
            st.publish();
            st.beats.fetch_add(1, Ordering::Relaxed);
        },
        move |e| {
            if let Ok(mut l) = last_err.lock() {
                *l = Some(e.to_string());
            }
        },
        None,
    )
    .map_err(|e| e.to_string())
}

pub fn list_names() -> Vec<String> {
    let host = cpal::default_host();
    host.input_devices()
        .map(|d| d.filter_map(|x| x.description().ok().map(|n| n.name().to_string())).collect())
        .unwrap_or_default()
}

/// Nome do microfone que `open` escolheria agora (o pedido, ou o padrão do Windows se ele não existir).
pub fn resolve(wanted: &str) -> Option<String> {
    let host = cpal::default_host();
    let wanted_l = wanted.trim().to_lowercase();
    if !wanted_l.is_empty() {
        if let Ok(list) = host.input_devices() {
            for d in list {
                if let Ok(n) = d.description() {
                    if n.name().to_lowercase().contains(&wanted_l) {
                        return Some(n.name().to_string());
                    }
                }
            }
        }
    }
    host.default_input_device().and_then(|d| d.description().ok()).map(|n| n.name().to_string())
}

pub fn open(wanted: &str, out: Arc<AtomicU32>) -> Result<Mic, String> {
    let host = cpal::default_host();
    let wanted_l = wanted.trim().to_lowercase();
    let mut dev = None;
    if !wanted_l.is_empty() {
        if let Ok(list) = host.input_devices() {
            for d in list {
                if let Ok(n) = d.description() {
                    if n.name().to_lowercase().contains(&wanted_l) {
                        dev = Some(d);
                        break;
                    }
                }
            }
        }
    }
    let dev = match dev.or_else(|| host.default_input_device()) {
        Some(d) => d,
        None => return Err("nenhum microfone encontrado".into()),
    };
    let name = dev.description().map(|n| n.name().to_string()).unwrap_or_else(|_| "microfone".into());
    let sc = dev.default_input_config().map_err(|e| e.to_string())?;
    let cfg = sc.config();
    let beats = Arc::new(AtomicU32::new(0));
    let last_err = Arc::new(std::sync::Mutex::new(None));
    let (b, l) = (beats.clone(), last_err.clone());
    let stream = match sc.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(&dev, cfg, out, b, l),
        cpal::SampleFormat::I16 => build::<i16>(&dev, cfg, out, b, l),
        cpal::SampleFormat::U16 => build::<u16>(&dev, cfg, out, b, l),
        cpal::SampleFormat::I32 => build::<i32>(&dev, cfg, out, b, l),
        f => return Err(format!("formato de áudio não suportado: {f:?}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(Mic { _stream: stream, name, beats, last_err })
}
