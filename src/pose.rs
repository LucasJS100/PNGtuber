//! Poses com acessórios: controle (segue o seu controle de verdade) e teclado + mouse
//! (seguem as teclas e o mouse). Só as mãos brilhantes aparecem, sem braços.
use crate::config::{Config, Prop};
use crate::prop3d::*;
use crate::prop3d::Mat;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use tiny_skia::{BlendMode, FilterQuality, Pixmap, PixmapPaint, Transform};

// botões XInput
pub const PAD_UP: u16 = 0x0001;
pub const PAD_DOWN: u16 = 0x0002;
pub const PAD_LEFT: u16 = 0x0004;
pub const PAD_RIGHT: u16 = 0x0008;
pub const PAD_START: u16 = 0x0010;
pub const PAD_BACK: u16 = 0x0020;
pub const PAD_LS: u16 = 0x0040;
pub const PAD_RS: u16 = 0x0080;
pub const PAD_LB: u16 = 0x0100;
pub const PAD_RB: u16 = 0x0200;
pub const PAD_A: u16 = 0x1000;
pub const PAD_B: u16 = 0x2000;
pub const PAD_X: u16 = 0x4000;
pub const PAD_Y: u16 = 0x8000;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Pad {
    pub connected: bool,
    pub buttons: u16,
    pub lt: f32,
    pub rt: f32,
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
}

/// Estado de entrada do quadro atual.
#[derive(Clone, Default, Debug)]
pub struct InputState {
    pub pad: Pad,
    /// scancodes apertados, na ordem em que foram apertados (E0 = 0xE0xx)
    pub keys: Vec<u16>,
    /// 1 = esquerdo, 2 = direito, 4 = meio
    pub mouse_btn: u8,
    /// movimento desde o último quadro (contagens do mouse)
    pub mouse_dx: f32,
    pub mouse_dy: f32,
    pub wheel: f32,
    /// a janela em foco não é um jogo em tela cheia (chat, navegador, Discord, LIVE Studio...):
    /// letras e números não aparecem no teclado, para ninguém ler o que você digita
    pub text_window: bool,
}

/// Teclas mostradas no modo "jogo" (lado esquerdo do teclado).
pub const GAME_KEYS: &[u16] = &[
    0x29, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x3A, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x2A, 0x2C, 0x2D, 0x2E,
    0x2F, 0x30, 0x1D, 0x38, 0x39,
];

/// Letras, números e pontuação (o que escreve texto no chat).
fn is_text_key(k: u16) -> bool {
    matches!(k, 0x02..=0x0D | 0x10..=0x1B | 0x1E..=0x29 | 0x2B..=0x35 | 0x56 | 0x73 | 0x7E)
}

/// A tecla acende no teclado da live? `mode`: auto, jogo ou todas; `text_window`: a janela em
/// foco não é jogo em tela cheia; `typing`: o modo automático percebeu que você está digitando.
pub fn key_shown(mode: &str, code: u16, text_window: bool, typing: bool) -> bool {
    match mode {
        "todas" => true,
        // fora de jogo em tela cheia, letras e números nunca acendem (as mãos só fingem digitar)
        _ if text_window && is_text_key(code) => false,
        "jogo" => GAME_KEYS.contains(&code),
        // automático: tudo aparece, menos letras/números enquanto você está digitando
        _ => !(typing && is_text_key(code)),
    }
}

/// tempo mínimo que um toque aparece apertado (s): toques rápidos de jogo duram ~50 ms,
/// rápido demais para o dedo chegar e para alguém ver na live
const MIN_PRESS: f32 = 0.16;

/// duração do aceno de tchau (s)
pub const WAVE_LEN: f32 = 2.9;
const WAVE_ART_PPM: f32 = 1750.0;

const CTRL_ART_PPM: f32 = 1600.0; // unidades de arte por metro
const KB_ART_PPM: f32 = 1250.0;
const CTRL_POS: (f32, f32) = (271.2, 795.0);
const KB_POS: (f32, f32) = (271.2, 875.0);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Ctrl,
    Kb,
}

#[derive(Clone, Copy, PartialEq)]
enum RFocus {
    Rest,
    Btn(u16),
    Stick,
}

pub struct PoseScene {
    ctrl: Model,
    kb: Model,
    raster: Raster,
    mao_c: u8,
    mao_k: u8,
    // controle
    thumb_l: Option<V3>,
    thumb_r: Option<V3>,
    rfocus: RFocus,
    rhold: f32,
    prev_buttons: u16,
    // teclado
    tips: [Option<V3>; 5],
    tips_r: [Option<V3>; 5],
    off_l: V3,
    off_r: Option<V3>,
    r_timer: f32,
    /// mão direita encaixada no mouse (segue o mouse sem atraso)
    r_docked: bool,
    prev_pad: Pad,
    /// acenando tchau: a mão direita sai do mouse/teclado
    pub waving: bool,
    wave_raster: Raster,
    wave_mesh: Option<Mesh>,
    mao_estrela: u8,
    /// teclas escondidas (modo "jogo"): qual dedo "finge" apertar cada uma
    ghost: Vec<(u16, usize, usize)>,
    rr: [usize; 2],
    knob_ang: f32,
    prev_keys: Vec<u16>,
    /// toques rápidos ficam visíveis por um tempo mínimo (tecla, tempo restante)
    key_hold: Vec<(u16, f32)>,
    raw_prev: u16,
    btn_hold: [f32; 16],
    mb_prev: u8,
    typing_until: f32,
    type_prev: Vec<u16>,
    type_recent: Vec<(u16, f32)>,
    mb_hold: [f32; 3],
    mouse_off: (f32, f32),
    wheel_t: f32,
    // modo automático
    active: Option<Kind>,
    shown: Option<Kind>,
    fade: f32,
    last_pad: f32,
    last_kb: f32,
    t: f32,
    // cache da última imagem
    key: u64,
    out: Option<Out>,
    /// 0 = segurando, 1 = largou (AFK)
    drop: f32,
    pub ms: f32,
}

