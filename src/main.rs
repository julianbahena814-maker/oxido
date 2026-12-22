mod libretro;
mod juego;
mod rutas;

use minifb::{Key, KeyRepeat, Window, WindowOptions};
use std::path::Path;

const ANCHO: usize = 1280;
const ALTO: usize = 720;
const FONDO: u32 = 0xf2e3c6;
const TEXTO: u32 = 0x333a44;
const ACENTO: u32 = 0xc0392b;
const SELECCION: u32 = 0x01cdfe;

// Fuente 5x7 sencilla, cada letra son 7 filas de 5 pixeles
fn glifo(c: char) -> [&'static str; 7] {
    match c.to_ascii_uppercase() {
        'A' => ["01110","10001","10001","11111","10001","10001","10001"],
        'B' => ["11110","10001","10001","11110","10001","10001","11110"],
        'C' => ["01110","10001","10000","10000","10000","10001","01110"],
        'D' => ["11100","10010","10001","10001","10001","10010","11100"],
        'E' => ["11111","10000","10000","11110","10000","10000","11111"],
        'F' => ["11111","10000","10000","11110","10000","10000","10000"],
        'G' => ["01110","10001","10000","10111","10001","10001","01111"],
        'H' => ["10001","10001","10001","11111","10001","10001","10001"],
        'I' => ["01110","00100","00100","00100","00100","00100","01110"],
        'J' => ["00111","00010","00010","00010","00010","10010","01100"],
        'K' => ["10001","10010","10100","11000","10100","10010","10001"],
        'L' => ["10000","10000","10000","10000","10000","10000","11111"],
        'M' => ["10001","11011","10101","10101","10001","10001","10001"],
        'N' => ["10001","11001","10101","10011","10001","10001","10001"],
        'O' => ["01110","10001","10001","10001","10001","10001","01110"],
        'P' => ["11110","10001","10001","11110","10000","10000","10000"],
        'Q' => ["01110","10001","10001","10001","10101","10010","01101"],
        'R' => ["11110","10001","10001","11110","10100","10010","10001"],
        'S' => ["01111","10000","10000","01110","00001","00001","11110"],
        'T' => ["11111","00100","00100","00100","00100","00100","00100"],
        'U' => ["10001","10001","10001","10001","10001","10001","01110"],
        'V' => ["10001","10001","10001","10001","10001","01010","00100"],
        'W' => ["10001","10001","10001","10101","10101","11011","10001"],
        'X' => ["10001","01010","00100","00100","00100","01010","10001"],
        'Y' => ["10001","10001","01010","00100","00100","00100","00100"],
        'Z' => ["11111","00001","00010","00100","01000","10000","11111"],
        '0' => ["01110","10001","10011","10101","11001","10001","01110"],
        '1' => ["00100","01100","00100","00100","00100","00100","01110"],
        '2' => ["01110","10001","00001","00010","00100","01000","11111"],
        '3' => ["11111","00010","00100","00010","00001","10001","01110"],
        '4' => ["00010","00110","01010","10010","11111","00010","00010"],
        '5' => ["11111","10000","11110","00001","00001","10001","01110"],
        '6' => ["00110","01000","10000","11110","10001","10001","01110"],
        '7' => ["11111","00001","00010","00100","01000","01000","01000"],
        '8' => ["01110","10001","10001","01110","10001","10001","01110"],
        '9' => ["01110","10001","10001","01111","00001","00010","01100"],
        '-' => ["00000","00000","00000","01110","00000","00000","00000"],
        '.' => ["00000","00000","00000","00000","00000","01100","01100"],
        '/' => ["00001","00001","00010","00100","01000","10000","10000"],
        '>' => ["10000","01000","00100","00010","00100","01000","10000"],
        _ => ["00000","00000","00000","00000","00000","00000","00000"],
    }
}

fn dibujar_texto(buffer: &mut [u32], x0: usize, y0: usize, escala: usize, color: u32, texto: &str) {
    let mut cx = x0;
    for c in texto.chars() {
        let g = glifo(c);
        for (fila, linea) in g.iter().enumerate() {
            for (col, pixel) in linea.chars().enumerate() {
                if pixel == '1' {
                    for dy in 0..escala {
                        for dx in 0..escala {
                            let x = cx + col * escala + dx;
                            let y = y0 + fila * escala + dy;
                            if x < ANCHO && y < ALTO {
                                buffer[y * ANCHO + x] = color;
                            }
                        }
                    }
                }
            }
        }
        cx += 6 * escala;
    }
}

fn rectangulo(buffer: &mut [u32], x0: usize, y0: usize, w: usize, h: usize, color: u32) {
    for y in y0..(y0 + h).min(ALTO) {
        for x in x0..(x0 + w).min(ANCHO) {
            buffer[y * ANCHO + x] = color;
        }
    }
}

// Extension de los nucleos segun el sistema operativo.
#[cfg(target_os = "windows")]
const EXTENSION_NUCLEO: &str = "dll";
#[cfg(target_os = "macos")]
const EXTENSION_NUCLEO: &str = "dylib";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const EXTENSION_NUCLEO: &str = "so";

struct NucleoOpcion {
    base: &'static str,   // nombre de archivo sin extension
    nombre: &'static str, // nombre visible del nucleo
}

struct Consola {
    nombre: String,
    carpeta: &'static str,
    nucleos: Vec<NucleoOpcion>, // en orden: preferido primero, luego respaldo
    version: String,
    arte: Option<Imagen>,
}

fn cargar_consolas() -> Vec<Consola> {
    // Lista fija: cargar los nucleos solo para leer su nombre dejaba
    // estado interno y luego el juego se caia al cargar de nuevo.
    // Cada consola trae su cadena de respaldo por si el preferido no carga.
    let conocidas: [(&str, &[(&str, &str)]); 8] = [
        ("juegos/gameboy", &[("boytacean_libretro", "Boytacean"), ("gambatte_libretro", "Gambatte")]),
        ("juegos/gba", &[("mgba_libretro", "mGBA")]),
        ("juegos/nes", &[("rustynes_libretro", "RustyNES"), ("mesen_libretro", "Mesen")]),
        ("juegos/snes", &[("bsnes_libretro", "bsnes")]),
        ("juegos/genesis", &[("genesis_plus_gx_libretro", "Genesis Plus GX")]),
        ("juegos/n64", &[("mupen64plus_next_libretro", "Mupen64Plus-Next")]),
        ("juegos/psx", &[("mednafen_psx_libretro", "Beetle PSX")]),
        ("juegos/psp", &[("ppsspp_libretro", "PPSSPP")]),
    ];
    let mut lista = Vec::new();
    for (carpeta, nucleos) in conocidas {
        let opciones: Vec<NucleoOpcion> = nucleos
            .iter()
            .filter(|(base, _)| {
                rutas::en_base(&format!("cores/{base}.{EXTENSION_NUCLEO}")).exists()
            })
            .map(|(base, nombre)| NucleoOpcion { base, nombre })
            .collect();
        if let Some(primero) = opciones.first() {
            lista.push(Consola {
                arte: arte_para(primero.nombre),
                nombre: primero.nombre.to_string(),
                carpeta,
                nucleos: opciones,
                version: String::new(),
            });
        }
    }
    lista
}


