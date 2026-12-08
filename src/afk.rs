//! AFK: tecla de atalho global (gancho de teclado: funciona com qualquer janela em foco e a tecla
//! perde a função normal enquanto o app está aberto) e mudo do microfone no próprio Windows.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::OnceLock;
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyNameTextW, MapVirtualKeyW, MAPVK_VK_TO_VSC_EX, MOD_ALT, MOD_CONTROL, MOD_SHIFT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HHOOK, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL,
    WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER,
};

// atalhos: 0 = AFK, 1 = tchau, 2..=10 = presets 1 a 9. Cada um: vk | mods << 16
pub const SLOTS: usize = 11;
static TARGET: [AtomicU32; SLOTS] = [const { AtomicU32::new(0) }; SLOTS];
static PRESSES: [AtomicU32; SLOTS] = [const { AtomicU32::new(0) }; SLOTS];
static OK: AtomicBool = AtomicBool::new(false);
static DOWN: [AtomicBool; SLOTS] = [const { AtomicBool::new(false) }; SLOTS];
static STARTED: OnceLock<()> = OnceLock::new();

/// Gancho de teclado do Windows: vê a tecla em qualquer janela (jogo incluído) e a "engole",
/// então ela perde a função normal enquanto o app estiver aberto.
unsafe extern "system" fn hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = unsafe { &*(lp as *const KBDLLHOOKSTRUCT) };
        for slot in 0..SLOTS {
        let t = TARGET[slot].load(Ordering::Relaxed);
        if t != 0 && k.vkCode == (t & 0xFFFF) {
            let msg = wp as u32;
            let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
            if is_down {
                let want = t >> 16;
                let held = |vk: i32| unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000 != 0;
                let mut mods = 0;
                if held(0x11) {
                    mods |= MOD_CONTROL;
                }
                if held(0x12) {
                    mods |= MOD_ALT;
                }
                if held(0x10) {
                    mods |= MOD_SHIFT;
                }
                // presets (Ctrl+Alt+número): no teclado brasileiro/internacional o AltGr é
                // Ctrl+Alt; com o Alt da direita apertado, deixa o símbolo (², ³, £, €...) passar
                let altgr = slot >= 2 && held(0xA5);
                if mods == want && !altgr {
                    // conta só a primeira descida (segurar a tecla não fica alternando)
                    if !DOWN[slot].swap(true, Ordering::Relaxed) {
                        PRESSES[slot].fetch_add(1, Ordering::SeqCst);
                    }
                    return 1;
                }
            } else if is_up && DOWN[slot].swap(false, Ordering::Relaxed) {
                return 1;
            }
        }
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wp, lp) }
}

/// Define a tecla. vk = 0 desliga.
pub fn set_hotkey(slot: usize, vk: u32, mods: u32) {
    TARGET[slot].store(if vk == 0 { 0 } else { vk | (mods & 0x7) << 16 }, Ordering::SeqCst);
    DOWN[slot].store(false, Ordering::SeqCst);
    if STARTED.set(()).is_ok() {
        std::thread::spawn(|| unsafe {
            use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
            // prioridade alta: o gancho precisa responder rápido mesmo com o jogo pesando a CPU
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
            let mut h = install_hook();
            // O Windows tira o gancho sem avisar se ele demorar a responder (até 1 s).
            // Para as teclas não pararem de vez, reinstala a cada 30 s: põe o novo e só
            // depois tira o antigo, então não fica nenhum instante sem gancho.
            SetTimer(std::ptr::null_mut(), 0, 30_000, None);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                if msg.message == WM_TIMER {
                    let novo = install_hook();
                    if !novo.is_null() {
                        if !h.is_null() {
                            UnhookWindowsHookEx(h);
                        }
                        h = novo;
                    }
                }
            }
        });
    }
}

unsafe fn install_hook() -> HHOOK {
    let h = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), GetModuleHandleW(std::ptr::null()), 0) };
    // só marca como quebrado se nunca conseguiu instalar
    if !h.is_null() || !OK.load(Ordering::SeqCst) {
        OK.store(!h.is_null(), Ordering::SeqCst);
    }
    h
}

/// O gancho de teclado está ativo?
pub fn hotkey_ok() -> bool {
    OK.load(Ordering::SeqCst)
}

/// Quantas vezes a tecla foi apertada (contador sempre crescente).
pub fn presses(slot: usize) -> u32 {
    PRESSES[slot].load(Ordering::SeqCst)
}