fn q(h: &mut DefaultHasher, v: f32) {
    ((v * 20000.0).round() as i64).hash(h);
}
fn qv(h: &mut DefaultHasher, v: V3) {
    q(h, v[0]);
    q(h, v[1]);
    q(h, v[2]);
}
fn qx(h: &mut DefaultHasher, x: &Xf) {
    for r in &x.r {
        qv(h, *r);
    }
    qv(h, x.t);
}

fn smooth(cur: &mut Option<V3>, tgt: V3, dt: f32, rate: f32) -> V3 {
    let k = 1.0 - (-dt * rate).exp();
    let v = match cur {
        Some(c) => lerp(*c, tgt, k),
        None => tgt,
    };
    *cur = Some(v);
    v
}

impl PoseScene {
    pub fn new() -> Self {
        let ctrl = Model::parse(include_bytes!("../assets/props/controle.op3d"));
        let kb = Model::parse(include_bytes!("../assets/props/teclado.op3d"));
        let mut ctrl = ctrl;
        // material da mão do tchau: miolo creme-claro e borda amarela, igual à estrela
        let mao_estrela = ctrl.mats.len() as u8;
        ctrl.mats.push(Mat {
            name: "mao_estrela".into(),
            kind: 3,
            base: [0.95, 0.93, 0.84],
            emit: [1.0, 0.82, 0.25],
            s1: 0.48,
            s2: 0.65,
            rough: 0.5,
            lit: -1,
        });
        let mao_c = ctrl.mat("mao");
        let mao_k = kb.mat("mao");
        PoseScene {
            ctrl,
            kb,
            raster: Raster::new(),
            mao_c,
            mao_k,
            thumb_l: None,
            thumb_r: None,
            rfocus: RFocus::Rest,
            rhold: 0.0,
            prev_buttons: 0,
            tips: [None; 5],
            tips_r: [None; 5],
            off_l: [0.0; 3],
            off_r: None,
            r_timer: 0.0,
            r_docked: true,
            prev_pad: Pad::default(),
            waving: false,
            wave_raster: Raster::new(),
            wave_mesh: None,
            mao_estrela,
            ghost: Vec::new(),
            rr: [0, 0],
            knob_ang: 0.0,
            prev_keys: Vec::new(),
            key_hold: Vec::new(),
            raw_prev: 0,
            btn_hold: [0.0; 16],
            mb_prev: 0,
            typing_until: 0.0,
            type_prev: Vec::new(),
            type_recent: Vec::new(),
            mb_hold: [0.0; 3],
            mouse_off: (0.0, 0.0),
            wheel_t: 0.0,
            active: None,
            shown: None,
            fade: 0.0,
            last_pad: -1.0,
            last_kb: -1.0,
            t: 0.0,
            key: 0,
            out: None,
            drop: 0.0,
            ms: 0.0,
        }
    }

    fn key_visible(&self, cfg: &Config, code: u16, text_window: bool) -> bool {
        key_shown(&cfg.teclas, code, text_window, self.t < self.typing_until)
    }

    /// Está escondendo as teclas porque detectou que você está digitando (modo automático).
    #[allow(dead_code)]
    pub fn hiding_typing(&self) -> bool {
        self.t < self.typing_until
    }

    /// Detecta digitação: Enter (abre o chat na maioria dos jogos) ou 3 letras diferentes
    /// fora das de jogo em 1,5 s. Esconde letras e números até 2,5 s depois da última.
    fn detect_typing(&mut self, keys: &[u16]) {
        let newly: Vec<u16> = keys.iter().copied().filter(|k| !self.type_prev.contains(k)).collect();
        self.type_prev = keys.to_vec();
        let t = self.t;
        self.type_recent.retain(|r| t - r.1 < 1.5);
        for k in newly {
            if k == 0x1C || k == 0xE01C {
                self.typing_until = self.typing_until.max(t + 4.0);
            }
            if !is_text_key(k) {
                continue;
            }
            if !GAME_KEYS.contains(&k) {
                self.type_recent.retain(|r| r.0 != k);
                self.type_recent.push((k, t));
            }
            if t < self.typing_until || self.type_recent.len() >= 3 {
                self.typing_until = t + 2.5;
            }
        }
    }

