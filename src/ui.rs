//! Menu próprio, desenhado com tiny-skia na janela de prévia (sem framework de UI):
//! prévia da câmera à esquerda, ajustes com mouse à direita.
use crate::config::Config;
use std::collections::HashMap;
use tiny_skia::{Color, FillRule, FilterQuality, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Transform};

pub const WIN_W: usize = 1000;
pub const WIN_H: usize = 720;
const PREV: (f32, f32, f32, f32) = (16.0, 16.0, 640.0, 360.0);
const PANEL_X: f32 = 676.0;
const PANEL_W: f32 = 308.0;

// paleta
const BG: [u8; 3] = [0x12, 0x0e, 0x1a];
const CARD: [u8; 3] = [0x1d, 0x17, 0x2a];
const TRACK: [u8; 3] = [0x33, 0x2a, 0x45];
const ACCENT: [u8; 3] = [0xb4, 0x8c, 0xff];
const TEXT: [u8; 3] = [0xec, 0xe6, 0xff];
const MUTED: [u8; 3] = [0x9a, 0x90, 0xb4];
const OK: [u8; 3] = [0x6e, 0xe0, 0x9a];
const WARN: [u8; 3] = [0xff, 0xb4, 0x6e];

#[derive(Default, Clone, Copy)]
pub struct Input {
    pub x: f32,
    pub y: f32,
    pub down: bool,
    pub pressed: bool,
    pub wheel: f32,
}

pub struct Status<'a> {
    pub cam: &'a str,
    pub cam_ok: bool,
    pub mic: &'a str,
    pub mic_ok: bool,
    pub meter: f32,
    pub ms: f32,
    /// pior quadro dos últimos segundos (ms)
    pub worst_ms: f32,
    pub note: Option<&'a str>,
    pub mics: &'a [String],
    pub fundos: &'a [(String, String)], // (valor, rótulo)
    /// None = pose desligada; Some(true) = controle conectado
    pub pad: Option<bool>,
    pub raw_ok: bool,
    pub pose_ms: f32,
    pub afk: bool,
    /// nome da tecla do AFK ("" = nenhuma)
    pub afk_key: &'a str,
    /// capturando tecla para: 0 = AFK, 1 = tchau
    pub capturing: Option<u8>,
    pub wave_key: &'a str,
    pub hotkey_ok: bool,
    /// microfone mutado / erro ao mutar
    pub afk_msg: Option<&'a str>,
    /// presets salvos: (nome, está em uso)
    pub presets: &'a [(String, bool)],
    pub preset_msg: Option<&'a str>,
    /// o preset em uso tem mudanças que ainda não foram para ele
    pub preset_changed: bool,
    pub can_undo: bool,
    /// atalhos Ctrl+Alt+1…9 ligados
    pub preset_keys: bool,
}

#[derive(Default)]
pub struct Actions {
    pub changed: bool,
    pub fake_talk: bool,
    pub open_config: bool,
    pub open_folder: bool,
    pub refresh_lists: bool,
    pub afk_toggle: bool,
    /// escolher/limpar tecla: 0 = AFK, 1 = tchau
    pub capture_key: Option<u8>,
    pub clear_key: Option<u8>,
    pub wave: bool,
    pub preset_save: Option<String>,
    pub preset_apply: Option<String>,
    pub preset_delete: Option<String>,
    /// salvar o visual atual por cima deste preset
    pub preset_overwrite: Option<String>,
    pub undo: bool,
    /// mexeu no volume dos sons: toca um bipe de teste
    pub som_teste: bool,
}

struct Glyph {
    w: usize,
    h: usize,
    xmin: i32,
    ymin: i32,
    adv: f32,
    bmp: Vec<u8>,
}

pub struct Ui {
    pub pix: Pixmap,
    font: fontdue::Font,
    bold: fontdue::Font,
    cache: HashMap<(char, u32, bool), Glyph>,
    active: Option<u32>, // slider sendo arrastado
    id: u32,
    input: Input,
    hover_id: Option<u32>,
    /// aba do painel: 0 = ajustes, 1 = poses
    pub tab: u8,
    /// letras digitadas desde o último quadro do menu (WM_CHAR)
    pub chars: Vec<u32>,
    name_buf: String,
    name_focus: bool,
    confirm_del: Option<String>,
    preset_scroll: usize,
    blink: u32,
    /// prévia em tela cheia (sem o menu)
    pub full: bool,
    full_t: u32,
    /// lista aberta de um seletor (ex.: microfones) e o item escolhido nela
    popup: Option<Popup>,
    popup_new: bool,
    popup_pick: Option<(String, usize)>,
}

/// Lista que abre por cima do menu ao clicar no meio de um seletor.
struct Popup {
    key: String,
    x: f32,
    y: f32,
    w: f32,
    items: Vec<String>,
    sel: usize,
}

fn c(rgb: [u8; 3], a: f32) -> Color {
    Color::from_rgba8(rgb[0], rgb[1], rgb[2], (a.clamp(0.0, 1.0) * 255.0) as u8)
}

fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = 0.5523 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

impl Ui {
    pub fn new() -> Self {
        let font = fontdue::Font::from_bytes(&include_bytes!("../assets/Poppins-Regular.ttf")[..], Default::default()).unwrap();
        let bold = fontdue::Font::from_bytes(&include_bytes!("../assets/Poppins-Medium.ttf")[..], Default::default()).unwrap();
        Ui {
            pix: Pixmap::new(WIN_W as u32, WIN_H as u32).unwrap(),
            font,
            bold,
            cache: HashMap::new(),
            active: None,
            id: 0,
            input: Input::default(),
            hover_id: None,
            tab: 0,
            chars: Vec::new(),
            name_buf: String::new(),
            name_focus: false,
            confirm_del: None,
            preset_scroll: 0,
            blink: 0,
            full: false,
            full_t: 0,
            popup: None,
            popup_new: false,
            popup_pick: None,
        }
    }

