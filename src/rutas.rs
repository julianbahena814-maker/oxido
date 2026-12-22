// Rutas portables: la carpeta base (cores, juegos, arte, datos, trucos)
// y la carpeta de datos escribible (guardados, configuracion).
// Asi el emulador funciona igual en desarrollo (ejecutable en
// target/release y cores/ en la raiz del proyecto) que instalado
// (ejecutable junto a cores/), se abra desde donde se abra.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static BASE: OnceLock<PathBuf> = OnceLock::new();
static DATOS: OnceLock<PathBuf> = OnceLock::new();

// Carpeta que contiene cores/: se busca desde la carpeta del ejecutable
// hacia arriba (ella y 4 niveles mas). Si no aparece, la carpeta de
// trabajo, como antes.
pub fn base() -> &'static PathBuf {
    BASE.get_or_init(|| {
        // Base explicita (Android: carpeta de la app, via JNI).
        if let Ok(base) = std::env::var("OXIDO_BASE") {
            if !base.is_empty() {
                return PathBuf::from(base);
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            let mut dir = exe.parent().map(|p| p.to_path_buf());
            for _ in 0..5 {
                match dir {
                    Some(d) => {
                        if d.join("cores").is_dir() {
                            return d;
                        }
                        dir = d.parent().map(|p| p.to_path_buf());
                    }
                    None => break,
                }
            }
        }
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    })
}

// Carpeta escribible: si la base se puede escribir, todo queda junto
// (como hasta hoy). Si no (instalado en carpeta de solo lectura), la
// carpeta de datos del sistema.
pub fn datos() -> &'static PathBuf {
    DATOS.get_or_init(|| {
        let base = base().clone();
        let guardados = base.join("guardados");
        if std::fs::create_dir_all(&guardados).is_ok() && es_escribible(&guardados) {
            return base;
        }
        let sistema = carpeta_datos_sistema();
        let _ = std::fs::create_dir_all(sistema.join("guardados"));
        sistema
    })
}

pub fn en_base(relativa: &str) -> PathBuf {
    ruta_en_base(relativa, carpeta_juegos_documentos(), base())
}

// Los juegos instalados van en Documentos/Oxido/juegos (el
// instalador crea esa carpeta); si no existe, junto a la app
// como siempre (desarrollo y portable). «juegos» exacto tambien
// redirige: el detector copia a en_base("juegos") y el selector
// lee en_base("juegos/<consola>"); si no coinciden, no aparece
// ningun juego.
fn ruta_en_base(
    relativa: &str,
    documentos: Option<PathBuf>,
    base: &Path,
) -> PathBuf {
    let resto = if relativa == "juegos" {
        Some("")
    } else {
        relativa.strip_prefix("juegos/")
    };
    if let (Some(resto), Some(documentos)) = (resto, documentos) {
        return documentos.join(resto);
    }
    base.join(relativa)
}

// Documentos/Oxido/juegos si el instalador ya la creo.
fn carpeta_juegos_documentos() -> Option<PathBuf> {
    let documentos = carpeta_documentos()?;
    let juegos = documentos.join("Oxido").join("juegos");
    if juegos.is_dir() {
        Some(juegos)
    } else {
        None
    }
}

fn carpeta_documentos() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        if let Ok(perfil) = std::env::var("USERPROFILE") {
            if !perfil.is_empty() {
                return Some(PathBuf::from(perfil).join("Documents"));
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(xdg) = std::env::var("XDG_DOCUMENTS_DIR") {
            if !xdg.is_empty() {
                return Some(PathBuf::from(xdg));
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.is_empty() {
                for nombre in ["Documentos", "Documents"] {
                    let dir = PathBuf::from(&home).join(nombre);
                    if dir.is_dir() {
                        return Some(dir);
                    }
                }
            }
        }
    }
    None
}

pub fn en_datos(relativa: &str) -> PathBuf {
    datos().join(relativa)
}

fn es_escribible(dir: &Path) -> bool {
    // Probar de verdad creando y borrando un archivo temporal.
    let prueba = dir.join(".prueba_escritura");
    match std::fs::write(&prueba, b"") {
        Ok(()) => {
            let _ = std::fs::remove_file(&prueba);
            true
        }
        Err(_) => false,
    }
}

fn carpeta_datos_sistema() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            if !appdata.is_empty() {
                return PathBuf::from(appdata).join("mi-emulador");
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            if !home.is_empty() {
                return PathBuf::from(home).join("Library/Application Support/mi-emulador");
            }
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg).join("mi-emulador");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.is_empty() {
                return PathBuf::from(home).join(".local/share/mi-emulador");
            }
        }
    }
    base().clone()
}

// Carpeta personal del usuario, para el detector de juegos.
pub fn carpeta_personal() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        if let Ok(perfil) = std::env::var("USERPROFILE") {
            if !perfil.is_empty() {
                return Some(PathBuf::from(perfil));
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(home) = std::env::var("HOME") {
            if !home.is_empty() {
                return Some(PathBuf::from(home));
            }
        }
    }
    None
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn juegos_exacto_tambien_va_a_documentos() {
        let documentos = PathBuf::from("/home/x/Documentos/Oxido/juegos");
        let base = Path::new("/home/x/.local/share/oxido");
        // El detector usa «juegos» y el selector «juegos/<consola>»:
        // ambos deben caer en la misma carpeta.
        assert_eq!(
            ruta_en_base("juegos", Some(documentos.clone()), base),
            documentos
        );
        assert_eq!(
            ruta_en_base("juegos/nes", Some(documentos.clone()), base),
            documentos.join("nes")
        );
        // Sin carpeta en Documentos, junto a la app como siempre.
        assert_eq!(ruta_en_base("juegos", None, base), base.join("juegos"));
        assert_eq!(
            ruta_en_base("juegos/nes", None, base),
            base.join("juegos/nes")
        );
        // Otras carpetas no se redirigen.
        assert_eq!(
            ruta_en_base("cores", Some(documentos), base),
            base.join("cores")
        );
    }
}
