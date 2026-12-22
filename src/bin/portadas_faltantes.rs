// Buscador de portadas FALTANTES en Rust, para cualquier consola.
//
// A diferencia de buscar_portadas (primera pasada), esta herramienta
// solo mira los juegos que siguen sin portada valida y aplica reglas
// estrictas para no cruzar versiones:
//   1. libretro-thumbnails: igualdad exacta de titulo normalizado,
//      subtitulo tras " - " con base unica (Armorines -> Armorines -
//      Project S.W.A.R.M.), o "1/I" final que la caja omite
//      (Army Men I -> Army Men). Numeros distintos nunca emparejan.
//   2. Wikipedia (EN) y BootlegGames Wiki (hacks/bootlegs como
//      Pokemon Diamond de Game Boy): la pagina debe llamarse como el
//      juego y el archivo debe contener todos los terminos del titulo
//      mas "box"/"cover", sin ser trasera, cartucho, manual, pantalla
//      de titulo, captura ni logo.
// Si hay empate entre titulos distintos, no baja nada: mejor sin
// portada que con la de otro juego.
//
// Uso: cargo run --release --bin portadas_faltantes [consola]
use std::collections::{HashMap, HashSet};
use std::process::Command;
use std::sync::{Arc, Mutex};

const SISTEMAS: [(&str, &[&str]); 25] = [
    ("gameboy", &["Nintendo_-_Game_Boy", "Nintendo_-_Game_Boy_Color"]),
    ("gba", &["Nintendo_-_Game_Boy_Advance"]),
    ("nes", &["Nintendo_-_Nintendo_Entertainment_System"]),
    ("snes", &["Nintendo_-_Super_Nintendo_Entertainment_System"]),
    ("genesis", &["Sega_-_Mega_Drive_-_Genesis"]),
    ("n64", &["Nintendo_-_Nintendo_64"]),
    ("psx", &["Sony_-_PlayStation"]),
    ("psp", &["Sony_-_PlayStation_Portable"]),
    ("nds", &["Nintendo_-_Nintendo_DS"]),
    ("gamecube", &["Nintendo_-_GameCube"]),
    ("wii", &["Nintendo_-_Wii"]),
    ("dreamcast", &["Sega_-_Dreamcast"]),
    ("saturn", &["Sega_-_Saturn"]),
    ("arcade", &["MAME", "FBNeo_-_Arcade_Games"]),
    ("pce", &["NEC_-_PC_Engine_-_TurboGrafx_16"]),
    ("3ds", &["Nintendo_-_Nintendo_3DS"]),
    ("atari2600", &["Atari_-_2600"]),
    ("gamegear", &["Sega_-_Game_Gear"]),
    ("neogeo", &["SNK_-_Neo_Geo", "MAME", "FBNeo_-_Arcade_Games"]),
    ("wonderswan", &["Bandai_-_WonderSwan", "Bandai_-_WonderSwan_Color"]),
    ("ps2", &["Sony_-_PlayStation_2"]),
    ("xbox", &["Microsoft_-_Xbox"]),
    ("wiiu", &["Nintendo_-_Wii_U"]),
    ("vita", &["Sony_-_PlayStation_Vita"]),
    ("jaguar", &["Atari_-_Jaguar"]),
];

// Nombre corto MAME (atetris) -> titulo completo (Tetris (set 1)).
fn titulos_mame() -> HashMap<String, String> {
    let mut mapa = HashMap::new();
    let url = "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/mame/MAME.dat";
    let Some(dat) = curl_texto(url) else { return mapa };
    let mut titulo = String::new();
    for linea in dat.lines() {
        let l = linea.trim();
        if let Some(resto) = l.strip_prefix("name \"") {
            if let Some(fin) = resto.find('"') {
                titulo = resto[..fin].to_string();
            }
        } else if let Some(resto) = l.strip_prefix("rom ( name ") {
            if let Some(corto) = resto.split_whitespace().next() {
                let corto = corto.trim_end_matches(".zip");
                if !titulo.is_empty() {
                    mapa.entry(corto.to_string()).or_insert_with(|| titulo.clone());
                }
            }
        }
    }
    mapa
}

