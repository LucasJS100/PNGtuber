use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    /// galaxia, ceu, hiperespaco, nebulosa, roxo, escuro, verde, azul, magenta, cor
    pub fundo: String,
    /// usada quando fundo = "cor"
    pub cor: String,
    /// parte do nome do microfone (vazio = padrão do Windows)
    pub microfone: String,
    pub ganho: f32,
    pub limiar: f32,
    pub tamanho: f32,
    pub zoom: f32,
    pub foco: f32,
    pub mover_x: f32,
    pub mover_y: f32,
    pub reacao_fundo: f32,
    /// como o boneco reage à voz: padrao, pulsar, tremer, quicar, girar, flutuar, olhar
    pub reacao: String,
    /// força da reação (0.2 a 2)
    pub intensidade: f32,
    pub raios: bool,
    pub faiscas: bool,
    pub profundidade: bool,
    pub contorno: bool,
    /// fundos de imagem (pasta "fundos"): movimento lento de câmera
    pub imagem_movimento: bool,
    /// fundos de imagem: granulado de filme
    pub imagem_granulado: bool,
    /// fundos de imagem: escurece para o personagem destacar (0 a 0.8)
    pub imagem_escurecer: f32,
    /// acessório nas mãos: nenhuma, controle, teclado, auto (muda sozinho pelo que você usa)
    pub pose: String,
    /// teclas que aparecem no teclado: "auto" (todas, mas esconde letras quando você digita),
    /// "jogo" (só as de jogo, lado esquerdo) ou "todas"
    pub teclas: String,
    /// brilho das mãos e das teclas acesas (0 a 2)
    pub pose_brilho: f32,
    pub controle: Prop,
    pub teclado: Prop,
    /// tecla do AFK (código de tecla virtual do Windows; 0 = nenhuma) e modificadores (1 Alt, 2 Ctrl, 4 Shift)
    pub afk_tecla: u32,
    pub afk_mods: u32,
    /// mutar o microfone no Windows enquanto estiver AFK
    pub afk_mutar: bool,
    /// microfone a mutar no AFK ("" = o mesmo que o personagem escuta)
    pub afk_microfone: String,
    /// som ao ligar e ao desligar o AFK
    pub afk_som: bool,
    /// bipe enquanto estiver AFK, a cada tantos segundos (0 = sem bipe)
    pub afk_bipe: f32,
    /// volume dos sons do AFK (0 a 1)
    pub afk_volume: f32,
    /// Ctrl+Alt+1…9 trocam para os presets 1 a 9 da lista
    pub atalhos_presets: bool,
    /// preset em uso ("" = nenhum): o último que você usou ou salvou
    pub preset_ativo: String,
    /// o que você muda vai sozinho para o preset em uso
    pub salvar_no_preset: bool,
    /// tecla do tchau (aceno) — mesmo formato da do AFK
    pub tchau_tecla: u32,
    pub tchau_mods: u32,
    /// fechar a janela deixa o app rodando no ícone perto do relógio
    pub bandeja: bool,
    /// abrir junto com o Windows, já escondido na bandeja
    pub iniciar_com_windows: bool,
    pub camera: Camera,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Prop {
    pub tamanho: f32,
    /// graus: 0 = deitado, 90 = de pé virado para a câmera
    pub inclinacao: f32,
    /// graus: 0 = virado para o personagem, 180 = virado para quem assiste
    pub giro: f32,
    pub altura: f32,
    pub lado: f32,
}

impl Default for Prop {
    fn default() -> Self {
        Self { tamanho: 1.0, inclinacao: 38.0, giro: 0.0, altura: 0.0, lado: 0.0 }
    }
}

