// Buscador de portadas en Rust: baja la lista de libretro-thumbnails,
// busca el nombre mas parecido para cada juego y descarga la portada.
// Uso: cargo run --release --bin buscar_portadas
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
    // Arcade/MAME: los archivos son nombres cortos (atetris.zip) y las
    // portadas llevan el titulo completo (Tetris (set 1).png); el titulo
    // se traduce con el DAT de MAME en titulos_mame().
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

// Nombre corto MAME (atetris) -> titulo completo (Tetris (set 1)),
// segun el DAT de libretro-database. Sin esto Arcade nunca encuentra
// portada: "atetris" no se parece a "Tetris".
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
    // PNG o JPEG de verdad; un 404 guardado como .png no cuenta.
    let Ok(bytes) = std::fs::read(ruta) else { return false };
    bytes.starts_with(&[0x89, b'P', b'N', b'G']) || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
}

fn limpiar(nombre: &str) -> Vec<String> {
    // Subtitulo tras el segundo " - " fuera: "Pokemon - Yellow
    // Version - Special Pikachu Edition" es Pokemon Yellow.
    let nombre = match nombre.match_indices(" - ").nth(1) {
        Some((i, _)) => &nombre[..i],
        None => nombre,
    };
    let mut limpio = String::new();
    let mut dentro = false;
    for c in nombre.chars() {
        match c {
            '(' | '[' => dentro = true,
            ')' | ']' => dentro = false,
            _ if !dentro => limpio.push(c.to_ascii_lowercase()),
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

fn parecido(a: &[String], b: &[String]) -> f32 {
    if a.is_empty() || b.is_empty() || a[0] != b[0] {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    let sa: HashSet<&String> = a.iter().collect();
    let sb: HashSet<&String> = b.iter().collect();
    let comunes = sa.intersection(&sb).count() as f32;
    comunes / sa.len().max(sb.len()) as f32
}

fn curl_texto(url: &str) -> Option<String> {
    let salida = Command::new("curl").args(["-sL", "--max-time", "30", url]).output().ok()?;
    String::from_utf8(salida.stdout).ok()
}

fn curl_archivo(url: &str, destino: &str) -> bool {
    let ok = Command::new("curl")
        .args(["-fsL", "--max-time", "20", "-o", destino, url])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok && imagen_valida(destino) {
        return true;
    }
    // libretro-thumbnails guarda algunas portadas como symlink en git:
    // raw.githubusercontent devuelve el nombre del archivo destino
    // como texto (p. ej. "Pokemon - Crystal Version (USA).png").
    // Se sigue ese nombre en la misma carpeta del repo.
    if ok {
        if let Ok(texto) = std::fs::read_to_string(destino) {
            let nombre = texto.trim();
            if nombre.len() < 200 && nombre.ends_with(".png") && !nombre.contains('/') {
                if let Some((base, _)) = url.rsplit_once('/') {
                    let url_real = format!("{base}/{}", codificar(nombre));
                    let ok2 = Command::new("curl")
                        .args(["-fsL", "--max-time", "20", "-o", destino, &url_real])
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
    // Nunca dejar un archivo invalido contando como portada.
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


fn portada_wikipedia(titulo: &str, destino: &str) -> bool {
    // Segunda fuente: Wikipedia en ingles, imagen principal del articulo
    let consulta = codificar(&format!("{titulo} video game"));
    let url = format!(
        "https://en.wikipedia.org/w/api.php?action=query&generator=search&gsrsearch={consulta}&gsrlimit=1&prop=pageimages&piprop=thumbnail&pithumbsize=400&format=json"
    );
    let Some(json) = curl_texto(&url) else { return false };
    let Some(inicio) = json.find("\"source\":\"") else { return false };
    let resto = &json[inicio + 10..];
    let Some(fin) = resto.find('"') else { return false };
    let imagen = resto[..fin].replace("\\/", "/");
    curl_archivo(&imagen, destino)
}


// Lista Named_Boxarts de un repo sin usar api.github.com: esa API
// limita a 60 consultas/hora sin cuenta y al acabarse el script no
// encontraba ninguna portada. Con git (clon sin archivos) no hay limite.
fn listar_repo(repo: &str) -> Vec<String> {
    let dir = std::env::temp_dir()
        .join("oxido-thumbnails")
        .join(repo);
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
    }
    let salida = Command::new("git")
        .args(["-C", &dir.to_string_lossy(), "ls-tree", "-r", "--name-only", "HEAD"])
        .output();
    let Ok(salida) = salida else { return Vec::new() };
    String::from_utf8_lossy(&salida.stdout)
        .lines()
        .filter(|l| l.starts_with("Named_Boxarts/") && l.ends_with(".png"))
        .map(|l| l.to_string())
        .collect()
}

fn main() {
    std::fs::create_dir_all("arte/portadas").ok();
    let mut mame: Option<HashMap<String, String>> = None;
    let filtro = std::env::args().nth(1);
    for (carpeta, repos) in SISTEMAS {
        if let Some(f) = &filtro {
            if f != carpeta {
                continue;
            }
        }
        let ruta = format!("juegos/{carpeta}");
        let Ok(entradas) = std::fs::read_dir(&ruta) else { continue };
        let juegos: Vec<String> = entradas
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| !n.starts_with('.'))
            .filter(|n| {
                let min = n.to_ascii_lowercase();
                ![".xml", ".txt", ".png", ".jpg", ".jpeg", ".srm", ".state", ".cht"]
                    .iter()
                    .any(|e| min.ends_with(e))
            })
            .collect();
        if juegos.is_empty() {
            continue;
        }
        // Varias fuentes: repos del sistema y categorias portada, captura, titulo
        let mut portadas: Vec<(String, String)> = Vec::new(); // (repo, ruta)
        for repo in repos {
            let lista = listar_repo(repo);
            if lista.is_empty() {
                println!("{repo}: no pude consultar portadas");
            }
            for ruta in lista {
                portadas.push((repo.to_string(), ruta));
            }
        }
        let nombres: Vec<Vec<String>> = portadas
            .iter()
            .map(|(_, p)| {
                let archivo = p.rsplit('/').next().unwrap_or(p);
                limpiar(archivo.trim_end_matches(".png"))
            })
            .collect();

        let mut tareas: Vec<(String, String, String)> = Vec::new();
        for juego in &juegos {
            let stem = juego.rsplit_once('.').map(|(s, _)| s).unwrap_or(juego);
            let destino = format!("arte/portadas/{stem}.png");
            if imagen_valida(&destino) {
                continue;
            }
            // Arcade/Neo Geo: traducir nombre corto a titulo completo.
            let titulo;
            let buscado: &str = if carpeta == "arcade" || carpeta == "neogeo" {
                let mapa = mame.get_or_insert_with(titulos_mame);
                titulo = mapa.get(stem).cloned().unwrap_or_else(|| stem.to_string());
                &titulo
            } else {
                stem
            };
            let palabras = limpiar(buscado);
            // Pasada 1 estricta exacta; pasada 2 menos estricta solo si sobra,
            // con candados: numeros iguales y candidato unico sin empate cercano
            let numeros = |v: &[String]| -> Vec<String> {
                v.iter().filter(|w| w.chars().all(|c| c.is_ascii_digit())).cloned().collect()
            };
            let mut mejor: Option<usize> = None;
            let mut puntaje = 0.0f32;
            let mut segundo = 0.0f32;
            // Titulo exacto manda: Tetris (set 1), no otra variante.
            for (i, (_, ruta)) in portadas.iter().enumerate() {
                let archivo = ruta.rsplit('/').next().unwrap_or(ruta);
                if archivo.trim_end_matches(".png") == buscado {
                    mejor = Some(i);
                    puntaje = 2.0;
                    break;
                }
            }
            for (i, pp) in nombres.iter().enumerate() {
                if puntaje >= 2.0 {
                    break;
                }
                if numeros(&palabras) != numeros(pp) {
                    continue;
                }
                let s = parecido(&palabras, pp);
                if s > puntaje {
                    segundo = puntaje;
                    puntaje = s;
                    mejor = Some(i);
                } else if s > segundo {
                    segundo = s;
                }
            }
            // Pasada 3: prefijo unico, el titulo de la base empieza igual
            // que el archivo o al reves, sin otro candidato parecido
            if puntaje < 0.8 {
                let mut candidatos: Vec<usize> = Vec::new();
                for (i, pp) in nombres.iter().enumerate() {
                    if numeros(&palabras) != numeros(pp) {
                        continue;
                    }
                    let corto = palabras.len().min(pp.len());
                    if corto >= 2 && palabras[..corto] == pp[..corto] {
                        candidatos.push(i);
                    }
                }
                if candidatos.len() == 1 {
                    mejor = Some(candidatos[0]);
                    puntaje = 0.85;
                    segundo = 0.0;
                }
            }
            if let Some(i) = mejor {
                if puntaje >= 0.99 || (puntaje >= 0.8 && puntaje - segundo > 0.05) {
                    let url_img = format!(
                        "https://raw.githubusercontent.com/libretro-thumbnails/{}/master/{}",
                        portadas[i].0,
                        codificar(&portadas[i].1)
                    );
                    tareas.push((juego.clone(), url_img, destino));
                    continue;
                }
            }
            tareas.push((buscado.to_string(), String::new(), destino));
        }

        // Descargas en paralelo con hilos
        let cola = Arc::new(Mutex::new(tareas));
        let mut hilos = Vec::new();
        for _ in 0..16 {
            let cola = Arc::clone(&cola);
            hilos.push(std::thread::spawn(move || loop {
                let tarea = { cola.lock().unwrap().pop() };
                let Some((juego, url, destino)) = tarea else { break };
                let ok = if url.is_empty() {
                    let titulo = juego.rsplit_once('.').map(|(s, _)| s).unwrap_or(&juego);
                    portada_wikipedia(titulo, &destino)
                } else {
                    curl_archivo(&url, &destino)
                };
                if ok {
                    println!("{juego}: portada bajada");
                } else {
                    println!("{juego}: error al bajar portada [{url}]");
                }
            }));
        }
        for h in hilos {
            h.join().ok();
        }
    }
    println!("Listo.");
}
