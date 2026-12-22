use std::ffi::{c_char, CStr};
use std::path::Path;

// Estructura que el nucleo llena con su nombre y version (libretro.h)
#[repr(C)]
pub struct RetroSystemInfo {
    pub library_name: *const c_char,
    pub library_version: *const c_char,
    pub valid_extensions: *const c_char,
    pub need_fullpath: bool,
    pub block_extract: bool,
}

pub struct Nucleo {
    _lib: libloading::Library,
    pub nombre: String,
    pub version: String,
    pub extensiones: String,
}

impl Nucleo {
    pub fn cargar(ruta: &Path) -> Result<Self, String> {
        unsafe {
            let lib = libloading::Library::new(ruta)
                .map_err(|e| format!("No se pudo cargar {}: {e}", ruta.display()))?;

            // Verificar que existan las funciones obligatorias
            for funcion in ["retro_init", "retro_load_game", "retro_run", "retro_get_system_info"] {
                lib.get::<unsafe extern "C" fn()>(funcion.as_bytes())
                    .map_err(|_| format!("Falta la funcion {funcion}"))?;
            }

            let get_info: libloading::Symbol<unsafe extern "C" fn(*mut RetroSystemInfo)> =
                lib.get(b"retro_get_system_info").unwrap();

            let mut info = RetroSystemInfo {
                library_name: std::ptr::null(),
                library_version: std::ptr::null(),
                valid_extensions: std::ptr::null(),
                need_fullpath: false,
                block_extract: false,
            };
            get_info(&mut info);

            let leer = |p: *const c_char| -> String {
                if p.is_null() { String::new() }
                else { CStr::from_ptr(p).to_string_lossy().into_owned() }
            };

            Ok(Nucleo {
                nombre: leer(info.library_name),
                version: leer(info.library_version),
                extensiones: leer(info.valid_extensions),
                _lib: lib,
            })
        }
    }
}