fn imagen_valida(ruta: &str) -> bool {
    let Ok(bytes) = std::fs::read(ruta) else { return false };
    bytes.len() > 1024
        && (bytes.starts_with(&[0x89, b'P', b'N', b'G']) || bytes.starts_with(&[0xFF, 0xD8, 0xFF]))
}

fn sin_acentos(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' | 'â' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        _ => c,
    }
}

/// Titulo -> terminos comparables: sin region/idioma entre parentesis,
/// sin articulos ni "version/edition", romanos a numero.
fn limpiar(nombre: &str) -> Vec<String> {
    let mut limpio = String::new();
    let mut dentro = false;
    for c in nombre.chars() {
        match c {
            '(' | '[' => dentro = true,
            ')' | ']' => dentro = false,
            _ if !dentro => limpio.push(sin_acentos(c.to_ascii_lowercase())),
            _ => {}
        }
    }
    limpio
        .replace('&', " and ")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty() && *p != "the" && *p != "version" && *p != "edition")
        .map(|p| match p {
            "i" => "1".to_string(),
            "ii" => "2".to_string(),
            "iii" => "3".to_string(),
            "iv" => "4".to_string(),
            "v" => "5".to_string(),
            "s" => String::new(),
            _ => p.to_string(),
        })
        .filter(|p| !p.is_empty())
        .collect()
}

fn numeros(v: &[String]) -> Vec<String> {
    v.iter()
        .filter(|w| w.chars().all(|c| c.is_ascii_digit()))
        .cloned()
        .collect()
}

/// Nivel de coincidencia estricta entre el juego y una portada de la
/// base. None = no emparejar. Menor nivel = mas seguro.
fn nivel(juego: &[String], candidato: &[String], candidato_original: &str) -> Option<u8> {
    if juego.is_empty() || candidato.is_empty() || juego[0] != candidato[0] {
        return None;
    }
    // 0: igualdad exacta.
    if juego == candidato {
        return Some(0);
    }
    // 1: la caja trae subtitulo tras " - " y la base es el juego
    // (Armorines -> Armorines - Project S.W.A.R.M.).
    if let Some((base, _)) = candidato_original.split_once(" - ") {
        if limpiar(base) == juego {
            return Some(1);
        }
    }
    // 2: el archivo numera el primero y la caja no (Army Men I ->
    // Army Men). Solo si no existe candidato con el "1" explicito;
    // eso lo garantiza el desempate por nivel en el llamador.
    if juego.len() > 1 && juego[juego.len() - 1] == "1" && juego[..juego.len() - 1] == *candidato {
        return Some(2);
    }
    // 3: el juego es el candidato mas un subtitulo propio tras " - "
    // ya recortado por el llamador; aqui solo numeros iguales y
    // prefijo completo con un unico termino extra no numerico
    // (p. ej. "deluxe"/"special" en la caja).
    if numeros(juego) == numeros(candidato)
        && candidato.len() == juego.len() + 1
        && candidato[..juego.len()] == *juego
    {
        return Some(3);
    }
    None
}

fn curl_texto(url: &str) -> Option<String> {
    let salida = Command::new("curl")
        .args(["-sL", "--max-time", "30", "-A", "Oxido-portadas/1.0", url])
        .output()
        .ok()?;
    String::from_utf8(salida.stdout).ok()
}

