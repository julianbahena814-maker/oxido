// Detector de juegos: escanea la carpeta personal, reconoce ROMs
// por extension y cabecera (magic bytes) y las COPIA a
// Documentos/Oxido/juegos/<consola>/. Nunca corta ni borra el
// original. Todo en Rust (std + crate zip ya presente), sin
// comandos del sistema ni scripts externos.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

// Logo de Nintendo (48 bytes): va en GB/GBC (0x104), GBA (0x04)
// y NDS (0xC0). Si no coincide, no es una ROM de esas consolas.
const LOGO_NINTENDO: [u8; 48] = [
    0xCE, 0xED, 0x66, 0x66, 0xCC, 0x0D, 0x00, 0x0B, 0x03, 0x73, 0x00, 0x83,
    0x00, 0x0C, 0x00, 0x0D, 0x00, 0x08, 0x11, 0x1F, 0x88, 0x89, 0x00, 0x0E,
    0xDC, 0xCC, 0x6E, 0xE6, 0xDD, 0xDD, 0xD9, 0x99, 0xBB, 0xBB, 0x67, 0x63,
    0x6E, 0x0E, 0xEC, 0xCC, 0xDD, 0xDC, 0x99, 0x9F, 0xBB, 0xB9, 0x33, 0x3E,
];