    /// Atualiza e desenha. `base` leva unidades da arte do personagem para pixels do quadro.
    pub fn draw(&mut self, frame: &mut Pixmap, base: Transform, dt: f32, inp: &InputState, cfg: &Config, afk: bool) {
        self.t += dt;
        self.detect_typing(&inp.keys);
        // AFK: o acessório cai e some; ao voltar, sobe de novo
        self.drop = if afk { (self.drop + dt * 1.8).min(1.0) } else { (self.drop - dt * 3.0).max(0.0) };
        let empty = InputState::default();
        let inp = if afk { &empty } else { inp };
        let pad = &inp.pad;
        // atividade do controle: só conta mudança real (analógico com "drift" parado não conta)
        let pp = self.prev_pad;
        let pad_act = pad.connected
            && (pad.buttons != pp.buttons
                || (pad.lt - pp.lt).abs() > 0.15
                || (pad.rt - pp.rt).abs() > 0.15
                || (pad.lx - pp.lx).hypot(pad.ly - pp.ly) > 0.25
                || (pad.rx - pp.rx).hypot(pad.ry - pp.ry) > 0.25);
        if pad_act || !pad.connected {
            self.prev_pad = *pad;
        }
        // qualquer tecla conta como uso do teclado, mesmo as escondidas
        let kb_act = !inp.keys.is_empty() || inp.mouse_btn != 0 || inp.mouse_dx.hypot(inp.mouse_dy) > 3.0;
        if pad_act {
            self.last_pad = self.t;
        }
        if kb_act {
            self.last_kb = self.t;
        }
        let want = match cfg.pose.as_str() {
            "controle" => Some(Kind::Ctrl),
            "teclado" => Some(Kind::Kb),
            "auto" => {
                if self.last_pad < 0.0 && self.last_kb < 0.0 {
                    Some(if pad.connected { Kind::Ctrl } else { Kind::Kb })
                } else {
                    // só troca quando o outro foi usado e o atual ficou parado por um tempinho
                    const HOLD: f32 = 1.0;
                    match self.active {
                        Some(Kind::Ctrl) if self.last_kb > self.last_pad + HOLD => Some(Kind::Kb),
                        Some(Kind::Kb) if self.last_pad > self.last_kb + HOLD => Some(Kind::Ctrl),
                        Some(k) => Some(k),
                        None => Some(if self.last_pad >= self.last_kb { Kind::Ctrl } else { Kind::Kb }),
                    }
                }
            }
            _ => None,
        };
        self.active = want;
        // troca com esmaecimento rápido
        if self.shown != self.active {
            self.fade -= dt * 6.0;
            if self.fade <= 0.0 {
                self.fade = 0.0;
                self.shown = self.active;
                self.out = None;
                self.thumb_l = None;
                self.thumb_r = None;
                self.tips = [None; 5];
                self.tips_r = [None; 5];
                self.off_r = None;
            }
        } else {
            self.fade = (self.fade + dt * 6.0).min(1.0);
        }
        // estado que acompanha mesmo escondido
        self.mouse_off.0 = (self.mouse_off.0 + inp.mouse_dx * 0.00004).clamp(-0.022, 0.022);
        self.mouse_off.1 = (self.mouse_off.1 - inp.mouse_dy * 0.00004).clamp(-0.016, 0.016);
        let dk = (-dt * 3.5).exp();
        self.mouse_off.0 *= dk;
        self.mouse_off.1 *= dk;
        if inp.wheel != 0.0 {
            self.wheel_t = 0.18;
        }
        self.wheel_t = (self.wheel_t - dt).max(0.0);

        let Some(kind) = self.shown else { return };
        if self.fade <= 0.001 {
            return;
        }
        let prop: &Prop = if kind == Kind::Ctrl { &cfg.controle } else { &cfg.teclado };
        let dev = base.sx;
        let (art_ppm, pos) = if kind == Kind::Ctrl { (CTRL_ART_PPM, CTRL_POS) } else { (KB_ART_PPM, KB_POS) };
        let view = View { incl: prop.inclinacao, giro: prop.giro, ppm: art_ppm * prop.tamanho * dev, glow: cfg.pose_brilho };

        let t0 = std::time::Instant::now();
        let mut dynm = Mesh::default();
        let mut xfs: Vec<(usize, Xf, bool)> = Vec::new();
        if kind == Kind::Ctrl {
            self.build_ctrl(dt, pad, &mut xfs, &mut dynm);
        } else {
            self.build_kb(dt, inp, cfg, &mut xfs, &mut dynm);
        }
        let mut h = DefaultHasher::new();
        (kind as u8).hash(&mut h);
        q(&mut h, view.incl);
        q(&mut h, view.giro);
        q(&mut h, view.ppm * 0.01);
        q(&mut h, view.glow);
        for (i, x, l) in &xfs {
            i.hash(&mut h);
            qx(&mut h, x);
            l.hash(&mut h);
        }
        for p in dynm.pos.iter().step_by(7) {
            qv(&mut h, *p);
        }
        let key = h.finish();
        if key != self.key || self.out.is_none() {
            let model = if kind == Kind::Ctrl { &self.ctrl } else { &self.kb };
            let mut items: Vec<Item> = xfs.iter().map(|(i, x, l)| Item { src: Src::Part(*i), xf: *x, lit: *l }).collect();
            if !dynm.idx.is_empty() {
                items.push(Item { src: Src::Mesh(&dynm), xf: Xf::ID, lit: false });
            }
            self.out = self.raster.render(model, &items, &view);
            self.key = key;
            self.ms = t0.elapsed().as_secs_f32() * 1000.0;
        }
        let Some(out) = &self.out else { return };
        // posição na tela
        let ax = pos.0 + prop.lado * 320.0;
        let ay = pos.1 - prop.altura * 320.0 + self.drop * self.drop * 420.0;
        let mut pt = [tiny_skia::Point::from_xy(ax, ay)];
        base.map_points(&mut pt);
        let (px, py) = (pt[0].x - out.origin.0, pt[0].y - out.origin.1);
        let opacity = self.fade * (1.0 - self.drop).powi(2);
        if opacity <= 0.002 {
            return;
        }
        frame.draw_pixmap(
            0,
            0,
            out.img.as_ref(),
            &PixmapPaint { opacity, blend_mode: BlendMode::SourceOver, quality: FilterQuality::Bilinear },
            Transform::from_translate(px, py),
            None,
        );
        if let Some(g) = &out.glow {
            frame.draw_pixmap(
                0,
                0,
                g.as_ref(),
                &PixmapPaint { opacity: opacity * 0.6, blend_mode: BlendMode::Plus, quality: FilterQuality::Bilinear },
                Transform::from_row(2.0, 0.0, 0.0, 2.0, px, py),
                None,
            );
        }
    }

