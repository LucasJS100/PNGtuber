//! Loop principal no Windows: microfone -> desenho -> NV12 -> OBS Virtual Camera,
//! com janela de prévia + menu de ajustes (mouse).
use crate::audio;
use crate::config::{Config, ConfigFile};
use crate::nv12::Converter;
use crate::render::Renderer;
use crate::ui::{self, Input, Status, Ui};
use crate::vcam::{OpenError, VirtualCam};
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use std::sync::atomic::Ordering;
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

/// Garante uma cópia só do app. `wait`: quanto tempo esperar a cópia anterior terminar
/// de fechar (usado quando o app se reabre sozinho depois de um erro).
fn single_instance(wait: Duration) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let n: Vec<u16> = "Local\\OlhoEstelarRust".encode_utf16().chain(Some(0)).collect();
    let deadline = Instant::now() + wait;
    loop {
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, n.as_ptr());
            let exists = GetLastError() == ERROR_ALREADY_EXISTS;
            if !h.is_null() && !exists {
                return true; // o identificador fica aberto até o app fechar
            }
            if !h.is_null() {
                // sem soltar, a outra cópia nunca "termina de fechar" para nós
                CloseHandle(h);
            }
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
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
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let p = exe_dir().join("olho.log");
    if std::fs::metadata(&p).map(|m| m.len() > 200_000).unwrap_or(false) {
        // guarda o registro anterior em olho.log.old (em vez de apagar)
        let _ = std::fs::rename(&p, exe_dir().join("olho.log.old"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe { GetLocalTime(&mut t) };
        let _ = writeln!(
            f,
            "[{:04}-{:02}-{:02} {:02}:{:02}:{:02}] {msg}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
        );
    }
}

// ---------------------------------------------------------------- erros
// O app é compilado para fechar na hora em qualquer erro interno. Antes de fechar, este
// gancho anota o erro no olho.log, desmuta o microfone do AFK, tira o ícone da bandeja e
// abre o app de novo (a câmera virtual volta sozinha no programa da live).

const VERSION: &str = env!("CARGO_PKG_VERSION");
static STARTED_AT: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
/// a janela estava aberta? (para reabrir do mesmo jeito)
static WINDOW_SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// estava no AFK? (reabre ainda no AFK)
static AFK_NOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Quantas vezes seguidas o app já se reabriu sozinho (argumento --reiniciado=N).
fn restart_count() -> u32 {
    std::env::args().find_map(|a| a.strip_prefix("--reiniciado=").and_then(|n| n.parse().ok())).unwrap_or(0)
}

fn install_crash_handler() {
    let _ = STARTED_AT.set(Instant::now());
    let restarts = restart_count();
    std::panic::set_hook(Box::new(move |info| {
        let p = info.payload();
        let msg = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "erro desconhecido".into());
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let th = std::thread::current().name().unwrap_or("sem nome").to_string();
        log(&format!("ERRO (v{VERSION}): {msg} — em {at}, thread {th}"));
        // o microfone do AFK continua mudo de propósito (você pode estar longe do PC):
        // avisa o vigia para não desmutar; a cópia nova continua no AFK
        if let Some(n) = muted_left_behind() {
            let _ = std::fs::write(state_path(), format!("mutado={n}\npid={}\nmanter=1\n", std::process::id()));
        }
        crate::tray::remove();
        let up = STARTED_AT.get().map(|t| t.elapsed().as_secs_f32()).unwrap_or(0.0);
        match crate::config::next_restart(restarts, up) {
            Some(n) => {
                if let Ok(exe) = std::env::current_exe() {
                    let mut c = std::process::Command::new(exe);
                    c.arg(format!("--reiniciado={n}"));
                    if !WINDOW_SHOWN.load(Ordering::Relaxed) {
                        c.arg("--bandeja");
                    }
                    if AFK_NOW.load(Ordering::Relaxed) {
                        c.arg("--afk");
                    }
                    match c.spawn() {
                        Ok(_) => log("reabrindo o app sozinho"),
                        Err(e) => log(&format!("não consegui reabrir o app: {e}")),
                    }
                }
            }
            None => {
                log("vários erros seguidos logo ao abrir: não vou reabrir sozinho");
                message_box("O Olho Estelar fechou por um erro várias vezes seguidas.\nOs detalhes estão no arquivo olho.log, na pasta do app.");
            }
        }
        // fecha já, sem a janela de "parou de funcionar" do Windows segurando o app aberto
        // (a câmera virtual fica com o último quadro até a cópia nova assumir)
        unsafe {
            use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
            TerminateProcess(GetCurrentProcess(), 3);
        }
    }));
}

