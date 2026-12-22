#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod blit;
mod ceu;
mod config;
mod estetica;
mod som;
mod imgbg;
mod nv12;
mod pose;
mod prop3d;
mod render;
mod ui;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod afk;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod audio;
#[cfg(windows)]
mod input;
#[cfg(windows)]
mod vcam;

#[cfg(windows)]
fn main() {
    // modo vigia: processo pequeno que desmuta o microfone se o app for fechado no meio do AFK
    let arg = |k: &str| std::env::args().find_map(|a| a.strip_prefix(k).and_then(|p| p.parse::<u32>().ok()));
    if let Some(pid) = arg("--guardiao-abrir=") {
        app::launch_guardian(pid);
        return;
    }
    if let Some(pid) = arg("--guardiao=") {
        app::run_guardian(pid);
        return;
    }
    app::run();
}

/// Fora do Windows: teste de desempenho e quadros de exemplo em PNG.
#[cfg(not(windows))]
fn main() {
    use std::time::Instant;
    let out = std::env::args().nth(1).unwrap_or_else(|| "/tmp/olho_bench".into());
    if let Ok(dir) = std::env::var("ESTETICA") {
        let (w, h) = (std::env::var("CW").ok().and_then(|v| v.parse().ok()).unwrap_or(1920u32), std::env::var("CH").ok().and_then(|v| v.parse().ok()).unwrap_or(1080u32));
        for (id, nome) in estetica::LIST {
            let mut e = estetica::Estetica::new(id, w, h).unwrap();
            let mut f = tiny_skia::Pixmap::new(w, h).unwrap();
            let t0 = Instant::now();
            for _ in 0..60 { e.draw(&mut f, 1.0 / 30.0, 0.0); }
            println!("{nome:32} {:.2} ms/quadro", t0.elapsed().as_secs_f64() * 1000.0 / 60.0);
            f.save_png(format!("{dir}/{id}.png")).unwrap();
        }
        return;
    }
    if let Ok(f) = std::env::var("BASEFRAME") {
        let mut cfg = config::Config::default();
        cfg.fundo = std::env::var("BG").unwrap_or_else(|_| "roxo".into());
        let mut r = render::Renderer::new(1280, 720, &cfg);
        for _ in 0..20 { r.render(1.0 / 30.0, 0.0, false, &cfg); }
        r.frame.save_png(&f).unwrap();
        return;
    }
    std::fs::create_dir_all(&out).unwrap();
    if std::env::var("POSE").is_ok() {
        pose_test(&out);
        return;
    }
    if std::env::var("DEMO").is_ok() {
        demo(&out);
        return;
    }
    let mut cfg = config::Config::default();
    let (w, h) = (cfg.camera.largura, cfg.camera.altura);
    let conv = nv12::Converter::new("709", "limitada", 1.0);
    let mut buf = vec![0u8; (w * h * 3 / 2) as usize];
    let variants: Vec<(&str, bool, bool, bool)> = if std::env::var("PROF").is_ok() {
        vec![("roxo", true, true, true), ("roxo", false, true, true), ("roxo", true, false, true), ("roxo", true, true, false), ("roxo", false, false, false)]
    } else {
        ["ceu", "galaxia", "hiperespaco", "nebulosa", "roxo", "verde"].iter().map(|f| (*f, true, true, true)).collect()
    };
    for (fundo, raios, contorno, faiscas) in variants {
        cfg.fundo = fundo.into();
        cfg.raios = raios;
        cfg.contorno = contorno;
        cfg.faiscas = faiscas;
        let mut r = render::Renderer::new(w, h, &cfg);
        let n = 150;
        let (mut tr, mut tc) = (0.0f64, 0.0f64);
        for i in 0..n {
            // fala nos quadros 40..110
            let talking = (40..110).contains(&i);
            let lvl = if talking { 0.05 + 0.04 * ((i as f32) * 0.7).sin().abs() } else { 0.002 };
            let t0 = Instant::now();
            r.render(1.0 / 30.0, lvl, false, &cfg);
            let t1 = Instant::now();
            conv.convert(r.frame.data(), w as usize, h as usize, std::hint::black_box(&mut buf));
            std::hint::black_box(&buf);
            tc += t1.elapsed().as_secs_f64();
            tr += (t1 - t0).as_secs_f64();
            if i == 20 || i == 90 {
                r.frame.save_png(format!("{out}/{fundo}_{i}.png")).unwrap();
            }
        }
        println!("{fundo:12} r{} c{} f{} desenho", raios as u8, contorno as u8, faiscas as u8, ); println!("   desenho {:.2} ms/quadro | nv12 {:.2} ms/quadro", tr * 1000.0 / n as f64, tc * 1000.0 / n as f64);
    }

    // ---- estilos de reação: 3 quadros de cada (parado, falando, falando alto)
    if std::env::var("STYLES").is_ok() {
        for st in ["padrao", "pulsar", "tremer", "quicar", "girar", "flutuar", "olhar"] {
            let mut cfg = config::Config::default();
            cfg.fundo = "roxo".into();
            cfg.reacao = st.into();
            let mut r = render::Renderer::new(640, 360, &cfg);
            for i in 0..120 {
                // padrão de fala: rajadas de sílabas, pausa no meio
                let tt = i as f32 / 30.0;
                let speaking = (0.6..1.9).contains(&tt) || (2.4..3.8).contains(&tt);
                let lvl = if speaking { 0.02 + 0.07 * (tt * 11.0).sin().abs() * (0.6 + 0.4 * (tt * 3.1).sin().abs()) } else { 0.0 };
                r.render(1.0 / 30.0, lvl, false, &cfg);
                r.frame.save_png(format!("{out}/st_{st}_{i:03}.png")).unwrap();
            }
        }
        return;
    }

    // ---- fundos de imagem + menu
    let dir = std::env::var("IMG_DIR").unwrap_or_else(|_| "/tmp/fundos".into());
    let imgs = imgbg::list(std::path::Path::new(&dir));
    let mut fundos: Vec<(String, String)> = vec![("galaxia".into(), "Galáxia".into())];
    for (n, _) in &imgs {
        fundos.push((format!("img:{n}"), format!("Imagem: {n}")));
    }
    let mut cfg = config::Config::default();
    let mut ui = ui::Ui::new();
    let mics = vec!["Microfone (Wave Link Stream)".to_string(), "Microfone (Realtek)".to_string()];
    for (name, _) in imgs.iter().take(6) {
        cfg.fundo = format!("img:{name}");
        let mut r = render::Renderer::new(w, h, &cfg);
        r.images = imgs.clone();
        let n = 90;
        let tl = Instant::now();
        r.render(1.0 / 30.0, 0.0, false, &cfg);
        let load = tl.elapsed().as_secs_f64() * 1000.0;
        let mut res = vec![];
        for (mv, gr) in [(true, true), (false, true), (true, false), (false, false)] {
            cfg.imagem_movimento = mv;
            cfg.imagem_granulado = gr;
            let t0 = Instant::now();
            for i in 0..n {
                let lvl = if (30..70).contains(&i) { 0.06 } else { 0.002 };
                r.render(1.0 / 30.0, lvl, false, &cfg);
            }
            res.push(format!("mov{} gran{}: {:.2}", mv as u8, gr as u8, t0.elapsed().as_secs_f64() * 1000.0 / n as f64));
        }
        cfg.imagem_movimento = true;
        cfg.imagem_granulado = true;
        r.render(1.0 / 30.0, 0.05, false, &cfg);
        println!("img:{name:10} carga {load:.0} ms | {} ms/quadro | erro={:?}", res.join(" | "), r.img_error);
        r.frame.save_png(format!("{out}/img_{name}.png")).unwrap();
        let st = ui::Status { cam: "ligada 1280x720 @ 30", cam_ok: true, mic: "Microfone (Wave Link Stream)", mic_ok: true, meter: 0.42, ms: 3.4, worst_ms: 6.0, note: None, mics: &mics, fundos: &fundos, pad: Some(false), raw_ok: true, pose_ms: 2.0, afk: false, afk_key: "", capturing: None, wave_key: "", hotkey_ok: true, afk_msg: None, presets: &[], preset_msg: None, can_undo: false, preset_keys: true, preset_changed: false };
        let t1 = Instant::now();
        let _ = ui.frame(ui::Input { x: 800.0, y: 300.0, ..Default::default() }, &r.frame, &mut cfg, &st);
        println!("   menu {:.2} ms", t1.elapsed().as_secs_f64() * 1000.0);
        ui.pix.save_png(format!("{out}/ui_{name}.png")).unwrap();
    }
    cfg.fundo = "galaxia".into();
    let mut r = render::Renderer::new(w, h, &cfg);
    for _ in 0..30 { r.render(1.0 / 30.0, 0.05, false, &cfg); }
    let st = ui::Status { cam: "em uso — desligue a câmera virtual do OBS", cam_ok: false, mic: "Microfone (Wave Link Stream)", mic_ok: true, meter: 0.2, ms: 3.4, worst_ms: 6.0, note: None, mics: &mics, fundos: &fundos, pad: Some(false), raw_ok: true, pose_ms: 2.0, afk: false, afk_key: "", capturing: None, wave_key: "", hotkey_ok: true, afk_msg: None, presets: &[], preset_msg: None, can_undo: false, preset_keys: true, preset_changed: false };
    let _ = ui.frame(ui::Input { x: 900.0, y: 140.0, ..Default::default() }, &r.frame, &mut cfg, &st);
    ui.pix.save_png(format!("{out}/ui_galaxia.png")).unwrap();
    // lista de microfones: clica no meio do seletor, passa o mouse num item e escolhe
    ui.tab = 0;
    let _ = ui.frame(ui::Input { x: 879.0, y: 0.0, ..Default::default() }, &r.frame, &mut cfg, &st);
    let mut my = 0.0;
    for yy in (150..330).step_by(4) {
        // acha a linha do seletor de microfone clicando e vendo se a lista abriu
        let mut u2 = ui::Ui::new();
        u2.tab = 0;
        let _ = u2.frame(ui::Input { x: 879.0, y: yy as f32, down: true, pressed: true, wheel: 0.0 }, &r.frame, &mut cfg.clone(), &st);
        if u2.has_popup() {
            my = yy as f32;
            ui = u2;
            break;
        }
    }
    println!("lista de microfones aberta em y={my}: {}", ui.has_popup());
    let _ = ui.frame(ui::Input { x: 879.0, y: my + 70.0, ..Default::default() }, &r.frame, &mut cfg, &st);
    ui.pix.save_png(format!("{out}/ui_lista_mic.png")).unwrap();
    let _ = ui.frame(ui::Input { x: 879.0, y: my + 70.0, down: true, pressed: true, wheel: 0.0 }, &r.frame, &mut cfg, &st);
    let _ = ui.frame(ui::Input { x: 879.0, y: my + 70.0, ..Default::default() }, &r.frame, &mut cfg, &st);
    println!("microfone escolhido na lista: {:?} (lista aberta: {})", cfg.microfone, ui.has_popup());
}