    // ------------------------------------------------------------------ controle
    fn build_ctrl(&mut self, dt: f32, pad: &Pad, out: &mut Vec<(usize, Xf, bool)>, dynm: &mut Mesh) {
        // segura toques rápidos por um tempo mínimo
        let raw = pad.buttons;
        let newly_raw = raw & !self.raw_prev;
        self.raw_prev = raw;
        let mut b = raw;
        for i in 0..16 {
            if newly_raw >> i & 1 != 0 {
                self.btn_hold[i] = MIN_PRESS;
            } else {
                self.btn_hold[i] = (self.btn_hold[i] - dt).max(0.0);
            }
            if self.btn_hold[i] > 0.0 {
                b |= 1 << i;
            }
        }
        let m = &self.ctrl;
        let mut tops: Vec<(String, V3)> = Vec::new();
        let tilt = 0.30f32;
        for (i, p) in m.parts.iter().enumerate() {
            let (xf, lit) = match p.name.as_str() {
                "stick_l" | "stick_r" => {
                    let l = p.name == "stick_l";
                    let (sx, sy) = if l { (pad.lx, pad.ly) } else { (pad.rx, pad.ry) };
                    let press = b & if l { PAD_LS } else { PAD_RS } != 0;
                    let rot = Xf::ry(sx * tilt).then_after(&Xf::rx(-sy * tilt));
                    let xf = Xf::tr([0.0, 0.0, if press { -0.0015 } else { 0.0 }]).then_after(&Xf::about(rot, p.bottom()));
                    (xf, press)
                }
                "dpad" => {
                    let dx = (b & PAD_RIGHT != 0) as i32 - (b & PAD_LEFT != 0) as i32;
                    let dy = (b & PAD_UP != 0) as i32 - (b & PAD_DOWN != 0) as i32;
                    let any = dx != 0 || dy != 0;
                    let rot = Xf::ry(dx as f32 * 0.12).then_after(&Xf::rx(-dy as f32 * 0.12));
                    (Xf::about(rot, p.center()), any)
                }
                "btn_A" | "btn_B" | "btn_X" | "btn_Y" => {
                    let bit = match &p.name[4..] {
                        "A" => PAD_A,
                        "B" => PAD_B,
                        "X" => PAD_X,
                        _ => PAD_Y,
                    };
                    let on = b & bit != 0;
                    (Xf::tr([0.0, 0.0, if on { -0.0014 } else { 0.0 }]), on)
                }
                "lb" | "rb" => {
                    let on = b & if p.name == "lb" { PAD_LB } else { PAD_RB } != 0;
                    (Xf::tr([0.0, 0.0, if on { -0.0018 } else { 0.0 }]), on)
                }
                "lt" | "rt" => {
                    let v = if p.name == "lt" { pad.lt } else { pad.rt };
                    let rot = Xf::rx(-v * 0.35);
                    let piv = [p.center()[0], p.min[1], p.max[2]];
                    (Xf::tr([0.0, 0.0, -0.004 * v]).then_after(&Xf::about(rot, piv)), v > 0.15)
                }
                "back" | "start" => {
                    let on = b & if p.name == "back" { PAD_BACK } else { PAD_START } != 0;
                    (Xf::tr([0.0, 0.0, if on { -0.0008 } else { 0.0 }]), on)
                }
                _ => (Xf::ID, false),
            };
            if p.name.starts_with("btn_") || p.name.starts_with("stick") || p.name == "dpad" {
                tops.push((p.name.clone(), xf.apply(p.top())));
            }
            out.push((i, xf, lit));
        }
        let top_of = |n: &str| tops.iter().find(|t| t.0 == n).map(|t| t.1).unwrap_or([0.0; 3]);

        // polegar direito: botão apertado por último > analógico direito > descanso no A
        let newly = b & !self.prev_buttons;
        self.prev_buttons = b;
        for (bit, _) in [(PAD_A, "A"), (PAD_B, "B"), (PAD_X, "X"), (PAD_Y, "Y")] {
            if newly & bit != 0 {
                self.rfocus = RFocus::Btn(bit);
                self.rhold = 0.5;
            }
        }
        let face = b & (PAD_A | PAD_B | PAD_X | PAD_Y);
        if let RFocus::Btn(bit) = self.rfocus {
            if b & bit != 0 {
                self.rhold = 0.5;
            } else if face != 0 {
                // outro botão ainda apertado
                for bit2 in [PAD_A, PAD_B, PAD_X, PAD_Y] {
                    if face & bit2 != 0 {
                        self.rfocus = RFocus::Btn(bit2);
                    }
                }
            }
        }
        if face == 0 && (pad.rx.hypot(pad.ry) > 0.2 || b & PAD_RS != 0) {
            self.rfocus = RFocus::Stick;
            self.rhold = 0.5;
        }
        self.rhold -= dt;
        if self.rhold <= 0.0 && face == 0 {
            self.rfocus = RFocus::Rest;
        }
        let rt_r = 0.0064;
        let r_target = match self.rfocus {
            RFocus::Btn(bit) => {
                let n = match bit {
                    PAD_A => "btn_A",
                    PAD_B => "btn_B",
                    PAD_X => "btn_X",
                    _ => "btn_Y",
                };
                let pressed = b & bit != 0;
                add(top_of(n), [0.0, -0.002, rt_r * if pressed { 0.75 } else { 1.3 }])
            }
            RFocus::Stick => add(top_of("stick_r"), [0.0, -0.003, rt_r * 0.8]),
            RFocus::Rest => add(top_of("btn_A"), [0.0, -0.004, rt_r * 1.6]),
        };
        // polegar esquerdo: direcional quando apertado, senão o analógico esquerdo
        let dx = (b & PAD_RIGHT != 0) as i32 - (b & PAD_LEFT != 0) as i32;
        let dy = (b & PAD_UP != 0) as i32 - (b & PAD_DOWN != 0) as i32;
        let l_target = if dx != 0 || dy != 0 {
            add(top_of("dpad"), [dx as f32 * 0.008, dy as f32 * 0.008 - 0.002, rt_r * 0.8])
        } else {
            add(top_of("stick_l"), [0.0, -0.003, rt_r * 0.8])
        };
        let lt = smooth(&mut self.thumb_l, l_target, dt, 40.0);
        let rtp = smooth(&mut self.thumb_r, r_target, dt, 40.0);
        for (k, tip) in [("l", lt), ("r", rtp)] {
            let p0 = m.anchor(&format!("thumb_{k}0"));
            let p1 = m.anchor(&format!("thumb_{k}1"));
            let p2 = add(lerp(p1, tip, 0.5), [0.0, 0.0, 0.004]);
            capsule(dynm, p0, p1, 0.0088, 0.0082, self.mao_c);
            capsule(dynm, p1, p2, 0.0082, 0.0074, self.mao_c);
            capsule(dynm, p2, tip, 0.0074, rt_r, self.mao_c);
        }
    }

