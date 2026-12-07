//! Escreve quadros NV12 na "OBS Virtual Camera" (memória compartilhada OBSVirtualCamVideo).
//! O driver da câmera virtual vem com o OBS; o OBS em si não precisa estar aberto.
use std::sync::atomic::{AtomicU32, Ordering};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_ALL_ACCESS, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READWRITE, UnmapViewOfFile,
};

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
            if GetLastError() == ERROR_ALREADY_EXISTS {
                // outro programa (OBS, outra cópia deste app...) já está enviando imagem
                CloseHandle(map);
                return Err(OpenError::InUse);
            }
            let view = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, 0);
            if view.Value.is_null() {
                CloseHandle(map);
                return Err(OpenError::Other("MapViewOfFile falhou".into()));
            }
            let base = view.Value as *mut u8;
            let header = base as *mut Header;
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

impl Drop for VirtualCam {
    fn drop(&mut self) {
        unsafe {
            (*self.header).state.store(STATE_STOPPING, Ordering::Release);
            UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.base as *mut _ });
            CloseHandle(self.map);
        }
    }
}
