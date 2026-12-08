//! Escreve quadros NV12 na "OBS Virtual Camera" (memória compartilhada OBSVirtualCamVideo).
//! O driver da câmera virtual vem com o OBS; o OBS em si não precisa estar aberto.
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_ALL_ACCESS, MEMORY_BASIC_INFORMATION, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READWRITE,
    UnmapViewOfFile, VirtualQuery,
};

/// Informações básicas de um objeto do Windows (PUBLIC_OBJECT_BASIC_INFORMATION).
#[repr(C)]
struct ObjBasicInfo {
    attributes: u32,
    granted_access: u32,
    handle_count: u32,
    pointer_count: u32,
    reserved: [u32; 10],
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQueryObject(handle: HANDLE, class: u32, info: *mut core::ffi::c_void, len: u32, ret: *mut u32) -> i32;
}

/// Última olhada numa câmera virtual que já existia: (contador de quadros, quando).
/// Se o contador não andar entre duas tentativas, ninguém mais está mandando imagem.
static PROBE: Mutex<Option<(u32, Instant)>> = Mutex::new(None);

const NAME: &str = "OBSVirtualCamVideo";
const FRAME_HEADER: usize = 32;
const STATE_STARTING: u32 = 1;
const STATE_READY: u32 = 2;
const STATE_STOPPING: u32 = 3;

#[repr(C)]
struct Header {
    write_idx: AtomicU32,
    read_idx: AtomicU32,
    state: AtomicU32,
    offsets: [u32; 3],
    kind: u32,
    cx: u32,
    cy: u32,
    interval: u64,
    reserved: [u32; 8],
}
const _: () = assert!(std::mem::size_of::<Header>() == 80);

pub struct VirtualCam {
    map: HANDLE,
    base: *mut u8,
    header: *mut Header,
    offsets: [u32; 3],
    frame_len: usize,
}

fn align(v: usize) -> usize {
    (v + 31) & !31
}

pub enum OpenError {
    InUse,
    Other(String),
}

impl VirtualCam {
    pub fn open(w: u32, h: u32, fps: u32) -> Result<Self, OpenError> {
        let frame_len = (w * h * 3 / 2) as usize;
        let mut size = align(std::mem::size_of::<Header>());
        let mut offsets = [0u32; 3];
        for o in &mut offsets {
            *o = size as u32;
            size = align(size + FRAME_HEADER + frame_len);
        }
        let name: Vec<u16> = NAME.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let map = CreateFileMappingW(INVALID_HANDLE_VALUE, std::ptr::null(), PAGE_READWRITE, 0, size as u32, name.as_ptr());
            if map.is_null() {
                return Err(OpenError::Other(format!("CreateFileMapping falhou ({})", GetLastError())));
            }
            let existed = GetLastError() == ERROR_ALREADY_EXISTS;
            let view = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, 0);
            if view.Value.is_null() {
                CloseHandle(map);
                return Err(OpenError::Other("MapViewOfFile falhou".into()));
            }
            let base = view.Value as *mut u8;
            let header = base as *mut Header;
            if existed {
                // A câmera virtual já existe. Ou outro programa está mandando imagem (OBS...),
                // ou sobrou de uma vez em que este app fechou de repente e o programa da live
                // ainda segura a memória antiga. No segundo caso, reaproveita.
                let idx = (*header).write_idx.load(Ordering::Acquire);
                let state = (*header).state.load(Ordering::Acquire);
                let now = Instant::now();
                let abandoned = {
                    let mut pr = PROBE.lock().unwrap_or_else(|e| e.into_inner());
                    let stale = matches!(*pr, Some((i, t)) if i == idx && now - t >= Duration::from_millis(500));
                    if !stale && state != STATE_STOPPING {
                        *pr = Some((idx, now));
                    }
                    stale || state == STATE_STOPPING
                };
                if !abandoned {
                    UnmapViewOfFile(view);
                    CloseHandle(map);
                    return Err(OpenError::InUse);
                }
                let mut info: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
                let got = VirtualQuery(base as *const _, &mut info, std::mem::size_of::<MEMORY_BASIC_INFORMATION>());
                if got == 0 || info.RegionSize < size {
                    // pequena demais para o tamanho atual: pede para o programa da live soltar
                    (*header).state.store(STATE_STOPPING, Ordering::Release);
                    UnmapViewOfFile(view);
                    CloseHandle(map);
                    return Err(OpenError::Other("esperando o programa da live soltar a câmera antiga".into()));
                }
                *PROBE.lock().unwrap_or_else(|e| e.into_inner()) = None;
                // reaproveita: só refaz o cabeçalho (os contadores continuam de onde estavam)
                (*header).offsets = offsets;
                (*header).kind = 0;
                (*header).cx = w;
                (*header).cy = h;
                (*header).interval = 10_000_000u64 / fps.max(1) as u64;
                (*header).state.store(STATE_STARTING, Ordering::Release);
                return Ok(VirtualCam { map, base, header, offsets, frame_len });
            }
            *PROBE.lock().unwrap_or_else(|e| e.into_inner()) = None;
            std::ptr::write_bytes(base, 0, size);
            (*header).offsets = offsets;
            (*header).kind = 0;
            (*header).cx = w;
            (*header).cy = h;
            (*header).interval = 10_000_000u64 / fps.max(1) as u64;
            (*header).state.store(STATE_STARTING, Ordering::Release);
            Ok(VirtualCam { map, base, header, offsets, frame_len })
        }
    }

    pub fn send(&mut self, nv12: &[u8], timestamp_100ns: u64) {
        debug_assert_eq!(nv12.len(), self.frame_len);
        unsafe {
            let idx_n = (*self.header).write_idx.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
            let idx = (idx_n % 3) as usize;
            let slot = self.base.add(self.offsets[idx] as usize);
            *(slot as *mut u64) = timestamp_100ns;
            std::ptr::copy_nonoverlapping(nv12.as_ptr(), slot.add(FRAME_HEADER), self.frame_len.min(nv12.len()));
            (*self.header).read_idx.store(idx_n, Ordering::Release);
            (*self.header).state.store(STATE_READY, Ordering::Release);
        }
    }
}