    // ------------------------------------------------------------------ teclado + mouse
    fn build_kb(&mut self, dt: f32, inp: &InputState, cfg: &Config, out: &mut Vec<(usize, Xf, bool)>, dynm: &mut Mesh) {
        let m = &self.kb;
        let an = |n: &str| m.anchor(n);
        // dedos: 0 mindinho, 1 anelar, 2 médio, 3 indicador, 4 polegar
        let kn = [["kn_pinky", "kn_ring", "kn_middle", "kn_index", "kn_thumb"].map(an), ["kn_pinky_r", "kn_ring_r", "kn_middle_r", "kn_index_r", "kn_thumb_r"].map(an)];
        const REST: [[u16; 5]; 2] = [[0x2A, 0x1E, 0x11, 0x20, 0x39], [0x27, 0x26, 0x25, 0x24, 0x39]];
        const THUMB_KEYS: [u16; 4] = [0x39, 0x38, 0xE05B, 0xE038];
        let split = an("split")[0];
        let part_of = |code: u16| m.part(&format!("k_{code:X}"));
        let top_of = |code: u16| part_of(code).map(|pi| m.parts[pi].top());

        // teclas novas (para o knob e para os dedos "fingindo")
        let newly: Vec<u16> = inp.keys.iter().copied().filter(|k| !self.prev_keys.contains(k)).collect();
        self.prev_keys = inp.keys.clone();
        // toques rápidos continuam "apertados" por um tempo mínimo
        for h in &mut self.key_hold {
            h.1 -= dt;
        }
        self.key_hold.retain(|h| h.1 > 0.0);
        for &k in &newly {
            self.key_hold.retain(|h| h.0 != k);
            self.key_hold.push((k, MIN_PRESS));
        }
        let mut keys: Vec<u16> = self.key_hold.iter().map(|h| h.0).filter(|k| !inp.keys.contains(k)).collect();
        keys.extend(inp.keys.iter().copied());
        for &k in &newly {
            match k {
                0xE030 => self.knob_ang += 0.35,
                0xE02E => self.knob_ang -= 0.35,
                _ => {}
            }
        }
        self.ghost.retain(|g| keys.contains(&g.0));

        // cada tecla apertada: (mão, dedo, alvo, acende)
        let mut targ: [[Option<(V3, bool)>; 5]; 2] = [[None; 5]; 2];
        let mut lit_keys: Vec<u16> = Vec::new();
        let mut right_used = false;
        let (off_l, off_r_now) = (self.off_l, self.off_r.unwrap_or([0.0; 3]));
        for &k in &keys {
            let Some(t) = top_of(k) else { continue };
            let side = if THUMB_KEYS.contains(&k) { 0 } else if t[0] < split { 0 } else { 1 };
            if side == 1 {
                right_used = true;
            }
            if self.key_visible(cfg, k, inp.text_window) {
                lit_keys.push(k);
                let off = if side == 0 { off_l } else { off_r_now };
                let f = if THUMB_KEYS.contains(&k) {
                    4
                } else {
                    (0..4).min_by(|&a, &b| (kn[side][a][0] + off[0] - t[0]).abs().total_cmp(&(kn[side][b][0] + off[0] - t[0]).abs())).unwrap()
                };
                targ[side][f] = Some((add(t, [0.0, 0.0, -0.0025]), true));
            } else {
                // escondida: um dedo da mão certa "aperta" a própria tecla de descanso, sem acender nada
                let f = match self.ghost.iter().find(|g| g.0 == k) {
                    Some(g) => g.2,
                    None => {
                        let f = [3, 2, 1, 0][self.rr[side] % 4];
                        self.rr[side] += 1;
                        self.ghost.push((k, side, f));
                        f
                    }
                };
                if let Some(rt) = top_of(REST[side][f]) {
                    let off = if side == 0 { off_l } else { off_r_now };
                    targ[side][f] = Some((add(add(rt, [off[0], off[1], 0.0]), [0.0, 0.0, -0.0016]), false));
                }
            }
        }

        // mão direita: vai do mouse para o teclado quando precisa e volta depois
        if right_used {
            self.r_timer = 1.6;
        } else {
            let mouse_busy = inp.mouse_btn != 0 || inp.mouse_dx.hypot(inp.mouse_dy) > 2.0;
            self.r_timer -= dt * if mouse_busy { 4.0 } else { 1.0 };
        }
        let r_on = self.r_timer > 0.0;
        let mo = self.mouse_off;
        let at_mouse = sub(add(an("mouse_palm"), [mo.0, mo.1, 0.0]), an("palm_r"));

        // palma acompanha teclas fora do alcance
        let reach = |side: usize, off_now: V3| -> V3 {
            let k = &kn[side];
            let (lo, hi) = (k[0][0].min(k[3][0]) - 0.012, k[0][0].max(k[3][0]) + 0.014);
            let (ylo, yhi) = (k[2][1] - 0.012, k[2][1] + 0.05);
            let mut need = [0.0f32; 3];
            for f in 0..4 {
                if let Some((t, _)) = targ[side][f] {
                    let x = t[0] - off_now[0] * 0.0;
                    if x > hi + need[0] {
                        need[0] = x - hi;
                    } else if x < lo + need[0] && need[0] <= 0.0 {
                        need[0] = x - lo;
                    }
                    if t[1] > yhi {
                        need[1] = need[1].max((t[1] - yhi) * 0.8);
                    } else if t[1] < ylo {
                        need[1] = need[1].min(t[1] - ylo);
                    }
                }
            }
            need
        };
        let kf = 1.0 - (-dt * 10.0).exp();
        let nl = reach(0, off_l);
        self.off_l = lerp(self.off_l, nl, kf);
        let r_goal = if r_on { reach(1, off_r_now) } else { at_mouse };
        let cur_r = self.off_r.unwrap_or(at_mouse);
        if r_on {
            self.r_docked = false;
        }
        let nr = if self.r_docked {
            // já está no mouse: acompanha o mouse direto (sem trocar de mão a cada movimento)
            at_mouse
        } else {
            let v = lerp(cur_r, r_goal, 1.0 - (-dt * 12.0).exp());
            if !r_on && len(sub(v, at_mouse)) < 0.004 {
                self.r_docked = true;
                at_mouse
            } else {
                v
            }
        };
        self.off_r = Some(nr);
        let r_visible = !self.r_docked;

        // peças (cliques rápidos também ficam visíveis um tempo mínimo)
        let newly_mb = inp.mouse_btn & !self.mb_prev;
        self.mb_prev = inp.mouse_btn;
        let mut mb = inp.mouse_btn;
        for i in 0..3 {
            if newly_mb >> i & 1 != 0 {
                self.mb_hold[i] = MIN_PRESS;
            } else {
                self.mb_hold[i] = (self.mb_hold[i] - dt).max(0.0);
            }
            if self.mb_hold[i] > 0.0 {
                mb |= 1 << i;
            }
        }
        let mxf = Xf::tr([mo.0, mo.1, 0.0]);
        for (i, p) in m.parts.iter().enumerate() {
            let n = p.name.as_str();
            let (xf, lit) = if let Some(hex) = n.strip_prefix("k_") {
                let code = u16::from_str_radix(hex, 16).unwrap_or(0);
                let on = lit_keys.contains(&code);
                (Xf::tr([0.0, 0.0, if on { -0.0025 } else { 0.0 }]), on)
            } else {
                match n {
                    "palma" => (Xf::tr(self.off_l), false),
                    "palma_d" => {
                        if !r_visible || self.waving {
                            continue;
                        }
                        (Xf::tr(nr), false)
                    }
                    "knob" => (Xf::about(Xf::rz(self.knob_ang), an("knob_c")), false),
                    "mouse" => (mxf, false),
                    "mouse_mao" | "mouse_dedo_l" | "mouse_dedo_r" if r_visible || self.waving => continue,
                    "mouse_mao" => (mxf, false),
                    "mouse_roda" => (mxf, self.wheel_t > 0.0 || mb & 4 != 0),
                    "mouse_bl" | "mouse_dedo_l" => {
                        let on = mb & 1 != 0;
                        (Xf::tr([mo.0, mo.1, if on { -0.0012 } else { 0.0 }]), on && n == "mouse_bl")
                    }
                    "mouse_br" | "mouse_dedo_r" => {
                        let on = mb & 2 != 0;
                        (Xf::tr([mo.0, mo.1, if on { -0.0012 } else { 0.0 }]), on && n == "mouse_br")
                    }
                    _ => (Xf::ID, false),
                }
            };
            out.push((i, xf, lit));
        }

        // dedos (feitos na hora)
        let radii = [(0.0046, 0.0040), (0.0052, 0.0045), (0.0054, 0.0046), (0.0052, 0.0045), (0.0064, 0.0055)];
        for side in 0..2 {
            if side == 1 && (!r_visible || self.waving) {
                self.tips_r = [None; 5];
                continue;
            }
            let off = if side == 0 { self.off_l } else { nr };
            for f in 0..5 {
                let (r0, r1) = radii[f];
                let knk = add(kn[side][f], off);
                let tgt = match targ[side][f] {
                    Some((t, _)) => Some(add(t, [0.0, 0.0, r1 * 0.9])),
                    None => top_of(REST[side][f]).map(|mut t| {
                        if f == 4 {
                            t[0] = kn[side][4][0] + if side == 0 { 0.012 } else { -0.012 };
                        }
                        add(add(t, [off[0], off[1], 0.0]), [0.0, 0.0, r1 * 0.9 + 0.0035 + off[2]])
                    }),
                };
                let Some(tgt) = tgt else { continue };
                let tips = if side == 0 { &mut self.tips } else { &mut self.tips_r };
                let tip = smooth(&mut tips[f], tgt, dt, 45.0);
                let d = len(sub(tip, knk));
                let mid = add(lerp(knk, tip, 0.5), [0.0, 0.0, 0.003 + d * 0.22]);
                capsule(dynm, knk, mid, r0, (r0 + r1) * 0.5, self.mao_k);
                capsule(dynm, mid, tip, (r0 + r1) * 0.5, r1, self.mao_k);
            }
        }
    }