fn ventana_vintage(buffer: &mut [u32], x: i32, y: i32, w: i32, h: i32, titulo: &str, activa: bool) {
    let borde = if activa { 0x2b2118 } else { 0x8a7a66 };
    let cuerpo = if activa { 0xfff6e0 } else { 0xf7ead0 };
    let barra = if activa { 0xf2a007 } else { 0xd97b4f };
    rectangulo_i(buffer, x, y, w, h, borde);
    rectangulo_i(buffer, x + 3, y + 3, w - 6, h - 6, cuerpo);
    rectangulo_i(buffer, x + 3, y + 3, w - 6, 26, barra);
    dibujar_texto_i(buffer, x + 10, y + 8, 2, 0x1a1033, titulo);
    // boton X vintage
    rectangulo_i(buffer, x + w - 28, y + 6, 20, 20, 0xe85d26);
    dibujar_texto_i(buffer, x + w - 22, y + 9, 2, 0xffffff, "X");
}

fn rectangulo_i(buffer: &mut [u32], x0: i32, y0: i32, w: i32, h: i32, color: u32) {
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            if x >= 0 && y >= 0 && (x as usize) < ANCHO && (y as usize) < ALTO {
                buffer[y as usize * ANCHO + x as usize] = color;
            }
        }
    }
}

fn dibujar_texto_i(buffer: &mut [u32], x: i32, y: i32, escala: usize, color: u32, texto: &str) {
    if x >= 0 && y >= 0 {
        dibujar_texto(buffer, x as usize, y as usize, escala, color, texto);
    }
}

// Consola retro en pixel art segun el nombre del nucleo
fn dibujar_consola(buffer: &mut [u32], cx: i32, cy: i32, nombre: &str, activa: bool) {
    let escala = if activa { 11 } else { 9 };
    let cuerpo = 0xd8d8d8;
    let oscuro = 0x333344;
    let pantalla = if activa { 0x9bbc0f } else { 0x8aa06a };
    let boton = 0xb03060;
    let n = nombre.to_lowercase();
    if n.contains("boytacean") || n.contains("gambatte") || n.contains("mgba") {
        // Game Boy vertical
        rectangulo_i(buffer, cx - 12*escala/2, cy - 20*escala/2, 12*escala, 20*escala, cuerpo);
        rectangulo_i(buffer, cx - 9*escala/2, cy - 17*escala/2, 9*escala, 8*escala, pantalla);
        rectangulo_i(buffer, cx - 8*escala/2, cy + 2*escala, 3*escala, escala, oscuro);
        rectangulo_i(buffer, cx - 7*escala/2, cy + escala, escala, 3*escala, oscuro);
        rectangulo_i(buffer, cx + 2*escala, cy + 2*escala, 2*escala, 2*escala, boton);
        rectangulo_i(buffer, cx + 5*escala, cy + escala, 2*escala, 2*escala, boton);
    } else if n.contains("ppsspp") {
        // PSP horizontal
        rectangulo_i(buffer, cx - 20*escala/2, cy - 9*escala/2, 20*escala, 9*escala, oscuro);
        rectangulo_i(buffer, cx - 13*escala/2, cy - 7*escala/2, 13*escala, 7*escala, 0x01cdfe);
        rectangulo_i(buffer, cx + 8*escala, cy - escala, 2*escala, 2*escala, boton);
        rectangulo_i(buffer, cx - 9*escala, cy - escala, 2*escala, 2*escala, cuerpo);
    } else {
        // Consola de sobremesa con cartucho
        rectangulo_i(buffer, cx - 16*escala/2, cy, 16*escala, 6*escala, cuerpo);
        rectangulo_i(buffer, cx - 8*escala/2, cy - 8*escala, 8*escala, 8*escala, oscuro);
        rectangulo_i(buffer, cx - 6*escala/2, cy - 7*escala, 6*escala, 4*escala, 0xff71ce);
        rectangulo_i(buffer, cx - 6*escala, cy + 2*escala, 2*escala, 2*escala, boton);
        rectangulo_i(buffer, cx + 4*escala, cy + 2*escala, 2*escala, 2*escala, 0x05ffa1);
    }
}

fn scanlines(buffer: &mut [u32]) {
    for y in (0..ALTO).step_by(3) {
        for x in 0..ANCHO {
            let p = buffer[y * ANCHO + x];
            let r = ((p >> 16) & 0xff) * 3 / 4;
            let g = ((p >> 8) & 0xff) * 3 / 4;
            let b = (p & 0xff) * 3 / 4;
            buffer[y * ANCHO + x] = (r << 16) | (g << 8) | b;
        }
    }
}


struct Imagen { ancho: u32, alto: u32, pixeles: Vec<u8> }

fn cargar_imagen(ruta: &Path) -> Option<Imagen> {
    let img = image::open(ruta).ok()?.to_rgba8();
    let (ancho, alto) = img.dimensions();
    Some(Imagen { ancho, alto, pixeles: img.into_raw() })
}

fn arte_para(nombre: &str) -> Option<Imagen> {
    let n = nombre.to_lowercase();
    let archivo = if n.contains("boytacean") || n.contains("gambatte") { "arte/gameboy.png" }
        else if n.contains("mgba") { "arte/gba.png" }
        else if n.contains("rustynes") || n.contains("mesen") { "arte/nes.png" }
        else if n.contains("bsnes") { "arte/snes.png" }
        else if n.contains("genesis") { "arte/genesis.png" }
        else if n.contains("mupen") { "arte/n64.png" }
        else if n.contains("ppsspp") { "arte/psp.png" }
        else if n.contains("psx") { "arte/psx.png" }
        else { return None };
    cargar_imagen(&rutas::en_base(archivo))
}