impl Prop {
    fn sanitize(&mut self) {
        self.tamanho = self.tamanho.clamp(0.3, 2.5);
        self.inclinacao = self.inclinacao.clamp(0.0, 90.0);
        self.giro = self.giro.clamp(-180.0, 180.0);
        self.altura = self.altura.clamp(-1.0, 1.0);
        self.lado = self.lado.clamp(-1.0, 1.0);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Camera {
    pub largura: u32,
    pub altura: u32,
    pub fps: u32,
    /// mostra a janela de prévia
    pub previa: bool,
    /// com a janela na bandeja e nenhum programa usando a câmera, desenha bem devagar
    pub economia: bool,
    /// "limitada" (16-235) ou "completa" (0-255)
    pub faixa: String,
    /// "709" ou "601"
    pub matriz: String,
    pub saturacao: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            fundo: "galaxia".into(),
            cor: "#3b1d63".into(),
            microfone: String::new(),
            ganho: 10.0,
            limiar: 0.08,
            tamanho: 0.95,
            zoom: 1.0,
            foco: 1.0,
            mover_x: 0.0,
            mover_y: 0.0,
            reacao_fundo: 0.35,
            reacao: "padrao".into(),
            intensidade: 1.0,
            raios: true,
            faiscas: true,
            profundidade: true,
            contorno: true,
            imagem_movimento: true,
            imagem_granulado: true,
            imagem_escurecer: 0.15,
            pose: "nenhuma".into(),
            teclas: "auto".into(),
            pose_brilho: 1.0,
            controle: Prop::default(),
            teclado: Prop { inclinacao: 35.0, ..Prop::default() },
            afk_tecla: 0,
            afk_mods: 0,
            afk_mutar: true,
            afk_microfone: String::new(),
            afk_som: true,
            afk_bipe: 5.0,
            afk_volume: 0.5,
            atalhos_presets: true,
            preset_ativo: String::new(),
            salvar_no_preset: true,
            tchau_tecla: 0,
            tchau_mods: 0,
            bandeja: true,
            iniciar_com_windows: false,
            camera: Camera::default(),
        }
    }
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            largura: 1280,
            altura: 720,
            fps: 30,
            previa: true,
            economia: true,
            faixa: "limitada".into(),
            matriz: "709".into(),
            saturacao: 1.0,
        }
    }
}

const HEADER: &str = "\
# Olho Estelar — configurações (o app recarrega sozinho quando você salva)
# fundo: galaxia, ceu, hiperespaco, nebulosa, roxo, escuro, verde, azul, magenta, cor
#        ou img:NOME para uma imagem da pasta fundos (png/jpg, ex.: img:backrooms)
# microfone: parte do nome do microfone (vazio = padrão do Windows)
# ganho: sensibilidade | limiar: filtro de ruído (0 a 1)
# reacao: padrao, pulsar, tremer, quicar, girar, flutuar, olhar | intensidade 0.2-2
# zoom 0.5-4 | foco 0 (corpo) a 1 (cabeça) | mover_x / mover_y: -0.6 a 0.6
# pose: nenhuma, controle, teclado ou auto | teclas: auto (esconde ao digitar), jogo (só as de jogo) ou todas
# [controle] e [teclado]: tamanho 0.3-2.5, inclinacao 0-90, giro -180 a 180, altura e lado -1 a 1
# camera.largura/altura/fps: tamanho da webcam (dá para mudar pelo menu, aba Câmera)
# camera.faixa: limitada ou completa | camera.matriz: 709 ou 601 (ajuste de cor)
# preset_ativo: preset em uso | salvar_no_preset: o que você muda vai sozinho para ele

";