// ---------------------------------------------------------------- microfone mutado pelo AFK
// O AFK muta o microfone no próprio Windows, e o Windows guarda esse mudo até depois de
// reiniciar. Para nunca deixar o microfone mudo por acidente (app fechado por erro, pelo
// Gerenciador de Tarefas ou com o PC desligando no meio do AFK), o app anota aqui qual
// microfone ele mutou e desfaz isso na próxima vez que abrir.

fn state_path() -> std::path::PathBuf {
    exe_dir().join("olho.estado")
}

/// Anota (ou apaga, com None) o microfone que o AFK deixou mudo.
fn remember_muted(name: Option<&str>) {
    let p = state_path();
    match name {
        Some(n) => {
            let _ = std::fs::write(&p, format!("mutado={n}\npid={}\n", std::process::id()));
        }
        None => {
            let _ = std::fs::remove_file(&p);
        }
    }
}

/// Microfone que ficou mudo pelo AFK numa execução anterior, se houver.
fn muted_left_behind() -> Option<String> {
    crate::config::parse_muted_state(&std::fs::read_to_string(state_path()).ok()?)
}

/// Chama o vigia: uma cópia pequena do app, sem janela, que espera este app fechar.
/// Se ele for fechado de repente no meio do AFK (Gerenciador de Tarefas, por exemplo),
/// o vigia desmuta o microfone na hora. Ele aparece como um segundo "Olho Estelar" no
/// Gerenciador de Tarefas enquanto você está no AFK e sai sozinho quando o AFK acaba.
fn spawn_guardian() {
    // abre por um intermediário que fecha logo em seguida: assim o vigia não fica
    // "pendurado" no app e "Finalizar tarefa" no app não leva o vigia junto
    // (numa thread, para abrir processos não atrasar nenhum quadro da câmera)
    std::thread::spawn(|| {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).arg(format!("--guardiao-abrir={}", std::process::id())).spawn();
        }
    });
}

/// Intermediário (--guardiao-abrir=PID): abre o vigia e fecha.
pub fn launch_guardian(pid: u32) {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).arg(format!("--guardiao={pid}")).spawn();
    }
}

/// O mudo anotado é desta execução do app?
fn state_is_from(s: &str, pid: u32) -> bool {
    crate::config::parse_muted_state(s).is_some() && crate::config::state_pid(s) == Some(pid)
}

/// Modo vigia (--guardiao=PID): espera o app fechar. Se ele deixou o microfone mudo e
/// não foi um reinício por erro, desmuta. Se o AFK acabar normalmente, só sai.
pub fn run_guardian(pid: u32) {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    let h = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if h.is_null() {
        return;
    }
    let closed = loop {
        match unsafe { WaitForSingleObject(h, 1000) } {
            WAIT_OBJECT_0 => break true,
            WAIT_TIMEOUT => {
                // o AFK acabou (ou outra execução assumiu): nada para vigiar
                let s = std::fs::read_to_string(state_path()).unwrap_or_default();
                if !state_is_from(&s, pid) {
                    break false;
                }
            }
            _ => break false,
        }
    };
    unsafe { CloseHandle(h) };
    if !closed {
        return;
    }
    let s = std::fs::read_to_string(state_path()).unwrap_or_default();
    if !state_is_from(&s, pid) || crate::config::state_keeps_muted(&s) {
        return; // já desmutou, ou caiu por erro e está reabrindo no AFK (continua mudo)
    }
    let Some(name) = crate::config::parse_muted_state(&s) else { return };
    match crate::afk::set_mic_mute(&name, false, true) {
        Ok((n, _)) => {
            remember_muted(None);
            log(&format!("o app foi fechado no meio do AFK: o vigia desmutou o microfone ({n})"));
        }
        Err(e) => log(&format!("o app foi fechado no meio do AFK e o vigia não conseguiu desmutar {name}: {e}")),
    }
}