/// Nome legível da tecla (ex.: "F8", "Ctrl + Pause").
pub fn key_name(vk: u32, mods: u32) -> String {
    let mut s = String::new();
    if mods & MOD_CONTROL != 0 {
        s += "Ctrl + ";
    }
    if mods & MOD_ALT != 0 {
        s += "Alt + ";
    }
    if mods & MOD_SHIFT != 0 {
        s += "Shift + ";
    }
    let sc = unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_VSC_EX) };
    let ext = matches!(vk, 0x21..=0x28 | 0x2D | 0x2E | 0x6F | 0x90 | 0x13) || sc & 0xE000 != 0;
    let lp = ((sc & 0xFF) << 16) | if ext { 1 << 24 } else { 0 };
    let mut buf = [0u16; 64];
    let n = unsafe { GetKeyNameTextW(lp as i32, buf.as_mut_ptr(), 64) };
    let name = if n > 0 { String::from_utf16_lossy(&buf[..n as usize]) } else { format!("tecla {vk:#04X}") };
    s + &name
}

/// Captura de tecla para o menu: devolve (vk, mods) da primeira tecla nova apertada.
pub struct Capture {
    prev: [bool; 256],
}
impl Capture {
    pub fn new() -> Self {
        let mut c = Capture { prev: [false; 256] };
        for vk in 0..256 {
            c.prev[vk] = unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000 != 0;
        }
        c
    }
    /// Some(None) = cancelado (Esc); Some(Some(..)) = tecla escolhida.
    pub fn poll(&mut self) -> Option<Option<(u32, u32)>> {
        let mut got = None;
        for vk in 0x08..0xFF {
            let down = unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000 != 0;
            let was = self.prev[vk];
            self.prev[vk] = down;
            // ignora mouse e os próprios modificadores
            if !down || was || matches!(vk, 0x01..=0x06 | 0x10..=0x12 | 0xA0..=0xA5 | 0x5B | 0x5C) {
                continue;
            }
            if vk == 0x1B {
                return Some(None);
            }
            got = Some(vk as u32);
        }
        let vk = got?;
        let held = |k: i32| unsafe { GetAsyncKeyState(k) } as u16 & 0x8000 != 0;
        let mut mods = 0;
        if held(0x11) {
            mods |= MOD_CONTROL;
        }
        if held(0x12) {
            mods |= MOD_ALT;
        }
        if held(0x10) {
            mods |= MOD_SHIFT;
        }
        Some(Some((vk, mods)))
    }
}

/// Muta/desmuta o microfone no Windows (afeta todos os programas, inclusive a live).
/// `wanted` = parte do nome do microfone ("" = o padrão). Devolve (nome, estava_mudo).
/// Com `exact`, só mexe no microfone com esse nome (nunca cai no padrão do Windows).
pub fn set_mic_mute(wanted: &str, mute: bool, exact: bool) -> Result<(String, bool), String> {
    let wanted = wanted.to_lowercase();
    // em thread própria para não mexer no COM da thread principal
    std::thread::spawn(move || unsafe { mute_inner(&wanted, mute, exact) }).join().unwrap_or_else(|_| Err("falhou".into()))
}

unsafe fn mute_inner(wanted: &str, mute: bool, exact: bool) -> Result<(String, bool), String> {
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{eCapture, eConsole, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
    use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ};
    let e = |x: windows::core::Error| x.message().to_string();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(e)?;
        let name_of = |d: &IMMDevice| -> String {
            d.OpenPropertyStore(STGM_READ)
                .and_then(|st| st.GetValue(&PKEY_Device_FriendlyName))
                .and_then(|v| PropVariantToStringAlloc(&v))
                .map(|p| {
                    let s = p.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(p.0 as *const _));
                    s
                })
                .unwrap_or_default()
        };
        let mut dev = None;
        if !wanted.is_empty() {
            let col = en.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE).map_err(e)?;
            for i in 0..col.GetCount().map_err(e)? {
                if let Ok(d) = col.Item(i) {
                    if name_of(&d).to_lowercase().contains(wanted) {
                        dev = Some(d);
                        break;
                    }
                }
            }
        }
        let dev = match dev {
            Some(d) => d,
            None if exact => return Err(format!("microfone \"{wanted}\" não encontrado")),
            None => en.GetDefaultAudioEndpoint(eCapture, eConsole).map_err(e)?,
        };
        let name = name_of(&dev);
        let vol: IAudioEndpointVolume = dev.Activate(CLSCTX_ALL, None).map_err(e)?;
        let was = vol.GetMute().map_err(e)?.as_bool();
        vol.SetMute(mute, std::ptr::null()).map_err(e)?;
        Ok((name, was))
    }
}
