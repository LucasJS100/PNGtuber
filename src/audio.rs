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

// ---------------------------------------------------------------- thread do microfone
// Abrir o microfone e procurar os dispositivos (o Wave Link cria vários) pode levar
// dezenas de milissegundos. Por isso tudo isso roda numa thread separada, e a parte
// que desenha a câmera só lê o volume e o status prontos.

/// Estado do microfone compartilhado com o resto do app.
pub struct MicShared {
    /// volume (RMS) atual, em bits de f32
    pub level: Arc<AtomicU32>,
    /// microfone pedido (parte do nome; vazio = padrão do Windows)
    pub wanted: std::sync::Mutex<String>,
    /// texto para o menu e se está funcionando
    pub status: std::sync::Mutex<(String, bool)>,
    /// lista de microfones do Windows
    pub names: std::sync::Mutex<Vec<String>>,
    /// pede para atualizar a lista já
    pub refresh: std::sync::atomic::AtomicBool,
    pub quit: std::sync::atomic::AtomicBool,
}

pub fn start_worker(wanted: String, names: Vec<String>, log: fn(&str)) -> Arc<MicShared> {
    use std::time::{Duration, Instant};
    let sh = Arc::new(MicShared {
        level: Arc::new(AtomicU32::new(0)),
        wanted: std::sync::Mutex::new(wanted),
        status: std::sync::Mutex::new(("abrindo...".into(), false)),
        names: std::sync::Mutex::new(names),
        refresh: std::sync::atomic::AtomicBool::new(false),
        quit: std::sync::atomic::AtomicBool::new(false),
    });
    let s = sh.clone();
    let _ = std::thread::Builder::new().name("microfone".into()).spawn(move || {
        let mut mic: Option<Mic> = None;
        let mut opened_for: Option<String> = None; // pedido usado na última abertura
        let mut retry = Instant::now();
        let mut beats = (0u32, Instant::now()); // último contador visto e quando mudou
        let mut check = Instant::now() + Duration::from_secs(4);
        while !s.quit.load(Ordering::Relaxed) {
            let now = Instant::now();
            let wanted = s.wanted.lock().map(|w| w.clone()).unwrap_or_default();
            // o microfone só é considerado "caído" se parar de mandar áudio por 3 s
            let dead = match mic.as_ref() {
                None => true,
                Some(m) => {
                    let b = m.beats.load(Ordering::Relaxed);
                    if b != beats.0 {
                        beats = (b, now);
                    }
                    if now - beats.1 > Duration::from_secs(3) {
                        let err = m.last_err.lock().ok().and_then(|e| e.clone()).unwrap_or_default();
                        log(&format!("microfone parou de mandar áudio; reabrindo ({err})"));
                        true
                    } else {
                        false
                    }
                }
            };
            // a cada 4 s: se o microfone pedido voltou (ou o padrão do Windows mudou), troca
            let mut switch = false;
            if now >= check || s.refresh.swap(false, Ordering::Relaxed) {
                check = now + Duration::from_secs(4);
                if let (Some(m), Some(best)) = (mic.as_ref(), resolve(&wanted)) {
                    if best != m.name {
                        log(&format!("microfone mudou: {} -> {best}", m.name));
                        switch = true;
                    }
                }
                let l = list_names();
                if let Ok(mut n) = s.names.lock() {
                    if *n != l {
                        *n = l;
                    }
                }
            }
            let changed = opened_for.as_deref() != Some(wanted.as_str());
            if switch || changed || (dead && now >= retry) {
                mic = None;
                s.level.store(0, Ordering::Relaxed);
                opened_for = Some(wanted.clone());
                let st = match open(&wanted, s.level.clone()) {
                    Ok(m) => {
                        log(&format!("microfone: {}", m.name));
                        beats = (0, now);
                        let st = (m.name.clone(), true);
                        mic = Some(m);
                        st
                    }
                    Err(e) => {
                        let was_down = s.status.lock().map(|x| x.0.starts_with("sem microfone")).unwrap_or(false);
                        if !was_down {
                            log(&format!("microfone: erro {e}"));
                        }
                        (format!("sem microfone ({e})"), false)
                    }
                };
                if let Ok(mut x) = s.status.lock() {
                    *x = st;
                }
                retry = now + Duration::from_secs(2);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        drop(mic);
    });
    sh
}