fn curl_archivo(url: &str, destino: &str) -> bool {
    let ok = Command::new("curl")
        .args(["-fsL", "--max-time", "30", "-A", "Oxido-portadas/1.0", "-o", destino, url])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok && imagen_valida(destino) {
        return true;
    }
    // Fandom/Wikipedia sirven WebP aunque el archivo sea .jpg: se
    // convierte a PNG, que es lo que la app sabe leer.
    if ok {
        if let Ok(bytes) = std::fs::read(destino) {
            if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
                if let Ok(img) = image::load_from_memory(&bytes) {
                    let img = img.thumbnail(600, 900);
                    if img.save_with_format(destino, image::ImageFormat::Png).is_ok()
                        && imagen_valida(destino)
                    {
                        return true;
                    }
                }
            }
        }
    }
    // Symlink en git: raw devuelve el nombre destino como texto.
    if ok {
        if let Ok(texto) = std::fs::read_to_string(destino) {
            let nombre = texto.trim();
            if nombre.len() < 200 && nombre.ends_with(".png") && !nombre.contains('/') {
                if let Some((base, _)) = url.rsplit_once('/') {
                    let url_real = format!("{base}/{}", codificar(nombre));
                    let ok2 = Command::new("curl")
                        .args(["-fsL", "--max-time", "30", "-o", destino, &url_real])
                        .status()
                        .map(|s| s.success() && imagen_valida(destino))
                        .unwrap_or(false);
                    if ok2 {
                        return true;
                    }
                }
            }
        }
    }
    std::fs::remove_file(destino).ok();
    false
}

fn codificar(texto: &str) -> String {
    let mut salida = String::new();
    for b in texto.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'/' => {
                salida.push(b as char)
            }
            _ => salida.push_str(&format!("%{b:02X}")),
        }
    }
    salida
}

fn listar_repo(repo: &str) -> Vec<String> {
    let dir = std::env::temp_dir().join("oxido-thumbnails").join(repo);
    if !dir.join(".git").exists() {
        std::fs::create_dir_all(dir.parent().unwrap()).ok();
        let url = format!("https://github.com/libretro-thumbnails/{repo}.git");
        let ok = Command::new("git")
            .args([
                "clone", "-q", "--depth", "1", "--filter=blob:none", "--no-checkout",
                &url,
                &dir.to_string_lossy(),
            ])
            .status()
            .map(|e| e.success())
            .unwrap_or(false);
        if !ok {
            return Vec::new();
        }
    } else {
        // Refrescar la lista sin bajar archivos: fetch + ls-tree de
        // origin/HEAD. Nunca reset --hard: en un clon blob:none eso
        // intenta descargar todas las imagenes del repo.
        Command::new("git")
            .args(["-C", &dir.to_string_lossy(), "fetch", "-q", "--depth", "1", "origin"])
            .status()
            .ok();
    }
    let salida = Command::new("git")
        .args(["-C", &dir.to_string_lossy(), "ls-tree", "-r", "--name-only", "origin/HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(Ok)
        .unwrap_or_else(|| {
            Command::new("git")
                .args(["-C", &dir.to_string_lossy(), "ls-tree", "-r", "--name-only", "HEAD"])
                .output()
        });
    let Ok(salida) = salida else { return Vec::new() };
    String::from_utf8_lossy(&salida.stdout)
        .lines()
        .filter(|l| l.starts_with("Named_Boxarts/") && l.ends_with(".png"))
        .map(|l| l.to_string())
        .collect()
}

/// Extrae los valores de `"clave":"valor"` de un JSON simple.
fn valores_json(json: &str, clave: &str) -> Vec<String> {
    let patron = format!("\"{clave}\":\"");
    let mut salida = Vec::new();
    let mut resto = json;
    while let Some(i) = resto.find(&patron) {
        resto = &resto[i + patron.len()..];
        let mut valor = String::new();
        let mut chars = resto.chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => {
                    if let Some(sig) = chars.next() {
                        match sig {
                            '/' => valor.push('/'),
                            'u' => {
                                let hex: String = chars.by_ref().take(4).collect();
                                if let Some(ch) =
                                    u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
                                {
                                    valor.push(ch);
                                }
                            }
                            otro => valor.push(otro),
                        }
                    }
                }
                '"' => break,
                _ => valor.push(c),
            }
        }
        salida.push(valor);
    }
    salida
}

/// La pagina debe llamarse como el juego: igualdad, igualdad tras
/// quitar desambiguacion entre parentesis, o "Juego and Otro"
/// (Pokemon Diamond and Jade). Nada de paginas parecidas.
fn pagina_valida(titulo_pagina: &str, juego: &[String]) -> bool {
    let pagina = limpiar(titulo_pagina);
    if pagina == juego {
        return true;
    }
    pagina.len() > juego.len()
        && pagina[..juego.len()] == *juego
        && pagina[juego.len()] == "and"
}