/// Quadros de teste das poses com entradas simuladas.
#[cfg(not(windows))]
fn pose_test(out: &str) {
    use pose::*;
    use std::time::Instant;
    let mut cfg = config::Config::default();
    cfg.fundo = std::env::var("BG").unwrap_or_else(|_| "roxo".into());
    cfg.raios = false;
    if let Ok(v) = std::env::var("INCL") { let v: f32 = v.parse().unwrap(); cfg.controle.inclinacao = v; cfg.teclado.inclinacao = v; }
    if let Ok(v) = std::env::var("GIRO") { let v: f32 = v.parse().unwrap(); cfg.controle.giro = v; cfg.teclado.giro = v; }
    if let Ok(v) = std::env::var("TAM") { let v: f32 = v.parse().unwrap(); cfg.controle.tamanho = v; cfg.teclado.tamanho = v; }
    if std::env::var("TODAS").is_ok() { cfg.teclas = "todas".into(); }
    let (tw, th) = (std::env::var("CW").ok().and_then(|v| v.parse().ok()).unwrap_or(1280u32), std::env::var("CH").ok().and_then(|v| v.parse().ok()).unwrap_or(720u32));
    let mut r = render::Renderer::new(tw, th, &cfg);
    let cases: Vec<(&str, &str, InputState)> = vec![
        ("c_parado", "controle", InputState { pad: Pad { connected: true, ..Default::default() }, ..Default::default() }),
        ("c_A_rt", "controle", InputState { pad: Pad { connected: true, buttons: PAD_A, rt: 1.0, lx: -0.8, ly: 0.6, ..Default::default() }, ..Default::default() }),
        ("c_Y_dpad", "controle", InputState { pad: Pad { connected: true, buttons: PAD_Y | PAD_LEFT | PAD_LB, lt: 0.6, ..Default::default() }, ..Default::default() }),
        ("c_rstick", "controle", InputState { pad: Pad { connected: true, rx: 0.9, ry: -0.4, ..Default::default() }, ..Default::default() }),
        ("k_parado", "teclado", InputState::default()),
        ("k_wasd", "teclado", InputState { keys: vec![0x11, 0x1E, 0x39], mouse_btn: 1, mouse_dx: 300.0, ..Default::default() }),
        ("k_shift_e", "teclado", InputState { keys: vec![0x2A, 0x12, 0x20], mouse_btn: 2, ..Default::default() }),
        ("k_direita", "teclado", InputState { keys: vec![0x24, 0x26], ..Default::default() }),
        ("k_setas", "teclado", InputState { keys: vec![0x11, 0xE04D, 0xE048], ..Default::default() }),
        ("k_numeros", "teclado", InputState { keys: vec![0x0A, 0x3B], ..Default::default() }),
    ];
    for (name, pose, inp) in cases {
        cfg.pose = pose.into();
        r.input = inp;
        let mut tot = 0.0;
        for i in 0..40 {
            let t0 = Instant::now();
            r.render(1.0 / 30.0, 0.0, false, &cfg);
            if i >= 30 { tot += t0.elapsed().as_secs_f64(); }
            if i == 0 { r.input.mouse_dx = 0.0; r.input.mouse_dy = 0.0; }
        }
        println!("{name:12} quadro {:.2} ms | pose {:.2} ms (render 3D na última mudança)", tot * 100.0, r.pose.ms);
        r.frame.save_png(format!("{out}/{name}.png")).unwrap();
    }
    // piscadas: guarda um quadro com a pálpebra no meio
    {
        cfg.pose = "nenhuma".into();
        r.input = InputState::default();
        let mut got = 0;
        for _ in 0..3000 {
            r.render(1.0 / 120.0, 0.0, false, &cfg);
            let l = r.lid();
            if got == 0 && l > 0.3 && l < 0.6 { r.frame.save_png(format!("{out}/piscar_meio.png")).unwrap(); got = 1; }
            if got == 1 && l > 0.97 { r.frame.save_png(format!("{out}/piscar_fechado.png")).unwrap(); got = 2; }
        }
    }
    cfg.pose = "teclado".into();
    r.input = InputState::default();
    r.wave();
    for i in 0..60 {
        r.render(1.0 / 30.0, 0.3, false, &cfg);
        if [12, 20, 28, 36].contains(&i) { r.frame.save_png(format!("{out}/tchau_{i}.png")).unwrap(); }
    }
    cfg.pose = "controle".into();
    r.input = InputState::default();
    r.afk = true;
    for i in 0..120 {
        r.render(1.0 / 30.0, 0.5, false, &cfg);
        if i == 8 { r.frame.save_png(format!("{out}/afk_caindo.png")).unwrap(); }
    }
    r.frame.save_png(format!("{out}/afk.png")).unwrap();
    r.afk = false;
    // menu: as duas abas
    let mics = vec!["Microfone (Wave Link Stream)".to_string()];
    let fundos = vec![("roxo".to_string(), "Roxo liso".to_string())];
    let mut ui = ui::Ui::new();
    let prs = vec![("Live de jogo".to_string(), true), ("Conversa vertical".to_string(), false), ("Backrooms".to_string(), false)];
    for (tab, pose) in [(0u8, "controle"), (1, "controle"), (1, "auto"), (2, "controle"), (3, "controle"), (4, "controle")] {
        cfg.pose = pose.into();
        ui.tab = tab;
        let st = ui::Status { cam: "ligada 1280x720 @ 30", cam_ok: true, mic: "Mic", mic_ok: true, meter: 0.3, ms: 4.1, worst_ms: 7.0, note: None, mics: &mics, fundos: &fundos, pad: Some(true), raw_ok: true, pose_ms: 3.2, afk: tab == 2, afk_key: "Ctrl + F8", capturing: None, wave_key: "F9", hotkey_ok: true, afk_msg: Some("Mutado: Microfone (Wave:3)"), presets: &prs, preset_msg: Some("Preset \"Live de jogo\" salvo."), can_undo: true, preset_keys: true, preset_changed: false };
        let _ = ui.frame(ui::Input { x: 900.0, y: 200.0, ..Default::default() }, &r.frame, &mut cfg, &st);
        ui.pix.save_png(format!("{out}/ui_{tab}_{pose}.png")).unwrap();
    }
    println!("{}", toml::to_string_pretty(&cfg).unwrap());
}

