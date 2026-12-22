// Baja los trucos .cht de libretro-database para tus juegos y los
// guarda en trucos/<titulo>.cht, local y offline.
// Uso: cargo run --release --bin trucos
use std::process::Command;
use std::sync::{Arc, Mutex};

const SISTEMAS: [(&str, &[&str]); 8] = [
    ("gameboy", &["Nintendo - Game Boy", "Nintendo - Game Boy Color"]),
    ("gba", &["Nintendo - Game Boy Advance"]),
    ("nes", &["Nintendo - Nintendo Entertainment System"]),
    ("snes", &["Nintendo - Super Nintendo Entertainment System"]),
    ("genesis", &["Sega - Mega Drive - Genesis"]),
    ("n64", &["Nintendo - Nintendo 64"]),
    ("psx", &["Sony - PlayStation"]),
    ("psp", &["Sony - PlayStation Portable"]),
];

fn codificar(texto: &str) -> String {
    let mut salida = String::new();
    for b in texto.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'/' => salida.push(b as char),
            _ => salida.push_str(&format!("%{b:02X}")),
        }
    }
    salida
}

fn limpiar(nombre: &str) -> String {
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
        .map(|p| match p { "i" => "1", "ii" => "2", "iii" => "3", "iv" => "4", "v" => "5", "s" => "", _ => p })
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn curl_texto(url: &str) -> Option<String> {
    let salida = Command::new("curl").args(["-sL", url]).output().ok()?;
    String::from_utf8(salida.stdout).ok()
}

fn main() {
    std::fs::create_dir_all("trucos").ok();
    let filtro = std::env::args().nth(1);
    for (carpeta, sistemas) in SISTEMAS {
        if let Some(f) = &filtro { if *f != carpeta { continue; } }
        let Ok(entradas) = std::fs::read_dir(format!("juegos/{carpeta}")) else { continue };
        let juegos: Vec<String> = entradas.flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| !n.starts_with('.'))
            .map(|n| n.rsplit_once('.').map(|(s, _)| s.to_string()).unwrap_or(n))
            .collect();
        if juegos.is_empty() { continue; }
        // Lista de .cht disponibles por sistema
        let mut disponibles: Vec<(String, String)> = Vec::new(); // (clave, url)
        for sistema in sistemas {
            let url = format!("https://api.github.com/repos/libretro/libretro-database/contents/cht/{}", codificar(sistema));
            let Some(json) = curl_texto(&url) else { continue };
            for parte in json.split("\"name\": \"") {
                if let Some(fin) = parte.find('"') {
                    let archivo = &parte[..fin];
                    if archivo.ends_with(".cht") {
                        let clave = limpiar(archivo.trim_end_matches(".cht"));
                        let url_cht = format!(
                            "https://raw.githubusercontent.com/libretro/libretro-database/master/cht/{}/{}",
                            codificar(sistema), codificar(archivo)
                        );
                        disponibles.push((clave, url_cht));
                    }
                }
            }
        }
        let mut tareas = Vec::new();
        for juego in &juegos {
            let destino = format!("trucos/{juego}.cht");
            if std::path::Path::new(&destino).exists() { continue; }
            let clave = limpiar(juego);
            if let Some((_, url)) = disponibles.iter().find(|(c, _)| *c == clave) {
                tareas.push((juego.clone(), url.clone(), destino));
            }
        }
        println!("{carpeta}: {} con trucos", tareas.len());
        let cola = Arc::new(Mutex::new(tareas));
        let mut hilos = Vec::new();
        for _ in 0..16 {
            let cola = Arc::clone(&cola);
            hilos.push(std::thread::spawn(move || loop {
                let tarea = { cola.lock().unwrap().pop() };
                let Some((juego, url, destino)) = tarea else { break };
                if let Some(texto) = curl_texto(&url) {
                    std::fs::write(&destino, texto).ok();
                    println!("{juego}: trucos bajados");
                }
            }));
        }
        for h in hilos { h.join().ok(); }
    }
    println!("Listo.");
}
