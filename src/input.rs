//! Leitura do seu teclado, mouse (Raw Input, funciona com o jogo em foco) e controle (XInput).
//! Nada é gravado: só o estado atual fica na memória para animar as poses.
use crate::pose::{InputState, Pad};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::Input::XboxController::{XINPUT_STATE, XInputGetState};
use windows_sys::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT, RIDEV_INPUTSINK, RIM_TYPEKEYBOARD, RIM_TYPEMOUSE,
    RegisterRawInputDevices,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG, RegisterClassW, WM_INPUT, WNDCLASSW,
};

#[derive(Default)]
struct Shared {
    /// (scancode, tecla virtual), na ordem em que foram apertadas
    keys: Vec<(u16, u16)>,
    mouse_btn: u8,
    dx: f32,
    dy: f32,
    wheel: f32,
    ok: bool,
}

static SHARED: OnceLock<Mutex<Shared>> = OnceLock::new();

fn shared() -> &'static Mutex<Shared> {
    SHARED.get_or_init(|| Mutex::new(Shared::default()))
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_INPUT {
        let mut raw: RAWINPUT = Default::default();
        let mut size = std::mem::size_of::<RAWINPUT>() as u32;
        let n = unsafe {
            GetRawInputData(lp as HRAWINPUT, RID_INPUT, &mut raw as *mut _ as *mut _, &mut size, std::mem::size_of::<RAWINPUTHEADER>() as u32)
        };
        if n != u32::MAX && n > 0 {
            if let Ok(mut s) = shared().lock() {
                if raw.header.dwType == RIM_TYPEKEYBOARD {
                    let k = unsafe { raw.data.keyboard };
                    let e0 = k.Flags & 2 != 0;
                    let up = k.Flags & 1 != 0;
                    let mc = k.MakeCode & 0xFF;
                    // ignora "shift falso" que o Windows manda junto com algumas teclas
                    if k.VKey != 255 && mc != 0 && !(e0 && (mc == 0x2A || mc == 0x36)) {
                        let code = if e0 { 0xE000 | mc } else { mc };
                        s.keys.retain(|x| x.0 != code);
                        if !up {
                            s.keys.push((code, k.VKey));
                        }
                    }
                } else if raw.header.dwType == RIM_TYPEMOUSE {
                    let m = unsafe { raw.data.mouse };
                    if m.usFlags & 1 == 0 {
                        s.dx += m.lLastX as f32;
                        s.dy += m.lLastY as f32;
                    }
                    let f = unsafe { m.Anonymous.Anonymous.usButtonFlags };
                    for (down, upf, bit) in [(0x1u16, 0x2u16, 1u8), (0x4, 0x8, 2), (0x10, 0x20, 4)] {
                        if f & down != 0 {
                            s.mouse_btn |= bit;
                        }
                        if f & upf != 0 {
                            s.mouse_btn &= !bit;
                        }
                    }
                    if f & 0x400 != 0 {
                        let d = unsafe { m.Anonymous.Anonymous.usButtonData } as i16;
                        s.wheel += d as f32 / 120.0;
                    }
                }
            }
        }
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

/// Começa a ler teclado e mouse numa thread própria (janela invisível só de mensagens).
pub fn start_raw() {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    std::thread::spawn(|| unsafe {
        let name: Vec<u16> = "OlhoEstelarInput".encode_utf16().chain(Some(0)).collect();
        let inst = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: name.as_ptr(), ..Default::default() };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(0, name.as_ptr(), name.as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, std::ptr::null_mut(), inst, std::ptr::null());
        if hwnd.is_null() {
            return;
        }
        let devs = [
            RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd },
            RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd },
        ];
        let ok = RegisterRawInputDevices(devs.as_ptr(), 2, std::mem::size_of::<RAWINPUTDEVICE>() as u32) != 0;
        if let Ok(mut s) = shared().lock() {
            s.ok = ok;
        }
        let mut msg: MSG = Default::default();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&msg);
        }
    });
}