impl Config {
    pub fn sanitize(&mut self) {
        self.zoom = self.zoom.clamp(0.5, 4.0);
        self.foco = self.foco.clamp(0.0, 1.0);
        self.mover_x = self.mover_x.clamp(-0.6, 0.6);
        self.mover_y = self.mover_y.clamp(-0.6, 0.6);
        self.tamanho = self.tamanho.clamp(0.2, 2.0);
        self.ganho = self.ganho.clamp(0.1, 100.0);
        self.limiar = self.limiar.clamp(0.0, 0.95);
        self.reacao_fundo = self.reacao_fundo.clamp(0.0, 1.0);
        self.intensidade = self.intensidade.clamp(0.2, 2.0);
        self.imagem_escurecer = self.imagem_escurecer.clamp(0.0, 0.8);
        self.pose_brilho = self.pose_brilho.clamp(0.0, 2.0);
        self.controle.sanitize();
        self.teclado.sanitize();
        if !["nenhuma", "controle", "teclado", "auto"].contains(&self.pose.as_str()) {
            self.pose = "nenhuma".into();
        }
        if !["auto", "jogo", "todas"].contains(&self.teclas.as_str()) {
            self.teclas = "auto".into();
        }
        let c = &mut self.camera;
        c.largura = (c.largura.clamp(320, 3840) / 2) * 2;
        c.altura = (c.altura.clamp(240, 2160) / 2) * 2;
        c.fps = c.fps.clamp(10, 60);
        c.saturacao = c.saturacao.clamp(0.0, 2.0);
    }

    /// Define a cor personalizada pela matiz (0..1), com saturação/brilho fixos de fundo.
    pub fn set_hue(&mut self, h: f32) {
        let (s, v) = (0.62f32, 0.42f32);
        let h6 = (h.rem_euclid(1.0)) * 6.0;
        let c = v * s;
        let x = c * (1.0 - ((h6 % 2.0) - 1.0).abs());
        let (r, g, b) = match h6 as i32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = v - c;
        let to = |f: f32| ((f + m) * 255.0).round() as u8;
        self.cor = format!("#{:02x}{:02x}{:02x}", to(r), to(g), to(b));
    }

    pub fn hue(&self) -> f32 {
        let [r, g, b] = self.custom_rgb().map(|v| v as f32 / 255.0);
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        let d = mx - mn;
        if d < 1e-4 {
            return 0.0;
        }
        let h = if mx == r { ((g - b) / d).rem_euclid(6.0) } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
        h / 6.0
    }

    pub fn custom_rgb(&self) -> [u8; 3] {
        let h = self.cor.trim_start_matches('#');
        let v = u32::from_str_radix(h, 16).unwrap_or(0x3b1d63);
        [(v >> 16) as u8, (v >> 8) as u8, v as u8]
    }
}

pub struct ConfigFile {
    pub path: PathBuf,
    pub mtime: Option<SystemTime>,
    pub error: Option<String>,
}

impl ConfigFile {
    pub fn new(path: PathBuf) -> Self {
        Self { path, mtime: None, error: None }
    }

    fn mtime_of(p: &Path) -> Option<SystemTime> {
        std::fs::metadata(p).and_then(|m| m.modified()).ok()
    }

    /// Cópia de segurança: a última configuração que o próprio app gravou.
    pub fn backup_path(&self) -> PathBuf {
        let mut p = self.path.clone().into_os_string();
        p.push(".bak");
        PathBuf::from(p)
    }

    /// Lê o arquivo (cria com os padrões se não existir). Se ele estiver com erro,
    /// usa a cópia de segurança (sem apagar o seu arquivo, para você poder corrigir).
    pub fn load(&mut self) -> Config {
        match std::fs::read_to_string(&self.path) {
            Ok(s) => {
                self.mtime = Self::mtime_of(&self.path);
                match toml::from_str::<Config>(&s) {
                    Ok(mut c) => {
                        c.sanitize();
                        self.error = None;
                        c
                    }
                    Err(e) => {
                        let bak = std::fs::read_to_string(self.backup_path()).ok().and_then(|b| toml::from_str::<Config>(&b).ok());
                        match bak {
                            Some(mut c) => {
                                c.sanitize();
                                self.error = Some(format!("erro no olho.toml ({}); usei a cópia de segurança", e.message()));
                                c
                            }
                            None => {
                                self.error = Some(format!("erro no olho.toml: {}", e.message()));
                                Config::default()
                            }
                        }
                    }
                }
            }
            Err(_) => {
                let c = Config::default();
                self.save(&c);
                c
            }
        }
    }

