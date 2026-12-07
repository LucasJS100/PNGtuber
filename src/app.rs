//! Loop principal no Windows: microfone -> desenho -> NV12 -> OBS Virtual Camera,
//! com janela de prévia + menu de ajustes (mouse).
use crate::audio;
use crate::config::{Config, ConfigFile};
use crate::nv12::Converter;
use crate::render::Renderer;
use crate::ui::{self, Input, Status, Ui};
use crate::vcam::{OpenError, VirtualCam};
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

const FUNDOS: [(&str, &str); 10] = [
    ("galaxia", "Galáxia"),
    ("ceu", "Céu com nuvens"),
    ("hiperespaco", "Hiperespaço"),
    ("nebulosa", "Nebulosa"),
    ("roxo", "Roxo liso"),
    ("escuro", "Escuro"),
    ("verde", "Verde (chroma)"),
    ("azul", "Azul (chroma)"),
    ("magenta", "Magenta (chroma)"),
    ("cor", "Cor personalizada"),
];

fn exe_dir() -> std::path::PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(|| ".".into())
}

fn message_box(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_OK, MessageBoxW};
    let t: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    let c: Vec<u16> = "Olho Estelar".encode_utf16().chain(Some(0)).collect();
    unsafe { MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONWARNING) };
}

fn single_instance() -> bool {
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let n: Vec<u16> = "Local\\OlhoEstelarRust".encode_utf16().chain(Some(0)).collect();
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, n.as_ptr());
        !(h.is_null() || GetLastError() == ERROR_ALREADY_EXISTS)
    }
}

/// Usa o ícone embutido no .exe (estrela com olho) também na janela e na barra de tarefas.
fn set_window_icon(hwnd: *mut std::ffi::c_void) {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW, SendMessageW, WM_SETICON,
    };
    unsafe {
        let inst = GetModuleHandleW(std::ptr::null());
        for (kind, size) in [(ICON_BIG, 32), (ICON_SMALL, 16)] {
            let h = LoadImageW(inst, 1 as _, IMAGE_ICON, size, size, LR_DEFAULTCOLOR);
            if !h.is_null() {
                SendMessageW(hwnd as _, WM_SETICON, kind as usize, h as isize);
            }
        }
    }
}

/// Letras digitadas na janela (para o campo de nome dos presets).
static TYPED: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
struct TypedChars;
impl minifb::InputCallback for TypedChars {
    fn add_char(&mut self, c: u32) {
        if let Ok(mut v) = TYPED.lock() {
            if v.len() < 64 {
                v.push(c);
            }
        }
    }
}
fn typed_chars() -> Vec<u32> {
    TYPED.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default()
}

/// Abre a janela de prévia + menu.
fn open_window() -> Option<Window> {
    let mut wn = Window::new("Olho Estelar", ui::WIN_W, ui::WIN_H, WindowOptions::default()).ok()?;
    wn.set_input_callback(Box::new(TypedChars));
    wn.set_target_fps(0);
    set_window_icon(wn.get_window_handle());
    Some(wn)
}

/// Traz a janela para a frente (e tira de minimizada).
fn bring_to_front(hwnd: *mut std::ffi::c_void) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow};
    unsafe {
        if IsIconic(hwnd as _) != 0 {
            ShowWindow(hwnd as _, SW_RESTORE);
        }
        SetForegroundWindow(hwnd as _);
    }
}

fn log(msg: &str) {
    use std::io::Write;
    let p = exe_dir().join("olho.log");
    if std::fs::metadata(&p).map(|m| m.len() > 200_000).unwrap_or(false) {
        let _ = std::fs::remove_file(&p);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "[{secs}] {msg}");
    }
}

fn fundos_list(images: &[(String, std::path::PathBuf)]) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = FUNDOS.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    for (n, _) in images {
        v.push((format!("img:{n}"), format!("Imagem: {n}")));
    }
    v
}

