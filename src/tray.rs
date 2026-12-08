//! Ícone na área de notificação (perto do relógio, nos "ícones ocultos").
//! Fechar a janela deixa o app rodando aqui; clique no ícone para abrir de novo.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_USER, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW, FindWindowW, GetCursorPos, GetMessageW,
    GetSystemMetrics, IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR, LoadIconW, LoadImageW, MF_CHECKED, MF_SEPARATOR, MF_STRING, MSG,
    PostMessageW, RegisterClassW, RegisterWindowMessageW, SM_CXSMICON, SM_CYSMICON, SetForegroundWindow, SetMenuDefaultItem, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_APP, WM_ENDSESSION, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSW,
};

const CLASS: &str = "OlhoEstelarTray";
const WM_TRAY: u32 = WM_APP + 1;
/// Outra cópia do app pediu para mostrar a janela.
const WM_SHOW: u32 = WM_APP + 2;

static HWND_TRAY: AtomicIsize = AtomicIsize::new(0);
static OPEN: AtomicBool = AtomicBool::new(false);
static AFK: AtomicBool = AtomicBool::new(false);
static WAVE: AtomicBool = AtomicBool::new(false);
static QUIT: AtomicBool = AtomicBool::new(false);
static AFK_ON: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn copy(dst: &mut [u16], s: &str) {
    let v: Vec<u16> = s.encode_utf16().take(dst.len() - 1).collect();
    dst[..v.len()].copy_from_slice(&v);
    dst[v.len()] = 0;
}

fn base_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = hwnd;
    d.uID = 1;
    d
}

unsafe fn add_icon(hwnd: HWND) {
    unsafe {
        let inst = GetModuleHandleW(std::ptr::null());
        let (cx, cy) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        let mut icon = LoadImageW(inst, 1 as _, IMAGE_ICON, cx, cy, LR_DEFAULTCOLOR);
        if icon.is_null() {
            icon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
        }
        let mut d = base_data(hwnd);
        d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        d.uCallbackMessage = WM_TRAY;
        d.hIcon = icon as _;
        copy(&mut d.szTip, concat!("Olho Estelar v", env!("CARGO_PKG_VERSION")));
        Shell_NotifyIconW(NIM_ADD, &d);
    }
}

unsafe fn show_menu(hwnd: HWND) {
    unsafe {
        let m = CreatePopupMenu();
        let afk = AFK_ON.load(Ordering::Relaxed);
        AppendMenuW(m, MF_STRING, 1, w("Abrir Olho Estelar").as_ptr());
        AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(m, MF_STRING | if afk { MF_CHECKED } else { 0 }, 2, w(if afk { "Voltar do AFK" } else { "Ficar AFK" }).as_ptr());
        AppendMenuW(m, MF_STRING, 3, w("Dar tchau").as_ptr());
        AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(m, MF_STRING, 4, w("Sair").as_ptr());
        SetMenuDefaultItem(m, 1, 0);
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        // sem isso o menu não some ao clicar fora
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, hwnd, std::ptr::null());
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(m);
        match id {
            1 => OPEN.store(true, Ordering::SeqCst),
            2 => AFK.store(true, Ordering::SeqCst),
            3 => WAVE.store(true, Ordering::SeqCst),
            4 => QUIT.store(true, Ordering::SeqCst),
            _ => {}
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_TRAY {
        match lp as u32 {
            WM_LBUTTONUP => OPEN.store(true, Ordering::SeqCst),
            WM_RBUTTONUP => unsafe { show_menu(hwnd) },
            _ => {}
        }
        return 0;
    }
    if msg == WM_SHOW {
        OPEN.store(true, Ordering::SeqCst);
        return 0;
    }
    // o Windows está desligando ou saindo da conta: desmuta o microfone do AFK já,
    // porque depois desta mensagem o app pode ser fechado a qualquer momento
    if msg == WM_ENDSESSION && wp != 0 {
        QUIT.store(true, Ordering::SeqCst);
        crate::app::emergency_unmute();
        return 0;
    }
    // o Explorer reiniciou: põe o ícone de volta
    if Some(&msg) == TASKBAR_CREATED.get() {
        unsafe { add_icon(hwnd) };
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

/// Cria o ícone (uma vez).
pub fn start() {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    std::thread::spawn(|| unsafe {
        let _ = TASKBAR_CREATED.set(RegisterWindowMessageW(w("TaskbarCreated").as_ptr()));
        let class = w(CLASS);
        let inst = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: class.as_ptr(), ..Default::default() };
        RegisterClassW(&wc);
        // janela invisível (nunca é mostrada), só para receber os cliques no ícone
        let hwnd = CreateWindowExW(0, class.as_ptr(), w("Olho Estelar").as_ptr(), 0, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), inst, std::ptr::null());
        if hwnd.is_null() {
            return;
        }
        HWND_TRAY.store(hwnd as isize, Ordering::SeqCst);
        add_icon(hwnd);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

/// Balãozinho de aviso do Windows saindo do ícone. Devolve false se o ícone ainda não existe.
pub fn notify(title: &str, text: &str) -> bool {
    let hwnd = HWND_TRAY.load(Ordering::SeqCst) as HWND;
    if hwnd.is_null() {
        return false;
    }
    let mut d = base_data(hwnd);
    d.uFlags = NIF_INFO;
    copy(&mut d.szInfoTitle, title);
    copy(&mut d.szInfo, text);
    d.dwInfoFlags = NIIF_USER;
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) != 0 }
}

/// Tira o ícone (ao sair do app).
pub fn remove() {
    let hwnd = HWND_TRAY.load(Ordering::SeqCst) as HWND;
    if !hwnd.is_null() {
        let d = base_data(hwnd);
        unsafe { Shell_NotifyIconW(NIM_DELETE, &d) };
    }
}

/// Se já existe um Olho Estelar rodando, pede para ele mostrar a janela. Devolve true se avisou.
pub fn wake_existing() -> bool {
    let h = unsafe { FindWindowW(w(CLASS).as_ptr(), std::ptr::null()) };
    if h.is_null() {
        return false;
    }
    unsafe { PostMessageW(h, WM_SHOW, 0, 0) != 0 }
}

pub fn set_afk(on: bool) {
    AFK_ON.store(on, Ordering::Relaxed);
}
pub fn take_open() -> bool {
    OPEN.swap(false, Ordering::SeqCst)
}
pub fn take_afk() -> bool {
    AFK.swap(false, Ordering::SeqCst)
}
pub fn take_wave() -> bool {
    WAVE.swap(false, Ordering::SeqCst)
}
pub fn take_quit() -> bool {
    QUIT.swap(false, Ordering::SeqCst)
}

// ---------------------------------------------------------------- iniciar com o Windows
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_NAME: &str = "Olho Estelar";

/// Liga/desliga abrir junto com o Windows (já escondido na bandeja). Fica só no seu usuário
/// (HKEY_CURRENT_USER\\...\\Run), sem precisar de administrador. Devolve true se deu certo.
pub fn set_autostart(on: bool) -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
    let key = w(RUN_KEY);
    let name = w(RUN_NAME);
    unsafe {
        if on {
            let Ok(exe) = std::env::current_exe() else { return false };
            let cmd = w(&format!("\"{}\" --bandeja", exe.display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, cmd.as_ptr() as _, (cmd.len() * 2) as u32) == 0
        } else {
            let r = RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
            r == 0 || r == 2 // 2 = já não existia
        }
    }
}