    // ------------------------------------------------------------------ tchau
    /// Mão aberta (palma para a câmera) acenando. `anchor` em unidades da arte (transform `head`).
    pub fn draw_wave(&mut self, frame: &mut Pixmap, head: Transform, t: f32, anchor: (f32, f32), cfg: &Config) {
        let ease = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        // sobe, acena, desce
        let inn = ease(t / 0.35);
        let outn = ease((WAVE_LEN - t) / 0.4);
        let vis = inn.min(outn);
        if vis <= 0.001 {
            return;
        }
        let w = ((t - 0.2).max(0.0) * std::f32::consts::TAU * 2.1).sin();
        let ang = w * 0.42 * vis + 0.12; // giro do pulso
        if self.wave_mesh.is_none() {
            self.wave_mesh = Some(hand_mesh(self.mao_estrela));
        }
        let mesh = self.wave_mesh.as_ref().unwrap();
        let wrist = [0.0, 0.0, -0.030];
        // gira no pulso e inclina um pouco para a câmera
        let xf = Xf::about(Xf::ry(ang).then_after(&Xf::rx(-0.12)), wrist);
        let dev = head.sx;
        let view = View { incl: 0.0, giro: 180.0, ppm: WAVE_ART_PPM * dev, glow: cfg.pose_brilho * 2.0 };
        let items = [Item { src: Src::Mesh(mesh), xf, lit: false }];
        let Some(out) = self.wave_raster.render(&self.ctrl, &items, &view) else { return };
        let mut pt = [tiny_skia::Point::from_xy(anchor.0, anchor.1 + (1.0 - vis) * 90.0)];
        head.map_points(&mut pt);
        let (px, py) = (pt[0].x - out.origin.0, pt[0].y - out.origin.1);
        // brilho por baixo (vira uma aura em volta) e a mão por cima, mantendo o relevo
        if let Some(g) = &out.glow {
            frame.draw_pixmap(
                0,
                0,
                g.as_ref(),
                &PixmapPaint { opacity: vis, blend_mode: BlendMode::Plus, quality: FilterQuality::Bilinear },
                Transform::from_row(2.0, 0.0, 0.0, 2.0, px, py),
                None,
            );
        }
        frame.draw_pixmap(
            0,
            0,
            out.img.as_ref(),
            &PixmapPaint { opacity: vis, blend_mode: BlendMode::SourceOver, quality: FilterQuality::Bilinear },
            Transform::from_translate(px, py),
            None,
        );
    }
}