/// Desmuta já (com limite de tempo) o microfone que o AFK tinha mutado.
/// Usado quando o Windows está desligando ou saindo da conta.
pub fn emergency_unmute() {
    let Some(name) = muted_left_behind() else { return };
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(crate::afk::set_mic_mute(&name, false, true));
    });
    if let Ok(Ok((n, _))) = rx.recv_timeout(Duration::from_secs(2)) {
        remember_muted(None);
        log(&format!("microfone desmutado antes de fechar: {n}"));
    }
}

/// Mensagem ao trocar de preset. Se o tamanho da câmera mudou, o programa da live ainda
/// está com o tamanho antigo combinado e a imagem pode chegar esticada até religar a câmera.
fn preset_text(name: &str, cfg: &Config, resized: bool) -> String {
    if resized {
        format!(
            "Usando \"{name}\". A câmera mudou para {}x{}: se a imagem ficar esticada, desligue e ligue a câmera no programa da live.",
            cfg.camera.largura, cfg.camera.altura
        )
    } else {
        format!("Usando \"{name}\".")
    }
}

/// Grava o olho.toml e leva as mudanças do visual para o preset em uso (se essa opção
/// estiver ligada). Assim o zoom e o resto que você ajusta ficam guardados no preset.
fn save_config(file: &mut ConfigFile, cfg: &mut Config, presets: &mut Vec<(String, Config)>, dir: &std::path::Path) {
    if !cfg.preset_ativo.is_empty() {
        match presets.iter().find(|p| p.0 == cfg.preset_ativo) {
            // o arquivo do preset sumiu (apagado por fora): não há mais preset em uso
            None => cfg.preset_ativo.clear(),
            Some((n, p)) => {
                if cfg.salvar_no_preset && crate::config::differs_from_preset(p, cfg) {
                    let n = n.clone();
                    match crate::config::save_preset(dir, &n, cfg) {
                        Ok(_) => {
                            *presets = crate::config::list_presets(dir);
                            log(&format!("preset \"{n}\" atualizado com as mudanças"));
                        }
                        Err(e) => log(&format!("não consegui atualizar o preset \"{n}\": {e}")),
                    }
                }
            }
        }
    }
    file.save(cfg);
}

fn fundos_list(images: &[(String, std::path::PathBuf)]) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = FUNDOS.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    v.extend(crate::estetica::LIST.iter().map(|(a, b)| (a.to_string(), b.to_string())));
    for (n, _) in images {
        v.push((format!("img:{n}"), format!("Imagem: {n}")));
    }
    v
}