    /// Recarrega se o arquivo mudou. Devolve a nova config quando muda e é válida.
    pub fn poll(&mut self) -> Option<Config> {
        let m = Self::mtime_of(&self.path);
        if m.is_none() || m == self.mtime {
            return None;
        }
        let s = std::fs::read_to_string(&self.path).ok()?;
        self.mtime = m;
        match toml::from_str::<Config>(&s) {
            Ok(mut c) => {
                c.sanitize();
                self.error = None;
                Some(c)
            }
            Err(e) => {
                self.error = Some(format!("erro no olho.toml: {}", e.message()));
                None
            }
        }
    }

    pub fn save(&mut self, c: &Config) {
        if let Ok(body) = toml::to_string_pretty(c) {
            let txt = format!("{HEADER}{body}");
            if write_atomic(&self.path, &txt).is_ok() {
                let _ = std::fs::write(self.backup_path(), &txt);
            }
            self.mtime = Self::mtime_of(&self.path);
        }
    }
}

/// Grava sem nunca deixar o arquivo pela metade: escreve numa cópia temporária,
/// força a ida para o disco e só então troca pelo arquivo de verdade.
/// Se a troca falhar (ex.: antivírus segurando o arquivo), grava direto.
pub fn write_atomic(path: &Path, txt: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut tmp = path.to_path_buf().into_os_string();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let res = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(txt.as_bytes())?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
        return std::fs::write(path, txt);
    }
    Ok(())
}

// ---------------------------------------------------------------------- erros

/// Depois de um erro: reabre o app? `prev` = quantas vezes já se reabriu seguidas,
/// `uptime` = segundos que esta execução durou. Devolve o novo contador, ou None para
/// não reabrir (3 erros seguidos logo ao abrir: provavelmente vai cair de novo).
pub fn next_restart(prev: u32, uptime: f32) -> Option<u32> {
    if uptime >= 60.0 {
        Some(1)
    } else if prev < 3 {
        Some(prev + 1)
    } else {
        None
    }
}

// ---------------------------------------------------------------------- estado (olho.estado)

/// `olho.estado` diz para manter o microfone mudo? ("manter=1": o app caiu por erro no
/// meio do AFK e está reabrindo; você pode estar longe do PC).
pub fn state_keeps_muted(s: &str) -> bool {
    s.lines().any(|l| l.trim() == "manter=1")
}

/// Qual execução do app anotou o mudo ("pid=N").
pub fn state_pid(s: &str) -> Option<u32> {
    s.lines().find_map(|l| l.trim().strip_prefix("pid=")).and_then(|n| n.parse().ok())
}

/// Lê o nome do microfone anotado em `olho.estado` ("mutado=NOME").
pub fn parse_muted_state(s: &str) -> Option<String> {
    s.lines().find_map(|l| l.trim_start_matches('\u{feff}').strip_prefix("mutado=")).map(|n| n.trim().to_string()).filter(|n| !n.is_empty())
}

// ---------------------------------------------------------------------- presets
// Cada preset é um arquivo `presets/<nome>.toml` ao lado do .exe com a aparência salva.
// Coisas do seu PC (microfone, teclas de atalho, bandeja, iniciar com o Windows) não entram:
// ao usar um preset elas continuam como estão.

/// Deixa o nome seguro para virar nome de arquivo (até 32 caracteres).
pub fn preset_name(s: &str) -> String {
    let t: String = s
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '(' | ')' | '!' | '+'))
        .take(32)
        .collect();
    t.trim().to_string()
}