    // ---------------------------------------------------------- desenho básico
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, col: Color) {
        if let Some(p) = rrect(x, y, w, h, r) {
            let mut paint = Paint::default();
            paint.set_color(col);
            paint.anti_alias = true;
            self.pix.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }

    fn tri(&mut self, x: f32, y: f32, s: f32, left: bool, col: Color) {
        let mut pb = PathBuilder::new();
        if left {
            pb.move_to(x + s * 0.65, y - s * 0.6);
            pb.line_to(x - s * 0.45, y);
            pb.line_to(x + s * 0.65, y + s * 0.6);
        } else {
            pb.move_to(x - s * 0.65, y - s * 0.6);
            pb.line_to(x + s * 0.45, y);
            pb.line_to(x - s * 0.65, y + s * 0.6);
        }
        pb.close();
        if let Some(p) = pb.finish() {
            let mut paint = Paint::default();
            paint.set_color(col);
            paint.anti_alias = true;
            self.pix.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }

    fn glyph(&mut self, ch: char, size: u32, bold: bool) -> &Glyph {
        let font = if bold { &self.bold } else { &self.font };
        self.cache.entry((ch, size, bold)).or_insert_with(|| {
            let (m, bmp) = font.rasterize(ch, size as f32);
            Glyph { w: m.width, h: m.height, xmin: m.xmin, ymin: m.ymin, adv: m.advance_width, bmp }
        })
    }

    pub fn text_w(&mut self, s: &str, size: u32, bold: bool) -> f32 {
        s.chars().map(|ch| self.glyph(ch, size, bold).adv).sum()
    }

    /// Escreve texto com a linha de base em `y`. Corta com "…" se passar de `max_w`.
    fn text(&mut self, s: &str, x: f32, y: f32, size: u32, bold: bool, col: [u8; 3], max_w: f32) {
        let mut chars: Vec<char> = s.chars().collect();
        if self.text_w(s, size, bold) > max_w {
            let ell = self.glyph('…', size, bold).adv;
            while !chars.is_empty() && chars.iter().map(|&ch| self.glyph(ch, size, bold).adv).sum::<f32>() + ell > max_w {
                chars.pop();
            }
            chars.push('…');
        }
        let (pw, ph) = (self.pix.width() as i32, self.pix.height() as i32);
        let mut pen = x;
        for ch in chars {
            let (w, h, xmin, ymin, adv, bmp) = {
                let g = self.glyph(ch, size, bold);
                (g.w, g.h, g.xmin, g.ymin, g.adv, g.bmp.clone())
            };
            let gx = pen.round() as i32 + xmin;
            let gy = y.round() as i32 - h as i32 - ymin;
            let d = self.pix.data_mut();
            for j in 0..h {
                let py = gy + j as i32;
                if py < 0 || py >= ph {
                    continue;
                }
                for i in 0..w {
                    let px = gx + i as i32;
                    if px < 0 || px >= pw {
                        continue;
                    }
                    let a = bmp[j * w + i] as u32;
                    if a == 0 {
                        continue;
                    }
                    let o = ((py * pw + px) * 4) as usize;
                    for k in 0..3 {
                        d[o + k] = ((col[k] as u32 * a + d[o + k] as u32 * (255 - a)) / 255) as u8;
                    }
                    d[o + 3] = 255;
                }
            }
            pen += adv;
        }
    }

    fn inside(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        let i = &self.input;
        i.x >= x && i.x < x + w && i.y >= y && i.y < y + h
    }

    fn next_id(&mut self) -> u32 {
        self.id += 1;
        self.id
    }

    // ---------------------------------------------------------- widgets
    fn header(&mut self, s: &str, y: &mut f32) {
        *y += 8.0;
        self.text(s, PANEL_X + 14.0, *y + 14.0, 13, true, ACCENT, PANEL_W);
        *y += 22.0;
    }

    /// Linha "Rótulo  ◀ valor ▶". Devolve -1, 0 ou +1.
    /// Tem uma lista aberta por cima do menu?
    #[allow(dead_code)]
    pub fn has_popup(&self) -> bool {
        self.popup.is_some()
    }

    /// Seletor com lista: as setas trocam um por um e clicar no meio abre a lista inteira.
    fn select_list(&mut self, key: &str, label: &str, items: &[String], cur: usize, y: &mut f32) -> Option<usize> {
        let y0 = *y;
        let value = items.get(cur).cloned().unwrap_or_default();
        let (d, mid) = self.selector_ex(label, &value, y);
        if let Some((k, i)) = self.popup_pick.take() {
            if k == key {
                return Some(i);
            }
            self.popup_pick = Some((k, i));
        }
        if mid && !items.is_empty() {
            // a lista usa a largura toda do painel para caber nomes longos de microfone
            self.popup = Some(Popup { key: key.into(), x: PANEL_X + 14.0, y: y0 + 30.0, w: PANEL_W - 28.0, items: items.to_vec(), sel: cur });
            self.popup_new = true;
            return None;
        }
        if d != 0 && !items.is_empty() {
            return Some(((cur as i32 + d).rem_euclid(items.len() as i32)) as usize);
        }
        None
    }

    /// Desenha a lista aberta por cima de tudo e trata o clique nela.
    fn draw_popup(&mut self) {
        let Some(p) = self.popup.take() else { return };
        let row = 28.0;
        let h = row * p.items.len() as f32 + 8.0;
        let py = if p.y + h > WIN_H as f32 - 8.0 { (WIN_H as f32 - 8.0 - h).max(8.0) } else { p.y };
        self.rect(p.x - 2.0, py - 2.0, p.w + 4.0, h + 4.0, 9.0, c(ACCENT, 0.9));
        self.rect(p.x, py, p.w, h, 8.0, c(BG, 1.0));
        let mut pick = None;
        for (i, it) in p.items.iter().enumerate() {
            let ry = py + 4.0 + i as f32 * row;
            let hover = self.inside(p.x, ry, p.w, row);
            if hover || i == p.sel {
                self.rect(p.x + 4.0, ry + 1.0, p.w - 8.0, row - 2.0, 6.0, c(if hover { TRACK } else { CARD }, 1.0));
            }
            self.text(it, p.x + 12.0, ry + 19.0, 13, false, if i == p.sel { ACCENT } else { TEXT }, p.w - 24.0);
            if hover && self.input.pressed {
                pick = Some(i);
            }
        }
        let new = std::mem::take(&mut self.popup_new);
        if let Some(i) = pick {
            self.popup_pick = Some((p.key, i));
        } else if new || !(self.input.pressed && !self.inside(p.x, py, p.w, h)) {
            self.popup = Some(p); // continua aberta (o clique que abriu não fecha)
        }
    }

    fn selector(&mut self, label: &str, value: &str, y: &mut f32) -> i32 {
        let (d, mid) = self.selector_ex(label, value, y);
        if mid { 1 } else { d }
    }

    /// Seletor ◀ valor ▶. Devolve (-1/+1 pelas setas ou roda do mouse, clicou no meio?).
    fn selector_ex(&mut self, label: &str, value: &str, y: &mut f32) -> (i32, bool) {
        let x = PANEL_X + 14.0;
        let h = 30.0;
        self.text(label, x, *y + 20.0, 13, false, MUTED, 96.0);
        let bx = x + 98.0;
        let bw = PANEL_W - 28.0 - 98.0;
        let hover = self.inside(bx, *y, bw, h);
        self.rect(bx, *y + 1.0, bw, h - 2.0, 7.0, c(if hover { TRACK } else { CARD }, 1.0));
        let mut r = 0;
        let mut mid = false;
        let left_hit = self.inside(bx, *y, 30.0, h);
        let right_hit = self.inside(bx + bw - 30.0, *y, 30.0, h);
        self.tri(bx + 14.0, *y + h / 2.0, 7.0, true, c(if left_hit { ACCENT } else { TEXT }, 1.0));
        self.tri(bx + bw - 14.0, *y + h / 2.0, 7.0, false, c(if right_hit { ACCENT } else { TEXT }, 1.0));
        let tw = self.text_w(value, 13, false).min(bw - 64.0);
        self.text(value, bx + (bw - tw) / 2.0, *y + 20.0, 13, false, TEXT, bw - 64.0);
        if self.input.pressed {
            if left_hit {
                r = -1;
            } else if right_hit {
                r = 1;
            } else if hover {
                mid = true;
            }
        }
        if hover && self.input.wheel != 0.0 {
            r = if self.input.wheel > 0.0 { -1 } else { 1 };
        }
        *y += h + 6.0;
        (r, mid)
    }

    fn slider(&mut self, label: &str, v: &mut f32, lo: f32, hi: f32, fmt: &dyn Fn(f32) -> String, y: &mut f32) -> bool {
        let id = self.next_id();
        let x = PANEL_X + 14.0;
        let h = 30.0;
        let tx = x + 98.0;
        let tw = PANEL_W - 28.0 - 98.0 - 48.0;
        self.text(label, x, *y + 20.0, 13, false, MUTED, 96.0);
        let hover = self.inside(tx - 6.0, *y, tw + 12.0, h);
        if self.input.pressed && hover {
            self.active = Some(id);
        }
        let mut changed = false;
        if self.active == Some(id) {
            let f = ((self.input.x - tx) / tw).clamp(0.0, 1.0);
            let nv = lo + f * (hi - lo);
            if (nv - *v).abs() > 1e-6 {
                *v = nv;
                changed = true;
            }
        } else if hover && self.input.wheel != 0.0 {
            *v = (*v + self.input.wheel.signum() * (hi - lo) * 0.02).clamp(lo, hi);
            changed = true;
        }
        if hover {
            self.hover_id = Some(id);
        }
        let f = ((*v - lo) / (hi - lo)).clamp(0.0, 1.0);
        let cy = *y + h / 2.0;
        self.rect(tx, cy - 3.0, tw, 6.0, 3.0, c(TRACK, 1.0));
        self.rect(tx, cy - 3.0, tw * f, 6.0, 3.0, c(ACCENT, 1.0));
        let kr = if hover || self.active == Some(id) { 8.0 } else { 7.0 };
        self.rect(tx + tw * f - kr, cy - kr, kr * 2.0, kr * 2.0, kr, c(TEXT, 1.0));
        let s = fmt(*v);
        self.text(&s, tx + tw + 12.0, *y + 20.0, 12, false, TEXT, 44.0);
        *y += h + 2.0;
        changed
    }

    fn toggle(&mut self, label: &str, v: &mut bool, x: f32, y: f32, w: f32) -> bool {
        let h = 28.0;
        let hover = self.inside(x, y, w, h);
        let sw = 34.0;
        self.rect(x, y + 6.0, sw, 18.0, 9.0, c(if *v { ACCENT } else { TRACK }, 1.0));
        let kx = if *v { x + sw - 16.0 } else { x + 2.0 };
        self.rect(kx, y + 8.0, 14.0, 14.0, 7.0, c(TEXT, 1.0));
        self.text(label, x + sw + 8.0, y + 20.0, 13, false, if hover { TEXT } else { MUTED }, w - sw - 8.0);
        if self.input.pressed && hover {
            *v = !*v;
            return true;
        }
        false
    }

    fn button(&mut self, label: &str, x: f32, y: f32, w: f32, h: f32, primary: bool) -> (bool, bool) {
        let hover = self.inside(x, y, w, h);
        let held = hover && self.input.down;
        let bg = if primary { if held { [0x8e, 0x66, 0xe0] } else if hover { [0xc4, 0xa2, 0xff] } else { ACCENT } } else if hover { TRACK } else { CARD };
        self.rect(x, y, w, h, 8.0, c(bg, 1.0));
        let tw = self.text_w(label, 13, true).min(w - 12.0);
        self.text(label, x + (w - tw) / 2.0, y + h / 2.0 + 5.0, 13, true, if primary { [0x1a, 0x10, 0x2a] } else { TEXT }, w - 12.0);
        (self.input.pressed && hover, held)
    }

    // ---------------------------------------------------------- tela inteira
    /// Desenha a janela inteira e aplica os cliques em `cfg`.
    pub fn frame(&mut self, input: Input, cam_frame: &Pixmap, cfg: &mut Config, st: &Status) -> Actions {
        self.input = input;
        self.id = 0;
        self.hover_id = None;
        if !input.down {
            self.active = None;
        }
        let mut act = Actions::default();
        self.pix.fill(c(BG, 1.0));

        // ---- prévia em tela cheia: só a câmera; clique (ou Esc/F11) volta
        if self.full {
            self.full_t = self.full_t.saturating_add(1);
            let (ww, wh) = (WIN_W as f32, WIN_H as f32);
            let s = (ww / cam_frame.width() as f32).min(wh / cam_frame.height() as f32);
            let (dw, dh) = (cam_frame.width() as f32 * s, cam_frame.height() as f32 * s);
            self.pix.fill(Color::from_rgba8(0, 0, 0, 255));
            self.pix.draw_pixmap(
                0,
                0,
                cam_frame.as_ref(),
                &PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() },
                Transform::from_row(s, 0.0, 0.0, s, (ww - dw) / 2.0, (wh - dh) / 2.0),
                None,
            );
            // dica some sozinha depois de uns segundos
            if self.full_t < 90 {
                let a = if self.full_t < 70 { 0.85 } else { 0.85 * (90 - self.full_t) as f32 / 20.0 };
                let t = "Clique, Esc ou F11 para voltar ao menu";
                let tw = self.text_w(t, 13, false);
                self.rect((ww - tw) / 2.0 - 14.0, wh - 52.0, tw + 28.0, 32.0, 10.0, c(CARD, a));
                self.text(t, (ww - tw) / 2.0, wh - 31.0, 13, false, TEXT, tw + 4.0);
            }
            if self.input.pressed {
                self.full = false;
            }
            return act;
        }
        self.full_t = 0;

        // ---- prévia + status + botões
        // câmera em pé (720x1280 etc.): prévia alta à esquerda e o resto numa coluna ao lado;
        // câmera deitada: prévia larga em cima e o resto embaixo
        let (fw, fh) = (cam_frame.width() as f32, cam_frame.height() as f32);
        let (px, py) = (PREV.0, PREV.1);
        let col_right = PREV.0 + PREV.2; // borda direita da coluna da esquerda
        if fh > fw {
            let ph = WIN_H as f32 - 2.0 * py;
            let pw = (ph * fw / fh).min(PREV.2 * 0.62).round();
            self.draw_preview(cam_frame, px, py, pw, ph);
            let sx = px + pw + 14.0;
            let sw = col_right - sx;
            let y = self.draw_status(cfg, st, sx, py, sw, true);
            self.draw_buttons(st, &mut act, sx, y + 12.0, sw, true);
        } else {
            let (pw, ph) = (PREV.2, PREV.3);
            self.draw_preview(cam_frame, px, py, pw, ph);
            let y = self.draw_status(cfg, st, px, py + ph + 18.0, pw, false);
            self.draw_buttons(st, &mut act, px, y + 12.0, pw, false);
        }

        // ---- painel de ajustes
        self.rect(PANEL_X, 16.0, PANEL_W, WIN_H as f32 - 32.0, 12.0, c(CARD, 1.0));
        // abas
        let tw = (PANEL_W - 28.0) / 5.0;
        for (i, name) in ["Ajustes", "Poses", "Ações", "Câmera", "Presets"].iter().enumerate() {
            let x = PANEL_X + 14.0 + i as f32 * tw;
            let sel = self.tab == i as u8;
            let hover = self.inside(x, 26.0, tw - 4.0, 30.0);
            self.rect(x, 26.0, tw - 4.0, 30.0, 8.0, c(if sel { ACCENT } else if hover { TRACK } else { BG }, 1.0));
            let w_ = self.text_w(name, 11, true).min(tw - 8.0);
            self.text(name, x + (tw - 4.0 - w_) / 2.0, 46.0, 11, true, if sel { [0x1a, 0x10, 0x2a] } else { TEXT }, tw - 8.0);
            if self.input.pressed && hover {
                self.tab = i as u8;
            }
        }
        let mut y = 58.0;
        // com uma lista aberta, o resto do painel não recebe cliques (ela fica por cima)
        let real_input = self.input;
        if self.popup.is_some() {
            self.input.pressed = false;
            self.input.wheel = 0.0;
        }
        let ch = match self.tab {
            0 => self.panel_main(cfg, st, &mut act, &mut y),
            1 => self.panel_poses(cfg, st, &mut y),
            2 => self.panel_afk(cfg, st, &mut act, &mut y),
            3 => self.panel_camera(cfg, st, &mut y),
            _ => self.panel_presets(cfg, st, &mut act, &mut y),
        };
        self.input = real_input;
        self.draw_popup();
        if ch {
            cfg.sanitize();
        }
        act.changed = ch;
        act
    }

    /// Desenha a imagem da câmera encaixada no retângulo (com faixas pretas se sobrar espaço).
    fn draw_preview(&mut self, cam_frame: &Pixmap, px: f32, py: f32, pw: f32, ph: f32) {
        self.rect(px - 1.0, py - 1.0, pw + 2.0, ph + 2.0, 6.0, c(TRACK, 1.0));
        let s = (pw / cam_frame.width() as f32).min(ph / cam_frame.height() as f32);
        let (dw, dh) = (cam_frame.width() as f32 * s, cam_frame.height() as f32 * s);
        if let Some(r) = Rect::from_xywh(px, py, pw, ph) {
            let mut paint = Paint::default();
            paint.set_color(Color::from_rgba8(0, 0, 0, 255));
            self.pix.fill_rect(r, &paint, Transform::identity(), None);
        }
        self.pix.draw_pixmap(
            0,
            0,
            cam_frame.as_ref(),
            &PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() },
            Transform::from_row(s, 0.0, 0.0, s, px + (pw - dw) / 2.0, py + (ph - dh) / 2.0),
            None,
        );
    }

    /// Quebra o texto em linhas que cabem na largura.
    fn wrap(&mut self, s: &str, size: u32, max_w: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut cur = String::new();
        for w in s.split_whitespace() {
            let cand = if cur.is_empty() { w.to_string() } else { format!("{cur} {w}") };
            if !cur.is_empty() && self.text_w(&cand, size, false) > max_w {
                lines.push(std::mem::replace(&mut cur, w.to_string()));
            } else {
                cur = cand;
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        lines
    }

    /// Cartão de status (câmera, microfone, medidor). `narrow`: coluna estreita ao lado da
    /// prévia vertical. Devolve onde o cartão termina.
    fn draw_status(&mut self, cfg: &Config, st: &Status, lx: f32, y: f32, pw: f32, narrow: bool) -> f32 {
        let dot = |ok: bool| if ok { OK } else { WARN };
        let perf = format!("{:.1} ms · pior {:.0} ms", st.ms, st.worst_ms);
        let note = st.note.unwrap_or("A marca branca é o filtro de ruído: a barra precisa passar dela quando você fala.");
        let note_col = if st.note.is_some() { WARN } else { MUTED };
        if narrow {
            let note_lines = self.wrap(note, 12, pw - 28.0);
            let h = 150.0 + note_lines.len() as f32 * 17.0;
            self.rect(lx, y, pw, h, 10.0, c(CARD, 1.0));
            self.rect(lx + 14.0, y + 15.0, 9.0, 9.0, 4.5, c(dot(st.cam_ok), 1.0));
            self.text("Webcam", lx + 30.0, y + 24.0, 13, true, TEXT, pw - 44.0);
            self.text(st.cam, lx + 14.0, y + 44.0, 12, false, TEXT, pw - 28.0);
            self.text(&perf, lx + 14.0, y + 62.0, 12, false, MUTED, pw - 28.0);
            self.rect(lx + 14.0, y + 79.0, 9.0, 9.0, 4.5, c(dot(st.mic_ok), 1.0));
            self.text("Microfone", lx + 30.0, y + 88.0, 13, true, TEXT, pw - 44.0);
            self.text(st.mic, lx + 14.0, y + 108.0, 12, false, TEXT, pw - 28.0);
            let (mx, my, mw) = (lx + 14.0, y + 118.0, pw - 28.0);
            self.meter(cfg, st, mx, my, mw);
            let mut ty = y + 150.0;
            for l in note_lines {
                self.text(&l, lx + 14.0, ty, 12, false, note_col, pw - 28.0);
                ty += 17.0;
            }
            return y + h;
        }
        self.rect(lx, y, pw, 128.0, 10.0, c(CARD, 1.0));
        self.rect(lx + 14.0, y + 15.0, 9.0, 9.0, 4.5, c(dot(st.cam_ok), 1.0));
        self.text(&format!("Webcam: {}", st.cam), lx + 30.0, y + 24.0, 13, false, TEXT, pw - 175.0);
        // tempo médio de cada quadro e o pior dos últimos segundos (travadinhas)
        let perf_w = self.text_w(&perf, 12, false);
        self.text(&perf, lx + pw - 14.0 - perf_w, y + 24.0, 12, false, MUTED, perf_w + 2.0);
        self.rect(lx + 14.0, y + 41.0, 9.0, 9.0, 4.5, c(dot(st.mic_ok), 1.0));
        self.text(&format!("Microfone: {}", st.mic), lx + 30.0, y + 50.0, 13, false, TEXT, pw - 44.0);
        self.meter(cfg, st, lx + 14.0, y + 62.0, pw - 28.0);
        self.text(note, lx + 14.0, y + 92.0, 12, false, note_col, pw - 28.0);
        y + 128.0
    }

    /// Medidor do microfone com a marca do filtro de ruído.
    fn meter(&mut self, cfg: &Config, st: &Status, mx: f32, my: f32, mw: f32) {
        self.rect(mx, my, mw, 12.0, 6.0, c(TRACK, 1.0));
        let talking = st.meter > cfg.limiar;
        self.rect(mx, my, mw * st.meter.clamp(0.0, 1.0), 12.0, 6.0, c(if talking { OK } else { MUTED }, 1.0));
        let gx = mx + mw * cfg.limiar;
        self.rect(gx - 1.0, my - 3.0, 2.0, 18.0, 1.0, c(TEXT, 0.9));
    }

    /// Botões de baixo (em linha) ou da coluna ao lado da prévia vertical (um embaixo do outro).
    fn draw_buttons(&mut self, st: &Status, act: &mut Actions, lx: f32, y: f32, pw: f32, stacked: bool) {
        let gap = 8.0;
        let (bw, bh) = if stacked { (pw, 34.0) } else { ((pw - 4.0 * gap) / 5.0, 36.0) };
        let pos = |i: f32| if stacked { (lx, y + i * (bh + gap)) } else { (lx + i * (bw + gap), y) };
        let (x, yy) = pos(0.0);
        let (_, held) = self.button("Testar fala", x, yy, bw, bh, true);
        act.fake_talk = held;
        let (x, yy) = pos(1.0);
        if self.button("Desfazer", x, yy, bw, bh, false).0 && st.can_undo {
            act.undo = true;
        }
        let (x, yy) = pos(2.0);
        if self.button("Tela cheia", x, yy, bw, bh, false).0 {
            self.full = true;
        }
        let (x, yy) = pos(3.0);
        if self.button("Pasta de fundos", x, yy, bw, bh, false).0 {
            act.open_folder = true;
        }
        let (x, yy) = pos(4.0);
        if self.button("olho.toml", x, yy, bw, bh, false).0 {
            act.open_config = true;
        }
    }

    fn panel_main(&mut self, cfg: &mut Config, st: &Status, act: &mut Actions, yref: &mut f32) -> bool {
        let mut ch = false;
        let mut y = *yref;

        self.header("Fundo", &mut y);
        let idx = st.fundos.iter().position(|(v, _)| *v == cfg.fundo).unwrap_or(0);
        let label = st.fundos.get(idx).map(|f| f.1.clone()).unwrap_or_else(|| cfg.fundo.clone());
        let d = self.selector("Fundo", &label, &mut y);
        if d != 0 && !st.fundos.is_empty() {
            let n = st.fundos.len() as i32;
            cfg.fundo = st.fundos[((idx as i32 + d).rem_euclid(n)) as usize].0.clone();
            ch = true;
            act.refresh_lists = true;
        }
        if cfg.fundo.starts_with("img:") {
            let mut e = cfg.imagem_escurecer;
            if self.slider("Escurecer", &mut e, 0.0, 0.8, &|v| format!("{:.0}%", v * 100.0), &mut y) {
                cfg.imagem_escurecer = e;
                ch = true;
            }
            let half = (PANEL_W - 28.0) / 2.0;
            let (x0, yy) = (PANEL_X + 14.0, y);
            ch |= self.toggle("Movimento", &mut cfg.imagem_movimento, x0, yy, half);
            ch |= self.toggle("Granulado", &mut cfg.imagem_granulado, x0 + half, yy, half);
            y += 32.0;
        } else if cfg.fundo == "cor" {
            let mut hue = cfg.hue();
            if self.slider("Cor", &mut hue, 0.0, 1.0, &|v| format!("{:.0}°", v * 360.0), &mut y) {
                cfg.set_hue(hue);
                ch = true;
            }
            y += 32.0;
        } else {
            self.text("Suas imagens da pasta de fundos viram fundo.", PANEL_X + 14.0, y + 14.0, 12, false, MUTED, PANEL_W - 28.0);
            y += 34.0;
        }
        let mut r = cfg.reacao_fundo;
        if self.slider("Reação à voz", &mut r, 0.0, 1.0, &|v| format!("{:.0}%", v * 100.0), &mut y) {
            cfg.reacao_fundo = r;
            ch = true;
        }

        self.header("Voz", &mut y);
        let mut items: Vec<String> = vec!["Padrão do Windows".to_string()];
        items.extend(st.mics.iter().cloned());
        let cur = if cfg.microfone.is_empty() { 0 } else { st.mics.iter().position(|m| *m == cfg.microfone).map(|i| i + 1).unwrap_or(0) };
        if cur == 0 && !cfg.microfone.is_empty() {
            items[0] = cfg.microfone.clone(); // pedido que não está na lista agora
        }
        if let Some(i) = self.select_list("mic", "Microfone", &items, cur, &mut y) {
            cfg.microfone = if i == 0 { String::new() } else { st.mics[i - 1].clone() };
            ch = true;
            act.refresh_lists = true;
        }
        const ESTILOS: [(&str, &str); 7] = [
            ("padrao", "Padrão (pulinho)"),
            ("pulsar", "Pulsar"),
            ("tremer", "Tremer"),
            ("quicar", "Quicar"),
            ("girar", "Girar a estrela"),
            ("flutuar", "Flutuar"),
            ("olhar", "Olho arregalado"),
        ];
        let ei = ESTILOS.iter().position(|e| e.0 == cfg.reacao).unwrap_or(0);
        let d = self.selector("Reação", ESTILOS[ei].1, &mut y);
        if d != 0 {
            cfg.reacao = ESTILOS[((ei as i32 + d).rem_euclid(ESTILOS.len() as i32)) as usize].0.into();
            ch = true;
        }
        ch |= self.slider("Intensidade", &mut cfg.intensidade, 0.2, 2.0, &|v| format!("{v:.1}x"), &mut y);
        let mut g = cfg.ganho;
        if self.slider("Sensibilidade", &mut g, 1.0, 40.0, &|v| format!("{v:.1}"), &mut y) {
            cfg.ganho = g;
            ch = true;
        }
        let mut l = cfg.limiar;
        if self.slider("Filtro ruído", &mut l, 0.0, 0.6, &|v| format!("{:.0}%", v * 100.0), &mut y) {
            cfg.limiar = l;
            ch = true;
        }

        self.header("Personagem e câmera", &mut y);
        let pct = |v: f32| format!("{:.0}%", v * 100.0);
        let times = |v: f32| format!("{v:.2}x");
        ch |= self.slider("Tamanho", &mut cfg.tamanho, 0.4, 1.6, &pct, &mut y);
        ch |= self.slider("Zoom", &mut cfg.zoom, 0.5, 4.0, &times, &mut y);
        ch |= self.slider("Foco", &mut cfg.foco, 0.0, 1.0, &pct, &mut y);
        ch |= self.slider("Mover lados", &mut cfg.mover_x, -0.6, 0.6, &pct, &mut y);
        ch |= self.slider("Mover altura", &mut cfg.mover_y, -0.6, 0.6, &pct, &mut y);

        self.header("Efeitos", &mut y);
        let half = (PANEL_W - 28.0) / 2.0;
        let x0 = PANEL_X + 14.0;
        ch |= self.toggle("Raios", &mut cfg.raios, x0, y, half);
        ch |= self.toggle("Faíscas", &mut cfg.faiscas, x0 + half, y, half);
        y += 30.0;
        ch |= self.toggle("Profundidade", &mut cfg.profundidade, x0, y, half);
        ch |= self.toggle("Contorno", &mut cfg.contorno, x0 + half, y, half);
        y += 34.0;
        if self.button("Resetar câmera", x0, y, PANEL_W - 28.0, 28.0, false).0 {
            cfg.zoom = 1.0;
            cfg.foco = 1.0;
            cfg.mover_x = 0.0;
            cfg.mover_y = 0.0;
            cfg.tamanho = 0.95;
            ch = true;
        }

        *yref = y;
        let _ = act;
        ch
    }

    /// O campo de nome do preset está recebendo digitação (o app não usa atalhos de tecla nessa hora).
    pub fn typing(&self) -> bool {
        self.name_focus && self.tab == 4
    }

    fn panel_presets(&mut self, cfg: &mut Config, st: &Status, act: &mut Actions, y: &mut f32) -> bool {
        let mut ch = false;
        let x0 = PANEL_X + 14.0;
        let full = PANEL_W - 28.0;
        self.blink = self.blink.wrapping_add(1);
        self.header("Salvar o visual atual", y);
        // ---- campo de nome
        let (fy, fh) = (*y, 34.0);
        let hover = self.inside(x0, fy, full, fh);
        if self.input.pressed {
            self.name_focus = hover;
        }
        let mut submit = false;
        if self.name_focus {
            for ch in std::mem::take(&mut self.chars) {
                match ch {
                    8 => {
                        self.name_buf.pop();
                    }
                    13 => submit = true,
                    27 => self.name_focus = false,
                    c if c >= 32 && c != 127 => {
                        if let Some(c) = char::from_u32(c) {
                            if self.name_buf.chars().count() < 32 {
                                self.name_buf.push(c);
                            }
                        }
                    }
                    _ => {}
                }
            }
        } else {
            self.chars.clear();
        }
        let border = if self.name_focus { ACCENT } else if hover { TRACK } else { CARD };
        self.rect(x0, fy, full, fh, 8.0, c(border, 1.0));
        self.rect(x0 + 2.0, fy + 2.0, full - 4.0, fh - 4.0, 7.0, c(BG, 1.0));
        if self.name_buf.is_empty() && !self.name_focus {
            self.text("Clique e digite um nome...", x0 + 12.0, fy + 22.0, 13, false, MUTED, full - 24.0);
        } else {
            let shown = self.name_buf.clone();
            self.text(&shown, x0 + 12.0, fy + 22.0, 13, false, TEXT, full - 24.0);
            if self.name_focus && (self.blink / 15) % 2 == 0 {
                let tw = self.text_w(&shown, 13, false).min(full - 26.0);
                self.rect(x0 + 13.0 + tw, fy + 9.0, 2.0, 17.0, 1.0, c(ACCENT, 1.0));
            }
        }
        *y += fh + 8.0;
        let name = crate::config::preset_name(&self.name_buf);
        let exists = st.presets.iter().any(|p| p.0.eq_ignore_ascii_case(&name));
        let label = if exists { "Atualizar preset" } else { "Salvar preset" };
        if (self.button(label, x0, *y, full, 34.0, !name.is_empty()).0 || submit) && !name.is_empty() {
            act.preset_save = Some(name);
            self.name_buf.clear();
            self.name_focus = false;
        }
        *y += 42.0;
        for l in ["Guarda fundo, cores, reação, poses, zoom", "e câmera. Não mexe no mic nem nos atalhos."] {
            self.text(l, x0, *y + 10.0, 12, false, MUTED, full);
            *y += 18.0;
        }
        if let Some(m) = st.preset_msg {
            for l in self.wrap(m, 12, full) {
                self.text(&l, x0, *y + 12.0, 12, false, OK, full);
                *y += 17.0;
            }
            *y += 3.0;
        }
        *y += 4.0;
        ch |= self.toggle("Atalhos Ctrl+Alt+1 a 9", &mut cfg.atalhos_presets, x0, *y, full);
        *y += 34.0;
        ch |= self.toggle("Salvar ajustes no preset em uso", &mut cfg.salvar_no_preset, x0, *y, full);
        *y += 34.0;

        // ---- lista
        self.header(&format!("Seus presets ({})", st.presets.len()), y);
        if st.presets.is_empty() {
            self.text("Nenhum preset salvo ainda.", x0, *y + 12.0, 13, false, MUTED, full);
            return ch;
        }
        let row_h = 70.0;
        let bottom = 690.0;
        let fit = (((bottom - *y) / row_h).floor() as usize).max(1);
        let max_scroll = st.presets.len().saturating_sub(fit);
        if self.inside(PANEL_X, *y, PANEL_W, bottom - *y) && self.input.wheel != 0.0 {
            if self.input.wheel < 0.0 {
                self.preset_scroll = (self.preset_scroll + 1).min(max_scroll);
            } else {
                self.preset_scroll = self.preset_scroll.saturating_sub(1);
            }
        }
        self.preset_scroll = self.preset_scroll.min(max_scroll);
        for (name, active) in st.presets.iter().skip(self.preset_scroll).take(fit) {
            let ry = *y;
            self.rect(x0, ry, full, row_h - 6.0, 8.0, c(if *active { TRACK } else { CARD }, 1.0));
            // linha 1: nome + atalho / em uso
            let idx = st.presets.iter().position(|p| &p.0 == name).unwrap_or(99);
            let mut sub = String::new();
            if st.preset_keys && idx < 9 {
                sub = format!("Ctrl+Alt+{}", idx + 1);
            }
            if *active {
                // com "guardar mudanças" desligado, avisa que o que você mexeu não está no preset
                let tag = if st.preset_changed && !cfg.salvar_no_preset { "em uso · alterado" } else { "em uso" };
                sub = if sub.is_empty() { tag.into() } else { format!("{tag} · {sub}") };
            }
            let sub_w = if sub.is_empty() { 0.0 } else { self.text_w(&sub, 11, false) + 8.0 };
            self.text(name, x0 + 10.0, ry + 20.0, 13, true, TEXT, full - 24.0 - sub_w);
            if !sub.is_empty() {
                self.text(&sub, x0 + full - 10.0 - sub_w + 8.0, ry + 20.0, 11, false, if *active { OK } else { MUTED }, sub_w);
            }
            // linha 2: botões
            let bw = (full - 20.0 - 8.0) / 3.0;
            let by = ry + 30.0;
            let bh = 28.0;
            if self.button("Usar", x0 + 10.0, by, bw, bh, false).0 {
                act.preset_apply = Some(name.clone());
                self.confirm_del = None;
            }
            if self.button("Salvar", x0 + 14.0 + bw, by, bw, bh, false).0 {
                act.preset_overwrite = Some(name.clone());
                self.confirm_del = None;
            }
            let confirming = self.confirm_del.as_deref() == Some(name.as_str());
            if self.button(if confirming { "Certeza?" } else { "Apagar" }, x0 + 18.0 + 2.0 * bw, by, bw, bh, confirming).0 {
                if confirming {
                    act.preset_delete = Some(name.clone());
                    self.confirm_del = None;
                } else {
                    self.confirm_del = Some(name.clone());
                }
            }
            *y += row_h;
        }
        if max_scroll > 0 {
            self.text(&format!("Role para ver mais ({}/{})", self.preset_scroll + fit.min(st.presets.len()), st.presets.len()), x0, *y + 12.0, 11, false, MUTED, full);
        }
        ch
    }

    fn panel_camera(&mut self, cfg: &mut Config, st: &Status, y: &mut f32) -> bool {
        let mut ch = false;
        let x0 = PANEL_X + 14.0;
        let full = PANEL_W - 28.0;
        self.header("Tamanho da câmera", y);
        const FORMATOS: [(u32, u32, &str); 7] = [
            (1280, 720, "Horizontal HD"),
            (1920, 1080, "Horizontal Full HD"),
            (854, 480, "Horizontal leve"),
            (720, 1280, "Vertical HD"),
            (1080, 1920, "Vertical Full HD"),
            (720, 720, "Quadrado"),
            (1080, 1080, "Quadrado Full HD"),
        ];
        let c = &cfg.camera;
        let cur = FORMATOS.iter().position(|f| f.0 == c.largura && f.1 == c.altura);
        let label = match cur {
            Some(i) => FORMATOS[i].2.to_string(),
            None => "Personalizado".to_string(),
        };
        let d = self.selector("Formato", &label, y);
        if d != 0 {
            let i = match cur {
                Some(i) => (i as i32 + d).rem_euclid(FORMATOS.len() as i32) as usize,
                None => 0,
            };
            cfg.camera.largura = FORMATOS[i].0;
            cfg.camera.altura = FORMATOS[i].1;
            ch = true;
        }
        let px = |v: f32| format!("{} px", (v / 8.0).round() as u32 * 8);
        let mut lw = cfg.camera.largura as f32;
        if self.slider("Largura", &mut lw, 320.0, 1920.0, &px, y) {
            cfg.camera.largura = ((lw / 8.0).round() as u32 * 8).clamp(320, 1920);
            ch = true;
        }
        let mut lh = cfg.camera.altura as f32;
        if self.slider("Altura", &mut lh, 320.0, 1920.0, &px, y) {
            cfg.camera.altura = ((lh / 8.0).round() as u32 * 8).clamp(320, 1920);
            ch = true;
        }
        let fl = format!("{} FPS", cfg.camera.fps);
        if self.selector("Quadros", &fl, y) != 0 {
            cfg.camera.fps = if cfg.camera.fps >= 60 { 30 } else { 60 };
            ch = true;
        }
        for l in [
            "Depois de mudar, desligue e ligue a",
            "câmera no programa da live.",
            "Maior e 60 FPS pesam mais no PC.",
        ] {
            self.text(l, x0, *y + 10.0, 12, false, MUTED, full);
            *y += 18.0;
        }
        self.text(&format!("Agora: {}", st.cam), x0, *y + 12.0, 12, false, if st.cam_ok { OK } else { WARN }, full);
        *y += 26.0;
        ch |= self.toggle("Economizar sem ninguém usando", &mut cfg.camera.economia, x0, *y, full);
        *y += 34.0;

        self.header("Cor da imagem", y);
        let fx = if cfg.camera.faixa == "completa" { "Completa (0-255)" } else { "Limitada (16-235)" };
        if self.selector("Faixa", fx, y) != 0 {
            cfg.camera.faixa = if cfg.camera.faixa == "completa" { "limitada".into() } else { "completa".into() };
            ch = true;
        }
        let mx = if cfg.camera.matriz == "601" { "BT.601" } else { "BT.709" };
        if self.selector("Matriz", mx, y) != 0 {
            cfg.camera.matriz = if cfg.camera.matriz == "601" { "709".into() } else { "601".into() };
            ch = true;
        }
        let pct = |v: f32| format!("{:.0}%", v * 100.0);
        ch |= self.slider("Saturação", &mut cfg.camera.saturacao, 0.0, 2.0, &pct, y);
        self.text("Cores lavadas ou fortes demais na live?", x0, *y + 10.0, 12, false, MUTED, full);
        *y += 18.0;
        self.text("Troque a Faixa.", x0, *y + 10.0, 12, false, MUTED, full);
        *y += 20.0;
        *y += 6.0;
        self.header("Janela", y);
        ch |= self.toggle("Ao fechar, fica na bandeja", &mut cfg.bandeja, x0, *y, full);
        *y += 32.0;
        ch |= self.toggle("Abrir junto com o Windows", &mut cfg.iniciar_com_windows, x0, *y, full);
        *y += 32.0;
        // versão do app (para saber se está com a mais nova do GitHub)
        let v = concat!("Olho Estelar v", env!("CARGO_PKG_VERSION"));
        let vw = self.text_w(v, 11, false);
        self.text(v, PANEL_X + PANEL_W - 14.0 - vw, WIN_H as f32 - 28.0, 11, false, MUTED, vw + 2.0);

        let _ = st;
        ch
    }

    fn panel_afk(&mut self, cfg: &mut Config, st: &Status, act: &mut Actions, y: &mut f32) -> bool {
        let mut ch = false;
        let x0 = PANEL_X + 14.0;
        let full = PANEL_W - 28.0;
        self.header("Modo AFK", y);
        let lines: &[&str] = if st.afk {
            &["Você está AFK: olho fechado,", "acessório largado e sem reagir à voz."]
        } else {
            &["Fecha o olho, larga o controle/teclado e", "muta o microfone até você voltar."]
        };
        for l in lines {
            self.text(l, x0, *y + 12.0, 12, false, if st.afk { OK } else { MUTED }, full);
            *y += 18.0;
        }
        *y += 8.0;
        let label = if st.afk { "Voltar do AFK" } else { "Ficar AFK" };
        if self.button(label, x0, *y, full, 40.0, true).0 {
            act.afk_toggle = true;
        }
        *y += 52.0;
        self.key_row(0, st.afk_key, st, act, y);
        if !st.afk_key.is_empty() && st.capturing.is_none() && !st.hotkey_ok {
            self.text("O Windows não deixou ler o teclado.", x0, *y + 10.0, 12, false, WARN, full);
            *y += 18.0;
            self.text("Tente abrir o app como administrador.", x0, *y + 10.0, 12, false, WARN, full);
            *y += 22.0;
        }
        *y += 2.0;
        self.header("Microfone", y);
        ch |= self.toggle("Mutar o microfone no Windows", &mut cfg.afk_mutar, x0, *y, full);
        *y += 32.0;
        // qual microfone mutar: o mesmo do personagem ou outro (ex.: o físico, quando o personagem escuta uma mixagem)
        let mut items: Vec<String> = vec!["O mesmo de Ajustes".to_string()];
        items.extend(st.mics.iter().cloned());
        let cur = if cfg.afk_microfone.is_empty() { 0 } else { st.mics.iter().position(|m| m == &cfg.afk_microfone).map(|i| i + 1).unwrap_or(0) };
        if let Some(i) = self.select_list("afk_mic", "Mutar", &items, cur, y) {
            cfg.afk_microfone = if i == 0 { String::new() } else { st.mics[i - 1].clone() };
            ch = true;
        }
        let m = st.afk_msg.unwrap_or("Escolha o microfone que a live usa.");
        self.text(m, x0, *y + 8.0, 12, false, MUTED, full);
        *y += 24.0;

        self.header("Sons", y);
        ch |= self.toggle("Som ao ligar e desligar", &mut cfg.afk_som, x0, *y, full);
        *y += 32.0;
        ch |= self.slider("Bipe", &mut cfg.afk_bipe, 0.0, 30.0, &|v| if v < 1.0 { "não".into() } else { format!("{:.0} s", v) }, y);
        if self.slider("Volume", &mut cfg.afk_volume, 0.0, 1.0, &|v| format!("{:.0}%", v * 100.0), y) {
            ch = true;
            act.som_teste = true;
        }
        for l in ["Bipe: lembrete enquanto estiver AFK.", "Os sons tocam na saída de som do PC:", "se a live pega o som do PC, ouve também."] {
            self.text(l, x0, *y + 10.0, 12, false, MUTED, full);
            *y += 18.0;
        }
        *y += 6.0;

        self.header("Tchau", y);
        if self.button("Dar tchau", x0, *y, full, 36.0, true).0 {
            act.wave = true;
        }
        *y += 46.0;
        self.key_row(1, st.wave_key, st, act, y);
        *y += 4.0;
        for l in ["As teclas funcionam em qualquer janela", "e perdem a função normal com o app aberto.", "Pode usar Ctrl/Alt/Shift junto (ex.: Ctrl + F8)."] {
            self.text(l, x0, *y + 10.0, 12, false, MUTED, full);
            *y += 18.0;
        }
        ch
    }

    /// Linha "Tecla: X  [Escolher tecla] [Limpar]".
    fn key_row(&mut self, slot: u8, name: &str, st: &Status, act: &mut Actions, y: &mut f32) {
        let x0 = PANEL_X + 14.0;
        let full = PANEL_W - 28.0;
        let capturing = st.capturing == Some(slot);
        let key = if capturing {
            "Aperte a tecla agora... (Esc cancela)".to_string()
        } else if name.is_empty() {
            "Tecla: nenhuma".to_string()
        } else {
            format!("Tecla: {name}")
        };
        self.text(&key, x0, *y + 14.0, 14, true, if capturing { ACCENT } else { TEXT }, full);
        *y += 24.0;
        let half = (full - 8.0) / 2.0;
        if self.button(if capturing { "Cancelar" } else { "Escolher tecla" }, x0, *y, half, 30.0, false).0 {
            act.capture_key = Some(slot);
        }
        if self.button("Limpar", x0 + half + 8.0, *y, half, 30.0, false).0 {
            act.clear_key = Some(slot);
        }
        *y += 40.0;
    }

    fn panel_poses(&mut self, cfg: &mut Config, st: &Status, y: &mut f32) -> bool {
        let mut ch = false;
        let x0 = PANEL_X + 14.0;
        let full = PANEL_W - 28.0;
        self.header("Acessório nas mãos", y);
        const POSES: [(&str, &str); 4] = [("nenhuma", "Nenhum"), ("controle", "Controle"), ("teclado", "Teclado e mouse"), ("auto", "Automático")];
        let pi = POSES.iter().position(|p| p.0 == cfg.pose).unwrap_or(0);
        let d = self.selector("Pose", POSES[pi].1, y);
        if d != 0 {
            cfg.pose = POSES[((pi as i32 + d).rem_euclid(4)) as usize].0.into();
            ch = true;
        }
        let (msg, col) = match st.pad {
            None => ("Escolha uma pose para ele seguir o que você aperta.".to_string(), MUTED),
            Some(_) if !st.raw_ok => ("Não consegui ler teclado/mouse.".to_string(), WARN),
            Some(true) => (format!("Controle conectado. Desenho 3D: {:.1} ms", st.pose_ms), OK),
            Some(false) => ("Controle não encontrado (use o modo X/XInput).".to_string(), MUTED),
        };
        self.text(&msg, x0, *y + 12.0, 12, false, col, full);
        *y += 22.0;
        if cfg.pose == "auto" {
            self.text("Muda sozinho para o último que você usou.", x0, *y + 10.0, 12, false, MUTED, full);
            *y += 20.0;
        }
        let deg = |v: f32| format!("{v:.0}°");
        let pct = |v: f32| format!("{:.0}%", v * 100.0);
        let times = |v: f32| format!("{v:.2}x");
        let show_c = cfg.pose != "teclado";
        let show_k = cfg.pose != "controle";
        if show_c {
            self.header("Controle", y);
            ch |= self.slider("Tamanho", &mut cfg.controle.tamanho, 0.3, 2.5, &times, y);
            ch |= self.slider("Inclinação", &mut cfg.controle.inclinacao, 0.0, 90.0, &deg, y);
            ch |= self.slider("Giro", &mut cfg.controle.giro, -180.0, 180.0, &deg, y);
            ch |= self.slider("Altura", &mut cfg.controle.altura, -1.0, 1.0, &pct, y);
            ch |= self.slider("Lado", &mut cfg.controle.lado, -1.0, 1.0, &pct, y);
        }
        if show_k {
            self.header("Teclado e mouse", y);
            ch |= self.slider("Tamanho", &mut cfg.teclado.tamanho, 0.3, 2.5, &times, y);
            ch |= self.slider("Inclinação", &mut cfg.teclado.inclinacao, 0.0, 90.0, &deg, y);
            ch |= self.slider("Giro", &mut cfg.teclado.giro, -180.0, 180.0, &deg, y);
            ch |= self.slider("Altura", &mut cfg.teclado.altura, -1.0, 1.0, &pct, y);
            ch |= self.slider("Lado", &mut cfg.teclado.lado, -1.0, 1.0, &pct, y);
            const TECLAS: [(&str, &str); 3] = [("auto", "Automático"), ("jogo", "Só as de jogo"), ("todas", "Todas, sempre")];
            let ti = TECLAS.iter().position(|t| t.0 == cfg.teclas).unwrap_or(0);
            let d = self.selector("Teclas", TECLAS[ti].1, y);
            if d != 0 {
                cfg.teclas = TECLAS[((ti as i32 + d).rem_euclid(3)) as usize].0.into();
                ch = true;
            }
            let note = match cfg.teclas.as_str() {
                "jogo" => "Só o lado esquerdo (WASD etc.), em jogo de tela cheia.",
                "todas" => "Tudo aparece, até senhas e o chat.",
                _ => "Letras só aparecem em jogo de tela cheia.",
            };
            self.text(note, PANEL_X + 14.0, *y + 8.0, 12, false, MUTED, PANEL_W - 28.0);
            *y += 18.0;
        }
        self.header("Aparência", y);
        ch |= self.slider("Brilho", &mut cfg.pose_brilho, 0.0, 2.0, &pct, y);
        *y += 4.0;
        let half = (full - 8.0) / 2.0;
        if self.button("Virar p/ a live", x0, *y, half, 32.0, false).0 {
            for p in [&mut cfg.controle, &mut cfg.teclado] {
                p.giro = if p.giro.abs() > 90.0 { 0.0 } else { 180.0 };
            }
            ch = true;
        }
        if self.button("Resetar poses", x0 + half + 8.0, *y, half, 32.0, false).0 {
            let d = Config::default();
            cfg.controle = d.controle;
            cfg.teclado = d.teclado;
            cfg.pose_brilho = d.pose_brilho;
            ch = true;
        }
        ch
    }

    /// Copia para o buffer 0RGB da janela.
    pub fn to_buffer(&self, out: &mut [u32]) {
        for (o, p) in out.iter_mut().zip(self.pix.data().chunks_exact(4)) {
            *o = ((p[0] as u32) << 16) | ((p[1] as u32) << 8) | p[2] as u32;
        }
    }
}