pub fn run() {
    if !single_instance() {
        // já está rodando (talvez escondido na bandeja): mostra a janela dele
        if !crate::tray::wake_existing() {
            message_box("O Olho Estelar já está aberto.");
        }
        return;
    }
    unsafe { windows_sys::Win32::Media::timeBeginPeriod(1) };

    let dir = exe_dir();
    let img_dir = dir.join("fundos");
    let _ = std::fs::create_dir_all(&img_dir);
    let mut file = ConfigFile::new(dir.join("olho.toml"));
    let mut cfg: Config = file.load();
    let (mut w, mut h, mut fps) = (cfg.camera.largura, cfg.camera.altura, cfg.camera.fps);
    let mut frame_dur = Duration::from_secs_f64(1.0 / fps as f64);

    let mut renderer = Renderer::new(w, h, &cfg);
    renderer.images = crate::imgbg::list(&img_dir);
    let mut fundos = fundos_list(&renderer.images);
    let mut conv = Converter::new(&cfg.camera.matriz, &cfg.camera.faixa, cfg.camera.saturacao);
    let mut conv_key = (cfg.camera.matriz.clone(), cfg.camera.faixa.clone(), cfg.camera.saturacao);
    let mut nv12 = vec![0u8; (w * h * 3 / 2) as usize];

    let mut cam: Option<VirtualCam> = None;
    let mut cam_status = String::from("iniciando");
    let mut cam_retry = Instant::now();

    let rms = Arc::new(AtomicU32::new(0));
    let mut mic: Option<audio::Mic> = None;
    let mut mic_status = String::new();
    let mut mic_retry = Instant::now();
    let mut mic_wanted = cfg.microfone.clone();
    let mut mics = audio::list_names();
    let mut mic_beats = (0u32, Instant::now()); // último contador visto e quando mudou

    // janela com prévia + menu
    let mut ui = if cfg.camera.previa { Some(Ui::new()) } else { None };
    let mut buf = vec![0u32; ui::WIN_W * ui::WIN_H];
    // aberto pelo Windows na inicialização: começa só na bandeja
    let start_hidden = std::env::args().any(|a| a == "--bandeja");
    let mut win = if cfg.camera.previa && !start_hidden { open_window() } else { None };
    if start_hidden && ui.is_none() {
        ui = Some(Ui::new());
    }
    // mantém o registro de "iniciar com o Windows" apontando para este .exe
    let mut autostart = cfg.iniciar_com_windows;
    crate::tray::set_autostart(autostart);
    // ícone na área de notificação (fechar a janela deixa o app rodando lá)
    crate::tray::start();
    let mut tray_told = false;

    log(&format!("início: {w}x{h} @ {fps} fps, fundo {}, microfones: {:?}, imagens: {}", cfg.fundo, mics, renderer.images.len()));
    let test_secs: Option<f32> = std::env::var("OLHO_TEST_SECS").ok().and_then(|v| v.parse().ok());
    let start = Instant::now();
    let mut next = Instant::now();
    let mut last = Instant::now();
    let mut frame_no: u64 = 0;
    let mut last_poll = Instant::now();
    let mut last_scan = Instant::now();
    let mut last_ui = Instant::now() - Duration::from_secs(1);
    let mut dirty_since: Option<Instant> = None;
    let mut render_ms = 0.0f32;
    // troca de tamanho/FPS da câmera: espera os valores pararem de mudar um instante
    let mut size_pending: Option<Instant> = None;
    let mut was_down = false;
    let mut pressed_latch = false;
    let mut fake_ui = false;
    let mut reader = crate::input::Reader::new();
    // presets salvos (pasta presets/ ao lado do .exe)
    let preset_dir = dir.join("presets");
    let mut presets = crate::config::list_presets(&preset_dir);
    let mut preset_msg: Option<(String, Instant)> = None;
    // AFK
    let mut afk = false;
    let mut afk_seen = crate::afk::presses(0);
    let mut wave_seen = crate::afk::presses(1);
    let mut afk_muted: Option<(String, bool)> = None; // (microfone, estava_mudo antes) quando nós mutamos
    // microfone: confere de tempos em tempos se trocou/voltou
    let mut mic_check = Instant::now() + Duration::from_secs(4);
    // câmera: avisa na bandeja quando cai e quando volta
    let mut cam_was_ok = false;
    let mut cam_warned = false;
    let mut afk_msg: Option<String> = None;
    // captura de tecla: (0 = AFK, 1 = tchau)
    let mut capture: Option<(usize, crate::afk::Capture)> = None;
    let mut hk = [(cfg.afk_tecla, cfg.afk_mods), (cfg.tchau_tecla, cfg.tchau_mods)];
    crate::afk::set_hotkey(0, hk[0].0, hk[0].1);
    crate::afk::set_hotkey(1, hk[1].0, hk[1].1);
    // Ctrl+Alt+1…9 → presets
    let mut preset_keys_on: Option<bool> = None;
    let mut preset_seen = [0u32; 9];
    // desfazer: guarda o visual antes de cada "rodada" de mudanças
    let mut undo: Vec<crate::config::Config> = Vec::new();
    let mut prev_cfg = cfg.clone();
    let mut last_edit = Instant::now() - Duration::from_secs(10);
    let mut toggle_afk = false;

    loop {
        let now = Instant::now();
        let dt = (now - last).as_secs_f32();
        last = now;

        // ---- câmera virtual
        if cam.is_none() && now >= cam_retry {
            match VirtualCam::open(w, h, fps) {
                Ok(c) => {
                    cam = Some(c);
                    cam_status = format!("ligada {w}x{h} @ {fps}");
                    log("câmera virtual ligada");
                    if cam_warned {
                        cam_warned = false;
                        crate::tray::notify("Câmera virtual voltou", "O Olho Estelar está mandando imagem de novo.");
                    }
                    cam_was_ok = true;
                }
                Err(OpenError::InUse) => cam_status = "em uso — desligue a câmera virtual do OBS".into(),
                Err(OpenError::Other(e)) => {
                    log(&format!("câmera virtual: erro {e}"));
                    cam_status = format!("erro: {e}")
                }
            }
            cam_retry = now + Duration::from_secs(2);
            if cam.is_none() && cam_was_ok && !cam_warned {
                cam_warned = true;
                crate::tray::notify("A câmera virtual caiu", &format!("Câmera: {cam_status}. Vou tentando religar sozinho."));
            }
        }

        // ---- microfone
        // o microfone só é considerado "caído" se parar de mandar áudio por 3 s
        let mic_dead = match mic.as_ref() {
            None => true,
            Some(m) => {
                let b = m.beats.load(Ordering::Relaxed);
                if b != mic_beats.0 {
                    mic_beats = (b, now);
                }
                if now - mic_beats.1 > Duration::from_secs(3) {
                    let err = m.last_err.lock().ok().and_then(|e| e.clone()).unwrap_or_default();
                    log(&format!("microfone parou de mandar áudio; reabrindo ({err})"));
                    true
                } else {
                    false
                }
            }
        };
        // a cada 4 s: se o microfone pedido voltou (ou o padrão do Windows mudou), troca para ele
        let mut mic_switch = false;
        if now >= mic_check {
            mic_check = now + Duration::from_secs(4);
            if let (Some(m), Some(best)) = (mic.as_ref(), audio::resolve(&cfg.microfone)) {
                if best != m.name {
                    log(&format!("microfone mudou: {} -> {best}", m.name));
                    mic_switch = true;
                }
            }
            let l = audio::list_names();
            if l != mics {
                mics = l;
            }
        }
        if mic_switch || ((mic_dead || mic_wanted != cfg.microfone) && (now >= mic_retry || mic_wanted != cfg.microfone)) {
            mic = None;
            rms.store(0, Ordering::Relaxed);
            mic_wanted = cfg.microfone.clone();
            match audio::open(&cfg.microfone, rms.clone()) {
                Ok(m) => {
                    log(&format!("microfone: {}", m.name));
                    mic_status = m.name.clone();
                    mic_beats = (0, now);
                    mic = Some(m);
                }
                Err(e) => {
                    if !mic_status.starts_with("sem microfone") {
                        log(&format!("microfone: erro {e}"));
                    }
                    mic_status = format!("sem microfone ({e})")
                }
            }
            mic_retry = now + Duration::from_secs(2);
        }

        // ---- config e pasta de fundos
        if now - last_poll > Duration::from_millis(500) {
            last_poll = now;
            if let Some(c) = file.poll() {
                if c.camera.matriz != cfg.camera.matriz || c.camera.faixa != cfg.camera.faixa || c.camera.saturacao != cfg.camera.saturacao {
                    conv = Converter::new(&c.camera.matriz, &c.camera.faixa, c.camera.saturacao);
                }
                cfg = c;
            }
        }
        if now - last_scan > Duration::from_secs(3) {
            last_scan = now;
            let l = crate::imgbg::list(&img_dir);
            if l != renderer.images {
                renderer.images = l;
                renderer.retry_images();
                fundos = fundos_list(&renderer.images);
            }
        }

        // ---- ícone da bandeja e janela fechada
        if crate::tray::take_quit() {
            break;
        }
        if crate::tray::take_open() {
            match win.as_ref() {
                Some(wn) => bring_to_front(wn.get_window_handle()),
                None => {
                    win = open_window();
                    if ui.is_none() {
                        ui = Some(Ui::new());
                    }
                    last_ui = Instant::now() - Duration::from_secs(1);
                }
            }
        }
        if crate::tray::take_afk() {
            toggle_afk = true;
        }
        if crate::tray::take_wave() {
            renderer.wave();
        }
        crate::tray::set_afk(afk);
        if cfg.iniciar_com_windows != autostart {
            autostart = cfg.iniciar_com_windows;
            let ok = crate::tray::set_autostart(autostart);
            log(&format!("iniciar com o Windows: {} ({})", if autostart { "ligado" } else { "desligado" }, if ok { "ok" } else { "falhou" }));
        }
        if win.as_ref().map(|wn| !wn.is_open()).unwrap_or(false) {
            if cfg.bandeja {
                win = None;
                log("janela fechada: continua rodando na bandeja");
                if dirty_since.take().is_some() {
                    file.save(&cfg);
                }
                if !tray_told {
                    tray_told = true;
                    crate::tray::notify("O Olho Estelar continua ligado", "A webcam segue funcionando. Clique no ícone aqui para abrir de novo ou com o botão direito para sair.");
                }
            } else {
                break;
            }
        }

        // ---- janela: mouse e teclas
        let mut fake = fake_ui;
        let mut input = Input::default();
        if let Some(wn) = win.as_mut() {
            if !wn.is_open() {
                break;
            }
            if let Some((mx, my)) = wn.get_mouse_pos(MouseMode::Discard) {
                input.x = mx;
                input.y = my;
            } else {
                input.x = -1.0;
                input.y = -1.0;
            }
            let down = wn.get_mouse_down(MouseButton::Left);
            if down && !was_down {
                pressed_latch = true;
            }
            was_down = down;
            input.down = down;
            input.wheel = wn.get_scroll_wheel().map(|(_, y)| y).unwrap_or(0.0);
            let typing = ui.as_ref().map(|u| u.typing()).unwrap_or(false);
            fake |= !typing && wn.is_key_down(Key::T);
            let mut changed = false;
            let keys = if typing { Vec::new() } else { wn.get_keys_pressed(KeyRepeat::Yes) };
            let ctrl = wn.is_key_down(Key::LeftCtrl) || wn.is_key_down(Key::RightCtrl);
            for k in keys {
                match k {
                    Key::Z if ctrl => {
                        if let Some(c) = undo.pop() {
                            cfg = c;
                            prev_cfg = cfg.clone();
                            dirty_since = Some(now);
                        }
                    }
                    Key::F11 => {
                        if let Some(u) = ui.as_mut() {
                            u.full = !u.full;
                        }
                    }
                    Key::Escape => {
                        if let Some(u) = ui.as_mut() {
                            u.full = false;
                        }
                    }
                    Key::Equal | Key::NumPadPlus => { cfg.zoom *= 1.1; changed = true }
                    Key::Minus | Key::NumPadMinus => { cfg.zoom /= 1.1; changed = true }
                    Key::Left => { cfg.mover_x -= 0.02; changed = true }
                    Key::Right => { cfg.mover_x += 0.02; changed = true }
                    Key::Up => { cfg.mover_y -= 0.02; changed = true }
                    Key::Down => { cfg.mover_y += 0.02; changed = true }
                    Key::B => {
                        let i = fundos.iter().position(|f| f.0 == cfg.fundo).map(|i| (i + 1) % fundos.len()).unwrap_or(0);
                        cfg.fundo = fundos[i].0.clone();
                        changed = true
                    }
                    _ => {}
                }
            }
            if changed {
                cfg.sanitize();
                dirty_since = Some(now);
            }
        }

        // ---- controle / teclado / mouse (só lê quando uma pose está ligada)
        if cfg.pose != "nenhuma" {
            crate::input::start_raw();
            reader.poll(&mut renderer.input);
        } else {
            renderer.input = Default::default();
        }

        // ---- AFK: tecla de atalho, captura de tecla e mudo do microfone
        let want = [(cfg.afk_tecla, cfg.afk_mods), (cfg.tchau_tecla, cfg.tchau_mods)];
        if capture.is_none() && want != hk {
            hk = want;
            crate::afk::set_hotkey(0, hk[0].0, hk[0].1);
            crate::afk::set_hotkey(1, hk[1].0, hk[1].1);
        }
        let p = crate::afk::presses(0);
        if p != afk_seen {
            afk_seen = p;
            toggle_afk = true;
        }
        let p = crate::afk::presses(1);
        if p != wave_seen {
            wave_seen = p;
            renderer.wave();
        }
        if let Some((slot, c)) = capture.as_mut() {
            if let Some(r) = c.poll() {
                if let Some((vk, mods)) = r {
                    if *slot == 0 {
                        cfg.afk_tecla = vk;
                        cfg.afk_mods = mods;
                    } else {
                        cfg.tchau_tecla = vk;
                        cfg.tchau_mods = mods;
                    }
                    dirty_since = Some(now);
                }
                capture = None;
                hk = [(cfg.afk_tecla, cfg.afk_mods), (cfg.tchau_tecla, cfg.tchau_mods)];
                crate::afk::set_hotkey(0, hk[0].0, hk[0].1);
                crate::afk::set_hotkey(1, hk[1].0, hk[1].1);
                afk_seen = crate::afk::presses(0);
                wave_seen = crate::afk::presses(1);
            }
        }
        if std::mem::take(&mut toggle_afk) {
            afk = !afk;
            renderer.afk = afk;
            log(if afk { "AFK ligado" } else { "AFK desligado" });
            if afk && cfg.afk_mutar {
                let alvo = if cfg.afk_microfone.is_empty() { cfg.microfone.clone() } else { cfg.afk_microfone.clone() };
                match crate::afk::set_mic_mute(&alvo, true) {
                    Ok((name, was)) => {
                        afk_muted = Some((name.clone(), was));
                        afk_msg = Some(format!("Mutado: {name}"));
                    }
                    Err(e) => afk_msg = Some(format!("Não consegui mutar: {e}")),
                }
            } else if !afk {
                if let Some((name, was)) = afk_muted.take() {
                    if !was {
                        let _ = crate::afk::set_mic_mute(&name, false);
                    }
                    afk_msg = Some("Microfone desmutado.".into());
                }
            }
        }

        // ---- ajuste de cor mudou (pelo menu ou pelo arquivo)
        if conv_key.0 != cfg.camera.matriz || conv_key.1 != cfg.camera.faixa || conv_key.2 != cfg.camera.saturacao {
            conv_key = (cfg.camera.matriz.clone(), cfg.camera.faixa.clone(), cfg.camera.saturacao);
            conv = Converter::new(&conv_key.0, &conv_key.1, conv_key.2);
        }

        // ---- atalhos de preset (Ctrl+Alt+1…9)
        if preset_keys_on != Some(cfg.atalhos_presets) && capture.is_none() {
            preset_keys_on = Some(cfg.atalhos_presets);
            for i in 0..9 {
                let (vk, mods) = if cfg.atalhos_presets { (0x31 + i as u32, 0x0002 | 0x0001) } else { (0, 0) };
                crate::afk::set_hotkey(2 + i, vk, mods);
                preset_seen[i] = crate::afk::presses(2 + i);
            }
        }
        for i in 0..9 {
            let p = crate::afk::presses(2 + i);
            if p != preset_seen[i] {
                preset_seen[i] = p;
                if let Some((n, pc)) = presets.get(i) {
                    cfg = crate::config::apply_preset(pc, &cfg);
                    dirty_since = Some(now);
                    preset_msg = Some((format!("Usando \"{n}\"."), now));
                    log(&format!("preset por atalho: {n}"));
                    if win.is_none() {
                        crate::tray::notify("Preset trocado", &format!("Usando \"{n}\"."));
                    }
                }
            }
        }

        // ---- desfazer: cada "rodada" de mudanças (separadas por 0,8 s) vira um passo
        if cfg != prev_cfg {
            if now - last_edit > Duration::from_millis(800) {
                undo.push(prev_cfg.clone());
                if undo.len() > 40 {
                    undo.remove(0);
                }
            }
            last_edit = now;
            prev_cfg = cfg.clone();
        }

        // ---- tamanho/FPS da câmera mudou: refaz o desenho e reabre a câmera virtual
        let want = (cfg.camera.largura, cfg.camera.altura, cfg.camera.fps);
        if want != (w, h, fps) {
            let t0 = *size_pending.get_or_insert(now);
            if now - t0 > Duration::from_millis(600) {
                size_pending = None;
                (w, h, fps) = want;
                frame_dur = Duration::from_secs_f64(1.0 / fps as f64);
                next = now;
                renderer = Renderer::new(w, h, &cfg);
                renderer.afk = afk;
                renderer.images = crate::imgbg::list(&img_dir);
                nv12 = vec![0u8; (w * h * 3 / 2) as usize];
                cam = None; // fecha a câmera virtual e abre de novo já no tamanho novo
                cam_retry = now;
                log(&format!("câmera: novo tamanho {w}x{h} @ {fps} fps"));
            }
        } else {
            size_pending = None;
        }

        // ---- desenha + envia
        let r0 = Instant::now();
        let level = f32::from_bits(rms.load(Ordering::Relaxed));
        renderer.render(dt, level, fake, &cfg);
        conv.convert(renderer.frame.data(), w as usize, h as usize, &mut nv12);
        if let Some(c) = cam.as_mut() {
            c.send(&nv12, (start.elapsed().as_nanos() / 100) as u64);
        }
        render_ms = render_ms * 0.95 + r0.elapsed().as_secs_f32() * 1000.0 * 0.05;

        // ---- menu: rápido com a janela em foco, devagar no fundo
        if let (Some(wn), Some(u)) = (win.as_mut(), ui.as_mut()) {
            let interval = if wn.is_active() { Duration::from_millis(30) } else { Duration::from_millis(200) };
            if now - last_ui >= interval {
                last_ui = now;
                input.pressed = std::mem::take(&mut pressed_latch);
                let note = if let Some(e) = &file.error {
                    Some(e.clone())
                } else if let Some(e) = &renderer.img_error {
                    Some(format!("Fundo de imagem: {e}"))
                } else if size_pending.is_some() {
                    Some("Mudando o tamanho da câmera...".to_string())
                } else {
                    None
                };
                let afk_key_name = if cfg.afk_tecla == 0 { String::new() } else { crate::afk::key_name(cfg.afk_tecla, cfg.afk_mods) };
                let wave_key_name = if cfg.tchau_tecla == 0 { String::new() } else { crate::afk::key_name(cfg.tchau_tecla, cfg.tchau_mods) };
                let preset_rows: Vec<(String, bool)> =
                    presets.iter().map(|(n, p)| (n.clone(), crate::config::apply_preset(p, &cfg) == cfg)).collect();
                if preset_msg.as_ref().map(|m| m.1.elapsed() > Duration::from_secs(4)).unwrap_or(false) {
                    preset_msg = None;
                }
                let st = Status {
                    cam: &cam_status,
                    cam_ok: cam.is_some(),
                    mic: &mic_status,
                    mic_ok: mic.is_some(),
                    meter: renderer.meter,
                    ms: render_ms,
                    note: note.as_deref(),
                    mics: &mics,
                    fundos: &fundos,
                    pad: if cfg.pose == "nenhuma" { None } else { Some(reader.pad_connected()) },
                    raw_ok: cfg.pose == "nenhuma" || reader.raw_ok(),
                    pose_ms: renderer.pose.ms,
                    afk,
                    afk_key: &afk_key_name,
                    capturing: capture.as_ref().map(|c| c.0 as u8),
                    wave_key: &wave_key_name,
                    hotkey_ok: crate::afk::hotkey_ok(),
                    afk_msg: afk_msg.as_deref(),
                    presets: &preset_rows,
                    can_undo: !undo.is_empty(),
                    preset_keys: cfg.atalhos_presets,
                    preset_msg: preset_msg.as_ref().map(|m| m.0.as_str()),
                };
                u.chars.extend(typed_chars());
                let mut act = u.frame(input, &renderer.frame, &mut cfg, &st);
                fake_ui = act.fake_talk;
                if act.changed {
                    dirty_since = Some(now);
                }
                if act.afk_toggle {
                    toggle_afk = true;
                }
                if let Some(n) = act.preset_save.take() {
                    match crate::config::save_preset(&preset_dir, &n, &cfg) {
                        Ok(n) => preset_msg = Some((format!("Preset \"{n}\" salvo."), now)),
                        Err(e) => preset_msg = Some((format!("Não consegui salvar: {e}"), now)),
                    }
                    presets = crate::config::list_presets(&preset_dir);
                }
                if let Some(n) = act.preset_apply.take() {
                    if let Some((_, p)) = presets.iter().find(|p| p.0 == n) {
                        cfg = crate::config::apply_preset(p, &cfg);
                        dirty_since = Some(now);
                        preset_msg = Some((format!("Usando \"{n}\"."), now));
                        log(&format!("preset aplicado: {n}"));
                    }
                }
                if act.undo {
                    if let Some(c) = undo.pop() {
                        cfg = c;
                        prev_cfg = cfg.clone();
                        dirty_since = Some(now);
                    }
                }
                if let Some(n) = act.preset_overwrite.take() {
                    match crate::config::save_preset(&preset_dir, &n, &cfg) {
                        Ok(n) => preset_msg = Some((format!("Preset \"{n}\" atualizado."), now)),
                        Err(e) => preset_msg = Some((format!("Não consegui salvar: {e}"), now)),
                    }
                    presets = crate::config::list_presets(&preset_dir);
                }
                if let Some(n) = act.preset_delete.take() {
                    crate::config::delete_preset(&preset_dir, &n);
                    presets = crate::config::list_presets(&preset_dir);
                    preset_msg = Some((format!("Preset \"{n}\" apagado."), now));
                }
                if act.wave {
                    renderer.wave();
                }
                if let Some(slot) = act.capture_key {
                    if capture.is_some() {
                        capture = None;
                        crate::afk::set_hotkey(0, hk[0].0, hk[0].1);
                        crate::afk::set_hotkey(1, hk[1].0, hk[1].1);
                    } else {
                        // solta as teclas atuais para conseguir ler a nova
                        for i in 0..crate::afk::SLOTS {
                            crate::afk::set_hotkey(i, 0, 0);
                        }
                        preset_keys_on = None;
                        capture = Some((slot as usize, crate::afk::Capture::new()));
                    }
                }
                if let Some(slot) = act.clear_key {
                    capture = None;
                    if slot == 0 {
                        cfg.afk_tecla = 0;
                        cfg.afk_mods = 0;
                    } else {
                        cfg.tchau_tecla = 0;
                        cfg.tchau_mods = 0;
                    }
                    dirty_since = Some(now);
                }
                if act.refresh_lists {
                    mics = audio::list_names();
                }
                if act.open_config {
                    file.save(&cfg);
                    let _ = std::process::Command::new("notepad.exe").arg(&file.path).spawn();
                }
                if act.open_folder {
                    let _ = std::process::Command::new("explorer.exe").arg(&img_dir).spawn();
                }
                u.to_buffer(&mut buf);
                let _ = wn.update_with_buffer(&buf, ui::WIN_W, ui::WIN_H);
            } else {
                wn.update();
            }
        }
        if let Some(t0) = dirty_since {
            if now - t0 > Duration::from_millis(800) {
                file.save(&cfg);
                dirty_since = None;
            }
        }

        // ---- ritmo fixo
        frame_no += 1;
        if let Some(ts) = test_secs {
            if start.elapsed().as_secs_f32() > ts {
                log(&format!("teste: {frame_no} quadros em {:.1}s, desenho+nv12 {:.2} ms, câmera: {cam_status}, mic: {mic_status}", start.elapsed().as_secs_f32(), render_ms));
                break;
            }
        }
        next += frame_dur;
        let now2 = Instant::now();
        if next > now2 {
            std::thread::sleep(next - now2);
        } else if now2 - next > frame_dur * 3 {
            next = now2;
        }
    }

    if dirty_since.is_some() {
        file.save(&cfg);
    }
    // saindo durante o AFK: devolve o microfone como estava
    if let Some((name, false)) = afk_muted.as_ref() {
        let _ = crate::afk::set_mic_mute(name, false);
    }
    for i in 0..crate::afk::SLOTS {
        crate::afk::set_hotkey(i, 0, 0);
    }
    crate::tray::remove();
    drop(cam);
    drop(mic);
    unsafe { windows_sys::Win32::Media::timeEndPeriod(1) };
}