fn keep_local(p: &mut Config, cur: &Config) {
    p.microfone = cur.microfone.clone();
    // a sensibilidade é do seu microfone, não do visual
    p.ganho = cur.ganho;
    p.limiar = cur.limiar;
    p.preset_ativo = cur.preset_ativo.clone();
    p.salvar_no_preset = cur.salvar_no_preset;
    p.afk_tecla = cur.afk_tecla;
    p.afk_mods = cur.afk_mods;
    p.tchau_tecla = cur.tchau_tecla;
    p.tchau_mods = cur.tchau_mods;
    p.afk_mutar = cur.afk_mutar;
    p.afk_microfone = cur.afk_microfone.clone();
    p.afk_som = cur.afk_som;
    p.afk_bipe = cur.afk_bipe;
    p.afk_volume = cur.afk_volume;
    p.atalhos_presets = cur.atalhos_presets;
    p.bandeja = cur.bandeja;
    p.iniciar_com_windows = cur.iniciar_com_windows;
    p.camera.previa = cur.camera.previa;
    p.camera.economia = cur.camera.economia;
}

/// Lista os presets (nome, configuração), em ordem alfabética.
pub fn list_presets(dir: &Path) -> Vec<(String, Config)> {
    let mut v: Vec<(String, Config)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension()?.to_str()? != "toml" {
                return None;
            }
            let name = p.file_stem()?.to_str()?.to_string();
            let txt = std::fs::read_to_string(&p).ok()?;
            let mut c: Config = toml::from_str(&txt).ok()?;
            c.sanitize();
            Some((name, c))
        })
        .collect();
    v.sort_by_key(|a| a.0.to_lowercase());
    v
}