#[derive(Debug, PartialEq)]
pub enum Clasificacion {
    // Carpeta de consola destino, p. ej. "nes".
    Juego(&'static str),
    // Parece juego pero no se puede asegurar la consola: se salta.
    Dudoso,
    No,
}

#[derive(Default, Debug, PartialEq)]
pub struct Resumen {
    pub encontrados: usize,
    pub copiados: usize,
    pub ya_estaban: usize,
    pub dudosos: usize,
    pub errores: usize,
}

fn en(cabecera: &[u8], pos: usize, esperado: &[u8]) -> bool {
    cabecera.len() >= pos + esperado.len()
        && &cabecera[pos..pos + esperado.len()] == esperado
}

// Consola segun las carpetas de la ruta, para formatos ambiguos
// (.iso/.bin/.chd/.rvz/.cue/.zip de arcade) y ROMs homebrew sin
// cabecera valida. Se revisan todas las componentes, no solo la
// carpeta padre: p. ej. juegos/gba/Ridge.gba o respaldos/.../nds/.
// Nombres largos por contenido; cortos (nes, ds, gb) solo exactos
// para no confundir carpetas cualquiera.
fn pista_carpeta(ruta: &Path) -> Option<&'static str> {
    let componentes: Vec<String> = ruta
        .parent()
        .map(|padre| {
            padre
                .components()
                .filter_map(|c| match c {
                    std::path::Component::Normal(n) => {
                        Some(n.to_string_lossy().to_lowercase())
                    }
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    // De la carpeta mas cercana a la mas lejana.
    for p in componentes.iter().rev() {
        let contiene = |claves: &[&str]| claves.iter().any(|c| p.contains(c));
        let exacta = |claves: &[&str]| claves.iter().any(|c| p == c);
        let consola = if contiene(&["ps2", "playstation 2", "playstation2"]) {
            Some("ps2")
        } else if contiene(&["psp", "playstation portable"]) {
            Some("psp")
        } else if contiene(&["psx", "ps1", "playstation"]) {
            Some("psx")
        } else if contiene(&["gamecube", "game cube", "ngc"]) {
            Some("gamecube")
        } else if contiene(&["wiiu", "wii u"]) {
            Some("wiiu")
        } else if contiene(&["wii"]) {
            Some("wii")
        } else if contiene(&["dreamcast"]) {
            Some("dreamcast")
        } else if contiene(&["saturn"]) {
            Some("saturn")
        } else if contiene(&["xbox"]) {
            Some("xbox")
        } else if contiene(&["neo geo", "neogeo", "neo-geo"]) {
            Some("neogeo")
        } else if contiene(&["arcade", "mame", "fbneo"]) {
            Some("arcade")
        } else if contiene(&["genesis", "mega drive", "megadrive"]) {
            Some("genesis")
        } else if contiene(&["game gear", "gamegear"]) {
            Some("gamegear")
        } else if contiene(&["game boy advance", "gameboy advance"])
            || exacta(&["gba"])
        {
            Some("gba")
        } else if contiene(&["game boy", "gameboy"]) || exacta(&["gb", "gbc"]) {
            Some("gameboy")
        } else if contiene(&["super nintendo", "super famicom"])
            || exacta(&["snes", "sfc"])
        {
            Some("snes")
        } else if contiene(&["nintendo 64"]) || exacta(&["n64"]) {
            Some("n64")
        } else if contiene(&["nintendo ds"]) || exacta(&["nds", "ds"]) {
            Some("nds")
        } else if exacta(&["3ds"]) {
            Some("3ds")
        } else if contiene(&["pc engine", "pc-engine", "turbografx"])
            || exacta(&["pce"])
        {
            Some("pce")
        } else if contiene(&["wonderswan"]) {
            Some("wonderswan")
        } else if contiene(&["jaguar"]) {
            Some("jaguar")
        } else if contiene(&["ps vita", "psvita"]) || exacta(&["vita"]) {
            Some("vita")
        } else if contiene(&["atari"]) {
            Some("atari2600")
        } else if exacta(&["nes", "famicom"]) {
            Some("nes")
        } else {
            None
        };
        if consola.is_some() {
            return consola;
        }
    }
    None
}

// SNES: la cabecera interna trae checksum y su complemento, que
// suman 0xFFFF. Se prueba en LoROM/HiROM, con y sin header de
// copiadora (512 bytes extra al principio).
fn es_snes(cabecera: &[u8], tamano: u64) -> bool {
    for base in [0x7FC0usize, 0xFFC0] {
        for extra in [0usize, 512] {
            let pos = base + extra;
            if cabecera.len() >= pos + 0x20 {
                let complemento = u16::from_le_bytes([
                    cabecera[pos + 0x1C],
                    cabecera[pos + 0x1D],
                ]);
                let checksum = u16::from_le_bytes([
                    cabecera[pos + 0x1E],
                    cabecera[pos + 0x1F],
                ]);
                if checksum != 0
                    && checksum.wrapping_add(complemento) == 0xFFFF
                {
                    return true;
                }
            }
        }
    }
    // ROM chica sin cabecera legible pero tamano tipico de cartucho.
    tamano >= 32 * 1024 && tamano % (32 * 1024) == 0
}

// Clasifica un archivo por extension y cabecera. `cabecera` son
// los primeros bytes del archivo (hasta 64 KiB).
pub fn clasificar(ruta: &Path, cabecera: &[u8], tamano: u64) -> Clasificacion {
    if tamano == 0 {
        return Clasificacion::No;
    }
    let ext = ruta
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let juego = |c: &'static str| Clasificacion::Juego(c);
    // Cabecera valida, o carpeta de esa consola: las ROMs homebrew
    // a veces no traen logo/magic (Ridge GBA, MicroCity NDS) pero
    // viven en juegos/<consola>/ y si son juegos.
    let juego_si = |valida: bool, c: &'static str| {
        if valida || pista_carpeta(ruta) == Some(c) {
            Clasificacion::Juego(c)
        } else {
            Clasificacion::Dudoso
        }
    };
    match ext.as_str() {
        "nes" => juego_si(en(cabecera, 0, b"NES\x1a"), "nes"),
        "fds" => juego_si(en(cabecera, 0, b"FDS\x1a"), "nes"),
        "gb" | "gbc" => juego_si(en(cabecera, 0x104, &LOGO_NINTENDO), "gameboy"),
        "gba" => juego_si(en(cabecera, 0x04, &LOGO_NINTENDO), "gba"),
        "sfc" | "smc" => juego_si(es_snes(cabecera, tamano), "snes"),
        "n64" | "z64" | "v64" => {
            let magias: [&[u8]; 3] = [
                &[0x80, 0x37, 0x12, 0x40],
                &[0x37, 0x80, 0x40, 0x12],
                &[0x40, 0x12, 0x37, 0x80],
            ];
            juego_si(magias.iter().any(|m| en(cabecera, 0, m)), "n64")
        }
        "nds" => juego_si(en(cabecera, 0xC0, &LOGO_NINTENDO), "nds"),
        "3ds" | "cci" => juego_si(en(cabecera, 0x100, b"NCSD"), "3ds"),
        "cia" => juego("3ds"),
        // Ojo: .md casi siempre es Markdown (README de docs), no
        // Genesis. Solo es juego con cabecera SEGA o en carpeta
        // de Genesis; si no, ni dudoso: no es juego.
        "md" => {
            if en(cabecera, 0x100, b"SEGA")
                || pista_carpeta(ruta) == Some("genesis")
            {
                juego("genesis")
            } else {
                Clasificacion::No
            }
        }
        "gen" => juego_si(en(cabecera, 0x100, b"SEGA"), "genesis"),
        "smd" => juego("genesis"),
        "gg" => juego_si(
            en(cabecera, 0x7FF0, b"TMR SEGA")
                || en(cabecera, 0x3FF0, b"TMR SEGA")
                || en(cabecera, 0x1FF0, b"TMR SEGA"),
            "gamegear",
        ),
        "a26" => juego("atari2600"),
        "pce" => juego("pce"),
        "ws" | "wsc" => juego("wonderswan"),
        "jag" | "j64" => juego("jaguar"),
        "gdi" | "cdi" => juego("dreamcast"),
        "gcm" | "gcz" => juego("gamecube"),
        "wbfs" => juego_si(en(cabecera, 0, b"WBFS"), "wii"),
        "cso" => juego_si(en(cabecera, 0, b"CISO"), "psp"),
        "pbp" => juego_si(en(cabecera, 0, b"\x00PBP"), "psp"),
        "vpk" => juego("vita"),
        "xbe" => juego_si(en(cabecera, 0, b"XBEH"), "xbox"),
        // Ambiguos: solo con cabecera de disco y pista de carpeta.
        "iso" => {
            let es_iso = en(cabecera, 0x8001, b"CD001")
                || en(cabecera, 0x8801, b"CD001")
                || en(cabecera, 0x9001, b"CD001");
            if !es_iso {
                return Clasificacion::Dudoso;
            }
            match pista_carpeta(ruta) {
                Some(c) => juego(c),
                None => Clasificacion::Dudoso,
            }
        }
        "chd" => {
            if !en(cabecera, 0, b"MComprHD") {
                return Clasificacion::Dudoso;
            }
            match pista_carpeta(ruta) {
                Some(c) => juego(c),
                None => Clasificacion::Dudoso,
            }
        }
        "rvz" => {
            if !en(cabecera, 0, b"RVZ\x01") {
                return Clasificacion::Dudoso;
            }
            match pista_carpeta(ruta) {
                Some(c) => juego(c),
                None => Clasificacion::Dudoso,
            }
        }
        // .bin suelto casi siempre es cache o datos de navegador,
        // no un juego: solo con pista de carpeta, o con su .cue
        // hermano (disco sin consola clara: dudoso).
        "bin" | "cue" => match pista_carpeta(ruta) {
            Some(c) => juego(c),
            None if ext == "bin" && ruta.with_extension("cue").is_file() => {
                Clasificacion::Dudoso
            }
            None => Clasificacion::No,
        },
        "zip" => clasificar_zip(ruta),
        _ => Clasificacion::No,
    }
}

// ZIP: se mira el contenido sin extraer. Si trae una sola clase
// de ROM clara, el zip entero se copia a esa consola. Los sets
// arcade/neogeo se reconocen por la carpeta o por sus chips.
fn clasificar_zip(ruta: &Path) -> Clasificacion {
    let Ok(archivo) = std::fs::File::open(ruta) else {
        return Clasificacion::Dudoso;
    };
    let Ok(mut zip) = zip::ZipArchive::new(archivo) else {
        return Clasificacion::Dudoso;
    };
    let mut consola: Option<&'static str> = None;
    let mut es_vita = false;
    let mut es_arcade = false;
    let mut es_nucleo = false;
    for i in 0..zip.len() {
        let Ok(mut entrada) = zip.by_index(i) else { continue };
        let nombre = entrada.name().replace('\\', "/").to_lowercase();
        if nombre.ends_with('/') {
            continue;
        }
        // Paquete de Oxido (trae su binario o instalador): no es
        // juego, aunque adentro vayan README.md que parecian ROMs
        // de Genesis por la extension .md.
        let base = nombre.rsplit('/').next().unwrap_or("");
        if matches!(
            base,
            "oxido.exe"
                | "oxido"
                | "instalar.bat"
                | "instalar.ps1"
                | "instalar.sh"
                | "instalar oxido.desktop"
        ) {
            return Clasificacion::No;
        }
        if nombre.ends_with("eboot.bin") {
            es_vita = true;
            continue;
        }
        let ext = nombre.rsplit('.').next().unwrap_or("");
        // Zip de nucleo libretro (fbneo_libretro.so): no es juego.
        if matches!(ext, "so" | "dll" | "dylib") {
            es_nucleo = true;
            continue;
        }
        let de_entrada = match ext {
            "nes" | "fds" => Some("nes"),
            "gb" | "gbc" => Some("gameboy"),
            "gba" => Some("gba"),
            "sfc" | "smc" => Some("snes"),
            "n64" | "z64" | "v64" => Some("n64"),
            "nds" => Some("nds"),
            "3ds" | "cci" | "cia" => Some("3ds"),
            // .md dentro de zip: solo Genesis con cabecera SEGA
            // real en 0x100; un README.md no cuenta.
            "md" | "gen" | "smd" => {
                let mut cabecera = vec![0u8; 0x104];
                let mut leidos = 0usize;
                while leidos < cabecera.len() {
                    match entrada.read(&mut cabecera[leidos..]) {
                        Ok(0) => break,
                        Ok(n) => leidos += n,
                        Err(_) => break,
                    }
                }
                cabecera.truncate(leidos);
                if en(&cabecera, 0x100, b"SEGA") {
                    Some("genesis")
                } else {
                    None
                }
            }
            "gg" => Some("gamegear"),
            "a26" => Some("atari2600"),
            "pce" => Some("pce"),
            "ws" | "wsc" => Some("wonderswan"),
            "jag" | "j64" => Some("jaguar"),
            "gdi" | "cdi" => Some("dreamcast"),
            "gcm" | "gcz" => Some("gamecube"),
            "wbfs" => Some("wii"),
            "cso" | "pbp" => Some("psp"),
            "vpk" => Some("vita"),
            "p1" | "s1" | "m1" | "v1" | "c1" | "c2" => {
                es_arcade = true;
                None
            }
            _ => None,
        };
        if let Some(c) = de_entrada {
            match consola {
                None => consola = Some(c),
                Some(previa) if previa != c => return Clasificacion::Dudoso,
                _ => {}
            }
        }
    }
    if let Some(c) = consola {
        return Clasificacion::Juego(c);
    }
    if es_vita {
        return Clasificacion::Juego("vita");
    }
    if es_arcade {
        return match pista_carpeta(ruta) {
            Some("neogeo") => Clasificacion::Juego("neogeo"),
            _ => Clasificacion::Juego("arcade"),
        };
    }
    if es_nucleo {
        return Clasificacion::No;
    }
    match pista_carpeta(ruta) {
        Some(c @ ("arcade" | "neogeo")) => Clasificacion::Juego(c),
        // Zip sin ninguna ROM dentro: no es juego, ni dudoso.
        _ => Clasificacion::No,
    }
}

fn leer_cabecera(ruta: &Path) -> Vec<u8> {
    let mut buf = vec![0u8; 64 * 1024];
    let Ok(mut archivo) = std::fs::File::open(ruta) else {
        return Vec::new();
    };
    let mut leidos = 0usize;
    while leidos < buf.len() {
        match archivo.read(&mut buf[leidos..]) {
            Ok(0) => break,
            Ok(n) => leidos += n,
            Err(_) => break,
        }
    }
    buf.truncate(leidos);
    buf
}

// Copia un juego a destino/<consola>/. Si ya esta (mismo nombre
// y tamano) no hace nada; si hay otro distinto con el mismo
// nombre, copia con sufijo " (2)", " (3)"... Nunca sobrescribe
// ni toca el original.
fn copiar_juego(
    origen: &Path,
    consola: &str,
    destino_juegos: &Path,
    tamano: u64,
) -> Result<bool, String> {
    let carpeta = destino_juegos.join(consola);
    std::fs::create_dir_all(&carpeta)
        .map_err(|e| format!("no se pudo crear {}: {e}", carpeta.display()))?;
    let nombre = origen
        .file_name()
        .ok_or_else(|| "archivo sin nombre".to_string())?
        .to_string_lossy()
        .to_string();
    let (tallo, ext) = match nombre.rsplit_once('.') {
        Some((t, e)) => (t.to_string(), format!(".{e}")),
        None => (nombre.clone(), String::new()),
    };
    let mut intento = 1usize;
    loop {
        let destino = if intento == 1 {
            carpeta.join(&nombre)
        } else {
            carpeta.join(format!("{tallo} ({intento}){ext}"))
        };
        if destino.exists() {
            let mismo = std::fs::metadata(&destino)
                .map(|m| m.len() == tamano)
                .unwrap_or(false);
            if mismo {
                return Ok(false); // ya estaba
            }
            intento += 1;
            if intento > 99 {
                return Err(format!("demasiados duplicados de {nombre}"));
            }
            continue;
        }
        // Copia a temporal y renombra: si se corta a la mitad no
        // queda una ROM incompleta con nombre bueno.
        let temporal = carpeta.join(format!(".{nombre}.tmp"));
        std::fs::copy(origen, &temporal)
            .map_err(|e| format!("no se pudo copiar {nombre}: {e}"))?;
        std::fs::rename(&temporal, &destino)
            .map_err(|e| format!("no se pudo guardar {nombre}: {e}"))?;
        return Ok(true);
    }
}

// Escanea `raiz` (carpeta personal) y copia los juegos hallados
// a `destino_juegos/<consola>/`. Busca en TODAS las carpetas,
// incluidas ocultas y el proyecto/instalacion de Oxido; solo
// salta `excluir` (la carpeta destino, para no copiarse a si
// mismo) y enlaces simbolicos, para evitar bucles.
// Actualiza estado/progreso compartidos con el menu.
pub fn detectar(
    raiz: &Path,
    destino_juegos: &Path,
    excluir: &[PathBuf],
    estado: &Arc<Mutex<String>>,
    progreso: &Arc<Mutex<(usize, usize)>>,
) -> Resumen {
    let mut resumen = Resumen::default();
    let _ = std::fs::create_dir_all(destino_juegos);
    let excluidas: Vec<PathBuf> = excluir
        .iter()
        .filter_map(|p| p.canonicalize().ok())
        .collect();
    let mut pila: Vec<(PathBuf, usize)> = vec![(raiz.to_path_buf(), 0)];
    let mut revisados = 0usize;
    while let Some((dir, profundidad)) = pila.pop() {
        if profundidad > 16 {
            continue;
        }
        if let Ok(canon) = dir.canonicalize() {
            if excluidas.iter().any(|e| canon.starts_with(e)) {
                continue;
            }
        }
        let Ok(entradas) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entrada in entradas.flatten() {
            let Ok(tipo) = entrada.file_type() else { continue };
            if tipo.is_symlink() {
                continue; // sin bucles ni saltos fuera de casa
            }
            let ruta = entrada.path();
            if tipo.is_dir() {
                pila.push((ruta, profundidad + 1));
                continue;
            }
            if !tipo.is_file() {
                continue;
            }
            revisados += 1;
            if revisados % 200 == 0 {
                if let Ok(mut e) = estado.lock() {
                    *e = format!(
                        "DETECTANDO JUEGOS... {} COPIADO(S)",
                        resumen.copiados
                    );
                }
                if let Ok(mut pr) = progreso.lock() {
                    *pr = (revisados, revisados);
                }
            }
            let Ok(meta) = entrada.metadata() else { continue };
            let tamano = meta.len();
            // Filtro barato por extension antes de leer cabecera.
            let ext = ruta
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            let candidata = matches!(
                ext.as_str(),
                "nes" | "fds" | "gb" | "gbc" | "gba" | "sfc" | "smc"
                    | "n64" | "z64" | "v64" | "nds" | "3ds" | "cci" | "cia"
                    | "md" | "gen" | "smd" | "gg" | "a26" | "pce" | "ws"
                    | "wsc" | "jag" | "j64" | "gdi" | "cdi" | "gcm" | "gcz"
                    | "wbfs" | "cso" | "pbp" | "vpk" | "xbe" | "iso" | "chd"
                    | "rvz" | "bin" | "cue" | "zip"
            );
            if !candidata {
                continue;
            }
            let cabecera = if ext == "zip" {
                Vec::new()
            } else {
                leer_cabecera(&ruta)
            };
            match clasificar(&ruta, &cabecera, tamano) {
                Clasificacion::Juego(consola) => {
                    resumen.encontrados += 1;
                    match copiar_juego(&ruta, consola, destino_juegos, tamano) {
                        Ok(true) => resumen.copiados += 1,
                        Ok(false) => resumen.ya_estaban += 1,
                        Err(_) => resumen.errores += 1,
                    }
                }
                Clasificacion::Dudoso => resumen.dudosos += 1,
                Clasificacion::No => {}
            }
        }
    }
    resumen
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dir_temporal(nombre: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("oxido-detector-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn cabecera_con(pos: usize, datos: &[u8], total: usize) -> Vec<u8> {
        let mut buf = vec![0u8; total];
        buf[pos..pos + datos.len()].copy_from_slice(datos);
        buf
    }

    #[test]
    fn clasifica_por_cabecera() {
        let nes = cabecera_con(0, b"NES\x1a", 64);
        assert_eq!(
            clasificar(Path::new("mario.nes"), &nes, 40976),
            Clasificacion::Juego("nes")
        );
        // Extension de NES pero cabecera falsa: dudoso, no se copia.
        assert_eq!(
            clasificar(Path::new("falso.nes"), &[0u8; 64], 40976),
            Clasificacion::Dudoso
        );
        let gb = cabecera_con(0x104, &LOGO_NINTENDO, 0x150);
        assert_eq!(
            clasificar(Path::new("tetris.gb"), &gb, 32768),
            Clasificacion::Juego("gameboy")
        );
        let gba = cabecera_con(0x04, &LOGO_NINTENDO, 0xC0);
        assert_eq!(
            clasificar(Path::new("zelda.gba"), &gba, 8 * 1024 * 1024),
            Clasificacion::Juego("gba")
        );
        let n64 = cabecera_con(0, &[0x80, 0x37, 0x12, 0x40], 64);
        assert_eq!(
            clasificar(Path::new("mario64.z64"), &n64, 8 * 1024 * 1024),
            Clasificacion::Juego("n64")
        );
        let genesis = cabecera_con(0x100, b"SEGA MEGA DRIVE", 512);
        assert_eq!(
            clasificar(Path::new("sonic.md"), &genesis, 1024 * 1024),
            Clasificacion::Juego("genesis")
        );
        // SNES con checksum y complemento que suman 0xFFFF.
        let mut snes = vec![0u8; 0x8000];
        snes[0x7FDC..0x7FDE].copy_from_slice(&0x1234u16.to_le_bytes());
        snes[0x7FDE..0x7FE0].copy_from_slice(&0xEDCBu16.to_le_bytes());
        assert_eq!(
            clasificar(Path::new("chrono.sfc"), &snes, 0x8000),
            Clasificacion::Juego("snes")
        );
    }

    #[test]
    fn ambiguos_necesitan_pista() {
        let iso = cabecera_con(0x8001, b"CD001", 0x9000);
        assert_eq!(
            clasificar(Path::new("/home/x/juegos.iso"), &iso, 700_000_000),
            Clasificacion::Dudoso
        );
        assert_eq!(
            clasificar(Path::new("/home/x/PS2/god of war.iso"), &iso, 4_000_000_000),
            Clasificacion::Juego("ps2")
        );
        // .bin suelto sin pista: cache, no juego ni dudoso.
        assert_eq!(
            clasificar(Path::new("/home/x/descargas/juego.bin"), &[0u8; 64], 10_000_000),
            Clasificacion::No
        );
        assert_eq!(
            clasificar(Path::new("/home/x/PSX/crash.bin"), &[0u8; 64], 600_000_000),
            Clasificacion::Juego("psx")
        );
        assert_eq!(
            clasificar(Path::new("foto.png"), &[0u8; 64], 1000),
            Clasificacion::No
        );
    }

    #[test]
    fn dudosos_reales_ya_no_cuentan() {
        // 615 de los 664 dudosos eran Markdown: .md sin SEGA no es
        // Genesis ni dudoso.
        assert_eq!(
            clasificar(
                Path::new("/home/x/.cargo/registry/src/docs/README.md"),
                b"# Titulo\n",
                5000
            ),
            Clasificacion::No
        );
        // .md con cabecera SEGA si es Genesis.
        let genesis = cabecera_con(0x100, b"SEGA MEGA DRIVE", 512);
        assert_eq!(
            clasificar(Path::new("/home/x/sonic.md"), &genesis, 1024 * 1024),
            Clasificacion::Juego("genesis")
        );
        // 43 eran .bin de cache/navegador sin pista.
        assert_eq!(
            clasificar(
                Path::new("/home/x/.cache/firedragon/startupCache/scriptCache.bin"),
                &[0u8; 64],
                14_000_000
            ),
            Clasificacion::No
        );
        // ROMs homebrew sin logo pero en carpeta de su consola.
        assert_eq!(
            clasificar(
                Path::new("/home/x/Proyectos/mi-emulador/juegos/gba/Ridge-gba.gba"),
                &[0u8; 512],
                29_041_312
            ),
            Clasificacion::Juego("gba")
        );
        assert_eq!(
            clasificar(
                Path::new("/home/x/respaldos/juegos/nds/MicroCityNDS.nds"),
                b"HOMEBREW",
                224_256
            ),
            Clasificacion::Juego("nds")
        );
        assert_eq!(
            clasificar(
                Path::new("/home/x/respaldos/juegos/gameboy/ATV Racing.gbc"),
                &[0xFFu8; 512],
                262_144
            ),
            Clasificacion::Juego("gameboy")
        );
        // La pista mira toda la ruta, no solo la carpeta padre.
        assert_eq!(
            clasificar(
                Path::new("/home/x/PS2/respaldos/god of war.iso"),
                &cabecera_con(0x8001, b"CD001", 0x9000),
                4_000_000_000
            ),
            Clasificacion::Juego("ps2")
        );
    }

    #[test]
    fn zip_de_nucleo_no_es_juego() {
        // 3 dudosos eran zip de nucleos libretro.
        let raiz = dir_temporal("zip-nucleo");
        let ruta = raiz.join("fbneo.zip");
        {
            let archivo = std::fs::File::create(&ruta).unwrap();
            let mut zip = zip::ZipWriter::new(archivo);
            zip.start_file(
                "fbneo_libretro.so",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            use std::io::Write;
            zip.write_all(b"ELF").unwrap();
            zip.finish().unwrap();
        }
        assert_eq!(clasificar(&ruta, &[], 1000), Clasificacion::No);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn detecta_copia_y_no_duplica() {
        let raiz = dir_temporal("copia");
        let destino = dir_temporal("copia-destino");
        // Una NES valida en una subcarpeta y una falsa.
        let sub = raiz.join("roms sueltas");
        std::fs::create_dir_all(&sub).unwrap();
        let mut nes = vec![0u8; 40976];
        nes[0..4].copy_from_slice(b"NES\x1a");
        std::fs::write(sub.join("Mario.nes"), &nes).unwrap();
        std::fs::write(sub.join("Falso.nes"), vec![0u8; 1000]).unwrap();
        std::fs::write(raiz.join("notas.txt"), b"hola").unwrap();

        let estado = Arc::new(Mutex::new(String::new()));
        let progreso = Arc::new(Mutex::new((0usize, 0usize)));
        let r = detectar(&raiz, &destino, &[destino.clone()], &estado, &progreso);
        assert_eq!(r.encontrados, 1);
        assert_eq!(r.copiados, 1);
        assert_eq!(r.dudosos, 1);
        assert!(destino.join("nes/Mario.nes").is_file());
        // El original sigue donde estaba: copiar, nunca cortar.
        assert!(sub.join("Mario.nes").is_file());

        // Segunda pasada: ya estaba, no duplica.
        let r2 = detectar(&raiz, &destino, &[destino.clone()], &estado, &progreso);
        assert_eq!(r2.copiados, 0);
        assert_eq!(r2.ya_estaban, 1);

        // Mismo nombre, otro tamano: copia con sufijo, sin pisar.
        let mut otra = vec![0u8; 8192];
        otra[0..4].copy_from_slice(b"NES\x1a");
        let sub2 = raiz.join("otras");
        std::fs::create_dir_all(&sub2).unwrap();
        std::fs::write(sub2.join("Mario.nes"), &otra).unwrap();
        let r3 = detectar(&raiz, &destino, &[destino.clone()], &estado, &progreso);
        assert_eq!(r3.copiados, 1);
        assert!(destino.join("nes/Mario (2).nes").is_file());

        let _ = std::fs::remove_dir_all(&raiz);
        let _ = std::fs::remove_dir_all(&destino);
    }

    #[test]
    fn detecta_en_proyecto_y_carpetas_ocultas() {
        let raiz = dir_temporal("todos");
        let destino = raiz.join("Documentos/Oxido/juegos");
        let mut nes = vec![0u8; 40976];
        nes[0..4].copy_from_slice(b"NES\x1a");
        // Juego dentro del proyecto de Oxido y otro en carpeta oculta.
        let proyecto = raiz.join("Proyectos/mi-emulador/juegos/nes");
        std::fs::create_dir_all(&proyecto).unwrap();
        std::fs::write(proyecto.join("Proyecto.nes"), &nes).unwrap();
        let oculta = raiz.join(".local/share/oxido/juegos/nes");
        std::fs::create_dir_all(&oculta).unwrap();
        std::fs::write(oculta.join("Oculto.nes"), &nes).unwrap();
        // Uno ya en el destino: no se recopia a si mismo.
        let en_destino = destino.join("nes");
        std::fs::create_dir_all(&en_destino).unwrap();
        std::fs::write(en_destino.join("YaEstaba.nes"), &nes).unwrap();

        let estado = Arc::new(Mutex::new(String::new()));
        let progreso = Arc::new(Mutex::new((0usize, 0usize)));
        let r = detectar(&raiz, &destino, &[destino.clone()], &estado, &progreso);
        assert_eq!(r.encontrados, 2);
        assert_eq!(r.copiados, 2);
        assert!(destino.join("nes/Proyecto.nes").is_file());
        assert!(destino.join("nes/Oculto.nes").is_file());
        assert!(!destino.join("nes/YaEstaba (2).nes").exists());
        // Originales intactos: copiar, nunca cortar.
        assert!(proyecto.join("Proyecto.nes").is_file());
        assert!(oculta.join("Oculto.nes").is_file());

        let _ = std::fs::remove_dir_all(&raiz);
    }

    fn zip_con(raiz: &Path, nombre_zip: &str, entradas: &[(&str, &[u8])]) -> PathBuf {
        let ruta = raiz.join(nombre_zip);
        let archivo = std::fs::File::create(&ruta).unwrap();
        let mut zip = zip::ZipWriter::new(archivo);
        use std::io::Write;
        for (nombre, datos) in entradas {
            zip.start_file(*nombre, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(datos).unwrap();
        }
        zip.finish().unwrap();
        ruta
    }

    #[test]
    fn zip_con_readme_md_no_es_genesis() {
        let raiz = dir_temporal("zip-readme");
        let ruta = zip_con(
            &raiz,
            "docs.zip",
            &[
                ("README.md", b"# Oxido\n"),
                ("CORES.md", b"# Nucleos\n"),
            ],
        );
        assert_eq!(clasificar(&ruta, &[], 1000), Clasificacion::No);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn zip_paquete_oxido_no_es_juego() {
        let raiz = dir_temporal("zip-paquete");
        let ruta = zip_con(
            &raiz,
            "Oxido-windows-x86_64.zip",
            &[
                ("Oxido/oxido.exe", b"MZ"),
                ("Oxido/README.md", b"# Oxido\n"),
                ("Oxido/instalar.bat", b"@echo off\n"),
            ],
        );
        assert_eq!(clasificar(&ruta, &[], 1000), Clasificacion::No);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn zip_con_rom_md_sega_es_genesis() {
        let raiz = dir_temporal("zip-genesis");
        let rom = cabecera_con(0x100, b"SEGA MEGA DRIVE", 512);
        let ruta = zip_con(&raiz, "sonic.zip", &[("sonic.md", &rom)]);
        assert_eq!(
            clasificar(&ruta, &[], 1000),
            Clasificacion::Juego("genesis")
        );
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
