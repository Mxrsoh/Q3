//! Lecture de la mémoire partagée d'Assetto Corsa (Windows uniquement).

use crate::ac::{self, Graphics, Physics, Static};
use crate::frame::Frame;

/// Source de trames : le jeu réel ou le simulateur.
pub trait FrameSource: Send {
    /// Renvoie la trame courante, ou `None` si la source n'est pas disponible.
    fn read(&mut self) -> Option<Frame>;
    fn name(&self) -> &'static str;
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Memory::{
        MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_READ,
        MEMORY_MAPPED_VIEW_ADDRESS,
    };

    struct Mapping {
        handle: HANDLE,
        view: *mut c_void,
    }

    // La vue est en lecture seule et n'est accédée que depuis le fil de l'enregistreur.
    unsafe impl Send for Mapping {}

    impl Mapping {
        fn open(name: &str, size: usize) -> Option<Self> {
            let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                let handle = OpenFileMappingW(FILE_MAP_READ, 0, wide.as_ptr());
                if handle.is_null() {
                    return None;
                }
                let view = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, size);
                if view.Value.is_null() {
                    CloseHandle(handle);
                    return None;
                }
                Some(Self { handle, view: view.Value })
            }
        }

        fn read<T: Copy>(&self) -> T {
            unsafe { std::ptr::read_volatile(self.view as *const T) }
        }
    }

    impl Drop for Mapping {
        fn drop(&mut self) {
            unsafe {
                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.view });
                CloseHandle(self.handle);
            }
        }
    }

    pub struct AcSource {
        maps: Option<(Mapping, Mapping, Mapping)>,
        last_packet: (i32, i32),
        last_change: std::time::Instant,
    }

    /// Notre propre poignée garde la page en vie après la fermeture d'AC : si plus rien
    /// ne bouge pendant ce délai, on relâche tout et on retente l'ouverture.
    const STALE_AFTER: std::time::Duration = std::time::Duration::from_secs(5);

    impl AcSource {
        pub fn new() -> Self {
            Self { maps: None, last_packet: (0, 0), last_change: std::time::Instant::now() }
        }

        fn ensure_open(&mut self) -> bool {
            if self.maps.is_none() {
                let p = Mapping::open(ac::PHYSICS_NAME, std::mem::size_of::<Physics>());
                let g = Mapping::open(ac::GRAPHICS_NAME, std::mem::size_of::<Graphics>());
                let s = Mapping::open(ac::STATIC_NAME, std::mem::size_of::<Static>());
                if let (Some(p), Some(g), Some(s)) = (p, g, s) {
                    self.maps = Some((p, g, s));
                }
            }
            self.maps.is_some()
        }
    }

    impl FrameSource for AcSource {
        fn read(&mut self) -> Option<Frame> {
            if !self.ensure_open() {
                return None;
            }
            let (p, g, s) = self.maps.as_ref()?;
            let phys: Physics = p.read();
            let graph: Graphics = g.read();
            let stat: Static = s.read();
            let packet = (phys.packet_id, graph.packet_id);
            if packet != self.last_packet {
                self.last_packet = packet;
                self.last_change = std::time::Instant::now();
            } else if self.last_change.elapsed() > STALE_AFTER {
                self.maps = None;
                self.last_change = std::time::Instant::now();
                return None;
            }
            let frame = ac::to_frame(&phys, &graph, &stat);
            // AC laisse les pages ouvertes après la fermeture : sans voiture, on considère
            // la source comme indisponible et on relâche les pages.
            if frame.car.is_empty() {
                self.maps = None;
                return None;
            }
            Some(frame)
        }

        fn name(&self) -> &'static str {
            "assetto-corsa"
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    /// Hors Windows, la mémoire partagée d'AC n'existe pas.
    pub struct AcSource;

    impl AcSource {
        pub fn new() -> Self {
            Self
        }
    }

    impl FrameSource for AcSource {
        fn read(&mut self) -> Option<Frame> {
            let _ = (ac::to_frame as fn(&Physics, &Graphics, &Static) -> Frame,);
            None
        }

        fn name(&self) -> &'static str {
            "assetto-corsa"
        }
    }
}

pub use imp::AcSource;

impl Default for AcSource {
    fn default() -> Self {
        Self::new()
    }
}