// ---------------------------------------------------------------------- mão lisa do tchau
// Feita como uma superfície implícita (palma + dedos unidos suavemente) e convertida em
// malha uma vez só (tetraedros em grade), com normais tiradas do próprio campo: fica lisa,
// sem emendas, mas com o relevo dos dedos e da palma.

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}

fn sd_cap(p: V3, a: V3, b: V3, r0: f32, r1: f32) -> f32 {
    let pa = sub(p, a);
    let ba = sub(b, a);
    let h = (dot(pa, ba) / dot(ba, ba)).clamp(0.0, 1.0);
    len(sub(pa, mul(ba, h))) - (r0 + (r1 - r0) * h)
}

struct HandSdf {
    caps: Vec<(V3, V3, f32, f32, f32)>, // a, b, r0, r1, k (suavidade da união)
}

impl HandSdf {
    fn new() -> Self {
        let mut caps = Vec::new();
        // palma (x = lado do polegar, z = cima, -y = câmera): cápsulas largas bem fundidas
        // o lado do mindinho (esquerda na imagem) é mais estreito que o do polegar
        for (z, hw, hl, r) in [
            (-0.013f32, 0.0105f32, 0.0055f32, 0.0085f32),
            (-0.002, 0.0125, 0.0072, 0.0088),
            (0.009, 0.0135, 0.0088, 0.0088),
            (0.0165, 0.0128, 0.0098, 0.0080),
        ] {
            caps.push(([-hl, 0.0, z], [hw, 0.0, z], r, r, 0.010));
        }
        // almofada do polegar
        caps.push(([0.006, -0.002, -0.016], [0.013, -0.003, -0.004], 0.0085, 0.0090, 0.008));
        // dedos (indicador → mindinho), 3 falanges com curva leve para a palma
        let fingers: [(f32, [f32; 3], f32, f32); 4] = [
            (0.0128, [0.0185, 0.0118, 0.0098], 0.0057, 0.13),
            (0.0043, [0.0205, 0.0128, 0.0102], 0.0059, 0.03),
            (-0.0045, [0.0195, 0.0122, 0.0098], 0.0056, -0.07),
            (-0.0120, [0.0150, 0.0094, 0.0082], 0.0049, -0.16),
        ];
        let up: V3 = [0.0, 0.0, 1.0];
        let fwd: V3 = [0.0, -1.0, 0.0];
        for (x, segs, r, spread) in fingers {
            let dir0 = norm(add(mul(up, spread.cos()), [spread.sin(), 0.0, 0.0]));
            let mut p = [x, 0.0, 0.0175];
            let mut cum = 0.0f32;
            for (k, l) in segs.iter().enumerate() {
                cum += if k == 0 { 0.08 } else { 0.14 };
                let d = norm(add(mul(dir0, cum.cos()), mul(fwd, cum.sin())));
                let q = add(p, mul(d, *l));
                let r0 = r * (1.0 - 0.07 * k as f32);
                let r1 = r * (1.0 - 0.07 * (k + 1) as f32);
                // primeira falange funde com a palma; juntas com fusão pequena (dá o relevo)
                caps.push((p, q, r0, r1, if k == 0 { 0.0045 } else { 0.0012 }));
                p = q;
            }
        }
        // polegar
        caps.push(([0.0150, -0.0030, -0.0080], [0.0280, -0.0075, 0.0030], 0.0078, 0.0069, 0.006));
        caps.push(([0.0280, -0.0075, 0.0030], [0.0358, -0.0100, 0.0132], 0.0069, 0.0062, 0.0012));
        caps.push(([0.0358, -0.0100, 0.0132], [0.0398, -0.0115, 0.0222], 0.0062, 0.0055, 0.0012));
        HandSdf { caps }
    }

    fn eval(&self, p: V3) -> f32 {
        let mut d = f32::MAX;
        for (a, b, r0, r1, k) in &self.caps {
            let c = sd_cap(p, *a, *b, *r0, *r1);
            d = if d == f32::MAX { c } else { smin(d, c, *k) };
        }
        d
    }

    fn grad(&self, p: V3) -> V3 {
        let h = 0.0004;
        norm([
            self.eval(add(p, [h, 0.0, 0.0])) - self.eval(sub(p, [h, 0.0, 0.0])),
            self.eval(add(p, [0.0, h, 0.0])) - self.eval(sub(p, [0.0, h, 0.0])),
            self.eval(add(p, [0.0, 0.0, h])) - self.eval(sub(p, [0.0, 0.0, h])),
        ])
    }
}