/// Quadros para o GIF do README: fala, teclado seguindo as teclas e tchau.
#[cfg(not(windows))]
fn demo(out: &str) {
    use pose::*;
    let mut cfg = config::Config::default();
    cfg.fundo = std::env::var("BG").unwrap_or_else(|_| "ceu".into());
    cfg.pose = "teclado".into();
    cfg.teclado.inclinacao = 38.0;
    cfg.teclado.giro = 180.0;
    cfg.teclado.tamanho = 1.5;
    cfg.teclado.altura = 0.15;
    cfg.teclas = "todas".into();
    let mut r = render::Renderer::new(960, 540, &cfg);
    let dt = 1.0 / 30.0;
    // sequência de teclas (scancodes) ao longo do tempo
    let seq: [(f32, f32, &[u16]); 8] = [
        (0.3, 0.9, &[0x11]), (0.9, 1.2, &[0x11, 0x1E]), (1.2, 1.5, &[0x1F]), (1.5, 1.8, &[0x20]),
        (1.8, 2.0, &[0x39]), (2.2, 2.4, &[0x13]), (2.5, 2.8, &[0x24, 0x26]), (3.0, 3.3, &[0x12]),
    ];
    let total = 150;
    for i in 0..total {
        let t = i as f32 * dt;
        let mut inp = InputState::default();
        for (a, b, keys) in seq.iter() {
            if t >= *a && t < *b {
                inp.keys = keys.to_vec();
            }
        }
        if (1.0..1.15).contains(&t) || (2.6..2.75).contains(&t) {
            inp.mouse_btn = 1;
        }
        inp.mouse_dx = (t * 3.0).sin() * 60.0;
        r.input = inp;
        if i == 100 {
            r.wave();
        }
        // fala em rajadas
        let talk = ((t * 2.2).sin() > 0.1) && t < 3.2;
        let rms = if talk { 0.25 + 0.15 * (t * 17.0).sin().abs() } else { 0.0 };
        r.render(dt, rms, false, &cfg);
        r.frame.save_png(format!("{out}/demo_{i:03}.png")).unwrap();
    }
}

