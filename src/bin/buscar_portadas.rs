// Buscador de portadas en Rust: baja la lista de libretro-thumbnails,
// busca el nombre mas parecido para cada juego y descarga la portada.
// Uso: cargo run --release --bin buscar_portadas
use std::collections::HashSet;
use std::process::Command;
use std::sync::{Arc, Mutex};

const SISTEMAS: [(&str, &[&str]); 8] = [
    ("gameboy", &["Nintendo_-_Game_Boy", "Nintendo_-_Game_Boy_Color"]),
    ("gba", &["Nintendo_-_Game_Boy_Advance"]),
    ("nes", &["Nintendo_-_Nintendo_Entertainment_System"]),
    ("snes", &["Nintendo_-_Super_Nintendo_Entertainment_System"]),
    ("genesis", &["Sega_-_Mega_Drive_-_Genesis"]),
    ("n64", &["Nintendo_-_Nintendo_64"]),
    ("psx", &["Sony_-_PlayStation"]),
    ("psp", &["Sony_-_PlayStation_Portable"]),
];

fn limpiar(nombre: &str) -> Vec<String> {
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
    let salida = Command::new("curl").args(["-sL", url]).output().ok()?;
    String::from_utf8(salida.stdout).ok()
}

fn curl_archivo(url: &str, destino: &str) -> bool {
    Command::new("curl")
        .args(["-sL", "-o", destino, url])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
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

fn main() {
    std::fs::create_dir_all("arte/portadas").ok();
    for (carpeta, repos) in SISTEMAS {
        let ruta = format!("juegos/{carpeta}");
        let Ok(entradas) = std::fs::read_dir(&ruta) else { continue };
        let juegos: Vec<String> = entradas
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| !n.starts_with('.'))
            .collect();
        if juegos.is_empty() {
            continue;
        }
        // Varias fuentes: repos del sistema y categorias portada, captura, titulo
        let mut portadas: Vec<(String, String)> = Vec::new(); // (repo, ruta)
        for repo in repos {
            let url = format!(
                "https://api.github.com/repos/libretro-thumbnails/{repo}/git/trees/master?recursive=1"
            );
            let Some(json) = curl_texto(&url) else {
                println!("{repo}: no pude consultar portadas");
                continue;
            };
            for categoria in ["Named_Boxarts/"] {
                for parte in json.split("\"path\": \"") {
                    if let Some(fin) = parte.find('"') {
                        let p = &parte[..fin];
                        if p.starts_with(categoria) && p.ends_with(".png") {
                            portadas.push((repo.to_string(), p.to_string()));
                        }
                    }
                }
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
            if std::path::Path::new(&destino).exists() {
                continue;
            }
            let palabras = limpiar(stem);
            // Pasada 1 estricta exacta; pasada 2 menos estricta solo si sobra,
            // con candados: numeros iguales y candidato unico sin empate cercano
            let numeros = |v: &[String]| -> Vec<String> {
                v.iter().filter(|w| w.chars().all(|c| c.is_ascii_digit())).cloned().collect()
            };
            let mut mejor: Option<usize> = None;
            let mut puntaje = 0.0f32;
            let mut segundo = 0.0f32;
            for (i, pp) in nombres.iter().enumerate() {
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
            tareas.push((juego.clone(), String::new(), destino));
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
                    println!("{juego}: error al bajar portada");
                }
            }));
        }
        for h in hilos {
            h.join().ok();
        }
    }
    println!("Listo.");
}