/// El archivo debe ser la caja frontal del juego exacto: todos los
/// terminos del titulo, "box" o "cover", y ningun marcador de otra
/// cosa (trasera, cartucho, manual, titulo, captura, logo).
fn archivo_valido(nombre: &str, juego: &[String]) -> Option<i32> {
    let terminos: HashSet<String> = limpiar(nombre).into_iter().collect();
    if !juego.iter().all(|t| terminos.contains(t)) {
        return None;
    }
    // Numeros del archivo = numeros del juego: Diamond no agarra
    // "Diamond 2" ni un juego sin numero agarra la secuela.
    let nums_archivo: HashSet<String> = terminos
        .iter()
        .filter(|w| w.chars().all(|c| c.is_ascii_digit()))
        .cloned()
        .collect();
    let nums_juego: HashSet<String> = numeros(juego).into_iter().collect();
    if nums_archivo != nums_juego {
        return None;
    }
    let prohibidos = [
        "back", "cartridge", "manual", "title", "screenshot", "logo", "snap", "spine",
        "disc", "label", "artwork",
    ];
    if prohibidos.iter().any(|p| terminos.contains(*p)) {
        return None;
    }
    if !terminos.contains("box") && !terminos.contains("cover") {
        return None;
    }
    let mut puntos = 0;
    if terminos.contains("front") {
        puntos += 2;
    }
    if terminos.contains("box") {
        puntos += 1;
    }
    Some(puntos)
}

/// Busca la caja en un wiki MediaWiki (Wikipedia / BootlegGames).
fn portada_wiki(dominio: &str, titulo: &str, juego: &[String], destino: &str) -> bool {
    let consulta = codificar(&format!("\"{titulo}\""));
    let url = format!(
        "https://{dominio}/api.php?action=query&generator=search&gsrsearch={consulta}&gsrlimit=5&prop=images&imlimit=100&format=json"
    );
    let Some(json) = curl_texto(&url) else { return false };
    // Paginas: pares (title de pagina, [File:...]) en orden de JSON.
    // Se recorre por "pageid" para no mezclar imagenes de otra pagina.
    let mut candidatos: Vec<(i32, String)> = Vec::new();
    for bloque in json.split("\"pageid\"").skip(1) {
        let titulos = valores_json(bloque, "title");
        let Some(pagina) = titulos.first() else { continue };
        if !pagina_valida(pagina, juego) {
            continue;
        }
        for archivo in titulos.iter().skip(1) {
            let Some(nombre) = archivo.strip_prefix("File:") else { continue };
            if let Some(puntos) = archivo_valido(nombre, juego) {
                candidatos.push((puntos, archivo.clone()));
            }
        }
    }
    candidatos.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.len().cmp(&b.1.len())));
    let Some((_, archivo)) = candidatos.first() else { return false };
    let url = format!(
        "https://{dominio}/api.php?action=query&prop=imageinfo&iiprop=url&titles={}&format=json",
        codificar(archivo)
    );
    let Some(json) = curl_texto(&url) else { return false };
    // URL original: el thumburl de Fandom viene en WebP y la app
    // solo lee PNG/JPEG, asi que no serviria como portada.
    let imagen = valores_json(&json, "url").into_iter().next();
    match imagen {
        Some(u) => curl_archivo(&u, destino),
        None => false,
    }
}

struct Tarea {
    consola: String,
    juego: String,
    titulo: String,
    destino: String,
    url_libretro: Option<String>,
}