pub fn save_preset(dir: &Path, name: &str, cfg: &Config) -> Result<String, String> {
    let name = preset_name(name);
    if name.is_empty() {
        return Err("Dê um nome para o preset.".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut c = cfg.clone();
    c.preset_ativo.clear(); // não faz sentido dentro do próprio preset
    let txt = toml::to_string_pretty(&c).map_err(|e| e.to_string())?;
    write_atomic(&dir.join(format!("{name}.toml")), &format!("# preset do Olho Estelar: {name}\n{txt}")).map_err(|e| e.to_string())?;
    Ok(name)
}

/// A configuração do preset já com as coisas do seu PC mantidas.
pub fn apply_preset(p: &Config, cur: &Config) -> Config {
    let mut c = p.clone();
    keep_local(&mut c, cur);
    c.sanitize();
    c
}

/// As configurações atuais têm algo do visual diferente do preset?
pub fn differs_from_preset(p: &Config, cur: &Config) -> bool {
    apply_preset(p, cur) != *cur
}

pub fn delete_preset(dir: &Path, name: &str) -> bool {
    std::fs::remove_file(dir.join(format!("{name}.toml"))).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("olho_teste_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn reabre_depois_de_erro_mas_nao_em_loop() {
        assert_eq!(next_restart(0, 5.0), Some(1));
        assert_eq!(next_restart(2, 5.0), Some(3));
        assert_eq!(next_restart(3, 5.0), None); // 4º erro seguido logo ao abrir
        assert_eq!(next_restart(3, 600.0), Some(1)); // rodou um tempo: conta de novo
    }

    #[test]
    fn manter_mudo_so_quando_anotado() {
        assert!(state_keeps_muted("mutado=Mic\nmanter=1\n"));
        assert!(state_keeps_muted("mutado=Mic\r\nmanter=1\r\n"));
        assert!(!state_keeps_muted("mutado=Mic\n"));
        assert_eq!(parse_muted_state("mutado=Mic\nmanter=1\n").as_deref(), Some("Mic"));
        assert_eq!(state_pid("mutado=Mic\r\npid=4321\r\n"), Some(4321));
        assert_eq!(state_pid("mutado=Mic\n"), None);
    }

    #[test]
    fn le_o_microfone_anotado() {
        assert_eq!(parse_muted_state("mutado=Stream Mix (Elgato Virtual Audio)\n").as_deref(), Some("Stream Mix (Elgato Virtual Audio)"));
        assert_eq!(parse_muted_state("\u{feff}mutado=Mic\r\n").as_deref(), Some("Mic"));
        assert_eq!(parse_muted_state("mutado=\n"), None);
        assert_eq!(parse_muted_state(""), None);
    }

    #[test]
    fn salva_inteiro_e_guarda_copia() {
        let d = tmpdir("salvar");
        let mut f = ConfigFile::new(d.join("olho.toml"));
        let mut c = Config::default();
        c.fundo = "ceu".into();
        f.save(&c);
        assert!(d.join("olho.toml.bak").exists());
        assert!(!d.join("olho.toml.tmp").exists());
        let mut g = ConfigFile::new(d.join("olho.toml"));
        assert_eq!(g.load().fundo, "ceu");
        assert!(g.error.is_none());
    }

    #[test]
    fn arquivo_corrompido_usa_a_copia() {
        let d = tmpdir("corrompido");
        let mut f = ConfigFile::new(d.join("olho.toml"));
        let mut c = Config::default();
        c.fundo = "nebulosa".into();
        f.save(&c);
        // simula o arquivo cortado no meio (queda de energia / edição errada)
        std::fs::write(d.join("olho.toml"), "fundo = \"neb").unwrap();
        let mut g = ConfigFile::new(d.join("olho.toml"));
        let got = g.load();
        assert_eq!(got.fundo, "nebulosa");
        assert!(g.error.as_deref().unwrap_or("").contains("cópia de segurança"));
        // o arquivo com erro continua lá para você corrigir
        assert_eq!(std::fs::read_to_string(d.join("olho.toml")).unwrap(), "fundo = \"neb");
    }

    #[test]
    fn preset_guarda_zoom_mas_nao_o_microfone() {
        let mut vertical = Config::default();
        vertical.zoom = 1.34;
        vertical.ganho = 3.0;
        vertical.camera.largura = 720;
        vertical.camera.altura = 1280;
        let mut cur = Config::default();
        cur.zoom = 2.38;
        cur.ganho = 5.5;
        cur.preset_ativo = "Horizontal".into();
        let c = apply_preset(&vertical, &cur);
        assert_eq!(c.zoom, 1.34);
        assert_eq!(c.camera.altura, 1280);
        assert_eq!(c.ganho, 5.5); // sensibilidade do mic é sua, não do preset
        assert_eq!(c.preset_ativo, "Horizontal"); // quem troca o ativo é o app
        assert!(!differs_from_preset(&vertical, &c));
        let mut mexido = c.clone();
        mexido.zoom = 1.5;
        assert!(differs_from_preset(&vertical, &mexido));
        let mut so_mic = c.clone();
        so_mic.ganho = 9.0;
        assert!(!differs_from_preset(&vertical, &so_mic)); // mudar o mic não mexe no preset
    }

    #[test]
    fn preset_salvo_nao_guarda_o_nome_do_ativo() {
        let d = tmpdir("preset_ativo");
        let mut c = Config::default();
        c.preset_ativo = "Vertical".into();
        save_preset(&d, "Vertical", &c).unwrap();
        let txt = std::fs::read_to_string(d.join("Vertical.toml")).unwrap();
        assert!(txt.contains("preset_ativo = \"\""));
        assert_eq!(list_presets(&d).len(), 1);
    }

    #[test]
    fn sem_arquivo_comeca_do_padrao_mesmo_com_copia() {
        // apagar o olho.toml de propósito é o jeito de resetar: não restaura da cópia
        let d = tmpdir("resetar");
        let mut f = ConfigFile::new(d.join("olho.toml"));
        let mut c = Config::default();
        c.fundo = "verde".into();
        f.save(&c);
        std::fs::remove_file(d.join("olho.toml")).unwrap();
        let mut g = ConfigFile::new(d.join("olho.toml"));
        assert_eq!(g.load().fundo, Config::default().fundo);
    }
}
