// Instalacion automatica de nucleos libretro desde el buildbot
// oficial (menu Descargas, fila NUCLEOS). Sin ROMs ni BIOS: solo
// el binario del nucleo, en cores/, saltando los ya presentes.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

// Plataforma del buildbot y extension segun el sistema.
#[cfg(target_os = "windows")]
const PLATAFORMA: &str = "windows/x86_64";
#[cfg(target_os = "macos")]
const PLATAFORMA: &str = "apple/osx/x86_64";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const PLATAFORMA: &str = "linux/x86_64";

#[cfg(target_os = "windows")]
pub const EXTENSION: &str = "dll";
#[cfg(target_os = "macos")]
pub const EXTENSION: &str = "dylib";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub const EXTENSION: &str = "so";

// URL del zip de un nucleo en el buildbot oficial de libretro.
pub fn url_nucleo(base: &str, plataforma: &str, extension: &str) -> String {
    format!(
        "https://buildbot.libretro.com/nightly/{plataforma}/latest/{base}.{extension}.zip"
    )
}

// Nucleos que faltan en cores/: sin duplicados (varias consolas
// comparten nucleo) y en el orden dado.
pub fn faltantes(bases: &[String], dir_cores: &Path, extension: &str) -> Vec<String> {
    let mut lista: Vec<String> = Vec::new();
    for base in bases {
        if lista.contains(base) {
            continue;
        }
        if dir_cores.join(format!("{base}.{extension}")).exists() {
            continue;
        }
        lista.push(base.clone());
    }
    lista
}

// ¿Toca instalar solo al abrir? Solo si esta prendido y falta
// alguno; con todos presentes no se hace nada.
pub fn debe_instalar_auto(activo: bool, faltan: usize) -> bool {
    activo && faltan > 0
}

// Descarga un nucleo y lo deja en cores/<base>.<extension>:
// baja el zip a temporal, extrae solo el binario y renombra.
pub fn descargar(base: &str, dir_cores: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir_cores)
        .map_err(|e| format!("no se pudo crear cores/: {e}"))?;
    let url = url_nucleo(base, PLATAFORMA, EXTENSION);
    let zip_tmp = dir_cores.join(format!(".{base}.{}.zip.tmp", std::process::id()));
    let salida = std::process::Command::new("curl")
        .args(["-fL", "--max-time", "900", "-o"])
        .arg(&zip_tmp)
        .arg(&url)
        .output()
        .map_err(|e| format!("curl no disponible: {e}"))?;
    if !salida.status.success() {
        let _ = std::fs::remove_file(&zip_tmp);
        return Err(format!("descarga fallida de {base}"));
    }
    let resultado = extraer(&zip_tmp, base, dir_cores);
    let _ = std::fs::remove_file(&zip_tmp);
    resultado
}

fn extraer(zip_tmp: &Path, base: &str, dir_cores: &Path) -> Result<(), String> {
    let archivo = std::fs::File::open(zip_tmp)
        .map_err(|e| format!("no se pudo abrir el zip de {base}: {e}"))?;
    let mut zip = zip::ZipArchive::new(archivo)
        .map_err(|e| format!("zip invalido de {base}: {e}"))?;
    let buscado = format!("{base}.{EXTENSION}");
    let mut indice = None;
    for i in 0..zip.len() {
        if let Ok(entrada) = zip.by_index(i) {
            let nombre = entrada.name().replace('\\', "/");
            if nombre == buscado || nombre.ends_with(&format!("/{buscado}")) {
                indice = Some(i);
                break;
            }
        }
    }
    let i = indice.ok_or_else(|| format!("el zip de {base} no trae {buscado}"))?;
    let mut entrada = zip
        .by_index(i)
        .map_err(|e| format!("no se pudo leer {buscado}: {e}"))?;
    let mut datos = Vec::new();
    entrada
        .read_to_end(&mut datos)
        .map_err(|e| format!("no se pudo extraer {buscado}: {e}"))?;
    if datos.is_empty() {
        return Err(format!("{buscado} vino vacio"));
    }
    let destino_tmp: PathBuf =
        dir_cores.join(format!(".{buscado}.{}.tmp", std::process::id()));
    std::fs::write(&destino_tmp, &datos)
        .map_err(|e| format!("no se pudo escribir {buscado}: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(
            &destino_tmp,
            std::fs::Permissions::from_mode(0o755),
        );
    }
    std::fs::rename(&destino_tmp, dir_cores.join(&buscado))
        .map_err(|e| format!("no se pudo instalar {buscado}: {e}"))?;
    Ok(())
}

// Instala los nucleos faltantes uno por uno, actualizando estado
// y progreso compartidos con el menu. Devuelve (instalados, fallos).
// `hechos_previos`/`total` incluyen las demas descargas del menu.
pub fn instalar(
    bases: &[String],
    dir_cores: &Path,
    estado: &Arc<Mutex<String>>,
    progreso: &Arc<Mutex<(usize, usize)>>,
    hechos_previos: usize,
    total: usize,
) -> (usize, usize) {
    let pendientes = faltantes(bases, dir_cores, EXTENSION);
    let mut instalados = 0usize;
    let mut fallos = 0usize;
    for (i, base) in pendientes.iter().enumerate() {
        if let Ok(mut e) = estado.lock() {
            *e = format!(
                "DESCARGANDO NUCLEO {} ({}/{})",
                base.trim_end_matches("_libretro").to_uppercase(),
                hechos_previos + i + 1,
                total
            );
        }
        if let Ok(mut pr) = progreso.lock() {
            *pr = (hechos_previos + i, total);
        }
        match descargar(base, dir_cores) {
            Ok(()) => instalados += 1,
            Err(_) => fallos += 1,
        }
    }
    (instalados, fallos)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn url_del_buildbot_por_sistema() {
        assert_eq!(
            url_nucleo("mgba_libretro", "linux/x86_64", "so"),
            "https://buildbot.libretro.com/nightly/linux/x86_64/latest/mgba_libretro.so.zip"
        );
        assert_eq!(
            url_nucleo("mgba_libretro", "windows/x86_64", "dll"),
            "https://buildbot.libretro.com/nightly/windows/x86_64/latest/mgba_libretro.dll.zip"
        );
    }

    #[test]
    fn faltantes_salta_existentes_y_duplicados() {
        let dir = std::env::temp_dir().join("oxido-prueba-faltantes");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("mgba_libretro.so"), b"x").unwrap();
        let bases: Vec<String> = [
            "mgba_libretro",
            "gambatte_libretro",
            "gambatte_libretro",
            "mame_libretro",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            faltantes(&bases, &dir, "so"),
            vec!["gambatte_libretro".to_string(), "mame_libretro".to_string()]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn auto_solo_si_prendido_y_faltan() {
        assert!(debe_instalar_auto(true, 3));
        assert!(!debe_instalar_auto(true, 0));
        assert!(!debe_instalar_auto(false, 3));
        assert!(!debe_instalar_auto(false, 0));
    }

    // Descarga real de un nucleo chico a temporal: cargo test --
    // --ignored descarga_real. No corre en la suite normal.
    #[test]
    #[ignore]
    fn descarga_real_nucleo_chico() {
        let dir = std::env::temp_dir().join("oxido-prueba-descarga-real");
        let _ = std::fs::remove_dir_all(&dir);
        descargar("stella2014_libretro", &dir).unwrap();
        let so = dir.join(format!("stella2014_libretro.{EXTENSION}"));
        assert!(so.exists());
        assert!(std::fs::metadata(&so).unwrap().len() > 100_000);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