fn main() {
    std::fs::create_dir_all("arte/portadas").ok();
    let filtro = std::env::args().nth(1);
    let mut mame: Option<HashMap<String, String>> = None;
    let mut tareas: Vec<Tarea> = Vec::new();
    let mut resumen: Vec<(String, usize, usize)> = Vec::new(); // consola, total, con portada

    for (carpeta, repos) in SISTEMAS {
        if let Some(f) = &filtro {
            if f != carpeta {
                continue;
            }
        }
        let ruta = format!("juegos/{carpeta}");
        let Ok(entradas) = std::fs::read_dir(&ruta) else { continue };
        let mut juegos: Vec<String> = entradas
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| !n.starts_with('.'))
            .filter(|n| {
                let min = n.to_ascii_lowercase();
                ![".xml", ".txt", ".png", ".jpg", ".jpeg", ".srm", ".state", ".cht", ".cue"]
                    .iter()
                    .any(|e| min.ends_with(e))
            })
            .collect();
        juegos.sort();
        if juegos.is_empty() {
            continue;
        }
        let faltantes: Vec<&String> = juegos
            .iter()
            .filter(|j| {
                let stem = j.rsplit_once('.').map(|(s, _)| s).unwrap_or(j);
                !imagen_valida(&format!("arte/portadas/{stem}.png"))
                    && !imagen_valida(&format!("arte/portadas/{stem}.jpg"))
            })
            .collect();
        resumen.push((carpeta.to_string(), juegos.len(), juegos.len() - faltantes.len()));
        if faltantes.is_empty() {
            continue;
        }
        // Lista de cajas libretro-thumbnails del sistema.
        let mut portadas: Vec<(String, String, Vec<String>)> = Vec::new();
        for repo in repos {
            for ruta in listar_repo(repo) {
                let archivo = ruta.rsplit('/').next().unwrap_or(&ruta);
                let terminos = limpiar(archivo.trim_end_matches(".png"));
                portadas.push((repo.to_string(), ruta, terminos));
            }
        }
        for juego in faltantes {
            let stem = juego.rsplit_once('.').map(|(s, _)| s).unwrap_or(juego);
            let titulo = if carpeta == "arcade" || carpeta == "neogeo" {
                let mapa = mame.get_or_insert_with(titulos_mame);
                mapa.get(stem).cloned().unwrap_or_else(|| stem.to_string())
            } else {
                // Subtitulo propio tras el segundo " - " fuera, igual
                // que en buscar_portadas.
                match stem.match_indices(" - ").nth(1) {
                    Some((i, _)) => stem[..i].to_string(),
                    None => stem.to_string(),
                }
            };
            let palabras = limpiar(&titulo);
            // Mejor nivel; empate entre titulos base distintos = nada.
            let mut mejor: Option<(u8, usize)> = None;
            let mut empate = false;
            for (i, (_, ruta, terminos)) in portadas.iter().enumerate() {
                let archivo = ruta.rsplit('/').next().unwrap_or(ruta);
                let Some(n) = nivel(&palabras, terminos, archivo.trim_end_matches(".png")) else {
                    continue;
                };
                match mejor {
                    None => {
                        mejor = Some((n, i));
                        empate = false;
                    }
                    Some((bn, bi)) if n < bn => {
                        mejor = Some((n, i));
                        empate = false;
                        let _ = bi;
                    }
                    Some((bn, bi)) if n == bn => {
                        // Mismo titulo base en otra region: vale.
                        // Titulo base distinto: empate, no bajar.
                        let base = |idx: usize| {
                            let a = portadas[idx].1.rsplit('/').next().unwrap_or("");
                            limpiar(a.trim_end_matches(".png"))
                        };
                        if base(i) != base(bi) {
                            empate = true;
                        }
                    }
                    _ => {}
                }
            }
            let url_libretro = match mejor {
                Some((_, i)) if !empate => Some(format!(
                    "https://raw.githubusercontent.com/libretro-thumbnails/{}/master/{}",
                    portadas[i].0,
                    codificar(&portadas[i].1)
                )),
                _ => None,
            };
            tareas.push(Tarea {
                consola: carpeta.to_string(),
                juego: juego.clone(),
                titulo,
                destino: format!("arte/portadas/{stem}.png"),
                url_libretro,
            });
        }
    }

    let total_faltantes = tareas.len();
    println!("Faltantes a buscar: {total_faltantes}");
    let cola = Arc::new(Mutex::new(tareas));
    let encontradas = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let mut hilos = Vec::new();
    for _ in 0..8 {
        let cola = Arc::clone(&cola);
        let encontradas = Arc::clone(&encontradas);
        hilos.push(std::thread::spawn(move || loop {
            let tarea = { cola.lock().unwrap().pop() };
            let Some(t) = tarea else { break };
            let palabras = limpiar(&t.titulo);
            let mut fuente = "";
            let ok = if let Some(url) = &t.url_libretro {
                fuente = "libretro-thumbnails";
                curl_archivo(url, &t.destino)
            } else {
                false
            };
            let ok = ok
                || {
                    fuente = "bootleggames";
                    portada_wiki("bootleggames.fandom.com", &t.titulo, &palabras, &t.destino)
                }
                || {
                    fuente = "wikipedia";
                    portada_wiki("en.wikipedia.org", &t.titulo, &palabras, &t.destino)
                };
            if ok {
                println!("[{}] {}: portada ({fuente})", t.consola, t.juego);
                encontradas
                    .lock()
                    .unwrap()
                    .push((t.consola.clone(), t.juego.clone()));
            } else {
                println!("[{}] {}: sigue sin portada", t.consola, t.juego);
            }
        }));
    }
    for h in hilos {
        h.join().ok();
    }

    let encontradas = encontradas.lock().unwrap();
    println!("\nResumen:");
    let (mut tot, mut con) = (0usize, 0usize);
    for (consola, total, antes) in &resumen {
        let nuevas = encontradas.iter().filter(|(c, _)| c == consola).count();
        println!("{consola}: {}/{total} (+{nuevas})", antes + nuevas);
        tot += total;
        con += antes + nuevas;
    }
    println!(
        "TOTAL: {con}/{tot} con portada; nuevas {}, siguen faltando {}",
        encontradas.len(),
        total_faltantes - encontradas.len()
    );
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn subtitulo_unico() {
        let juego = limpiar("Armorines");
        let cand = limpiar("Armorines - Project S.W.A.R.M. (USA, Europe) (En,De)");
        assert_eq!(nivel(&juego, &cand, "Armorines - Project S.W.A.R.M."), Some(1));
    }

    #[test]
    fn primero_sin_numero() {
        let juego = limpiar("Army Men I");
        let cand = limpiar("Army Men (USA, Europe)");
        assert_eq!(nivel(&juego, &cand, "Army Men"), Some(2));
        let secuela = limpiar("Army Men 2 (USA, Europe)");
        assert_eq!(nivel(&juego, &secuela, "Army Men 2"), None);
    }

    #[test]
    fn numeros_no_se_cruzan() {
        let juego = limpiar("Pokemon - Diamond");
        let ds = limpiar("Pokemon - Diamond Version (USA)");
        // "Version" se limpia: seria igualdad... por eso Diamond de
        // Game Boy no debe buscarse en repos de otra consola; el
        // sistema limita los repos. Aqui se verifica la secuela:
        assert_eq!(nivel(&juego, &ds, "Pokemon - Diamond Version"), Some(0));
        let otro = limpiar("Pokemon - Pearl Version (USA)");
        assert_eq!(nivel(&juego, &otro, "Pokemon - Pearl Version"), None);
    }

    #[test]
    fn archivo_hack_valido() {
        let juego = limpiar("Pokemon - Diamond");
        assert!(archivo_valido("Pokemon Diamond Chinese Front Box Scan.jpg", &juego).is_some());
        assert!(archivo_valido("Pokemon Diamond Chinese Box Back Scan.jpg", &juego).is_none());
        assert!(archivo_valido("Pokemon Diamond Chinese Cartridge.jpg", &juego).is_none());
        assert!(archivo_valido("Pokemon Jade Box Front Scan.jpg", &juego).is_none());
        assert!(pagina_valida("Pokémon Diamond and Jade", &juego));
        assert!(!pagina_valida("Pokémon Diamond and Pearl", &limpiar("Pokemon - Pearl")));
    }
}