fn dibujar_imagen(buffer: &mut [u32], img: &Imagen, cx: i32, cy: i32, tamano: i32) {
    let x0 = cx - tamano / 2;
    let y0 = cy - tamano / 2;
    for dy in 0..tamano {
        for dx in 0..tamano {
            let sx = (dx as u32 * img.ancho / tamano as u32) as usize;
            let sy = (dy as u32 * img.alto / tamano as u32) as usize;
            let i = (sy * img.ancho as usize + sx) * 4;
            let (r, g, b, a) = (img.pixeles[i] as u32, img.pixeles[i+1] as u32, img.pixeles[i+2] as u32, img.pixeles[i+3] as u32);
            if a < 16 { continue; }
            let x = x0 + dx; let y = y0 + dy;
            if x < 0 || y < 0 || x as usize >= ANCHO || y as usize >= ALTO { continue; }
            let fondo = buffer[y as usize * ANCHO + x as usize];
            let mezclar = |frente: u32, atras: u32| (frente * a + atras * (255 - a)) / 255;
            let rr = mezclar(r, (fondo >> 16) & 0xff);
            let gg = mezclar(g, (fondo >> 8) & 0xff);
            let bb = mezclar(b, fondo & 0xff);
            buffer[y as usize * ANCHO + x as usize] = (rr << 16) | (gg << 8) | bb;
        }
    }
}


fn listar_juegos(carpeta: &str) -> Vec<String> {
    let mut juegos = Vec::new();
    if let Ok(entradas) = std::fs::read_dir(rutas::en_base(carpeta)) {
        for e in entradas.flatten() {
            let ruta = e.path();
            if ruta.is_file() {
                if let Some(nombre_archivo) = ruta.file_name().and_then(|n| n.to_str()) {
                    if !nombre_archivo.starts_with('.') {
                        juegos.push(nombre_archivo.to_string());
                    }
                }
            }
        }
    }
    juegos.sort();
    juegos
}

// Corazon y estrella pixel art decorativos
fn corazon(buffer: &mut [u32], x: i32, y: i32, escala: i32) {
    let filas = ["01100110","11111111","11111111","11111111","01111110","00111100","00011000"];
    for (f, linea) in filas.iter().enumerate() {
        for (c, pixel) in linea.chars().enumerate() {
            if pixel == '1' {
                rectangulo_i(buffer, x + c as i32 * escala, y + f as i32 * escala, escala, escala, 0xe8384f);
            }
        }
    }
}

fn estrella(buffer: &mut [u32], x: i32, y: i32, escala: i32) {
    let filas = ["00011000","00011000","11111111","01111110","00111100","01100110","11000011"];
    for (f, linea) in filas.iter().enumerate() {
        for (c, pixel) in linea.chars().enumerate() {
            if pixel == '1' {
                rectangulo_i(buffer, x + c as i32 * escala, y + f as i32 * escala, escala, escala, 0xf2c007);
            }
        }
    }
}

fn carpeta_icono(buffer: &mut [u32], x: i32, y: i32) {
    rectangulo_i(buffer, x, y + 8, 64, 44, 0xf2c14e);
    rectangulo_i(buffer, x, y, 28, 12, 0xf2c14e);
    rectangulo_i(buffer, x, y + 8, 64, 4, 0x2b2118);
}


fn filtrar_juegos(todos: &[String], busqueda: &str) -> Vec<String> {
    if busqueda.is_empty() {
        return todos.to_vec();
    }
    let b = busqueda.to_lowercase();
    todos.iter().filter(|j| j.to_lowercase().contains(&b)).cloned().collect()
}

fn portada_para(carpeta: &str, juego: &str) -> Option<Imagen> {
    let stem = juego.rsplit_once('.').map(|(s, _)| s).unwrap_or(juego);
    for ruta in [
        format!("arte/portadas/{stem}.png"),
        format!("arte/portadas/{stem}.jpg"),
        format!("portadas/{stem}.png"),
        format!("portadas/{stem}.jpg"),
        format!("{carpeta}/portadas/{stem}.png"),
        format!("{carpeta}/portadas/{stem}.jpg"),
        format!("{carpeta}/{stem}.png"),
        format!("{carpeta}/{stem}.jpg"),
        format!("arte/{stem}.png"),
        format!("arte/{stem}.jpg"),
    ] {
        if let Some(img) = cargar_imagen(&rutas::en_base(&ruta)) {
            return Some(img);
        }
    }
    None
}


const FAMOSOS: &[&str] = &[
    "pokemon", "mario", "zelda", "tetris", "kirby", "donkey kong", "metroid",
    "mega man", "castlevania", "final fantasy", "dragon quest", "sonic",
    "street fighter", "mortal kombat", "contra", "bomberman", "pac-man",
    "pac man", "galaga", "space invaders", "asteroids", "frogger", "dig dug",
    "qbert", "bubble bobble", "adventure island", "ducktales", "chip",
    "tiny toon", "looney", "batman", "spider", "x-men", "tortugas", "turtles",
    "simpsons", "futbol", "soccer", "fifa", "nba", "wrestling", "boxeo",
    "boxing", "carreras", "racing", "formula", "rally", "moto", "tenis",
    "tennis", "golf", "baseball", "beisbol", "pinball", "ajedrez", "chess",
    "solitario", "casino", "ruleta", "monopoly", "risk", "clue",
];

fn ordenar_juegos(juegos: &mut Vec<String>, modo: u8) {
    match modo {
        0 => juegos.sort(),
        1 => {
            // Barajar con semilla del reloj, sin crates extra
            let mut semilla = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(12345);
            for i in (1..juegos.len()).rev() {
                semilla = semilla.wrapping_mul(6364136223846793005).wrapping_add(1);
                let j = (semilla >> 33) as usize % (i + 1);
                juegos.swap(i, j);
            }
        }
        2 => {
            let rango = |nombre: &String| {
                let n = nombre.to_lowercase();
                FAMOSOS.iter().position(|f| n.contains(f)).unwrap_or(usize::MAX)
            };
            juegos.sort_by(|a, b| rango(a).cmp(&rango(b)).then_with(|| a.cmp(b)));
        }
        _ => {
            // Multijugador primero, segun datos/<titulo>.txt linea 3
            let jugadores = |nombre: &String| -> u32 {
                let stem = nombre.rsplit_once('.').map(|(s, _)| s).unwrap_or(nombre);
                std::fs::read_to_string(rutas::en_base(&format!("datos/{stem}.txt")))
                    .ok()
                    .and_then(|d| d.lines().nth(2).and_then(|l| l.trim().parse().ok()))
                    .unwrap_or(1)
            };
            juegos.sort_by(|a, b| jugadores(b).cmp(&jugadores(a)).then_with(|| a.cmp(b)));
        }
    }
}


