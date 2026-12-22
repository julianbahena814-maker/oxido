// Baja ano, genero y desarrollador de libretro-database (la base de
// RetroArch) y los guarda en datos/<titulo>.txt, local y offline.
// Uso: cargo run --release --bin datos
use std::collections::HashMap;
use std::process::Command;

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
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'/' => {
                salida.push(b as char)
            }
            _ => salida.push_str(&format!("%{b:02X}")),
        }
    }
    salida
}

fn curl_texto(url: &str) -> Option<String> {
    let salida = Command::new("curl").args(["-sL", url]).output().ok()?;
    String::from_utf8(salida.stdout).ok()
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
        .map(|p| match p {
            "i" => "1",
            "ii" => "2",
            "iii" => "3",
            "iv" => "4",
            "v" => "5",
            "s" => "",
            _ => p,
        })
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn bajar_base(categoria: &str, sistema: &str, campo: &str) -> HashMap<String, String> {
    let url = format!(
        "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/{categoria}/{}.dat",
        codificar(sistema)
    );
    let mut mapa = HashMap::new();
    let Some(texto) = curl_texto(&url) else { return mapa };
    let mut nombre = String::new();
    for linea in texto.lines() {
        let linea = linea.trim();
        if let Some(resto) = linea.strip_prefix("comment \"") {
            nombre = limpiar(resto.trim_end_matches('"'));
        } else if linea.starts_with(campo) {
            let valor = if let Some(inicio) = linea.find('"') {
                linea[inicio + 1..].trim_end_matches('"').to_string()
            } else {
                linea[campo.len()..].trim().to_string()
            };
            {
                let valor = valor;
                if !nombre.is_empty() && !valor.is_empty() {
                    mapa.entry(nombre.clone()).or_insert(valor);
                }
            }
        }
    }
    mapa
}

fn main() {
    std::fs::create_dir_all("datos").ok();
    let filtro = std::env::args().nth(1);
    for (carpeta, sistemas) in SISTEMAS {
        if let Some(f) = &filtro { if *f != carpeta { continue; } }
        let Ok(entradas) = std::fs::read_dir(format!("juegos/{carpeta}")) else { continue };
        let juegos: Vec<String> = entradas
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| !n.starts_with('.'))
            .map(|n| n.rsplit_once('.').map(|(s, _)| s.to_string()).unwrap_or(n))
            .collect();
        if juegos.is_empty() {
            continue;
        }
        let mut anos = HashMap::new();
        let mut generos = HashMap::new();
        let mut desarrolladores = HashMap::new();
        let mut usuarios = HashMap::new();
        for sistema in sistemas {
            anos.extend(bajar_base("releaseyear", sistema, "releaseyear"));
            generos.extend(bajar_base("genre", sistema, "genre"));
            desarrolladores.extend(bajar_base("developer", sistema, "developer"));
            usuarios.extend(bajar_base("maxusers", sistema, "users"));
        }
        let mut encontrados = 0;
        for juego in &juegos {
            let clave = limpiar(juego);
            let ano = anos.get(&clave).cloned().unwrap_or_default();
            let genero = generos.get(&clave).cloned().unwrap_or_default();
            let desarrollador = desarrolladores.get(&clave).cloned().unwrap_or_default();
            let jugadores = usuarios.get(&clave).cloned().unwrap_or_default();
            if ano.is_empty() && genero.is_empty() && desarrollador.is_empty() && jugadores.is_empty() {
                println!("{juego}: sin datos en la base");
                continue;
            }
            let descripcion = [genero, desarrollador]
                .iter()
                .filter(|s| !s.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(" - ");
            std::fs::write(format!("datos/{juego}.txt"), format!("{ano}\n{descripcion}\n{jugadores}")).ok();
            encontrados += 1;
        }
        println!("{carpeta}: {encontrados}/{} con datos", juegos.len());
    }
    println!("Listo.");
}