pub fn run() {
    let restarted = restart_count() > 0;
    if !single_instance(if restarted { Duration::from_secs(10) } else { Duration::ZERO }) {
        // já está rodando (talvez escondido na bandeja): mostra a janela dele
        if !crate::tray::wake_existing() {
            message_box("O Olho Estelar já está aberto.");
        }
        return;
    }
    install_crash_handler();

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
    // o driver da OBS Virtual Camera existe? (sem ele, nenhum programa vê a câmera)
    let mut vcam_driver = crate::vcam::driver_installed();
    let mut vcam_driver_check = Instant::now() + Duration::from_secs(15);
    if !vcam_driver {
        log("OBS Virtual Camera não está instalada: instale o OBS Studio");
    }
    let mut cam_retry = Instant::now();

    // microfone: tudo numa thread própria (ver audio::start_worker)
    let mut mics = audio::list_names();
    let micw = audio::start_worker(cfg.microfone.clone(), mics.clone(), log);
    let rms = micw.level.clone();
    let mut mic_wanted = cfg.microfone.clone();
    let mut mic_status = String::new();
    let mut mic_ok = false;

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
    // avisos que esperam o ícone da bandeja ficar pronto
    let mut notices: Vec<(String, String)> = Vec::new();
    let mut next_notice = Instant::now();
    // o AFK deixou um microfone mudo da última vez (app fechou no meio): desmuta.
    // Tenta por até 1 minuto, porque logo depois de ligar o PC o microfone pode ainda não existir.
    let mut unmute_pending: Option<(String, u32, Instant)> = muted_left_behind().map(|n| (n, 0, Instant::now()));

    log(&format!("início v{VERSION}: {w}x{h} @ {fps} fps, fundo {}, microfones: {:?}, imagens: {}", cfg.fundo, mics, renderer.images.len()));
    if restarted {
        let extra = if std::env::args().any(|a| a == "--afk") { " Você continua no AFK." } else { "" };
        notices.push(("O Olho Estelar reabriu sozinho".into(), format!("Ele fechou por causa de um erro e voltou.{extra} Os detalhes ficaram no olho.log.")));
    }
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
    // pior quadro dos últimos 5 s (todo o trabalho do quadro, não só o desenho)
    let (mut worst_win, mut worst_ms, mut worst_reset) = (0.0f32, 0.0f32, Instant::now() + Duration::from_secs(5));
    let mut next_slow_log = Instant::now();
    // tempo de cada etapa (desenho, NV12, câmera) somado desde a última linha no log
    let mut etapas = [0.0f32; 3];
    let mut etapas_n = 0u32;
    let mut etapas_desde = Instant::now();
    let mut etapas_de = String::new();
    // troca de tamanho/FPS da câmera: espera os valores pararem de mudar um instante
    let mut size_pending: Option<Instant> = None;
    let mut was_down = false;
    let mut pressed_latch = false;
    let mut fake_ui = false;
    let mut reader = crate::input::Reader::new();
    // presets salvos (pasta presets/ ao lado do .exe)
    let preset_dir = dir.join("presets");
    let mut presets = crate::config::list_presets(&preset_dir);
    if !cfg.preset_ativo.is_empty() && !presets.iter().any(|p| p.0 == cfg.preset_ativo) {
        cfg.preset_ativo.clear(); // o preset em uso foi apagado com o app fechado
    }
    let mut preset_msg: Option<(String, Instant)> = None;
    // AFK
    let mut afk = false;
    let mut afk_seen = crate::afk::presses(0);
    let mut wave_seen = crate::afk::presses(1);
    let mut afk_muted: Option<(String, bool)> = None; // (microfone, estava_mudo antes) quando nós mutamos
    if std::env::args().any(|a| a == "--afk") {
        // reaberto depois de um erro no meio do AFK: continua AFK, com o microfone ainda mudo
        afk = true;
        renderer.afk = true;
        if let Some(n) = muted_left_behind() {
            remember_muted(Some(&n)); // anota com o número desta execução e tira o "manter"
            spawn_guardian();
            afk_muted = Some((n, false));
        }
        unmute_pending = None;
        log("continuando no AFK depois de reabrir");
    }
    // câmera: avisa na bandeja quando cai e quando volta
    let mut cam_was_ok = false;
    let mut cam_warned = false;
    // fechar e reabrir de propósito (mudança de tamanho) não é "cair": sem aviso nesse tempo
    let mut cam_quiet_until = Instant::now();
    // quantos programas estão lendo a câmera (conferido 1 vez por segundo) e desde quando ninguém lê
    let mut cam_readers: Option<u32> = None;
    let mut readers_check = Instant::now();
    let mut nobody_since: Option<Instant> = None;
    let mut economy = false;
    let mut afk_msg: Option<String> = None;
    let mut next_test_beep = Instant::now();
    // próximo bipe do AFK
    let mut next_beep = Instant::now() + Duration::from_secs_f32(cfg.afk_bipe.max(1.0));
    // captura de tecla: (0 = AFK, 1 = tchau)
    let mut capture: Option<(usize, crate::afk::Capture)> = None;
    let mut hk = [(cfg.afk_tecla, cfg.afk_mods), (cfg.tchau_tecla, cfg.tchau_mods)];
    crate::afk::set_hotkey(0, hk[0].0, hk[0].1);
    crate::afk::set_hotkey(1, hk[1].0, hk[1].1);
    // Ctrl+Alt+1…9 → presets
    let mut preset_keys_on: Option<(bool, usize)> = None; // (ligado, quantos presets)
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
            if cam.is_none() && cam_was_ok && !cam_warned && now >= cam_quiet_until {
                cam_warned = true;
                crate::tray::notify("A câmera virtual caiu", &format!("Câmera: {cam_status}. Vou tentando religar sozinho."));
            }
        }

        // ---- alguém está usando a câmera? (para o modo econômico e para mostrar no menu)
        if now >= readers_check {
            readers_check = now + Duration::from_secs(1);
            let r = cam.as_ref().and_then(|c| c.readers());
            if r.map(|n| n > 0) != cam_readers.map(|n| n > 0) {
                match r {
                    Some(0) => log("nenhum programa está usando a câmera virtual"),
                    Some(n) => log(&format!("a câmera virtual está sendo usada ({n} programa(s))")),
                    None => {}
                }
            }
            cam_readers = r;
            nobody_since = if r == Some(0) { Some(nobody_since.unwrap_or(now)) } else { None };
        }
        // modo econômico: janela na bandeja e ninguém lendo a câmera há 3 s → 2 quadros por segundo
        let eco = cfg.camera.economia && win.is_none() && nobody_since.map(|t| now - t > Duration::from_secs(3)).unwrap_or(false);
        if eco != economy {
            economy = eco;
            log(if eco { "modo econômico: ninguém usando a câmera, desenhando a 2 FPS" } else { "modo econômico desligado" });
            next = now; // volta ao ritmo normal sem tentar "alcançar" quadros perdidos
        }

        if !vcam_driver && now >= vcam_driver_check {
            vcam_driver_check = now + Duration::from_secs(15);
            vcam_driver = crate::vcam::driver_installed();
            if vcam_driver {
                log("OBS Virtual Camera encontrada");
            }
        }

        // ---- microfone (a thread do microfone faz o trabalho pesado)
        if mic_wanted != cfg.microfone {
            mic_wanted = cfg.microfone.clone();
            if let Ok(mut w) = micw.wanted.lock() {
                *w = mic_wanted.clone();
            }
        }
        if let Ok(st) = micw.status.lock() {
            if st.0 != mic_status {
                mic_status = st.0.clone();
            }
            mic_ok = st.1;
        }
        if let Ok(n) = micw.names.lock() {
            if *n != mics {
                mics = n.clone();
            }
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
                    save_config(&mut file, &mut cfg, &mut presets, &preset_dir);
                }
                if !tray_told {
                    tray_told = true;
                    crate::tray::notify("O Olho Estelar continua ligado", "A webcam segue funcionando. Clique no ícone aqui para abrir de novo ou com o botão direito para sair.");
                }
            } else {
                break;
            }
        }

        WINDOW_SHOWN.store(win.is_some(), Ordering::Relaxed);
        AFK_NOW.store(afk, Ordering::Relaxed);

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
            let shift = wn.is_key_down(Key::LeftShift) || wn.is_key_down(Key::RightShift);
            for k in keys {
                match k {
                    // teste: força um erro para conferir que o app se reabre sozinho
                    Key::F12 if ctrl && shift => panic!("teste de erro (Ctrl+Shift+F12)"),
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
            // aviso de que funcionou: som (ligar sobe, desligar desce) e, com a janela fechada, o balão
            if cfg.afk_som {
                crate::som::tocar(if afk { crate::som::Som::Liga } else { crate::som::Som::Desliga }, cfg.afk_volume);
            }
            next_beep = now + Duration::from_secs_f32(cfg.afk_bipe.max(1.0));
            if win.is_none() {
                notices.clear();
                notices.push(if afk {
                    ("AFK ligado".into(), "Olho fechado e microfone mudo até você voltar.".into())
                } else {
                    ("AFK desligado".into(), "Bem-vindo de volta!".into())
                });
                next_notice = now;
            }
            if afk && cfg.afk_mutar {
                let alvo = if cfg.afk_microfone.is_empty() { cfg.microfone.clone() } else { cfg.afk_microfone.clone() };
                match crate::afk::set_mic_mute(&alvo, true, false) {
                    Ok((name, was)) => {
                        if !was {
                            // anota antes de qualquer outra coisa e chama o vigia
                            remember_muted(Some(&name));
                            spawn_guardian();
                        }
                        afk_muted = Some((name.clone(), was));
                        afk_msg = Some(format!("Mutado: {name}"));
                    }
                    Err(e) => afk_msg = Some(format!("Não consegui mutar: {e}")),
                }
            } else if !afk {
                if let Some((name, was)) = afk_muted.take() {
                    let res = if was { Ok((name.clone(), true)) } else { crate::afk::set_mic_mute(&name, false, true) };
                    match res {
                        Ok(_) => {
                            remember_muted(None);
                            afk_msg = Some("Microfone desmutado.".into());
                        }
                        Err(e) => {
                            // fica anotado: tenta de novo daqui a pouco
                            log(&format!("não consegui desmutar {name}: {e}"));
                            afk_msg = Some(format!("Não consegui desmutar: {e}"));
                            unmute_pending = Some((name, 0, now + Duration::from_secs(5)));
                        }
                    }
                }
            }
        }
        // bipe de lembrete enquanto estiver AFK
        if afk && cfg.afk_bipe >= 1.0 && now >= next_beep {
            crate::som::tocar(crate::som::Som::Bipe, cfg.afk_volume);
            next_beep = now + Duration::from_secs_f32(cfg.afk_bipe);
        }
        // desmuta o que ficou mudo (execução anterior que fechou no AFK, ou falha ao voltar)
        if !afk {
            if let Some((name, tries, at)) = unmute_pending.take() {
                if now < at {
                    unmute_pending = Some((name, tries, at));
                } else {
                    match crate::afk::set_mic_mute(&name, false, true) {
                        Ok((n, _)) => {
                            remember_muted(None);
                            log(&format!("microfone que tinha ficado mudo pelo AFK foi desmutado: {n}"));
                            notices.push(("Microfone desmutado".into(), format!("\"{n}\" tinha ficado mudo pelo AFK quando o app fechou.")));
                        }
                        Err(_) if tries < 11 => unmute_pending = Some((name, tries + 1, now + Duration::from_secs(5))),
                        Err(e) => {
                            // desiste por agora (fica anotado para a próxima vez que o app abrir)
                            log(&format!("não consegui desmutar {name}: {e}"));
                            notices.push(("Confira o seu microfone".into(), format!("\"{name}\" pode estar mudo no Windows: {e}")));
                        }
                    }
                }
            }
        }
        // um aviso por vez (o Windows só mostra o último balão)
        if !notices.is_empty() && now >= next_notice && crate::tray::notify(&notices[0].0, &notices[0].1) {
            notices.remove(0);
            next_notice = now + Duration::from_secs(6);
        }

        // ---- ajuste de cor mudou (pelo menu ou pelo arquivo)
        if conv_key.0 != cfg.camera.matriz || conv_key.1 != cfg.camera.faixa || conv_key.2 != cfg.camera.saturacao {
            conv_key = (cfg.camera.matriz.clone(), cfg.camera.faixa.clone(), cfg.camera.saturacao);
            conv = Converter::new(&conv_key.0, &conv_key.1, conv_key.2);
        }

        // ---- atalhos de preset (Ctrl+Alt+1…9)
        // só pega Ctrl+Alt+N dos presets que existem (os outros números ficam livres)
        if preset_keys_on != Some((cfg.atalhos_presets, presets.len())) && capture.is_none() {
            preset_keys_on = Some((cfg.atalhos_presets, presets.len()));
            for i in 0..9 {
                let (vk, mods) = if cfg.atalhos_presets && i < presets.len() { (0x31 + i as u32, 0x0002 | 0x0001) } else { (0, 0) };
                crate::afk::set_hotkey(2 + i, vk, mods);
                preset_seen[i] = crate::afk::presses(2 + i);
            }
        }
        for i in 0..9 {
            let p = crate::afk::presses(2 + i);
            if p != preset_seen[i] {
                preset_seen[i] = p;
                if i < presets.len() {
                    // guarda no preset atual o que ainda não foi salvo antes de trocar
                    if dirty_since.take().is_some() {
                        save_config(&mut file, &mut cfg, &mut presets, &preset_dir);
                    }
                }
                if let Some((n, pc)) = presets.get(i) {
                    let size_before = (cfg.camera.largura, cfg.camera.altura);
                    cfg = crate::config::apply_preset(pc, &cfg);
                    cfg.preset_ativo = n.clone();
                    dirty_since = Some(now);
                    let resized = size_before != (cfg.camera.largura, cfg.camera.altura);
                    preset_msg = Some((preset_text(n, &cfg, resized), now));
                    log(&format!("preset por atalho: {n}"));
                    if win.is_none() || resized {
                        crate::tray::notify("Preset trocado", &preset_text(n, &cfg, resized));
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
                cam_quiet_until = now + Duration::from_secs(8);
                log(&format!("câmera: novo tamanho {w}x{h} @ {fps} fps"));
            }
        } else {
            size_pending = None;
        }

        // ---- desenha + envia
        let r0 = Instant::now();
        let level = f32::from_bits(rms.load(Ordering::Relaxed));
        // resumo no log a cada 10 minutos, ou quando muda o que está sendo desenhado
        let cena = format!("{w}x{h} @ {fps}, fundo {}, pose {}", cfg.fundo, cfg.pose);
        if cena != etapas_de || now - etapas_desde > Duration::from_secs(600) {
            // menos de 10 s é só passagem (escolhendo fundo no menu): não vale uma linha
            if etapas_n as f32 > fps as f32 * 10.0 {
                let [d, n, c] = etapas.map(|t| t / etapas_n as f32);
                log(&format!("desempenho ({etapas_de}): desenho {d:.1} + nv12 {n:.1} + câmera {c:.1} ms por quadro, média de {etapas_n} quadros"));
            }
            etapas = [0.0; 3];
            etapas_n = 0;
            etapas_desde = now;
            etapas_de = cena;
        }
        renderer.render(dt, level, fake, &cfg);
        let r1 = Instant::now();
        conv.convert(renderer.frame.data(), w as usize, h as usize, &mut nv12);
        let r2 = Instant::now();
        if let Some(c) = cam.as_mut() {
            c.send(&nv12, (start.elapsed().as_nanos() / 100) as u64);
        }
        if !economy {
            // no modo econômico o processador desacelera e a medida não vale
            for (soma, t) in etapas.iter_mut().zip([r1 - r0, r2 - r1, r2.elapsed()]) {
                *soma += t.as_secs_f32() * 1000.0;
            }
            etapas_n += 1;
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
                let preset_rows: Vec<(String, bool)> = presets.iter().map(|(n, _)| (n.clone(), *n == cfg.preset_ativo)).collect();
                // o preset em uso tem mudanças que ainda não foram para ele?
                let preset_changed = presets.iter().find(|p| p.0 == cfg.preset_ativo).map(|(_, p)| crate::config::differs_from_preset(p, &cfg)).unwrap_or(false);
                // mensagens longas (aviso da câmera) ficam mais tempo na tela
                if preset_msg.as_ref().map(|m| m.1.elapsed() > Duration::from_secs(if m.0.len() > 60 { 10 } else { 4 })).unwrap_or(false) {
                    preset_msg = None;
                }
                let cam_shown = if !vcam_driver {
                    "falta instalar o OBS Studio (driver da câmera)".to_string()
                } else if cam.is_some() && cam_readers == Some(0) {
                    format!("{cam_status} · ninguém usando")
                } else {
                    cam_status.clone()
                };
                let st = Status {
                    cam: &cam_shown,
                    cam_ok: cam.is_some() && vcam_driver,
                    mic: &mic_status,
                    mic_ok,
                    meter: renderer.meter,
                    ms: render_ms,
                    worst_ms,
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
                    preset_changed,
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
                        Ok(n) => {
                            preset_msg = Some((format!("Preset \"{n}\" salvo e em uso."), now));
                            cfg.preset_ativo = n;
                            dirty_since = Some(now);
                        }
                        Err(e) => preset_msg = Some((format!("Não consegui salvar: {e}"), now)),
                    }
                    presets = crate::config::list_presets(&preset_dir);
                }
                if let Some(n) = act.preset_apply.take() {
                    if dirty_since.take().is_some() {
                        save_config(&mut file, &mut cfg, &mut presets, &preset_dir);
                    }
                    if let Some((_, p)) = presets.iter().find(|p| p.0 == n) {
                        let size_before = (cfg.camera.largura, cfg.camera.altura);
                        cfg = crate::config::apply_preset(p, &cfg);
                        cfg.preset_ativo = n.clone();
                        dirty_since = Some(now);
                        let resized = size_before != (cfg.camera.largura, cfg.camera.altura);
                        preset_msg = Some((preset_text(&n, &cfg, resized), now));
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
                        Ok(n) => {
                            preset_msg = Some((format!("Preset \"{n}\" atualizado e em uso."), now));
                            cfg.preset_ativo = n;
                            dirty_since = Some(now);
                        }
                        Err(e) => preset_msg = Some((format!("Não consegui salvar: {e}"), now)),
                    }
                    presets = crate::config::list_presets(&preset_dir);
                }
                if let Some(n) = act.preset_delete.take() {
                    crate::config::delete_preset(&preset_dir, &n);
                    presets = crate::config::list_presets(&preset_dir);
                    if cfg.preset_ativo == n {
                        cfg.preset_ativo.clear();
                        dirty_since = Some(now);
                    }
                    preset_msg = Some((format!("Preset \"{n}\" apagado."), now));
                }
                if act.som_teste && now >= next_test_beep {
                    next_test_beep = now + Duration::from_millis(350);
                    crate::som::tocar(crate::som::Som::Bipe, cfg.afk_volume);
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
                    micw.refresh.store(true, Ordering::Relaxed);
                }
                if act.open_config {
                    save_config(&mut file, &mut cfg, &mut presets, &preset_dir);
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
                save_config(&mut file, &mut cfg, &mut presets, &preset_dir);
                dirty_since = None;
            }
        }

        // ---- tempo de trabalho deste quadro (para achar travadinhas)
        let work_ms = now.elapsed().as_secs_f32() * 1000.0;
        worst_win = worst_win.max(work_ms);
        if now >= worst_reset {
            worst_ms = worst_win;
            worst_win = 0.0;
            worst_reset = now + Duration::from_secs(5);
        }
        if work_ms > (frame_dur.as_secs_f32() * 3000.0).max(100.0) && now >= next_slow_log {
            log(&format!("quadro lento: {work_ms:.0} ms (o normal é {render_ms:.1} ms; {etapas_de}{})", if economy { ", modo econômico" } else { "" }));
            next_slow_log = now + Duration::from_secs(30);
        }

        // ---- ritmo fixo
        frame_no += 1;
        if let Some(ts) = test_secs {
            if start.elapsed().as_secs_f32() > ts {
                log(&format!("teste: {frame_no} quadros em {:.1}s, desenho+nv12 {:.2} ms, câmera: {cam_status}, mic: {mic_status}", start.elapsed().as_secs_f32(), render_ms));
                break;
            }
        }
        // (o sleep do Rust já usa o timer de alta precisão do Windows 10/11, então não
        // precisa mais pedir ao Windows para deixar o relógio do sistema inteiro mais rápido)
        let pace = if economy { Duration::from_millis(500) } else { frame_dur };
        next += pace;
        let now2 = Instant::now();
        if next > now2 {
            std::thread::sleep(next - now2);
        } else if now2 - next > pace * 3 {
            next = now2;
        }
    }

    if dirty_since.is_some() {
        save_config(&mut file, &mut cfg, &mut presets, &preset_dir);
    }
    // saindo durante o AFK: devolve o microfone como estava
    match afk_muted.as_ref() {
        Some((name, false)) => {
            if crate::afk::set_mic_mute(name, false, true).is_ok() {
                remember_muted(None);
            }
        }
        Some((_, true)) => remember_muted(None),
        None => {}
    }
    log("app fechado");
    for i in 0..crate::afk::SLOTS {
        crate::afk::set_hotkey(i, 0, 0);
    }
    crate::tray::remove();
    drop(cam);
    micw.quit.store(true, Ordering::Relaxed);
}