impl VirtualCam {
    /// Quantos programas estão com a câmera aberta agora (lendo a imagem)? Cada programa
    /// que usa a câmera abre a memória compartilhada; o app conta quantos têm ela aberta.
    pub fn readers(&self) -> Option<u32> {
        let mut info: ObjBasicInfo = unsafe { std::mem::zeroed() };
        let st = unsafe {
            NtQueryObject(self.map, 0, &mut info as *mut ObjBasicInfo as *mut _, std::mem::size_of::<ObjBasicInfo>() as u32, std::ptr::null_mut())
        };
        if st < 0 {
            return None;
        }
        Some(info.handle_count.saturating_sub(1)) // tira o nosso
    }
}

impl Drop for VirtualCam {
    fn drop(&mut self) {
        unsafe {
            (*self.header).state.store(STATE_STOPPING, Ordering::Release);
            UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.base as *mut _ });
            CloseHandle(self.map);
        }
    }
}

/// O driver da "OBS Virtual Camera" está instalado? Sem ele, a imagem é enviada mas nenhum
/// programa enxerga a câmera. (O OBS registra a câmera com este identificador.)
pub fn driver_installed() -> bool {
    use windows_sys::Win32::System::Registry::{HKEY, HKEY_CLASSES_ROOT, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegGetValueW, RegOpenKeyExW};
    let key: Vec<u16> = "CLSID\\{A3FCE0F5-3493-419F-958A-ABA1250EC20B}\\InprocServer32".encode_utf16().chain(Some(0)).collect();
    unsafe {
        let mut h: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CLASSES_ROOT, key.as_ptr(), 0, KEY_READ, &mut h) != 0 {
            return false;
        }
        // confere se o arquivo do driver ainda existe (OBS desinstalado pode deixar o registro)
        let mut buf = [0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let ok = RegGetValueW(h, std::ptr::null(), std::ptr::null(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _, &mut len) == 0;
        RegCloseKey(h);
        if !ok {
            return true; // registrado; não deu para ler o caminho: confia no registro
        }
        let n = (len as usize / 2).saturating_sub(1).min(buf.len());
        let path = String::from_utf16_lossy(&buf[..n]);
        path.trim().is_empty() || std::path::Path::new(path.trim().trim_matches('"')).exists()
    }
}