/// Malha lisa da mão (gerada uma vez).
pub fn hand_mesh(mat: u8) -> Mesh {
    use std::collections::HashMap;
    let sdf = HandSdf::new();
    let h = 0.0009f32;
    let lo: V3 = [-0.030, -0.022, -0.032];
    let hi: V3 = [0.052, 0.014, 0.072];
    let n = [((hi[0] - lo[0]) / h) as usize + 1, ((hi[1] - lo[1]) / h) as usize + 1, ((hi[2] - lo[2]) / h) as usize + 1];
    let idx = |i: usize, j: usize, k: usize| (k * n[1] + j) * n[0] + i;
    let pt = |i: usize, j: usize, k: usize| [lo[0] + i as f32 * h, lo[1] + j as f32 * h, lo[2] + k as f32 * h];
    let mut val = vec![0.0f32; n[0] * n[1] * n[2]];
    for k in 0..n[2] {
        for j in 0..n[1] {
            for i in 0..n[0] {
                val[idx(i, j, k)] = sdf.eval(pt(i, j, k));
            }
        }
    }
    let mut mesh = Mesh::default();
    let mut edges: HashMap<(usize, usize), u32> = HashMap::new();
    let mut vert = |a: usize, pa: V3, b: usize, pb: V3, va: f32, vb: f32, mesh: &mut Mesh| -> u32 {
        let key = if a < b { (a, b) } else { (b, a) };
        if let Some(&v) = edges.get(&key) {
            return v;
        }
        let t = va / (va - vb);
        let p = lerp(pa, pb, t);
        let id = mesh.pos.len() as u32;
        mesh.pos.push(p);
        mesh.nrm.push(sdf.grad(p));
        mesh.mat.push(mat);
        edges.insert(key, id);
        id
    };
    const CORNER: [(usize, usize, usize); 8] = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0), (0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)];
    const TETS: [[usize; 4]; 6] = [[0, 5, 1, 6], [0, 1, 2, 6], [0, 2, 3, 6], [0, 3, 7, 6], [0, 7, 4, 6], [0, 4, 5, 6]];
    for k in 0..n[2] - 1 {
        for j in 0..n[1] - 1 {
            for i in 0..n[0] - 1 {
                let mut ci = [0usize; 8];
                let mut cv = [0.0f32; 8];
                let mut cp = [[0.0f32; 3]; 8];
                let (mut any_in, mut any_out) = (false, false);
                for (c, (di, dj, dk)) in CORNER.iter().enumerate() {
                    ci[c] = idx(i + di, j + dj, k + dk);
                    cv[c] = val[ci[c]];
                    cp[c] = pt(i + di, j + dj, k + dk);
                    if cv[c] < 0.0 {
                        any_in = true;
                    } else {
                        any_out = true;
                    }
                }
                if !(any_in && any_out) {
                    continue;
                }
                for t in TETS {
                    let ins: Vec<usize> = t.iter().copied().filter(|&c| cv[c] < 0.0).collect();
                    let outs: Vec<usize> = t.iter().copied().filter(|&c| cv[c] >= 0.0).collect();
                    let mut e = |a: usize, b: usize, m: &mut Mesh| vert(ci[a], cp[a], ci[b], cp[b], cv[a], cv[b], m);
                    let tris: Vec<[u32; 3]> = match ins.len() {
                        1 => {
                            let a = ins[0];
                            vec![[e(a, outs[0], &mut mesh), e(a, outs[1], &mut mesh), e(a, outs[2], &mut mesh)]]
                        }
                        3 => {
                            let b = outs[0];
                            vec![[e(ins[0], b, &mut mesh), e(ins[1], b, &mut mesh), e(ins[2], b, &mut mesh)]]
                        }
                        2 => {
                            let (a0, a1, b0, b1) = (ins[0], ins[1], outs[0], outs[1]);
                            let p0 = e(a0, b0, &mut mesh);
                            let p1 = e(a0, b1, &mut mesh);
                            let p2 = e(a1, b1, &mut mesh);
                            let p3 = e(a1, b0, &mut mesh);
                            vec![[p0, p1, p2], [p0, p2, p3]]
                        }
                        _ => vec![],
                    };
                    for mut tr in tris {
                        if tr[0] == tr[1] || tr[1] == tr[2] || tr[0] == tr[2] {
                            continue;
                        }
                        // orienta para fora (mesmo sentido do gradiente)
                        let (a, b, c) = (mesh.pos[tr[0] as usize], mesh.pos[tr[1] as usize], mesh.pos[tr[2] as usize]);
                        let fnrm = cross(sub(b, a), sub(c, a));
                        let g = add(add(mesh.nrm[tr[0] as usize], mesh.nrm[tr[1] as usize]), mesh.nrm[tr[2] as usize]);
                        if dot(fnrm, g) < 0.0 {
                            tr.swap(1, 2);
                        }
                        mesh.idx.extend_from_slice(&tr);
                    }
                }
            }
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::key_shown;
    const W: u16 = 0x11; // W (tecla de jogo)
    const F: u16 = 0x21; // F (tecla de jogo e letra de "fazer")
    const Y: u16 = 0x15; // Y (lado direito)
    const SPACE: u16 = 0x39;
    const ENTER: u16 = 0x1C;

    #[test]
    fn fora_de_jogo_nenhuma_letra_acende() {
        for mode in ["auto", "jogo"] {
            for k in [W, F, Y] {
                assert!(!key_shown(mode, k, true, false), "{mode} {k:#x}");
            }
        }
        // espaço e Enter não escrevem nada legível
        assert!(key_shown("auto", SPACE, true, false));
        assert!(key_shown("auto", ENTER, true, false));
    }

    #[test]
    fn em_jogo_de_tela_cheia_continua_como_antes() {
        assert!(key_shown("auto", W, false, false));
        assert!(key_shown("auto", Y, false, false));
        assert!(!key_shown("auto", Y, false, true)); // digitando no chat do jogo
        assert!(key_shown("jogo", W, false, false));
        assert!(!key_shown("jogo", Y, false, false));
    }

    #[test]
    fn todas_mostra_tudo() {
        assert!(key_shown("todas", F, true, true));
    }
}