fn traducir_genero(texto: &str) -> String {
    let mut salida = texto.to_string();
    for (en, es) in [
        ("ROLE-PLAYING", "ROL"),
        ("PLATFORM", "PLATAFORMAS"),
        ("ACTION", "ACCION"),
        ("ADVENTURE", "AVENTURA"),
        ("SPORTS", "DEPORTES"),
        ("RACING", "CARRERAS"),
        ("DRIVING", "CONDUCCION"),
        ("FIGHTING", "PELEAS"),
        ("SHOOTER", "DISPAROS"),
        ("PUZZLE", "ROMPECABEZAS"),
        ("MUSIC / DANCING", "MUSICA / BAILE"),
        ("MUSIC", "MUSICA"),
        ("DANCING", "BAILE"),
        ("STRATEGY", "ESTRATEGIA"),
        ("SIMULATION", "SIMULACION"),
        ("BOARD GAME", "JUEGO DE MESA"),
        ("CARD GAME", "CARTAS"),
        ("CASINO", "CASINO"),
        ("EDUCATIONAL", "EDUCATIVO"),
        ("CHILDREN", "INFANTIL"),
        ("HUNTING", "CAZA"),
        ("FISHING", "PESCA"),
        ("WRESTLING", "LUCHA LIBRE"),
        ("BOXING", "BOXEO"),
        ("SOCCER", "FUTBOL"),
        ("BASEBALL", "BEISBOL"),
        ("BASKETBALL", "BASQUETBOL"),
        ("TENNIS", "TENIS"),
        ("GOLF", "GOLF"),
        ("PINBALL", "PINBALL"),
        ("MAZE", "LABERINTO"),
        ("HORROR", "TERROR"),
        ("SURVIVAL", "SUPERVIVENCIA"),
    ] {
        salida = salida.replace(en, es);
    }
    salida
}

// --- Pantalla adaptable: la ventana se ajusta a cualquier monitor ---
#[derive(Clone)]
struct Monitor {
    x: i32,
    y: i32,
    ancho: usize,
    alto: usize,
}

fn monitor_principal() -> Option<Monitor> {
    let monitores = display_info::DisplayInfo::all().ok()?;
    let m = monitores
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitores.first())?;
    // Con escala HiDPI el tamano puede venir en pixeles fisicos; dividir
    // entre la escala evita que la ventana se salga del area util.
    let escala = if m.scale_factor > 1.0 { m.scale_factor } else { 1.0 };
    Some(Monitor {
        x: m.x,
        y: m.y,
        ancho: (m.width as f32 / escala) as usize,
        alto: (m.height as f32 / escala) as usize,
    })
}

// Ventana 16:9 que quepa al 90% del monitor, con tope de 1600x900:
// en pantallas grandes no se ve mini y el buffer 1280x720 no se estira
// de mas. En una laptop chica (1366x768) abre a 1229x691 y no se sale.
fn tamano_para_monitor(monitor: &Monitor) -> (usize, usize) {
    let ancho_max = (monitor.ancho as f32 * 0.9) as usize;
    let alto_max = (monitor.alto as f32 * 0.9) as usize;
    let ancho = ancho_max.min(alto_max * 16 / 9).min(1600).max(320);
    (ancho, ancho * 9 / 16)
}

// La ventana normal nunca abre mas grande que el 90% del monitor (con
// el tope de tamano_para_monitor), venga el tamano de config.txt o de
// donde sea: en Sway una ventana del tamano del monitor se recorta. Si
// el tamano guardado se pasa, se escala hacia abajo manteniendo 16:9.
fn limitar_tamano_ventana(ancho: usize, alto: usize, monitor: &Monitor) -> (usize, usize) {
    let (max_ancho, max_alto) = tamano_para_monitor(monitor);
    if ancho <= max_ancho && alto <= max_alto {
        return (ancho, alto);
    }
    let escala = (max_ancho as f32 / ancho as f32).min(max_alto as f32 / alto as f32);
    let ancho = ((ancho as f32 * escala) as usize).max(320);
    (ancho, ancho * 9 / 16)
}

// Un tamano casi igual al monitor no es una preferencia del usuario: es
// la pantalla completa o el gestor de ventanas (Sway) acomodando la
// ventana a todo el workspace. Guardarlo envenena config.txt y la
// proxima apertura sale recortada, asi que no se guarda ni se adopta
// como tamano a restaurar al salir de pantalla completa.
fn es_tamano_guardable(ancho: usize, alto: usize, monitor: &Monitor) -> bool {
    (ancho as f32) < monitor.ancho as f32 * 0.95
        && (alto as f32) < monitor.alto as f32 * 0.95
}

// El tamano de ventana se recuerda entre sesiones en la carpeta de datos.
fn leer_config_ventana() -> Option<(usize, usize)> {
    let texto = std::fs::read_to_string(rutas::en_datos("config.txt")).ok()?;
    let mut ancho = None;
    let mut alto = None;
    for linea in texto.lines() {
        if let Some((clave, valor)) = linea.split_once('=') {
            match clave.trim() {
                "ancho" => ancho = valor.trim().parse().ok(),
                "alto" => alto = valor.trim().parse().ok(),
                _ => {}
            }
        }
    }
    match (ancho, alto) {
        (Some(a), Some(h)) if a >= 320 && h >= 180 => Some((a, h)),
        _ => None,
    }
}

fn guardar_config_ventana(ancho: usize, alto: usize) {
    let _ = std::fs::write(
        rutas::en_datos("config.txt"),
        format!("ancho={ancho}\nalto={alto}\n"),
    );
}