#[cfg(test)]
mod perfil {
    use std::time::Instant;

    /// Mediana do tempo de `n` repetições, em ms (a média oscila com o resto da máquina).
    fn ms(n: u32, mut f: impl FnMut(u32)) -> f64 {
        let mut t: Vec<f64> = (0..n)
            .map(|i| {
                let t0 = Instant::now();
                f(i);
                t0.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        t.sort_by(f64::total_cmp);
        t[t.len() / 2]
    }

    /// Tempo do quadro com um preset de verdade: PRESET=arquivo.toml cargo test --release preset_real -- --ignored --nocapture
    #[test]
    #[ignore = "medição de tempo, não é um teste"]
    fn preset_real() {
        let cfg: crate::config::Config = toml::from_str(&std::fs::read_to_string(std::env::var("PRESET").unwrap()).unwrap()).unwrap();
        let (w, h) = (cfg.camera.largura, cfg.camera.altura);
        let mut r = crate::render::Renderer::new(w, h, &cfg);
        for (nome, voz, mexe) in [("calado, parado", 0.0, false), ("falando, parado", 0.05, false), ("falando, jogando", 0.05, true)] {
            for _ in 0..40 {
                r.render(1.0 / 30.0, voz, false, &cfg);
            }
            let t = ms(90, |i| {
                if mexe {
                    r.input.keys = if i % 8 < 4 { vec![0x11, 0x1E] } else { vec![0x20] };
                    r.input.mouse_dx = (i as f32 * 0.4).sin() * 40.0;
                }
                r.render(1.0 / 30.0, voz, false, &cfg)
            });
            println!("{w}x{h} {nome:18} {t:6.2} ms");
        }
        if let Ok(p) = std::env::var("SAIDA") {
            r.frame.save_png(p).unwrap();
        }
    }

    /// Tempo de cada etapa do quadro (rode com: cargo test --release perfil -- --ignored --nocapture).
    #[test]
    #[ignore = "medição de tempo, não é um teste"]
    fn etapas_do_quadro() {
        let imgs = crate::imgbg::list(std::path::Path::new("fundos"));
        for (w, h) in [(1280u32, 720u32), (1920, 1080), (1080, 1920)] {
            println!("== {w}x{h}");
            let mut f = tiny_skia::Pixmap::new(w, h).unwrap();
            let (nome, caminho) = &imgs[0];
            let mut bg = crate::imgbg::ImageBg::load(nome, caminho, w, h, 0.15).unwrap();
            println!("imagem parada     {:6.2} ms", ms(60, |i| bg.draw(&mut f, i as f32 / 30.0, false)));
            println!("imagem movimento  {:6.2} ms", ms(60, |i| bg.draw(&mut f, i as f32 / 30.0, true)));
            println!("granulado         {:6.2} ms", ms(60, |_| bg.grain(&mut f, 1.0)));
            println!("clarear (voz)     {:6.2} ms", ms(60, |_| crate::imgbg::ImageBg::brighten(&mut f, [9, 8, 7])));
            let conv = crate::nv12::Converter::new("709", "limitada", 1.0);
            let mut out = vec![0u8; (w * h * 3 / 2) as usize];
            println!("nv12              {:6.2} ms", ms(60, |_| conv.convert(f.data(), w as usize, h as usize, &mut out)));
            for (fundo, pose, voz) in [("roxo", "nenhuma", 0.0), ("roxo", "nenhuma", 0.06), ("roxo", "controle", 0.06), ("roxo", "teclado", 0.06), ("galaxia", "nenhuma", 0.06), ("ceu", "nenhuma", 0.06), ("hiperespaco", "nenhuma", 0.06), ("img", "nenhuma", 0.06), ("img", "teclado", 0.06)] {
                let mut cfg = crate::config::Config { fundo: if fundo == "img" { format!("img:{nome}") } else { fundo.into() }, pose: pose.into(), ..Default::default() };
                cfg.zoom = 1.4;
                let mut r = crate::render::Renderer::new(w, h, &cfg);
                r.images = imgs.clone();
                for _ in 0..30 {
                    r.render(1.0 / 30.0, voz, false, &cfg);
                }
                let t = ms(60, |i| {
                    // teclas e analógicos mudando, como num jogo
                    r.input.keys = if i % 8 < 4 { vec![0x11, 0x1E] } else { vec![0x20] };
                    r.input.pad = crate::pose::Pad { connected: true, lx: (i as f32 * 0.3).sin(), rx: (i as f32 * 0.2).cos(), ..Default::default() };
                    r.input.mouse_dx = (i as f32 * 0.4).sin() * 40.0;
                    r.render(1.0 / 30.0, voz, false, &cfg)
                });
                println!("render {fundo:12} pose {pose:9} voz {voz:.2}  {t:6.2} ms");
            }
        }
    }
}