pub struct Reader {
    slot: Option<u32>,
    next_scan: Instant,
    next_check: Instant,
    /// janela em foco: é jogo em tela cheia? (conferido 4 vezes por segundo)
    text_window: bool,
    next_fg: Instant,
}

/// A janela em foco ocupa o monitor inteiro (jogo em tela cheia ou sem bordas)?
/// A área de trabalho também cobre a tela, mas não conta.
fn foreground_fullscreen() -> bool {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowRect};
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return false;
        }
        let mut cls = [0u16; 64];
        let n = GetClassNameW(hwnd, cls.as_mut_ptr(), cls.len() as i32).max(0) as usize;
        let class = String::from_utf16_lossy(&cls[..n]);
        if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
            return false;
        }
        let mut r: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut r) == 0 {
            return false;
        }
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return false;
        }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

fn axis(x: i16, y: i16) -> (f32, f32) {
    let (fx, fy) = (x as f32 / 32767.0, y as f32 / 32767.0);
    let m = fx.hypot(fy);
    const DZ: f32 = 0.14;
    if m < DZ {
        return (0.0, 0.0);
    }
    let k = ((m - DZ) / (1.0 - DZ)).min(1.0) / m;
    (fx * k, fy * k)
}

impl Reader {
    pub fn new() -> Self {
        Reader { slot: None, next_scan: Instant::now(), next_check: Instant::now(), text_window: true, next_fg: Instant::now() }
    }

    pub fn raw_ok(&self) -> bool {
        shared().lock().map(|s| s.ok).unwrap_or(false)
    }

    pub fn pad_connected(&self) -> bool {
        self.slot.is_some()
    }

    /// Preenche o estado do quadro (zera os movimentos acumulados do mouse).
    pub fn poll(&mut self, st: &mut InputState) {
        let now = Instant::now();
        if let Ok(mut s) = shared().lock() {
            // tecla "presa" (soltou com outra janela pegando o evento): confere de vez em quando
            if now >= self.next_check {
                self.next_check = now + Duration::from_millis(400);
                s.keys.retain(|&(_, vk)| vk == 0 || unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000 != 0);
                for (bit, vk) in [(1u8, 0x01), (2, 0x02), (4, 0x04)] {
                    if s.mouse_btn & bit != 0 && unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000 == 0 {
                        s.mouse_btn &= !bit;
                    }
                }
            }
            st.keys.clear();
            st.keys.extend(s.keys.iter().map(|k| k.0));
            st.mouse_btn = s.mouse_btn;
            st.mouse_dx = std::mem::take(&mut s.dx);
            st.mouse_dy = std::mem::take(&mut s.dy);
            st.wheel = std::mem::take(&mut s.wheel);
        }
        if now >= self.next_fg {
            self.next_fg = now + Duration::from_millis(250);
            self.text_window = !foreground_fullscreen();
        }
        st.text_window = self.text_window;
        // controle: só procura controles desconectados a cada 2 s (a consulta é lenta)
        let mut xs: XINPUT_STATE = Default::default();
        if let Some(i) = self.slot {
            if unsafe { XInputGetState(i, &mut xs) } != 0 {
                self.slot = None;
            }
        }
        if self.slot.is_none() && now >= self.next_scan {
            self.next_scan = now + Duration::from_secs(2);
            for i in 0..4 {
                if unsafe { XInputGetState(i, &mut xs) } == 0 {
                    self.slot = Some(i);
                    break;
                }
            }
        }
        st.pad = if self.slot.is_some() {
            let g = xs.Gamepad;
            let (lx, ly) = axis(g.sThumbLX, g.sThumbLY);
            let (rx, ry) = axis(g.sThumbRX, g.sThumbRY);
            let tr = |v: u8| if v < 20 { 0.0 } else { (v as f32 - 20.0) / 235.0 };
            Pad { connected: true, buttons: g.wButtons, lt: tr(g.bLeftTrigger), rt: tr(g.bRightTrigger), lx, ly, rx, ry }
        } else {
            Pad::default()
        };
    }
}