// minifb no tiene pantalla completa nativa: es una ventana sin bordes
// del tamano del monitor; el buffer 1280x720 se escala solo.
fn crear_ventana(ancho: usize, alto: usize, pantalla_completa: bool) -> Window {
    let mut opciones = WindowOptions::default();
    opciones.resize = !pantalla_completa;
    opciones.borderless = pantalla_completa;
    opciones.scale_mode = minifb::ScaleMode::AspectRatioStretch;
    let mut ventana =
        Window::new("Mi Emulador", ancho, alto, opciones).expect("No se pudo abrir la ventana");
    ventana.set_target_fps(60);
    ventana
}

fn centrar_ventana(ventana: &mut Window, monitor: &Monitor, ancho: usize, alto: usize) {
    ventana.set_position(
        monitor.x as isize + (monitor.ancho as isize - ancho as isize) / 2,
        monitor.y as isize + (monitor.alto as isize - alto as isize) / 2,
    );
}

fn main() {
    // Modo prueba sin ventana: mi-emulador --probar <nucleo> <juego>
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 4 && args[1] == "--probar" {
        match juego::Juego::cargar(&args[2], &args[3]) {
            Ok(j) => {
                for _ in 0..120 { j.correr_frame(); }
                let frame = juego::FRAME.lock().unwrap();
                match &*frame {
                    Some(f) => println!("OK frame {}x{}", f.ancho, f.alto),
                    None => println!("SIN FRAME"),
                }
            }
            Err(e) => println!("ERROR {e}"),
        }
        return;
    }
    let consolas = cargar_consolas();
    if consolas.is_empty() {
        println!(
            "No se encontraron nucleos .{EXTENSION_NUCLEO} en {}",
            rutas::en_base("cores").display()
        );
        println!("Pon los nucleos de tu sistema en esa carpeta y vuelve a abrir.");
    }
    println!("Nucleos cargados: {}", consolas.len());
    for c in &consolas {
        println!("  {} v{}", c.nombre, c.version);
    }

    println!("Carpeta base: {}", rutas::base().display());
    println!("Carpeta de datos: {}", rutas::datos().display());
    // Si no se detecta el monitor, se asume 1920x1080 solo para F11 y la
    // ventana abre en 1280x720 como antes, para no salirse en laptops chicas.
    let monitor_detectado = monitor_principal();
    let monitor = monitor_detectado.clone().unwrap_or(Monitor {
        x: 0,
        y: 0,
        ancho: 1920,
        alto: 1080,
    });
    let (mut ventana_ancho, mut ventana_alto) = match leer_config_ventana() {
        Some((a, h)) => limitar_tamano_ventana(a, h, &monitor),
        _ if monitor_detectado.is_some() => tamano_para_monitor(&monitor),
        _ => (ANCHO, ALTO),
    };
    println!(
        "Monitor: {}x{} - ventana: {}x{} (F11 pantalla completa)",
        monitor.ancho, monitor.alto, ventana_ancho, ventana_alto
    );
    let mut buffer = vec![FONDO; ANCHO * ALTO];
    let mut ventana = crear_ventana(ventana_ancho, ventana_alto, false);
    centrar_ventana(&mut ventana, &monitor, ventana_ancho, ventana_alto);
    let mut pantalla_completa = false;
    let mut tamano_estable = (ventana_ancho, ventana_alto);
    let mut frames_estable: u32 = 0;

    let mut seleccion: usize = 0;
    let mut desplazamiento: f32 = 0.0;
    let mut en_juegos = false;
    let mut juegos: Vec<String> = Vec::new();
    let mut juego_sel: usize = 0;
    let mut jugando: Option<juego::Juego> = None;
    let mut velocidad: u32 = 1;
    let mut juego_actual_nombre = String::new();
    let mut trucos_activos = false;
    let mut enter_listo = true;
    let mut juegos_todos: Vec<String> = Vec::new();
    let mut busqueda = String::new();
    let mut portada_cache: Option<(String, Imagen)> = None;
    let mut modo_orden: u8 = 0; // 0 alfabetico, 1 al azar, 2 famosos
    let mut ingles = false;
    while ventana.is_open() && (en_juegos || !ventana.is_key_down(Key::Escape)) {
        // F11 alterna pantalla completa recreando la ventana
        if ventana.is_key_pressed(Key::F11, KeyRepeat::No) {
            if pantalla_completa {
                ventana = crear_ventana(ventana_ancho, ventana_alto, false);
                centrar_ventana(&mut ventana, &monitor, ventana_ancho, ventana_alto);
                pantalla_completa = false;
            } else {
                let (a, h) = ventana.get_size();
                if es_tamano_guardable(a, h, &monitor) {
                    ventana_ancho = a;
                    ventana_alto = h;
                    guardar_config_ventana(a, h);
                }
                ventana = crear_ventana(monitor.ancho, monitor.alto, true);
                ventana.set_position(monitor.x as isize, monitor.y as isize);
                pantalla_completa = true;
            }
        }
        // Recordar el tamano cuando deja de cambiar (~1 segundo estable)
        if !pantalla_completa {
            let tamano = ventana.get_size();
            if tamano == tamano_estable {
                frames_estable += 1;
                if frames_estable == 60
                    && tamano != (ventana_ancho, ventana_alto)
                    && es_tamano_guardable(tamano.0, tamano.1, &monitor)
                {
                    ventana_ancho = tamano.0;
                    ventana_alto = tamano.1;
                    guardar_config_ventana(tamano.0, tamano.1);
                }
            } else {
                tamano_estable = tamano;
                frames_estable = 0;
            }
        }
        if ventana.is_key_pressed(Key::F2, KeyRepeat::No) || ventana.is_key_pressed(Key::Key0, KeyRepeat::No) {
            ingles = !ingles;
        }
        if !en_juegos && jugando.is_none() && ventana.is_key_pressed(Key::Right, KeyRepeat::Yes) && seleccion + 1 < consolas.len() {
            seleccion += 1;
        }
        if !en_juegos && jugando.is_none() && ventana.is_key_pressed(Key::Left, KeyRepeat::Yes) && seleccion > 0 {
            seleccion -= 1;
        }
        if !ventana.is_key_down(Key::Enter) {
            enter_listo = true;
        }
        if enter_listo && !en_juegos && ventana.is_key_pressed(Key::Enter, KeyRepeat::No) {
            enter_listo = false;
            if let Some(c) = consolas.get(seleccion) {
                juegos_todos = listar_juegos(c.carpeta);
                ordenar_juegos(&mut juegos_todos, modo_orden);
                busqueda.clear();
                juegos = juegos_todos.clone();
                juego_sel = 0;
                en_juegos = true;
                println!("Abriendo juegos de {}: {}", c.nombre, juegos.len());
            }
        }
        if en_juegos {
            if ventana.is_key_pressed(Key::Down, KeyRepeat::Yes) && juego_sel + 1 < juegos.len() {
                juego_sel += 1;
            }
            if ventana.is_key_pressed(Key::Up, KeyRepeat::Yes) && juego_sel > 0 {
                juego_sel -= 1;
            }
            if jugando.is_none() {
                let teclas = [
                    (Key::A, 'a'), (Key::B, 'b'), (Key::C, 'c'), (Key::D, 'd'), (Key::E, 'e'),
                    (Key::F, 'f'), (Key::G, 'g'), (Key::H, 'h'), (Key::I, 'i'), (Key::J, 'j'),
                    (Key::K, 'k'), (Key::L, 'l'), (Key::M, 'm'), (Key::N, 'n'), (Key::O, 'o'),
                    (Key::P, 'p'), (Key::Q, 'q'), (Key::R, 'r'), (Key::S, 's'), (Key::T, 't'),
                    (Key::U, 'u'), (Key::V, 'v'), (Key::W, 'w'), (Key::X, 'x'), (Key::Y, 'y'),
                    (Key::Z, 'z'), (Key::Space, ' '),
                    (Key::Key0, '0'), (Key::Key1, '1'), (Key::Key2, '2'), (Key::Key3, '3'),
                    (Key::Key4, '4'), (Key::Key5, '5'), (Key::Key6, '6'), (Key::Key7, '7'),
                    (Key::Key8, '8'), (Key::Key9, '9'),
                ];
                for (tecla, letra) in teclas {
                    if ventana.is_key_pressed(tecla, KeyRepeat::No) {
                        busqueda.push(letra);
                        juegos = filtrar_juegos(&juegos_todos, &busqueda);
                        juego_sel = 0;
                    }
                }
            }
            if jugando.is_none() && ventana.is_key_pressed(Key::Tab, KeyRepeat::No) {
                modo_orden = (modo_orden + 1) % 4;
                ordenar_juegos(&mut juegos_todos, modo_orden);
                juegos = filtrar_juegos(&juegos_todos, &busqueda);
                juego_sel = 0;
            }
            if ventana.is_key_pressed(Key::Backspace, KeyRepeat::No) {
                if busqueda.is_empty() {
                    en_juegos = false;
                } else {
                    busqueda.pop();
                    juegos = filtrar_juegos(&juegos_todos, &busqueda);
                    juego_sel = 0;
                }
            }
            // Izquierda/derecha cambia de consola sin salir del selector
            if jugando.is_none() && ventana.is_key_pressed(Key::Right, KeyRepeat::Yes) && seleccion + 1 < consolas.len() {
                seleccion += 1;
                juegos_todos = listar_juegos(consolas[seleccion].carpeta);
                ordenar_juegos(&mut juegos_todos, modo_orden);
                busqueda.clear();
                juegos = juegos_todos.clone();
                juego_sel = 0;
            }
            if jugando.is_none() && ventana.is_key_pressed(Key::Left, KeyRepeat::Yes) && seleccion > 0 {
                seleccion -= 1;
                juegos_todos = listar_juegos(consolas[seleccion].carpeta);
                ordenar_juegos(&mut juegos_todos, modo_orden);
                busqueda.clear();
                juegos = juegos_todos.clone();
                juego_sel = 0;
            }
            if enter_listo && jugando.is_none() && ventana.is_key_pressed(Key::Enter, KeyRepeat::No) {
                enter_listo = false;
                if let (Some(c), Some(j)) = (consolas.get(seleccion), juegos.get(juego_sel)) {
                    let ruta_juego = rutas::en_base(&format!("{}/{j}", c.carpeta));
                    // Cadena de respaldo: si el nucleo preferido no carga,
                    // se prueba el siguiente y se avisa cual se uso.
                    let mut cargado = None;
                    for opcion in &c.nucleos {
                        let ruta_nucleo =
                            rutas::en_base(&format!("cores/{}.{EXTENSION_NUCLEO}", opcion.base));
                        match juego::Juego::cargar(
                            &ruta_nucleo.to_string_lossy(),
                            &ruta_juego.to_string_lossy(),
                        ) {
                            Ok(juego_cargado) => {
                                println!("Jugando {j} con {} ({})", opcion.nombre, ruta_nucleo.display());
                                cargado = Some(juego_cargado);
                                break;
                            }
                            Err(e) => println!("No cargo con {}: {e}", opcion.nombre),
                        }
                    }
                    match cargado {
                        Some(juego_cargado) => {
                            juego_actual_nombre = j.rsplit_once('.').map(|(s, _)| s.to_string()).unwrap_or_else(|| j.clone());
                            velocidad = 1;
                            trucos_activos = false;
                            jugando = Some(juego_cargado);
                        }
                        None => println!("No se pudo cargar {j} con ningun nucleo de {}", c.nombre),
                    }
                }
            }
        }
        // Deslizamiento suave hacia la consola elegida
        let objetivo = seleccion as f32;
        desplazamiento += (objetivo - desplazamiento) * 0.18;

        // Fondo minimalista pastel con rejilla suave, como la referencia
        for p in buffer.iter_mut() { *p = 0xf2e3c6; }
        for x in (0..ANCHO).step_by(32) {
            rectangulo(&mut buffer, x, 0, 1, ALTO, 0xe6d3ae);
        }
        for y in (0..ALTO).step_by(32) {
            rectangulo(&mut buffer, 0, y, ANCHO, 1, 0xe6d3ae);
        }
        corazon(&mut buffer, ANCHO as i32 - 180, 35, 5);
        corazon(&mut buffer, ANCHO as i32 - 130, 35, 5);
        estrella(&mut buffer, ANCHO as i32 - 80, 35, 5);
        if let Some(juego_actual) = &jugando {
            // RetroPad como RetroArch: un control virtual para todas las consolas.
            // Cada nucleo decide que botones usa su consola.
            {
                let mut b = juego::BOTONES.lock().unwrap();
                b[0] = ventana.is_key_down(Key::X) || ventana.is_key_down(Key::Space); // A
                b[1] = ventana.is_key_down(Key::Z); // B
                b[2] = ventana.is_key_down(Key::LeftShift); // Select
                b[3] = ventana.is_key_down(Key::Enter); // Start
                b[4] = ventana.is_key_down(Key::Up);
                b[5] = ventana.is_key_down(Key::Down);
                b[6] = ventana.is_key_down(Key::Left);
                b[7] = ventana.is_key_down(Key::Right);
                b[8] = ventana.is_key_down(Key::A); // Y
                b[9] = ventana.is_key_down(Key::S); // X
                b[10] = ventana.is_key_down(Key::Q); // L
                b[11] = ventana.is_key_down(Key::W); // R
                b[12] = ventana.is_key_down(Key::E); // L2
                b[13] = ventana.is_key_down(Key::R); // R2
            }
            // Velocidad x1 x2 x3 con teclas 1 2 3
            if ventana.is_key_pressed(Key::Key1, KeyRepeat::No) { velocidad = 1; }
            if ventana.is_key_pressed(Key::Key2, KeyRepeat::No) { velocidad = 2; }
            if ventana.is_key_pressed(Key::Key3, KeyRepeat::No) { velocidad = 3; }
            // Guardar partida F5, cargar F8 (tambien 5 y 8 por el teclado)
            let ruta_guardado = rutas::en_datos(&format!("guardados/{juego_actual_nombre}.state"))
                .to_string_lossy()
                .into_owned();
            if ventana.is_key_pressed(Key::F5, KeyRepeat::No) || ventana.is_key_pressed(Key::Key5, KeyRepeat::No) {
                println!("Guardar: {}", juego_actual.guardar_estado(&ruta_guardado));
            }
            if ventana.is_key_pressed(Key::F8, KeyRepeat::No) || ventana.is_key_pressed(Key::Key8, KeyRepeat::No) {
                println!("Cargar: {}", juego_actual.cargar_estado(&ruta_guardado));
            }
            // Trucos con C: lee trucos/<juego>.cht local
            if ventana.is_key_pressed(Key::C, KeyRepeat::No) {
                trucos_activos = !trucos_activos;
                if trucos_activos {
                    let mut codigos = Vec::new();
                    if let Ok(texto) = std::fs::read_to_string(rutas::en_base(&format!("trucos/{juego_actual_nombre}.cht"))) {
                        for linea in texto.lines() {
                            if let Some(resto) = linea.trim().strip_prefix("cheat") {
                                if let Some((_, codigo)) = resto.split_once("_code = \"") {
                                    codigos.push(codigo.trim_end_matches('"').to_string());
                                }
                            }
                        }
                    }
                    println!("Trucos activados: {}", codigos.len());
                    juego_actual.aplicar_trucos(&codigos);
                } else {
                    juego_actual.aplicar_trucos(&[]);
                    println!("Trucos desactivados");
                }
            }
            for _ in 0..velocidad {
                juego_actual.correr_frame();
            }
            for p in buffer.iter_mut() { *p = 0x1a1208; }
            if let Some(frame) = &*juego::FRAME.lock().unwrap() {
                let escala = (ANCHO / frame.ancho).min(ALTO / frame.alto).max(1);
                let ox = (ANCHO - frame.ancho * escala) / 2;
                let oy = (ALTO - frame.alto * escala) / 2;
                for y in 0..frame.alto {
                    for x in 0..frame.ancho {
                        let color = frame.pixeles[y * frame.ancho + x];
                        for dy in 0..escala {
                            for dx in 0..escala {
                                buffer[(oy + y * escala + dy) * ANCHO + ox + x * escala + dx] = color;
                            }
                        }
                    }
                }
            }
            ventana.update_with_buffer(&buffer, ANCHO, ALTO).expect("Error al dibujar");
            if ventana.is_key_pressed(Key::Escape, KeyRepeat::No) {
                jugando = None;
            }
            continue;
        }
        if en_juegos {
            let consola = &consolas[seleccion];
            dibujar_texto(&mut buffer, 50, 35, 6, ACENTO, if ingles { "YOUR GAMES" } else { "TUS JUEGOS" });
            dibujar_texto(&mut buffer, 50, 95, 3, TEXTO, &consola.nombre.to_uppercase());
            let modo_texto = match modo_orden {
                0 => if ingles { "SORT: A-Z (TAB)" } else { "ORDEN: ALFABETICO (TAB)" },
                1 => if ingles { "SORT: RANDOM (TAB)" } else { "ORDEN: AL AZAR (TAB)" },
                2 => if ingles { "SORT: FAMOUS (TAB)" } else { "ORDEN: FAMOSOS (TAB)" },
                _ => if ingles { "SORT: MULTIPLAYER (TAB)" } else { "ORDEN: MULTIJUGADOR (TAB)" },
            };
            dibujar_texto(&mut buffer, 480, 95, 2, TEXTO, modo_texto);
            ventana_vintage(&mut buffer, 80, 150, 760, 470, "GAME", true);
            carpeta_icono(&mut buffer, 120, 190);
            dibujar_texto(&mut buffer, 200, 200, 3, 0x2b2118, consola.carpeta.to_uppercase().as_str());
            if !busqueda.is_empty() {
                dibujar_texto(&mut buffer, 130, 245, 2, 0xc0392b, &format!("{}: {}", if ingles { "SEARCH" } else { "BUSCAR" }, busqueda.to_uppercase()));
            }
            if juegos.is_empty() {
                dibujar_texto(&mut buffer, 130, 300, 3, 0x2b2118, if ingles { "NO GAMES YET" } else { "NO HAY JUEGOS TODAVIA" });
                dibujar_texto(&mut buffer, 130, 345, 2, 0x2b2118, if ingles { "PUT YOUR GAMES IN THAT FOLDER" } else { "PON TUS JUEGOS EN ESA CARPETA" });
                dibujar_texto(&mut buffer, 130, 380, 2, 0x2b2118, if ingles { "AND REOPEN THE APP" } else { "Y VUELVE A ABRIR LA APP" });
            } else {
                let visibles = 8usize;
                let inicio = if juego_sel >= visibles { juego_sel + 1 - visibles } else { 0 };
                for (fila, i) in (inicio..juegos.len().min(inicio + visibles)).enumerate() {
                    let y = 285 + fila as i32 * 38;
                    if i == juego_sel {
                        rectangulo_i(&mut buffer, 110, y - 6, 700, 34, 0xf2a007);
                    }
                    dibujar_texto_i(&mut buffer, 130, y, 3, 0x2b2118, &juegos[i].rsplit_once(".").map(|(s, _)| s).unwrap_or(&juegos[i]).to_uppercase());
                }
                if juegos.len() > visibles {
                    dibujar_texto(&mut buffer, 720, 245, 2, 0x2b2118, &format!("{}/{}", juego_sel + 1, juegos.len()));
                }
            }
            let mut dibujo_portada = false;
            if let Some(j) = juegos.get(juego_sel) {
                let clave = format!("{}/{j}", consola.carpeta);
                if portada_cache.as_ref().map(|(k, _)| k) != Some(&clave) {
                    portada_cache = portada_para(consola.carpeta, j)
                        .map(|img| (clave.clone(), img));
                }
                if let Some((_, img)) = &portada_cache {
                    ventana_vintage(&mut buffer, 880, 150, 320, 470, if ingles { "COVER" } else { "PORTADA" }, true);
                    dibujar_imagen(&mut buffer, img, 1040, 370, 260);
                    dibujo_portada = true;
                }
            }
            if !dibujo_portada {
                if let Some(img) = &consola.arte {
                    dibujar_imagen(&mut buffer, img, 1040, 380, 320);
                }
            }
            // Ano y descripcion abajo de la portada
            if let Some(j) = juegos.get(juego_sel) {
                let stem = j.rsplit_once('.').map(|(s, _)| s).unwrap_or(j);
                if let Ok(datos) = std::fs::read_to_string(rutas::en_base(&format!("datos/{stem}.txt"))) {
                    let mut lineas = datos.lines();
                    let ano = lineas.next().unwrap_or("");
                    let descripcion = lineas.collect::<Vec<_>>().join(" ").to_uppercase();
                    let descripcion = if ingles { descripcion } else { traducir_genero(&descripcion) };
                    if !ano.is_empty() {
                        dibujar_texto(&mut buffer, 905, 545, 3, ACENTO, ano);
                    }
                    // Envolver por palabras para que no se salga de la ventana
                    let mut linea = String::new();
                    let mut y = 580;
                    for palabra in descripcion.split_whitespace() {
                        if linea.len() + palabra.len() + 1 > 24 {
                            if y < 640 {
                                dibujar_texto_i(&mut buffer, 905, y, 2, TEXTO, &linea);
                            }
                            y += 18;
                            linea = palabra.to_string();
                        } else {
                            if !linea.is_empty() {
                                linea.push(' ');
                            }
                            linea.push_str(palabra);
                        }
                    }
                    if !linea.is_empty() && y < 640 {
                        dibujar_texto_i(&mut buffer, 905, y, 2, TEXTO, &linea);
                    }
                }
            }
            rectangulo(&mut buffer, 0, ALTO - 48, ANCHO, 48, 0xd8c8a8);
            rectangulo(&mut buffer, 0, ALTO - 48, ANCHO, 3, 0x2b2118);
            rectangulo(&mut buffer, 16, ALTO - 40, 130, 32, 0xf2a007);
            dibujar_texto(&mut buffer, 30, ALTO - 32, 2, 0x2b2118, "START");
            dibujar_texto(&mut buffer, 180, ALTO - 32, 2, 0x2b2118, if ingles { "TYPE TO SEARCH  ENTER PLAY  BACKSPACE BACK  0 LANGUAGE" } else { "ESCRIBE PARA BUSCAR  ENTER JUGAR  BORRAR VOLVER  0 IDIOMA" });
            scanlines(&mut buffer);
            ventana.update_with_buffer(&buffer, ANCHO, ALTO).expect("Error al dibujar");
            continue;
        }
        dibujar_texto(&mut buffer, 50, 35, 6, ACENTO, if ingles { "MY EMULATOR" } else { "MI EMULADOR" });
        dibujar_texto(&mut buffer, 50, 95, 3, TEXTO, if ingles { "CHOOSE YOUR CONSOLE" } else { "ELIGE TU CONSOLA" });
        if consolas.is_empty() {
            dibujar_texto(&mut buffer, 50, 300, 3, ACENTO, if ingles { "NO CORES FOUND" } else { "NO SE ENCONTRARON NUCLEOS" });
            dibujar_texto(&mut buffer, 50, 345, 2, TEXTO, if ingles { "PUT YOUR SYSTEM CORES IN THE CORES FOLDER" } else { "PON LOS NUCLEOS DE TU SISTEMA EN LA CARPETA CORES" });
        }

        // Carrusel horizontal de ventanas vintage
        for (i, c) in consolas.iter().enumerate() {
            let distancia = i as f32 - desplazamiento;
            if distancia.abs() > 2.6 { continue; }
            let cx = ANCHO as i32 / 2 + (distancia * 390.0) as i32;
            let activa = i == seleccion;
            let w = if activa { 350 } else { 300 };
            let h = if activa { 430 } else { 370 };
            let x = cx - w / 2;
            let y = 150 + if activa { 0 } else { 30 };
            ventana_vintage(&mut buffer, x, y, w, h, &c.nombre.to_uppercase(), activa);
            if let Some(img) = &c.arte {
                dibujar_imagen(&mut buffer, img, cx, y + h / 2 + 20, if activa { 280 } else { 230 });
            } else {
                dibujar_consola(&mut buffer, cx, y + h / 2 + 20, &c.nombre, activa);
            }
            if activa {
                dibujar_texto_i(&mut buffer, cx - 60, y + h - 35, 2, 0x1a1033, "PRESS START");
            }
        }

        // Barra de tareas vintage abajo
        rectangulo(&mut buffer, 0, ALTO - 48, ANCHO, 48, 0xd8c8a8);
        rectangulo(&mut buffer, 0, ALTO - 48, ANCHO, 3, 0x2b2118);
        rectangulo(&mut buffer, 16, ALTO - 40, 130, 32, 0xf2a007);
        dibujar_texto(&mut buffer, 30, ALTO - 32, 2, 0x2b2118, "START");
        dibujar_texto(&mut buffer, 180, ALTO - 32, 2, 0x2b2118, if ingles { "ARROWS MOVE  ENTER SELECT  ESC EXIT  0 LANGUAGE" } else { "FLECHAS MOVER  ENTER ELEGIR  ESC SALIR  0 IDIOMA" });
        scanlines(&mut buffer);
        ventana.update_with_buffer(&buffer, ANCHO, ALTO).expect("Error al dibujar");
    }
    if !pantalla_completa {
        let (a, h) = ventana.get_size();
        if es_tamano_guardable(a, h, &monitor) {
            guardar_config_ventana(a, h);
        }
    }
}
