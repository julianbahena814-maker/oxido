mod contador;
mod detector;
mod extras;
mod gpu;
mod juego;
mod logros;
mod mando;
mod nube;
mod nucleos;
mod rutas;

use minifb::{Key, KeyRepeat, Window, WindowOptions};

// Blip de menu: tono corto con envolvente, en un hilo para no frenar la
// interfaz. Solo en menus (nunca dentro del juego, que tiene su audio).
// Si no hay dispositivo, silencio y ya.
fn blip_menu(frecuencia: f32) {
    std::thread::spawn(move || {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let host = cpal::default_host();
        let Some(dispositivo) = host.default_output_device() else { return };
        let Ok(config) = dispositivo.default_output_config() else { return };
        let sr = config.sample_rate().0 as f32;
        let canales = config.channels() as usize;
        if sr <= 0.0 || canales == 0 { return; }
        let total = (sr * 0.07) as usize; // 70 ms
        let mut pos = 0usize;
        let mut llenar = move |salida: &mut [f32]| {
            for frame in salida.chunks_mut(canales) {
                let v = if pos < total {
                    let t = pos as f32 / sr;
                    let env = (1.0 - pos as f32 / total as f32).powi(2);
                    (2.0 * std::f32::consts::PI * frecuencia * t).sin() * 0.12 * env
                } else { 0.0 };
                for m in frame.iter_mut() { *m = v; }
                pos += 1;
            }
        };
        let config_stream: cpal::StreamConfig = config.into();
        let stream = dispositivo.build_output_stream(
            &config_stream,
            move |salida: &mut [f32], _| llenar(salida),
            |_| {},
            None,
        );
        if let Ok(stream) = stream {
            if stream.play().is_ok() {
                std::thread::sleep(std::time::Duration::from_millis(110));
            }
        }
    });
}
use std::collections::HashMap;
use std::path::Path;

const ANCHO: usize = 1280;
const ALTO: usize = 720;
const FONDO: u32 = 0xf2e3c6;

// ---- Temas ----
// Cada tema recolorea fondo, rejilla, ventanas, acentos y texto del
// carrusel y el selector. El arte de consolas y las portadas no se tocan.
#[derive(Clone, Copy, PartialEq)]
enum Estilo { Normal, Xp, Cristal, Dark, Ultra, Gpu, GpuClasico }

struct Tema {
    estilo: Estilo,
    id: &'static str,
    nombre_es: &'static str,
    nombre_en: &'static str,
    fondo: u32,
    rejilla: u32,
    texto: u32,
    acento: u32,
    borde: u32,
    borde_inactivo: u32,
    cuerpo: u32,
    cuerpo_inactivo: u32,
    barra: u32,
    barra_inactiva: u32,
    titulo: u32,
    boton_x: u32,
    texto_boton_x: u32,
    texto_ventana: u32,
    barra_tareas: u32,
    fila_seleccion: u32,
}

const TEMAS: [Tema; 11] = [
    Tema { // Vintage pastel cafes/amarillos/rojos (el de siempre)
        estilo: Estilo::Normal, id: "vintage", nombre_es: "PASTEL", nombre_en: "PASTEL",
        fondo: 0xf2e3c6, rejilla: 0xe6d3ae, texto: 0x333a44, acento: 0xc0392b,
        borde: 0x2b2118, borde_inactivo: 0x8a7a66, cuerpo: 0xfff6e0,
        cuerpo_inactivo: 0xf7ead0, barra: 0xf2a007, barra_inactiva: 0xd97b4f,
        titulo: 0x1a1033, boton_x: 0xe85d26, texto_boton_x: 0xffffff,
        texto_ventana: 0x2b2118, barra_tareas: 0xd8c8a8, fila_seleccion: 0xf2a007,
    },
    Tema { // Oscuro nocturno
        estilo: Estilo::Normal, id: "oscuro", nombre_es: "OSCURO", nombre_en: "DARK",
        fondo: 0x141824, rejilla: 0x1e2436, texto: 0xe8e4d8, acento: 0xf2a007,
        borde: 0x0a0c12, borde_inactivo: 0x3a4258, cuerpo: 0x232a3d,
        cuerpo_inactivo: 0x1b2130, barra: 0x3a4a7a, barra_inactiva: 0x2a3350,
        titulo: 0xffffff, boton_x: 0xc0392b, texto_boton_x: 0xffffff,
        texto_ventana: 0xe8e4d8, barra_tareas: 0x1b2130, fila_seleccion: 0x3a4a7a,
    },
    Tema { // Game Boy verde
        estilo: Estilo::Normal, id: "gameboy", nombre_es: "GAME BOY VERDE", nombre_en: "GAME BOY GREEN",
        fondo: 0x88c070, rejilla: 0x78b060, texto: 0x081820, acento: 0x346856,
        borde: 0x081820, borde_inactivo: 0x346856, cuerpo: 0xe0f8d0,
        cuerpo_inactivo: 0xc8e8b0, barra: 0x346856, barra_inactiva: 0x5a9868,
        titulo: 0xe0f8d0, boton_x: 0x081820, texto_boton_x: 0xe0f8d0,
        texto_ventana: 0x081820, barra_tareas: 0x346856, fila_seleccion: 0x88c070,
    },
    Tema { // Vaporwave
        estilo: Estilo::Normal, id: "vaporwave", nombre_es: "NEON ROSA", nombre_en: "PINK NEON",
        fondo: 0x2a1a4a, rejilla: 0x3d2a6a, texto: 0xf8e8ff, acento: 0xff71ce,
        borde: 0x12082b, borde_inactivo: 0x5a3d8a, cuerpo: 0x3d2a6a,
        cuerpo_inactivo: 0x33245c, barra: 0xff71ce, barra_inactiva: 0xb967ff,
        titulo: 0x2a1a4a, boton_x: 0x01cdfe, texto_boton_x: 0x2a1a4a,
        texto_ventana: 0xf8e8ff, barra_tareas: 0x241243, fila_seleccion: 0xb967ff,
    },
    Tema { // Claro minimalista
        estilo: Estilo::Normal, id: "claro", nombre_es: "CLARO", nombre_en: "LIGHT",
        fondo: 0xf7f7f5, rejilla: 0xe8e8e4, texto: 0x222222, acento: 0x2563eb,
        borde: 0xd4d4d0, borde_inactivo: 0xe0e0dc, cuerpo: 0xffffff,
        cuerpo_inactivo: 0xf2f2f0, barra: 0xe8e8e4, barra_inactiva: 0xdededa,
        titulo: 0x222222, boton_x: 0xe5e5e0, texto_boton_x: 0x222222,
        texto_ventana: 0x222222, barra_tareas: 0xffffff, fila_seleccion: 0xdbeafe,
    },
    Tema { // Windows XP: colina, cielo, barras azules, START verde
        estilo: Estilo::Xp, id: "xp", nombre_es: "WINDOWS XP", nombre_en: "WINDOWS XP",
        fondo: 0x5aa7e8, rejilla: 0x8ec9f2, texto: 0xffffff, acento: 0x1c5fb8,
        borde: 0x0a3d91, borde_inactivo: 0x7a9cc6, cuerpo: 0xece9d8,
        cuerpo_inactivo: 0xe4e0cf, barra: 0x245edb, barra_inactiva: 0x8aa8d8,
        titulo: 0xffffff, boton_x: 0xe97b68, texto_boton_x: 0xffffff,
        texto_ventana: 0x1a1a1a, barra_tareas: 0x245edb, fila_seleccion: 0x316ac5,
    },
    Tema { // Cristal / blur tipo iPhone
        estilo: Estilo::Cristal, id: "cristal", nombre_es: "CRISTAL", nombre_en: "GLASS",
        fondo: 0x8fb8e8, rejilla: 0xffffff, texto: 0xffffff, acento: 0xffffff,
        borde: 0xffffff, borde_inactivo: 0xd8e8f8, cuerpo: 0xf4f8ff,
        cuerpo_inactivo: 0xe8f0fa, barra: 0xffffff, barra_inactiva: 0xe8f0fa,
        titulo: 0x1c2a3a, boton_x: 0xff5f57, texto_boton_x: 0xffffff,
        texto_ventana: 0x1c2a3a, barra_tareas: 0xdfeaf6, fila_seleccion: 0xbfe0ff,
    },
    Tema { // Cybersigilism: negro con picos cromados plateados
        estilo: Estilo::Dark, id: "darkfantasy", nombre_es: "NEGRO EMO", nombre_en: "BLACK EMO",
        fondo: 0x000000, rejilla: 0x0a0a0a, texto: 0xffffff, acento: 0xe8e8e8,
        borde: 0xd9d9d9, borde_inactivo: 0x777777, cuerpo: 0x2e2e2e,
        cuerpo_inactivo: 0x212121, barra: 0x161616, barra_inactiva: 0x161616,
        titulo: 0xffffff, boton_x: 0x111111, texto_boton_x: 0xffffff,
        texto_ventana: 0xffffff, barra_tareas: 0x000000, fila_seleccion: 0x454545,
    },
    Tema { // Ultra Oxido: cristal oscuro, cobre brillante, app premium
        estilo: Estilo::Ultra, id: "ultra", nombre_es: "OXIDO", nombre_en: "OXIDO",
        fondo: 0x070b16, rejilla: 0x16233d, texto: 0xffffff, acento: 0xff7a1a,
        borde: 0xff9a3d, borde_inactivo: 0x33415e, cuerpo: 0x121c30,
        cuerpo_inactivo: 0x0c1424, barra: 0xff7a1a, barra_inactiva: 0x263650,
        titulo: 0xffffff, boton_x: 0xff5f57, texto_boton_x: 0xffffff,
        texto_ventana: 0xf2f5ff, barra_tareas: 0x0a101f, fila_seleccion: 0x263650,
    },
    Tema { // GPU Original: el primer GPU, planeta cobre 2D sin postproceso
        estilo: Estilo::GpuClasico, id: "gpu-original", nombre_es: "PLANETA CLASICO", nombre_en: "CLASSIC PLANET",
        fondo: 0x050914, rejilla: 0x12303a, texto: 0xffffff, acento: 0x00e5c7,
        borde: 0x00e5c7, borde_inactivo: 0x1d3a4a, cuerpo: 0x0b1626,
        cuerpo_inactivo: 0x081120, barra: 0x00b8a9, barra_inactiva: 0x14384a,
        titulo: 0xffffff, boton_x: 0xff5f57, texto_boton_x: 0xffffff,
        texto_ventana: 0xeafcff, barra_tareas: 0x050b14, fila_seleccion: 0x14384a,
    },
    Tema { // GPU Shaders: nebulosa/aurora/planeta en compute shader wgpu
        estilo: Estilo::Gpu, id: "gpu", nombre_es: "PLANETA", nombre_en: "PLANET",
        fondo: 0x050914, rejilla: 0x12303a, texto: 0xffffff, acento: 0x00e5c7,
        borde: 0x00e5c7, borde_inactivo: 0x1d3a4a, cuerpo: 0x0b1626,
        cuerpo_inactivo: 0x081120, barra: 0x00b8a9, barra_inactiva: 0x14384a,
        titulo: 0xffffff, boton_x: 0xff5f57, texto_boton_x: 0xffffff,
        texto_ventana: 0xeafcff, barra_tareas: 0x050b14, fila_seleccion: 0x14384a,
    },
];

// Tema predeterminado en instalacion limpia: GAME BOY VERDE (indice 2).
static TEMA_ACTUAL: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(2);

fn tema() -> &'static Tema {
    &TEMAS[TEMA_ACTUAL.load(std::sync::atomic::Ordering::Relaxed) % TEMAS.len()]
}

fn poner_tema(indice: usize) {
    TEMA_ACTUAL.store(indice % TEMAS.len(), std::sync::atomic::Ordering::Relaxed);
}

fn acento_ventana() -> u32 {
    match tema().estilo {
        Estilo::Dark => 0xe8e8e8,
        Estilo::Ultra => 0xff9a3d,
        _ => tema().acento,
    }
}

fn indice_tema_actual() -> usize {
    TEMA_ACTUAL.load(std::sync::atomic::Ordering::Relaxed) % TEMAS.len()
}

// Fuente 5x7 sencilla, cada letra son 7 filas de 5 pixeles
fn glifo(c: char) -> [&'static str; 7] {
    match c {
        'Ó' => ["00100","01000","01110","10001","10001","10001","01110"],
        'x' => ["00000","00000","10001","01010","00100","01010","10001"],
        'i' => ["00100","00000","01100","00100","00100","00100","01110"],
        'd' => ["00001","00001","01101","10001","10001","10011","01101"],
        'o' => ["00000","00000","01110","10001","10001","10001","01110"],
        _ => match c.to_ascii_uppercase() {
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
        '+' => ["00000","00100","00100","01110","00100","00100","00000"],
        '@' => ["01110","10001","10111","10101","10110","10000","01110"],
        ':' => ["00000","01100","01100","00000","01100","01100","00000"],
        '(' => ["00010","00100","01000","01000","01000","00100","00010"],
        ')' => ["01000","00100","00010","00010","00010","00100","01000"],
        '_' => ["00000","00000","00000","00000","00000","00000","11111"],
        ',' => ["00000","00000","00000","00000","01100","01100","01000"],
        '=' => ["00000","00000","11111","00000","11111","00000","00000"],
        '?' => ["01110","10001","00010","00100","00100","00000","00100"],
        '-' => ["00000","00000","00000","01110","00000","00000","00000"],
        '.' => ["00000","00000","00000","00000","00000","01100","01100"],
        '/' => ["00001","00001","00010","00100","01000","10000","10000"],
        '>' => ["10000","01000","00100","00010","00100","01000","10000"],
        '<' => ["00001","00010","00100","01000","00100","00010","00001"],
        _ => ["00000","00000","00000","00000","00000","00000","00000"],
        },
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
    // Orden original por fama (ventas y reconocimiento, aprox):
    // PS2, DS, Game Boy, PS1, Wii... hasta Jaguar al final.
    // Lista fija: cargar los nucleos solo para leer su nombre dejaba
    // estado interno y luego el juego se caia al cargar de nuevo.
    // Cada consola trae su cadena de respaldo por si el preferido no carga.
    let conocidas: [(&str, &str, &[(&str, &str)]); 25] = [
        ("PlayStation 2", "juegos/ps2", &[("play_libretro", "Play!")]),
        ("Nintendo DS", "juegos/nds", &[("melonds_libretro", "melonDS")]),
        ("Game Boy", "juegos/gameboy", &[("gambatte_libretro", "Gambatte"), ("boytacean_libretro", "Boytacean")]),
        ("PlayStation", "juegos/psx", &[("mednafen_psx_libretro", "Beetle PSX")]),
        ("Nintendo Wii", "juegos/wii", &[("dolphin_libretro", "Dolphin")]),
        ("Game Boy Advance", "juegos/gba", &[("mgba_libretro", "mGBA")]),
        ("PlayStation Portable", "juegos/psp", &[("ppsspp_libretro", "PPSSPP")]),
        ("Nintendo 3DS", "juegos/3ds", &[("citra_libretro", "Citra")]),
        ("Nintendo Entertainment System", "juegos/nes", &[("rustynes_libretro", "RustyNES"), ("mesen_libretro", "Mesen")]),
        ("Super Nintendo Entertainment System", "juegos/snes", &[("bsnes_libretro", "bsnes")]),
        ("Atari 2600", "juegos/atari2600", &[("stella2014_libretro", "Stella")]),
        ("Nintendo 64", "juegos/n64", &[("parallel_n64_libretro", "ParaLLEl N64"), ("mupen64plus_next_libretro", "Mupen64Plus-Next")]),
        ("Sega Genesis", "juegos/genesis", &[("genesis_plus_gx_libretro", "Genesis Plus GX")]),
        ("Arcade", "juegos/arcade", &[("mame_libretro", "MAME")]),
        ("Microsoft Xbox", "juegos/xbox", &[("xemu_libretro", "xemu")]),
        ("Nintendo GameCube", "juegos/gamecube", &[("dolphin_libretro", "Dolphin")]),
        ("PlayStation Vita", "juegos/vita", &[("vita3k_libretro", "Vita3K")]),
        ("Nintendo Wii U", "juegos/wiiu", &[("cemu_libretro", "Cemu")]),
        ("Sega Game Gear", "juegos/gamegear", &[("genesis_plus_gx_libretro", "Genesis Plus GX")]),
        ("Sega Dreamcast", "juegos/dreamcast", &[("flycast_libretro", "Flycast")]),
        ("Sega Saturn", "juegos/saturn", &[("yabause_libretro", "Yabause")]),
        ("NEC PC Engine", "juegos/pce", &[("mednafen_pce_libretro", "Beetle PCE")]),
        ("SNK Neo Geo", "juegos/neogeo", &[("fbneo_libretro", "FinalBurn Neo"), ("mame_libretro", "MAME")]),
        ("Bandai WonderSwan", "juegos/wonderswan", &[("mednafen_wswan_libretro", "Beetle WonderSwan")]),
        ("Atari Jaguar", "juegos/jaguar", &[("virtualjaguar_libretro", "Virtual Jaguar"), ("mame_libretro", "MAME")]),
    ];
    // Favoritos va primero, a la izquierda de Game Boy: no es una
    // consola, es la categoria con los juegos marcados de cualquier
    // consola (persistidos en favoritos.txt, ver cargar_favoritos).
    let mut lista = vec![
        Consola {
            arte: None,
            nombre: "Favoritos".to_string(),
            carpeta: "favoritos",
            nucleos: Vec::new(),
            version: String::new(),
        },
        // Recientes: ultimos juegos jugados de cualquier consola,
        // el mas reciente primero (recientes.txt, ver cargar_recientes).
        Consola {
            arte: None,
            nombre: "Recientes".to_string(),
            carpeta: "recientes",
            nucleos: Vec::new(),
            version: String::new(),
        },
    ];
    for (nombre_consola, carpeta, nucleos) in conocidas {
        // Las 25 consolas salen siempre en el carrusel, aunque todavia
        // no haya nucleo en cores/ ni juegos: el paquete instalado
        // trae cores/ vacio y antes solo se veian Favoritos/Recientes.
        // La cadena completa queda guardada; al lanzar se saltan los
        // nucleos que no existan y se avisa en pantalla si falta.
        let opciones: Vec<NucleoOpcion> = nucleos
            .iter()
            .map(|(base, nombre)| NucleoOpcion { base, nombre })
            .collect();
        lista.push(Consola {
            arte: arte_para(carpeta),
            nombre: nombre_consola.to_string(),
            carpeta,
            nucleos: opciones,
            version: String::new(),
        });
    }
    // Orden elegido por el usuario (menu O): config orden=gameboy,nes,...
    // Favoritos y Recientes siempre primero; las no listadas al final.
    // Sin orden guardado manda el original: fama, pero las consolas
    // sin juegos bajan despues de las que si tienen (mayor ocupacion).
    let mut orden_usuario: Vec<String> = Vec::new();
    if let Ok(texto) = std::fs::read_to_string(rutas::en_datos("config.txt")) {
        for linea in texto.lines() {
            if let Some((clave, valor)) = linea.split_once('=') {
                if clave.trim() == "orden" && !valor.trim().is_empty() {
                    orden_usuario = valor.split(',').map(|v| v.trim().to_string()).collect();
                }
            }
        }
    }
    if orden_usuario.is_empty() {
        // sort_by_key es estable: dentro de cada grupo queda la fama.
        lista[2..].sort_by_key(|c| {
            let con_juegos = std::fs::read_dir(rutas::en_base(c.carpeta))
                .map(|mut e| e.any(|x| x.map(|x| x.path().is_file()).unwrap_or(false)))
                .unwrap_or(false);
            if con_juegos { 0 } else { 1 }
        });
    } else {
        let pos = |c: &Consola| {
            let corto = c.carpeta.trim_start_matches("juegos/");
            orden_usuario.iter().position(|o| o == corto).unwrap_or(usize::MAX)
        };
        lista[2..].sort_by_key(|c| pos(c));
    }
    lista
}

// ¿Algun nucleo de la consola existe en cores/? Favoritos y
// Recientes no tienen nucleos propios: devuelven false y no se
// les dibuja el aviso de "sin nucleo".
fn consola_tiene_nucleo(c: &Consola) -> bool {
    c.nucleos.iter().any(|o| {
        rutas::en_base(&format!("cores/{}.{EXTENSION_NUCLEO}", o.base)).exists()
    })
}

fn guardar_orden_consolas(consolas: &[Consola]) {
    let orden: Vec<&str> = consolas.iter().skip(2)
        .map(|c| c.carpeta.trim_start_matches("juegos/")).collect();
    guardar_clave_config("orden", &orden.join(","));
}




// Botones RetroPad que usa cada consola, para el panel de instrucciones.
// Devuelve (boton, tecla) ya en el idioma elegido.
fn botones_consola(nombre: &str, ingles: bool) -> Vec<(String, String)> {
    let n = nombre.to_lowercase();
    let cruceta = if ingles { "D-PAD" } else { "CRUCETA" };
    let flechas = if ingles { "ARROWS" } else { "FLECHAS" };
    let espacio = if ingles { "SPACE" } else { "ESPACIO" };
    let mut lista: Vec<(String, String)> = vec![
        (cruceta.into(), flechas.into()),
        ("A".into(), format!("X / {espacio}")),
        ("B".into(), "Z".into()),
    ];
    // Consolas con botones X/Y
    let con_xy = ["super nintendo", "genesis", "saturn", "arcade", "neo geo",
        "nintendo 64", "jaguar", "playstation", "xbox", "wii", "gamecube",
        "dreamcast", "ps vita", "3ds"];
    if con_xy.iter().any(|c| n.contains(c)) {
        lista.push(("X".into(), "S".into()));
        lista.push(("Y".into(), "A".into()));
    }
    // Consolas con L/R
    let con_lr = ["advance", "super nintendo", "genesis", "saturn", "arcade",
        "neo geo", "nintendo 64", "jaguar", "playstation", "psp", "ds",
        "gamecube", "wii", "dreamcast", "3ds", "xbox", "vita"];
    if con_lr.iter().any(|c| n.contains(c)) {
        lista.push(("L".into(), "Q".into()));
        lista.push(("R".into(), "W".into()));
    }
    // Consolas con L2/R2
    let con_l2r2 = ["playstation", "xbox", "wii u", "vita", "3ds"];
    if con_l2r2.iter().any(|c| n.contains(c)) && !n.contains("portable") {
        lista.push(("L2".into(), "E".into()));
        lista.push(("R2".into(), "R".into()));
    }
    lista.push(("START".into(), "ENTER".into()));
    if !n.contains("wonderswan") {
        lista.push(("SELECT".into(), "SHIFT".into()));
    }
    // Analogico: todavia no hay mapeo de teclado
    let con_analogico = ["nintendo 64", "playstation", "portable", "gamecube",
        "wii", "dreamcast", "3ds", "xbox", "vita"];
    if con_analogico.iter().any(|c| n.contains(c)) {
        lista.push((
            if ingles { "ANALOG STICK".into() } else { "ANALOGICO".into() },
            if ingles { "PAD STICK".into() } else { "STICK DEL MANDO".into() },
        ));
    }
    lista
}

// Panel de instrucciones de teclas para la consola elegida.
// Tres columnas con aire (botones de la consola / teclas en el
// juego / teclas en la app) y, bajo los botones, la seccion
// multijugador con los mandos detectados (J1-J4). Todo en escala 2
// con renglones de 26 px: antes las teclas de la app iban en escala
// 3 sobre renglones de 14 px y se encimaban unas con otras.
fn dibujar_instrucciones(buffer: &mut [u32], consola: &str, ingles: bool, mandos: &mando::Mandos) {
    let t = tema();
    let titulo = if ingles { "CONTROLS" } else { "INSTRUCCIONES" };
    ventana_vintage(buffer, 60, 36, 1160, 648, titulo, true);
    // Nombre original de la consola; baja de escala si es largo
    // (Super Nintendo Entertainment System) para no salirse.
    let nombre = consola.to_uppercase();
    let escala_nombre = if nombre.chars().count() <= 16 { 4 }
        else if nombre.chars().count() <= 26 { 3 } else { 2 };
    dibujar_texto_i(buffer, 100, 80, escala_nombre, acento_ventana(), &nombre);
    // Encabezados de las tres columnas, con su linea divisoria.
    let encabezados = [
        (100, if ingles { "CONSOLE BUTTONS" } else { "BOTONES DE LA CONSOLA" }),
        (510, if ingles { "IN GAME" } else { "EN EL JUEGO" }),
        (850, if ingles { "IN THE APP" } else { "EN LA APP" }),
    ];
    for (x, texto) in encabezados {
        dibujar_texto_i(buffer, x, 138, 2, t.texto_ventana, texto);
        rectangulo_i(buffer, x, 160, if x == 100 { 370 } else { 330 }, 2, t.borde_inactivo);
    }
    // Columna izquierda: botones de la consola.
    let botones = botones_consola(consola, ingles);
    for (i, (boton, tecla)) in botones.iter().enumerate() {
        let y = 176 + i as i32 * 26;
        dibujar_texto_i(buffer, 110, y, 2, t.texto_ventana, boton);
        dibujar_texto_i(buffer, 285, y, 2, acento_ventana(), tecla);
    }
    // Teclas de la app separadas por contexto: la O ordena consolas
    // en el carrusel y abre opciones del nucleo en el juego, la M
    // remapea fuera y silencia dentro, la T es tema rapido fuera y
    // logros dentro. Etiquetas cortas para que accion y tecla nunca
    // se monten: accion max 18 caracteres, tecla en su columna fija.
    let en_juego: [(&str, &str); 17] = if ingles {
        [("SPEED", "1 2 3"), ("SAVE SLOT+PHOTO", "5"),
         ("LOAD SLOT+PHOTO", "8"), ("FLUSH IN-GAME SAVE", "6"),
         ("CHEATS MENU", "C"), ("EXIT GAME", "ESC"),
         ("SCREENSHOT", "9"), ("VOLUME", "- +"),
         ("MUTE", "M"), ("REWIND (HOLD)", "BACKSPACE"),
         ("RESTART GAME", "4"), ("NOTES / GUIDE", "N"),
         ("OCR TRANSLATE", "L"), ("CHALLENGES", "J"),
         ("ONLINE", "P"), ("CORE OPTIONS", "O"),
         ("ACHIEVEMENTS RA", "T")]
    } else {
        [("VELOCIDAD", "1 2 3"), ("GUARDAR + FOTO", "5"),
         ("CARGAR + FOTO", "8"), ("GUARDAR INTERNO", "6"),
         ("TRUCOS (MENU)", "C"), ("SALIR DEL JUEGO", "ESC"),
         ("CAPTURA", "9"), ("VOLUMEN", "- +"),
         ("SILENCIO", "M"), ("REBOBINAR (MANTEN)", "BORRAR"),
         ("REINICIAR JUEGO", "4"), ("NOTAS / GUIA", "N"),
         ("OCR TRADUCIR", "L"), ("RETOS", "J"),
         ("ONLINE", "P"), ("OPCIONES NUCLEO", "O"),
         ("LOGROS RA", "T")]
    };
    let en_app: [(&str, &str); 15] = if ingles {
        [("HELP", "I"), ("FULLSCREEN", "F11"),
         ("LANGUAGE", "0 / F2"), ("SORT GAMES", "TAB"),
         ("REMAP GAMEPAD", "M"), ("FAVORITE ON/OFF", "CTRL+F"),
         ("FAV / RECENT", "ENTER"), ("THEMES", "CTRL+T"),
         ("QUICK THEME", "T+ARROWS"), ("SEARCH ALL 25", "/"),
         ("CONSOLE ORDER", "O"), ("DOWNLOADS", "D"),
         ("ACCESSIBILITY", "G"), ("CLOUD + COUNTER", "U"),
         ("DETECT GAMES", "D")]
    } else {
        [("AYUDA", "I"), ("PANTALLA COMPLETA", "F11"),
         ("IDIOMA", "0 / F2"), ("ORDENAR JUEGOS", "TAB"),
         ("REMAPEAR MANDO", "M"), ("FAVORITO SI/NO", "CTRL+F"),
         ("FAV / RECIENTES", "ENTER"), ("TEMAS", "CTRL+T"),
         ("TEMA RAPIDO", "T+FLECHAS"), ("BUSCAR EN LAS 25", "/"),
         ("ORDEN CONSOLAS", "O"), ("DESCARGAS", "D"),
         ("ACCESIBILIDAD", "G"), ("NUBE + CONTADOR", "U"),
         ("DETECTAR JUEGOS", "D")]
    };
    for (i, (accion, tecla)) in en_juego.iter().enumerate() {
        let y = 176 + i as i32 * 26;
        dibujar_texto_i(buffer, 510, y, 2, t.texto_ventana, accion);
        dibujar_texto_i(buffer, 732, y, 2, acento_ventana(), tecla);
    }
    for (i, (accion, tecla)) in en_app.iter().enumerate() {
        let y = 176 + i as i32 * 26;
        dibujar_texto_i(buffer, 850, y, 2, t.texto_ventana, accion);
        dibujar_texto_i(buffer, 1068, y, 2, acento_ventana(), tecla);
    }
    // Seccion multijugador: mandos detectados por jugador (hasta 4,
    // en orden de conexion). Va bajo los botones de la consola; su
    // posicion baja segun cuantos botones tenga la consola.
    let y_multi = 176 + botones.len() as i32 * 26 + 22;
    let titulo_multi = format!("{} ({}/4)",
        if ingles { "MULTIPLAYER" } else { "MULTIJUGADOR" },
        mandos.conectados());
    dibujar_texto_i(buffer, 100, y_multi, 2, t.texto_ventana, &titulo_multi);
    rectangulo_i(buffer, 100, y_multi + 22, 370, 2, t.borde_inactivo);
    for (i, jugador) in mandos.jugadores.iter().enumerate() {
        let y = y_multi + 38 + i as i32 * 24;
        let etiqueta = if ingles {
            format!("PLAYER {}", i + 1)
        } else {
            format!("JUGADOR {}", i + 1)
        };
        dibujar_texto_i(buffer, 110, y, 2, t.texto_ventana, &etiqueta);
        if jugador.conectado {
            let nombre: String = texto_pantalla(&jugador.nombre)
                .chars().take(15).collect();
            let nombre = if nombre.trim().is_empty() {
                if ingles { "DETECTED".to_string() } else { "DETECTADO".to_string() }
            } else { nombre };
            dibujar_texto_i(buffer, 285, y, 2, acento_ventana(), &nombre);
        } else {
            dibujar_texto_i(buffer, 285, y, 2, t.texto_ventana,
                if ingles { "NOT DETECTED" } else { "NO DETECTADO" });
        }
    }
    // Notas del multijugador, solo las que caben sin encimarse con
    // el pie (en consolas con muchos botones puede no caber ninguna;
    // lo esencial ya va en el pie).
    let notas: [&str; 4] = if ingles {
        ["PLUG USB OR BLUETOOTH PADS", "DETECTED AUTOMATICALLY",
         "KEYBOARD IS ALSO PLAYER 1", "M REMAPS THE BUTTONS"]
    } else {
        ["CONECTA MANDOS USB O BLUETOOTH", "SE DETECTAN SOLOS AL ABRIR",
         "TECLADO TAMBIEN ES JUGADOR 1", "M REMAPEA LOS BOTONES"]
    };
    let mut y_nota = y_multi + 38 + 4 * 24 + 14;
    for nota in notas {
        if y_nota + 14 > 628 { break; }
        dibujar_texto_i(buffer, 110, y_nota, 2, t.texto_ventana, nota);
        y_nota += 26;
    }
    dibujar_texto_i(buffer, 100, 648, 2, t.texto_ventana,
        if ingles { "I CLOSE  M REMAP  KEYBOARD=P1  PAD A ENTERS  B BACK" }
        else { "I CERRAR  M REMAPEAR  TECLADO=J1  MANDO A ENTRA  B VUELVE" });
}

// Pantalla de remapeo del mando (tecla M): flechas o cruceta eligen,
// Enter o A espera el siguiente boton fisico y lo asigna, Supr deja la
// accion sin asignar, R restablece y -/+ ajustan la zona muerta. Todo
// se guarda en config.txt al instante.
fn dibujar_remapeo(buffer: &mut [u32], mandos: &mando::Mandos, sel: usize,
                   capturando: bool, ingles: bool) {
    let t = tema();
    let titulo = if ingles { "REMAP GAMEPAD" } else { "REMAPEAR MANDO" };
    ventana_vintage(buffer, 140, 60, 1000, 600, titulo, true);
    let estado = if mandos.jugadores[0].conectado {
        format!("MANDO 1: {}  /  {} {}",
            mandos.jugadores[0].nombre.to_uppercase(),
            mandos.conectados(),
            if ingles { "CONNECTED" } else { "CONECTADO/S" })
    } else if ingles {
        "NO GAMEPAD: PLUG A USB OR BLUETOOTH ONE".to_string()
    } else {
        "SIN MANDO: CONECTA UNO USB O BLUETOOTH".to_string()
    };
    dibujar_texto_i(buffer, 180, 100, 2, acento_ventana(), &estado);
    for (fila, accion) in mando::ORDEN_PANTALLA.iter().enumerate() {
        let columna = fila / 8;
        let x = 180 + columna as i32 * 480;
        let y = 150 + (fila % 8) as i32 * 46;
        if fila == sel {
            rectangulo_i(buffer, x - 12, y - 8, 450, 38, t.fila_seleccion);
        }
        // Nombres largos (CRUCETA ARRIBA) en escala 2 para que no
        // se monten sobre la columna del boton asignado.
        let nombre = mando::ACCIONES[*accion].1;
        let escala = if nombre.len() > 10 { 2 } else { 3 };
        dibujar_texto_i(buffer, x, y + (3 - escala) as i32 * 3, escala,
            t.texto_ventana, nombre);
        let valor = if fila == sel && capturando {
            if ingles { "PRESS A BUTTON..." } else { "PULSA UN BOTON..." }
        } else {
            mando::etiqueta_boton(mandos.mapeo()[*accion])
        };
        let escala = if valor.len() > 10 { 2 } else { 3 };
        dibujar_texto_i(buffer, x + 250, y + (3 - escala) as i32 * 3, escala,
            acento_ventana(), valor);
    }
    let zona = format!("{} {:.2}",
        if ingles { "DEADZONE -/+" } else { "ZONA MUERTA -/+" },
        mandos.zona_muerta());
    dibujar_texto_i(buffer, 180, 545, 2, t.texto_ventana, &zona);
    dibujar_texto_i(buffer, 180, 580, 2, t.texto_ventana,
        if ingles { "ARROWS CHOOSE  ENTER ASSIGN  DEL CLEAR  R RESET  ESC EXIT" }
        else { "FLECHAS ELEGIR  ENTER ASIGNAR  SUPR QUITAR  R RESTABLECER  ESC SALIR" });
    dibujar_texto_i(buffer, 180, 608, 2, t.texto_ventana,
        if ingles { "STICKS ARE ANALOG IN N64 PS1 PSP GAMECUBE AND MORE" }
        else { "LOS STICKS SON ANALOGICOS EN N64 PS1 PSP GAMECUBE Y MAS" });
}

fn ventana_vintage(buffer: &mut [u32], x: i32, y: i32, w: i32, h: i32, titulo: &str, activa: bool) {
    let t = tema();
    // Nombres originales largos (Super Nintendo Entertainment
    // System) en escala 1 para que nunca se recorten en la barra.
    let escala_titulo = if titulo.len() as i32 * 12 > w - 48 { 1 } else { 2 };
    let y_titulo = if escala_titulo == 1 { 12 } else { 8 };
    let borde = if activa { t.borde } else { t.borde_inactivo };
    let cuerpo = if activa { t.cuerpo } else { t.cuerpo_inactivo };
    let barra = if activa { t.barra } else { t.barra_inactiva };
    match t.estilo {
        Estilo::Xp => {
            // Sombra, marco azul, barra degradada con brillo, X roja
            rect_alpha(buffer, x + 6, y + 8, w, h, 0x1a3a5a, 90);
            rectangulo_i(buffer, x, y, w, h, borde);
            degradado_v(buffer, x, y, w, 30, if activa { 0x5a9bf5 } else { 0xa8c4e8 },
                        if activa { 0x1c4fb8 } else { 0x7a9cc6 });
            rectangulo_i(buffer, x + 2, y + 2, w - 4, 3, 0x9fc4f7);
            rectangulo_i(buffer, x + 3, y + 30, w - 6, h - 33, cuerpo);
            dibujar_texto_i(buffer, x + 11, y + y_titulo + 1, escala_titulo, 0x1c3a6a, titulo);
            dibujar_texto_i(buffer, x + 10, y + y_titulo, escala_titulo, t.titulo, titulo);
            degradado_v(buffer, x + w - 30, y + 5, 22, 21, 0xf2a08a, 0xc84a32);
            rectangulo_i(buffer, x + w - 30, y + 5, 22, 2, 0xffd8c8);
            dibujar_texto_i(buffer, x + w - 24, y + 8, 2, 0xffffff, "X");
        }
        Estilo::Cristal => {
            // Cristal esmerilado: difumina lo de atras y velo blanco
            difuminar(buffer, x, y, w, h);
            rect_alpha(buffer, x, y, w, h, 0xffffff, if activa { 120 } else { 90 });
            rect_alpha(buffer, x, y, w, 2, 0xffffff, 220);
            rect_alpha(buffer, x, y + h - 2, w, 2, 0xffffff, 140);
            rect_alpha(buffer, x, y, 2, h, 0xffffff, 180);
            rect_alpha(buffer, x + w - 2, y, 2, h, 0xffffff, 140);
            rect_alpha(buffer, x, y, w, 30, 0xffffff, 90);
            // Brillo diagonal
            for i in 0..w.min(220) {
                rect_alpha(buffer, x + i, y + 2, 2, 26 - i / 12, 0xffffff, 60);
            }
            dibujar_texto_i(buffer, x + 12, y + y_titulo + 1, escala_titulo, t.titulo, titulo);
            circulo(buffer, x + w - 20, y + 15, 10, t.boton_x, 230);
            dibujar_texto_i(buffer, x + w - 26, y + 9, 2, 0xffffff, "X");
        }
        Estilo::Dark => {
            // Cybersigilism: caja negra con marco de picos cromados
            rectangulo_i(buffer, x, y, w, h, 0x000000);
            degradado_v(buffer, x + 2, y + 30, w - 4, h - 32,
                        if activa { 0x383838 } else { 0x2a2a2a },
                        if activa { 0x1e1e1e } else { 0x181818 });
            rectangulo_i(buffer, x + 2, y + 2, w - 4, 28, 0x161616);
            linea_cromo(buffer, x + 2, y + 30, x + w - 2, y + 30, 1);
            marco_sigil(buffer, x, y, w, h, activa);
            rectangulo_i(buffer, x + 8, y + 5, (titulo.len() as i32) * 6 * escala_titulo as i32 + 14, 22, 0x000000);
            dibujar_texto_i(buffer, x + 16, y + y_titulo + 1, escala_titulo, t.titulo, titulo);
            rectangulo_i(buffer, x + w - 28, y + 6, 20, 20, 0x000000);
            linea_cromo(buffer, x + w - 28, y + 6, x + w - 8, y + 6, 1);
            linea_cromo(buffer, x + w - 28, y + 26, x + w - 8, y + 26, 1);
            dibujar_texto_i(buffer, x + w - 22, y + 9, 2, 0xffffff, "X");
        }
        Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico => {
            panel_ultra(buffer, x, y, w, h, activa);
            let escala = if titulo.len() as i32 * 12 > w - 56 { 1 } else { 2 };
            texto_centrado(buffer, x + w / 2, y + if escala == 1 { 13 } else { 10 }, escala, t.titulo, titulo);
            if w > 500 {
                circulo(buffer, x + w - 22, y + 17, 9, t.boton_x, 235);
                dibujar_texto_i(buffer, x + w - 27, y + 11, 2, 0xffffff, "X");
            }
        }
        Estilo::Normal => {
            rectangulo_i(buffer, x, y, w, h, borde);
            rectangulo_i(buffer, x + 3, y + 3, w - 6, h - 6, cuerpo);
            rectangulo_i(buffer, x + 3, y + 3, w - 6, 26, barra);
            dibujar_texto_i(buffer, x + 10, y + y_titulo, escala_titulo, t.titulo, titulo);
            rectangulo_i(buffer, x + w - 28, y + 6, 20, 20, t.boton_x);
            dibujar_texto_i(buffer, x + w - 22, y + 9, 2, t.texto_boton_x, "X");
        }
    }
}

fn rectangulo_i(buffer: &mut [u32], x0: i32, y0: i32, w: i32, h: i32, color: u32) {
    let (xa, xb) = (x0.max(0), (x0 + w).min(ANCHO as i32));
    let (ya, yb) = (y0.max(0), (y0 + h).min(ALTO as i32));
    if xa >= xb || ya >= yb { return; }
    for y in ya..yb {
        buffer[y as usize * ANCHO + xa as usize..y as usize * ANCHO + xb as usize]
            .fill(color);
    }
}

// Nombre/correo de la cuenta a mayusculas sin acentos, que es lo que
// la fuente 5x7 sabe dibujar.
fn texto_pantalla(texto: &str) -> String {
    texto.chars().map(|c| match c {
        'á' | 'à' | 'ä' | 'Á' | 'À' | 'Ä' => 'A',
        'é' | 'è' | 'ë' | 'É' | 'È' | 'Ë' => 'E',
        'í' | 'ì' | 'ï' | 'Í' | 'Ì' | 'Ï' => 'I',
        'ó' | 'ò' | 'ö' | 'Ó' | 'Ò' | 'Ö' => 'O',
        'ú' | 'ù' | 'ü' | 'Ú' | 'Ù' | 'Ü' => 'U',
        'ñ' | 'Ñ' => 'N',
        otro => otro.to_ascii_uppercase(),
    }).collect()
}

fn dibujar_texto_i(buffer: &mut [u32], x: i32, y: i32, escala: usize, color: u32, texto: &str) {
    if x >= 0 && y >= 0 {
        dibujar_texto(buffer, x as usize, y as usize, escala, color, texto);
    }
}
// ---- Dibujo por estilo de tema (XP, cristal, dark, calculadora) ----
// Texto legible sobre un fondo de acento: negro si el acento es claro
// (Dark/Cristal tienen acento blanco), blanco si es oscuro.
fn texto_sobre(fondo: u32) -> u32 {
    let lum = 0.299 * ((fondo >> 16) & 0xff) as f32
        + 0.587 * ((fondo >> 8) & 0xff) as f32
        + 0.114 * (fondo & 0xff) as f32;
    if lum > 140.0 { 0x111111 } else { 0xffffff }
}

fn mezclar_color(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u32, y: u32| (x as f32 + (y as f32 - x as f32) * t) as u32;
    (m((a >> 16) & 0xff, (b >> 16) & 0xff) << 16)
        | (m((a >> 8) & 0xff, (b >> 8) & 0xff) << 8)
        | m(a & 0xff, b & 0xff)
}

fn pixel(buffer: &mut [u32], x: i32, y: i32, color: u32) {
    if x >= 0 && y >= 0 && (x as usize) < ANCHO && (y as usize) < ALTO {
        buffer[y as usize * ANCHO + x as usize] = color;
    }
}

fn pixel_alpha(buffer: &mut [u32], x: i32, y: i32, color: u32, alfa: u32) {
    if x >= 0 && y >= 0 && (x as usize) < ANCHO && (y as usize) < ALTO {
        let i = y as usize * ANCHO + x as usize;
        let a = alfa.min(255);
        if a >= 255 { buffer[i] = color; return; }
        let fondo = buffer[i];
        let inv = 255 - a;
        // >>8 en vez de /255: misma mezcla a ojo, sin divisiones
        let r = (((fondo >> 16) & 0xff) * inv + ((color >> 16) & 0xff) * a + 128) >> 8;
        let g = (((fondo >> 8) & 0xff) * inv + ((color >> 8) & 0xff) * a + 128) >> 8;
        let b = ((fondo & 0xff) * inv + (color & 0xff) * a + 128) >> 8;
        buffer[i] = (r << 16) | (g << 8) | b;
    }
}

fn rect_alpha(buffer: &mut [u32], x0: i32, y0: i32, w: i32, h: i32, color: u32, alfa: u32) {
    if alfa >= 255 { rectangulo_i(buffer, x0, y0, w, h, color); return; }
    let (xa, xb) = (x0.max(0), (x0 + w).min(ANCHO as i32));
    let (ya, yb) = (y0.max(0), (y0 + h).min(ALTO as i32));
    for y in ya..yb { for x in xa..xb { pixel_alpha(buffer, x, y, color, alfa); } }
}

fn degradado_v(buffer: &mut [u32], x0: i32, y0: i32, w: i32, h: i32, arriba: u32, abajo: u32) {
    for dy in 0..h {
        let c = mezclar_color(arriba, abajo, dy as f32 / h.max(1) as f32);
        rectangulo_i(buffer, x0, y0 + dy, w, 1, c);
    }
}

fn circulo(buffer: &mut [u32], cx: i32, cy: i32, r: i32, color: u32, alfa: u32) {
    for y in cy - r..=cy + r {
        for x in cx - r..=cx + r {
            if (x - cx) * (x - cx) + (y - cy) * (y - cy) <= r * r {
                if alfa >= 255 { pixel(buffer, x, y, color); } else { pixel_alpha(buffer, x, y, color, alfa); }
            }
        }
    }
}

fn elipse(buffer: &mut [u32], cx: i32, cy: i32, rx: i32, ry: i32, color: u32, alfa: u32) {
    for y in cy - ry..=cy + ry {
        for x in cx - rx..=cx + rx {
            let dx = (x - cx) as f32 / rx.max(1) as f32;
            let dy = (y - cy) as f32 / ry.max(1) as f32;
            if dx * dx + dy * dy <= 1.0 { pixel_alpha(buffer, x, y, color, alfa); }
        }
    }
}

// ---- Ultra Oxido: cristal oscuro premium ----
fn dentro_redondeado(x: i32, y: i32, x0: i32, y0: i32, w: i32, h: i32, r: i32) -> bool {
    if x < x0 || y < y0 || x >= x0 + w || y >= y0 + h { return false; }
    let cx = if x < x0 + r { x0 + r } else if x >= x0 + w - r { x0 + w - r - 1 } else { x };
    let cy = if y < y0 + r { y0 + r } else if y >= y0 + h - r { y0 + h - r - 1 } else { y };
    (x - cx) * (x - cx) + (y - cy) * (y - cy) <= r * r
}
// Distancia con signo al borde de un rectangulo redondeado: negativa
// adentro, positiva afuera. Sirve para suavizar las esquinas curvas
// (antialias) en vez de la escalera dura de pixeles.
fn distancia_redondeado(px: i32, py: i32, x: i32, y: i32, w: i32, h: i32, r: i32) -> f32 {
    let cx = x as f32 + w as f32 / 2.0;
    let cy = y as f32 + h as f32 / 2.0;
    let qx = (px as f32 + 0.5 - cx).abs() - (w as f32 / 2.0 - r as f32);
    let qy = (py as f32 + 0.5 - cy).abs() - (h as f32 / 2.0 - r as f32);
    let fuera = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    fuera + qx.max(qy).min(0.0) - r as f32
}
fn cobertura_redondeado(px: i32, py: i32, x: i32, y: i32, w: i32, h: i32, r: i32) -> f32 {
    (0.5 - distancia_redondeado(px, py, x, y, w, h, r)).clamp(0.0, 1.0)
}
fn rect_redondeado(buffer: &mut [u32], x: i32, y: i32, w: i32, h: i32, r: i32, color: u32, alfa: u32) {
    rect_redondeado_hueco(buffer, x, y, w, h, r, color, alfa, None);
}
fn rect_redondeado_hueco(buffer: &mut [u32], x: i32, y: i32, w: i32, h: i32, r: i32,
                         color: u32, alfa: u32, hueco: Option<(i32, i32, i32, i32)>) {
    if w <= 0 || h <= 0 || alfa == 0 { return; }
    let r = r.clamp(0, (w / 2).min(h / 2));
    // Cruz interior con cobertura 1: filas centrales a todo ancho y
    // franjas superior/inferior entre esquinas.
    let zonas = [
        (x, y + r, w, h - 2 * r),
        (x + r, y, w - 2 * r, r),
        (x + r, y + h - r, w - 2 * r, r),
    ];
    for (zx, zy, zw, zh) in zonas {
        if zw <= 0 || zh <= 0 { continue; }
        match hueco {
            None => rect_alpha(buffer, zx, zy, zw, zh, color, alfa),
            Some((hx, hy, hw, hh)) => {
                // Rellenar la zona menos el hueco, por franjas.
                rect_alpha(buffer, zx, zy, zw, (hy - zy).clamp(0, zh), color, alfa);
                let bajo = (hy + hh).max(zy);
                rect_alpha(buffer, zx, bajo, zw, (zy + zh - bajo).max(0), color, alfa);
                let (my, mh) = (zy.max(hy), (zy + zh).min(hy + hh) - zy.max(hy));
                if mh > 0 {
                    rect_alpha(buffer, zx, my, (hx - zx).clamp(0, zw), mh, color, alfa);
                    let der = (hx + hw).max(zx);
                    rect_alpha(buffer, der, my, (zx + zw - der).max(0), mh, color, alfa);
                }
            }
        }
    }
    // Esquinas: unico sitio con antialias de verdad.
    for (cx, cy) in [(x, y), (x + w - r, y), (x, y + h - r), (x + w - r, y + h - r)] {
        for yy in cy..cy + r { for xx in cx..cx + r {
            if let Some((hx, hy, hw, hh)) = hueco {
                if xx >= hx && xx < hx + hw && yy >= hy && yy < hy + hh { continue; }
            }
            let cobertura = cobertura_redondeado(xx, yy, x, y, w, h, r);
            if cobertura > 0.0 {
                let a = (alfa as f32 * cobertura).round() as u32;
                if a > 0 { pixel_alpha(buffer, xx, yy, color, a); }
            }
        }}
    }
}
fn degradado_redondeado(buffer: &mut [u32], x: i32, y: i32, w: i32, h: i32, r: i32, arriba: u32, abajo: u32) {
    if w <= 0 || h <= 0 { return; }
    let r = r.clamp(0, (w / 2).min(h / 2));
    for dy in 0..h {
        let c = mezclar_color(arriba, abajo, dy as f32 / h.max(1) as f32);
        if dy >= r && dy < h - r {
            rectangulo_i(buffer, x, y + dy, w, 1, c);
        } else {
            rectangulo_i(buffer, x + r, y + dy, w - 2 * r, 1, c);
            for xx in (x..x + r).chain(x + w - r..x + w) {
                let cobertura = cobertura_redondeado(xx, y + dy, x, y, w, h, r);
                if cobertura >= 1.0 { pixel(buffer, xx, y + dy, c); }
                else if cobertura > 0.0 {
                    pixel_alpha(buffer, xx, y + dy, c, (cobertura * 255.0).round() as u32);
                }
            }
        }
    }
}
fn panel_ultra(buffer: &mut [u32], x: i32, y: i32, w: i32, h: i32, activa: bool) {
    rect_redondeado_hueco(buffer, x + 5, y + 10, w, h, 22, 0x000000,
        if activa { 120 } else { 80 }, Some((x, y, w, h)));
    if activa {
        // Glow redondeado y suave: muchas capas finas que se apagan,
        // sin el borde cuadrado/escalonado de pocas capas fuertes.
        for g in 1..=10 {
            let alfa = (26.0 * (1.0 - g as f32 / 11.0).powi(2)).round() as u32;
            if alfa > 0 {
                rect_redondeado_hueco(buffer, x - g, y - g, w + g * 2, h + g * 2,
                    22 + g, 0xff7a1a, alfa, Some((x, y, w, h)));
            }
        }
    }
    rect_redondeado_hueco(buffer, x, y, w, h, 22,
        if activa { 0xff9a3d } else { 0x33415e }, 255, Some((x + 2, y + 2, w - 4, h - 4)));
    degradado_redondeado(buffer, x + 2, y + 2, w - 4, h - 4, 20,
        if activa { 0x1d2c4a } else { 0x111b2e },
        if activa { 0x0a1120 } else { 0x080e1a });
    // Brillo de cristal diagonal en la mitad superior, recortado a la
    // curva interior para que no se salga por las esquinas.
    for columna in x + 8..x + w - 8 {
        let avance = (columna - x) as f32 / w.max(1) as f32;
        let alto = ((1.0 - avance) * (h as f32 * 0.34)) as i32;
        for fila in 0..alto {
            if dentro_redondeado(columna, y + 4 + fila, x + 2, y + 2, w - 4, h - 4, 20) {
                pixel_alpha(buffer, columna, y + 4 + fila, 0xffffff, 20);
            }
        }
    }
    // Linea de acento cobre -> rosa siguiendo la curva superior del
    // borde (no recta cortada antes de las esquinas): para cada
    // columna se busca el primer pixel dentro del redondeado y se
    // pinta ahi, desvaneciendo en los extremos de la curva.
    for dx in 2..w - 2 {
        let c = mezclar_color(0xff7a1a, 0xff3d7e, dx as f32 / w.max(1) as f32);
        for dy in 0..24 {
            if cobertura_redondeado(x + dx, y + dy, x, y, w, h, 22) > 0.5 {
                let borde = (dx.min(w - dx) as f32 / 22.0).clamp(0.0, 1.0);
                let alfa = (235.0 * borde).round() as u32;
                pixel_alpha(buffer, x + dx, y + dy + 1, c, alfa);
                pixel_alpha(buffer, x + dx, y + dy + 2, c, alfa / 2);
                break;
            }
        }
    }
}
fn texto_centrado(buffer: &mut [u32], cx: i32, y: i32, escala: usize, color: u32, texto: &str) {
    let ancho = texto.chars().count() as i32 * 6 * escala as i32;
    dibujar_texto_i(buffer, cx - ancho / 2, y, escala, color, texto);
}
fn linea_alpha(buffer: &mut [u32], x0: i32, y0: i32, x1: i32, y1: i32, color: u32, alfa: u32) {
    let pasos = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    for i in 0..=pasos {
        pixel_alpha(buffer, x0 + (x1 - x0) * i / pasos, y0 + (y1 - y0) * i / pasos, color, alfa);
    }
}
fn flecha_ultra(buffer: &mut [u32], cx: i32, cy: i32, direccion: i32) {
    circulo(buffer, cx, cy, 25, 0x121c30, 210);
    circulo(buffer, cx, cy, 25, 0xff9a3d, 55);
    for d in -10i32..=10 {
        let x = cx + direccion * (10 - d.abs() / 2);
        linea_alpha(buffer, x, cy + d, x + direccion * 3, cy + d, 0xffffff, 230);
    }
}




// ---- Cybersigilism: picos cromados plateados sobre negro ----
// Linea gruesa con brillo cromado (claro arriba, oscuro abajo).
fn linea_cromo(buffer: &mut [u32], x0: i32, y0: i32, x1: i32, y1: i32, grosor: i32) {
    let pasos = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    for i in 0..=pasos {
        let x = x0 + (x1 - x0) * i / pasos;
        let y = y0 + (y1 - y0) * i / pasos;
        for dy in -grosor..=grosor {
            for dx in -grosor..=grosor {
                if dx * dx + dy * dy <= grosor * grosor {
                    let c = if dy < -grosor / 2 { 0xffffff } else if dy < 0 { 0xe8e8e8 }
                            else if dy == 0 { 0xa8a8a8 } else { 0x333333 };
                    pixel(buffer, x + dx, y + dy, c);
                }
            }
        }
    }
}

// Pico afilado curvo: dos curvas que se juntan en la punta, con vena central.
fn pico_cromo(buffer: &mut [u32], bx: i32, by: i32, tx: i32, ty: i32, ancho: i32, curva: i32) {
    let pasos = 40;
    let mut prev_l = (bx - ancho, by);
    let mut prev_r = (bx + ancho, by);
    let mut prev_c = (bx, by);
    for i in 1..=pasos {
        let t = i as f32 / pasos as f32;
        let cx = bx as f32 + (tx - bx) as f32 * t + curva as f32 * (t * (1.0 - t)) * 2.0;
        let cy = by as f32 + (ty - by) as f32 * t;
        let w = ancho as f32 * (1.0 - t).powf(1.4);
        // perpendicular aproximada
        let (dx, dy) = ((tx - bx) as f32, (ty - by) as f32);
        let len = (dx * dx + dy * dy).sqrt().max(1.0);
        let (px, py) = (-dy / len, dx / len);
        let l = ((cx + px * w) as i32, (cy + py * w) as i32);
        let r = ((cx - px * w) as i32, (cy - py * w) as i32);
        let c = (cx as i32, cy as i32);
        // relleno entre bordes
        linea_cromo(buffer, l.0, l.1, r.0, r.1, 1);
        linea_cromo(buffer, prev_l.0, prev_l.1, l.0, l.1, 2);
        linea_cromo(buffer, prev_r.0, prev_r.1, r.0, r.1, 2);
        linea_cromo(buffer, prev_c.0, prev_c.1, c.0, c.1, 1);
        prev_l = l; prev_r = r; prev_c = c;
    }
}

// Marco sigilista: picos pequenos, separados de esquinas/botones/textos.
// Fluyen por el centro de cada borde, hacia afuera, sin cruzarse.
fn marco_sigil(buffer: &mut [u32], x: i32, y: i32, w: i32, h: i32, grande: bool) {
    let largo = if grande { 36 } else { 30 };
    // Bordes horizontales: solo zona central, lejos de titulo y boton X.
    let mut px = x + 118;
    while px < x + w - 118 {
        pico_cromo(buffer, px, y, px + 12, y - largo, 5, 8);
        pico_cromo(buffer, px, y + h, px - 12, y + h + largo, 5, -8);
        px += 230;
    }
    // Bordes verticales: solo zona central, lejos de esquinas.
    let mut py = y + 118;
    while py < y + h - 118 {
        pico_cromo(buffer, x, py, x - largo, py + 12, 5, 8);
        pico_cromo(buffer, x + w, py, x + w + largo, py - 12, 5, -8);
        py += 250;
    }
    // Un picote grande por esquina, hacia afuera en diagonal, sin cruzarse
    // ni tapar el interior, el titulo o el boton X.
    for (cx, cy, sx, sy) in [(x, y, -1, -1), (x + w, y, 1, -1), (x, y + h, -1, 1), (x + w, y + h, 1, 1)] {
        pico_cromo(buffer, cx, cy, cx + sx * 42, cy + sy * 42, 6, sx * 10);
        circulo(buffer, cx, cy, 3, 0xe8e8e8, 255);
    }
    linea_cromo(buffer, x, y, x + w, y, 1);
    linea_cromo(buffer, x, y + h, x + w, y + h, 1);
    linea_cromo(buffer, x, y, x, y + h, 1);
    linea_cromo(buffer, x + w, y, x + w, y + h, 1);
}

// Estrella cromada de 4 puntas y cruz plateada para el fondo negro.
fn estrella_cromo(buffer: &mut [u32], cx: i32, cy: i32, r: i32) {
    pico_cromo(buffer, cx, cy, cx, cy - r, 2, 2);
    pico_cromo(buffer, cx, cy, cx, cy + r, 2, -2);
    pico_cromo(buffer, cx, cy, cx - r, cy, 2, 2);
    pico_cromo(buffer, cx, cy, cx + r, cy, 2, -2);
    circulo(buffer, cx, cy, 3, 0xffffff, 255);
}

fn cruz_cromo(buffer: &mut [u32], cx: i32, cy: i32, r: i32) {
    linea_cromo(buffer, cx, cy - r, cx, cy + r, 2);
    linea_cromo(buffer, cx - r * 2 / 3, cy - r / 3, cx + r * 2 / 3, cy - r / 3, 2);
    pico_cromo(buffer, cx, cy - r, cx, cy - r - 7, 2, 2);
    pico_cromo(buffer, cx, cy + r, cx, cy + r + 7, 2, -2);
}






// Blur de caja sobre una region ya dibujada: simula el cristal esmerilado.
fn difuminar(buffer: &mut [u32], x0: i32, y0: i32, w: i32, h: i32) {
    let copia = buffer.to_vec();
    let radio = 9i32;
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            if x < 0 || y < 0 || x as usize >= ANCHO || y as usize >= ALTO { continue; }
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            let mut yy = y - radio;
            while yy <= y + radio {
                let mut xx = x - radio;
                while xx <= x + radio {
                    if xx >= 0 && yy >= 0 && (xx as usize) < ANCHO && (yy as usize) < ALTO {
                        let p = copia[yy as usize * ANCHO + xx as usize];
                        r += (p >> 16) & 0xff; g += (p >> 8) & 0xff; b += p & 0xff; n += 1;
                    }
                    xx += 6;
                }
                yy += 6;
            }
            if n > 0 {
                buffer[y as usize * ANCHO + x as usize] = ((r / n) << 16) | ((g / n) << 8) | (b / n);
            }
        }
    }
}

fn dibujar_fondo(buffer: &mut [u32], tiempo: f32) {
    let t = tema();
    match t.estilo {
        Estilo::Normal => {
            for p in buffer.iter_mut() { *p = t.fondo; }
            let desliza = ((tiempo * 6.0) as i32).rem_euclid(32);
            let mut x = desliza - 32;
            while x < ANCHO as i32 { rectangulo_i(buffer, x, 0, 1, ALTO as i32, t.rejilla); x += 32; }
            let mut y = (desliza / 2) - 32;
            while y < ALTO as i32 { rectangulo_i(buffer, 0, y, ANCHO as i32, 1, t.rejilla); y += 32; }
            let flota = (tiempo * 1.6).sin() * 3.0;
            corazon(buffer, ANCHO as i32 - 180, 35 + flota as i32, 5);
            corazon(buffer, ANCHO as i32 - 130, 35 - flota as i32, 5);
            estrella(buffer, ANCHO as i32 - 80, 35 + flota as i32, 5);
        }
        Estilo::Xp => {
            // Cielo azul degradado, sol, nubes y la colina verde clasica
            degradado_v(buffer, 0, 0, ANCHO as i32, ALTO as i32, 0x3a7bd5, 0xbfe3f7);
            circulo(buffer, 1120, 110, 90, 0xfff6c8, 70);
            circulo(buffer, 1120, 110, 45, 0xfffbe0, 200);
            for (cx, cy, rx) in [(220, 110, 130), (300, 95, 90), (760, 80, 110), (980, 180, 80), (140, 230, 70)] {
                let cx = ((cx + (tiempo * 9.0) as i32) % (ANCHO as i32 + 320)) - 160;
                elipse(buffer, cx, cy, rx, 26, 0xffffff, 190);
                elipse(buffer, cx + 40, cy - 16, rx / 2, 22, 0xffffff, 190);
            }
            for x in 0..ANCHO as i32 {
                let fx = x as f32 / ANCHO as f32;
                let lejana = 470.0 + 60.0 * (fx - 0.75) * (fx - 0.75) * 4.0 - 40.0 * fx;
                for y in lejana as i32..ALTO as i32 {
                    pixel(buffer, x, y, mezclar_color(0x7ab648, 0x4a8a28, (y as f32 - lejana) / 250.0));
                }
                let cercana = 560.0 + 130.0 * (fx - 0.25) * (fx - 0.25) * 3.0;
                for y in cercana as i32..ALTO as i32 {
                    pixel(buffer, x, y, mezclar_color(0x8fce4e, 0x3f7d1e, (y as f32 - cercana) / 180.0));
                }
            }
        }
        Estilo::Cristal => {
            // Degradado suave con manchas de color difusas, tipo fondo de iPhone
            degradado_v(buffer, 0, 0, ANCHO as i32, ALTO as i32, 0x7fb2e8, 0xc9a8e8);
            for (i, (cx, cy, r, c)) in [(220, 150, 260, 0xffb3d9), (1060, 130, 300, 0x9fe8ff),
                                   (640, 620, 340, 0xa8ffd8), (180, 600, 240, 0xffe3a8),
                                   (1120, 560, 260, 0xd8b3ff)].iter().enumerate() {
                let deriva = ((tiempo * 0.35 + i as f32 * 1.7).sin() * 18.0) as i32;
                circulo(buffer, cx + deriva, cy - deriva / 2, *r, *c, 90);
                circulo(buffer, cx + deriva, cy - deriva / 2, r / 2, *c, 90);
            }
        }
        Estilo::Dark => {
            // Negro puro, borde cromado fino, picotes en esquinas y
            // estrellas/cruces, como estaba antes de la imagen de fondo.
            for p in buffer.iter_mut() { *p = 0x000000; }
            linea_cromo(buffer, 18, 16, ANCHO as i32 - 18, 16, 1);
            linea_cromo(buffer, 18, ALTO as i32 - 64, ANCHO as i32 - 18, ALTO as i32 - 64, 1);
            linea_cromo(buffer, 18, 16, 18, ALTO as i32 - 64, 1);
            linea_cromo(buffer, ANCHO as i32 - 18, 16, ANCHO as i32 - 18, ALTO as i32 - 64, 1);
            for (cx, cy, sx, sy) in [(18, 16, -1, -1), (ANCHO as i32 - 18, 16, 1, -1),
                                     (18, ALTO as i32 - 64, -1, 1), (ANCHO as i32 - 18, ALTO as i32 - 64, 1, 1)] {
                pico_cromo(buffer, cx, cy, cx + sx * 46, cy + sy * 46, 6, sx * 10);
            }
            let mut px = 150;
            while px < ANCHO as i32 - 150 {
                pico_cromo(buffer, px, 16, px + 10, -14, 5, 8);
                pico_cromo(buffer, px, ALTO as i32 - 64, px - 10, ALTO as i32 - 94, 5, -8);
                px += 430;
            }
            let mut py = 170;
            while py < ALTO as i32 - 170 {
                pico_cromo(buffer, 18, py, -14, py + 12, 5, 8);
                pico_cromo(buffer, ANCHO as i32 - 18, py, ANCHO as i32 + 14, py - 12, 5, -8);
                py += 430;
            }
            for (i, (cx, cy, r)) in [(92, 560, 16), (1190, 170, 18), (1150, 560, 15), (640, 62, 13)].iter().enumerate() {
                let pulso = ((tiempo * 1.8 + i as f32 * 1.9).sin() * 2.5) as i32;
                estrella_cromo(buffer, *cx, *cy, (r + pulso).max(8));
            }
            for (i, (cx, cy, r)) in [(62, 380, 17), (1218, 380, 17), (420, 640, 13), (880, 58, 12)].iter().enumerate() {
                let pulso = ((tiempo * 1.4 + i as f32 * 2.3).sin() * 2.0) as i32;
                cruz_cromo(buffer, *cx, *cy, (r + pulso).max(9));
            }
        }
        Estilo::Ultra => {
            degradado_v(buffer, 0, 0, ANCHO as i32, ALTO as i32, 0x101c38, 0x04060d);
            let pulso = 0.5 + 0.5 * (tiempo * 1.3).sin();
            for (cx, cy, rx, ry, c, a) in [
                (640, 90, 520, 210, 0xff7a1a, 7),
                (130, 640, 360, 190, 0x2563eb, 9),
                (1170, 620, 380, 200, 0xb967ff, 8),
                (640, 720, 560, 150, 0xff3d7e, 6),
            ] {
                // Capas concentricas: borde suave, sin ovalo solido
                for capa in 0..7 {
                    let f = 1.0 - capa as f32 / 8.0;
                    elipse(buffer, cx, cy, (rx as f32 * f) as i32, (ry as f32 * f) as i32, c,
                        (a as f32 * (0.7 + pulso * 0.5)) as u32);
                }
            }
            // Estrellas que derivan lento
            for i in 0..90i32 {
                let sx = (i * 173 + 41 + (tiempo * (4.0 + (i % 5) as f32)) as i32).rem_euclid(ANCHO as i32);
                let sy = (i * 97 + 23).rem_euclid(500);
                let brillo = 90 + ((tiempo * 2.0 + i as f32).sin() * 55.0) as i32;
                pixel_alpha(buffer, sx, sy, 0xffffff, brillo.clamp(25, 180) as u32);
                if i % 9 == 0 { pixel_alpha(buffer, sx + 1, sy, 0xffd9b0, 110); }
            }
            // Piso en perspectiva
            for fila in 0..9 {
                let y = 565 + fila * fila * 2 + fila * 4;
                if y < ALTO as i32 { linea_alpha(buffer, 0, y, ANCHO as i32, y, 0x3d5a8a, 70); }
            }
            for k in -8..=8 {
                linea_alpha(buffer, 640 + k * 42, 565, 640 + k * 190, ALTO as i32, 0x3d5a8a, 55);
            }
            // Vineta suave en bordes
            for x in 0..90 {
                rect_alpha(buffer, x, 0, 1, ALTO as i32, 0x000000, (90 - x) as u32 / 2);
                rect_alpha(buffer, ANCHO as i32 - 1 - x, 0, 1, ALTO as i32, 0x000000, (90 - x) as u32 / 2);
            }
        }
        Estilo::Gpu | Estilo::GpuClasico => {
            // Compute shader wgpu real; sin GPU, plasma procedural CPU
            if !gpu::dibujar(buffer, ANCHO, ALTO, tiempo,
                matches!(tema().estilo, Estilo::GpuClasico)) {
                for y in 0..ALTO {
                    for x in 0..ANCHO {
                        let fx = x as f32 / ANCHO as f32;
                        let fy = y as f32 / ALTO as f32;
                        let v = 0.5 + 0.5 * ((fx * 7.0 + tiempo * 0.4).sin()
                            + (fy * 5.0 - tiempo * 0.3).sin()
                            + ((fx + fy) * 9.0).sin()) / 3.0;
                        buffer[y * ANCHO + x] = mezclar_color(0x050914,
                            mezclar_color(0x007a8a, 0xff7a1a, v), v * 0.85);
                    }
                }
            }
        }
    }
}


// Aviso temporal del menu, centrado sobre la barra de tareas.
fn dibujar_aviso_menu(
    buffer: &mut [u32],
    aviso: &Option<(String, std::time::Instant)>,
) {
    if let Some((texto, hasta)) = aviso {
        if std::time::Instant::now() < *hasta {
            let ancho = texto.chars().count() as i32 * 12 + 36;
            rect_alpha(buffer, 640 - ancho / 2, 618, ancho, 34, 0x000000, 200);
            texto_centrado(buffer, 640, 627, 2, 0xffffff, texto);
        }
    }
}

// Aviso de nucleos automaticos al abrir: (hechos, total, fase)
// fase 0 instalando, 1 listos, 2 fallo sin internet. Visible
// siempre que haya algo que decir, sin bloquear el carrusel.
fn dibujar_aviso_auto(
    buffer: &mut [u32],
    estado: &std::sync::Arc<std::sync::Mutex<Option<(usize, usize, u8)>>>,
    ingles: bool,
) {
    let actual = estado.lock().map(|e| *e).unwrap_or(None);
    if let Some((hechos, total, fase)) = actual {
        let texto = match (fase, ingles) {
            (1, false) => "NUCLEOS LISTOS".to_string(),
            (1, true) => "CORES READY".to_string(),
            (2, false) => "SIN INTERNET: NUCLEOS EN LA PROXIMA APERTURA".to_string(),
            (2, true) => "NO INTERNET: CORES ON NEXT LAUNCH".to_string(),
            (_, true) => format!("INSTALLING CORES... {hechos}/{total}"),
            _ => format!("INSTALANDO NUCLEOS... {hechos}/{total}"),
        };
        let ancho = texto.chars().count() as i32 * 12 + 36;
        rect_alpha(buffer, 640 - ancho / 2, 578, ancho, 34, 0x000000, 200);
        texto_centrado(buffer, 640, 587, 2, 0xffffff, &texto);
    }
}

fn dibujar_barra_tareas(buffer: &mut [u32], texto: &str) {
    let t = tema();
    let y0 = ALTO as i32 - 48;
    // Fondo del pie segun tema, sin picos encima de los botones.
    match t.estilo {
        Estilo::Xp => {
            degradado_v(buffer, 0, y0, ANCHO as i32, 48, 0x3c81f0, 0x1c4fb8);
            rectangulo_i(buffer, 0, y0, ANCHO as i32, 2, 0x7fb0f7);
        }
        Estilo::Cristal => {
            difuminar(buffer, 0, y0, ANCHO as i32, 48);
            rect_alpha(buffer, 0, y0, ANCHO as i32, 48, 0xffffff, 140);
            rect_alpha(buffer, 0, y0, ANCHO as i32, 2, 0xffffff, 220);
        }
        Estilo::Dark => {
            rectangulo_i(buffer, 0, y0, ANCHO as i32, 48, 0x000000);
            linea_cromo(buffer, 0, y0, ANCHO as i32, y0, 1);
        }
        Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico => {
            rect_alpha(buffer, 0, y0, ANCHO as i32, 48, 0x0a101f, 225);
            for dx in 0..ANCHO as i32 {
                let c = mezclar_color(0xff7a1a, 0xff3d7e, dx as f32 / ANCHO as f32);
                pixel_alpha(buffer, dx, y0, c, 210);
                pixel_alpha(buffer, dx, y0 + 1, c, 90);
            }
        }
        Estilo::Normal => {
            rectangulo(buffer, 0, ALTO - 48, ANCHO, 48, t.barra_tareas);
            rectangulo(buffer, 0, ALTO - 48, ANCHO, 3, t.borde);
        }
    }
    // Boton START en su propia caja.
    let (start_bg, start_fg) = match t.estilo {
        Estilo::Xp => (0x3d8a1e, 0xffffff),
        Estilo::Dark => (0xffffff, 0x000000),
        Estilo::Cristal => (0xffffff, 0x1c2a3a),
        Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico => (0xff7a1a, 0xffffff),
        Estilo::Normal => (t.barra, t.titulo),
    };
    if matches!(t.estilo, Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico) {
        degradado_v(buffer, 14, y0 + 7, 118, 34, 0xffa03d, 0xe85d04);
    } else if matches!(t.estilo, Estilo::Xp) {
        degradado_v(buffer, 14, y0 + 7, 118, 34, 0x7ac74f, 0x3d8a1e);
    } else {
        rectangulo_i(buffer, 14, y0 + 7, 118, 34, start_bg);
    }
    if matches!(t.estilo, Estilo::Dark) {
        linea_cromo(buffer, 14, y0 + 7, 132, y0 + 7, 1);
        linea_cromo(buffer, 14, y0 + 41, 132, y0 + 41, 1);
    }
    dibujar_texto_i(buffer, 36, y0 + 16, 2, start_fg, "START");
    // Cada accion en su cajita separada: [TECLA] Etiqueta.
    let claves = ["T", "I", "O", "D", "R", "0", "ENTER", "ESC", "TAB", "BORRAR", "BACKSPACE", "FLECHAS", "ARROWS", "CTRL+F", "CTRL+T"];
    let mut x = 148;
    for segmento in texto.split("  ").map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let (clave, etiqueta) = match segmento.split_once(' ') {
            Some((primera, resto)) if claves.contains(&primera) => (Some(primera), resto),
            _ if claves.contains(&segmento) => (Some(segmento), ""),
            _ => (None, segmento),
        };
        let ancho_clave = clave.map(|c| c.len() as i32 * 12 + 16).unwrap_or(0);
        let ancho_etiqueta = if etiqueta.is_empty() { 0 } else { etiqueta.len() as i32 * 12 + 14 };
        let ancho = ancho_clave + ancho_etiqueta + 10;
        if x + ancho > ANCHO as i32 - 10 { break; }
        let (caja_bg, caja_fg, chip_bg, chip_fg) = match t.estilo {
            Estilo::Dark => (0x000000, 0xffffff, 0xffffff, 0x000000),
            Estilo::Cristal => (0xffffff, 0x1c2a3a, 0x1c2a3a, 0xffffff),
            Estilo::Xp => (0x1c4fb8, 0xffffff, 0xffffff, 0x1c4fb8),
            Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico => (0x121c30, 0xffffff, 0xff7a1a, 0xffffff),
            Estilo::Normal => (t.cuerpo, t.texto, t.barra, t.titulo),
        };
        rectangulo_i(buffer, x, y0 + 7, ancho, 34, caja_bg);
        // Borde de la cajita
        let borde_caja = match t.estilo {
            Estilo::Dark => 0xe8e8e8,
            Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico => 0x33415e,
            Estilo::Cristal => 0xffffff,
            _ => t.borde,
        };
        rectangulo_i(buffer, x, y0 + 7, ancho, 2, borde_caja);
        rectangulo_i(buffer, x, y0 + 39, ancho, 2, borde_caja);
        rectangulo_i(buffer, x, y0 + 7, 2, 34, borde_caja);
        rectangulo_i(buffer, x + ancho - 2, y0 + 7, 2, 34, borde_caja);
        let mut tx = x + 5;
        if let Some(c) = clave {
            rectangulo_i(buffer, tx, y0 + 12, ancho_clave, 24, chip_bg);
            dibujar_texto_i(buffer, tx + 8, y0 + 16, 2, chip_fg, c);
            tx += ancho_clave + 7;
        }
        if !etiqueta.is_empty() {
            dibujar_texto_i(buffer, tx, y0 + 16, 2, caja_fg, etiqueta);
        }
        x += ancho + 14;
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


struct Imagen { ancho: u32, alto: u32, pixeles: Vec<u8>, recorte: (u32, u32, u32, u32) }

fn cargar_imagen(ruta: &Path) -> Option<Imagen> {
    let img = image::open(ruta).ok()?.to_rgba8();
    let (ancho, alto) = img.dimensions();
    let pixeles = img.into_raw();
    let (mut x0, mut y0, mut x1, mut y1) = (ancho, alto, 0u32, 0u32);
    for y in 0..alto { for x in 0..ancho {
        if pixeles[((y * ancho + x) * 4 + 3) as usize] >= 16 {
            x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x + 1); y1 = y1.max(y + 1);
        }
    }}
    let recorte = if x1 > x0 && y1 > y0 { (x0, y0, x1, y1) } else { (0, 0, ancho, alto) };
    Some(Imagen { ancho, alto, pixeles, recorte })
}

fn arte_para(carpeta: &str) -> Option<Imagen> {
    // Arte por consola (no por nucleo): Wii y GameCube comparten Dolphin,
    // Game Gear comparte Genesis Plus GX, etc. Pixel art de Pecas primero;
    // el arte anterior queda como respaldo sin borrar.
    let slug = carpeta.strip_prefix("juegos/").unwrap_or(carpeta);
    let pixel = format!("arte/pixel-{slug}.png");
    if let Some(img) = cargar_imagen(&rutas::en_base(&pixel)) {
        return Some(img);
    }
    let respaldo = match slug {
        "arcade" => "arte/mame.png",
        "psx" => "arte/psx.png",
        "vita" => "arte/vita.png",
        otro => return cargar_imagen(&rutas::en_base(&format!("arte/{otro}.png"))),
    };
    cargar_imagen(&rutas::en_base(respaldo))
}

fn dibujar_imagen(buffer: &mut [u32], img: &Imagen, cx: i32, cy: i32, tamano: i32, recuadro: Option<(i32, i32, i32, i32)>) {
    // Recorta al contenido real (sin el margen transparente del PNG) y
    // lo ajusta centrado al area, para que ninguna consola se vea chica.
    let (rx0, ry0, rx1, ry1) = img.recorte;
    let (rw, rh) = ((rx1 - rx0) as f32, (ry1 - ry0) as f32);
    let caja_w = tamano as f32;
    let caja_h = tamano as f32 * 1.18;
    let escala = (caja_w / rw).min(caja_h / rh);
    let dw = (rw * escala) as i32;
    let dh = (rh * escala) as i32;
    let x0 = cx - dw / 2;
    let y0 = cy - dh / 2;
    // Contraste suave: solo las consolas muy blancas (Wii U, PS Vita, Wii,
    // Dreamcast, Game Boy) llevan fondo a todo el recuadro de la tarjeta,
    // apenas un poco mas oscuro que el cuerpo, en temas claros.
    if let Some((px, py, pw, ph)) = recuadro {
        let cuerpo = tema().cuerpo;
        let luminancia = (((cuerpo >> 16) & 0xff) * 3 + ((cuerpo >> 8) & 0xff) * 6 + (cuerpo & 0xff)) / 10;
        if luminancia > 165 {
            let (mut suma, mut cuenta, mut blancos) = (0u64, 0u64, 0u64);
            let mut i = 0usize;
            while i + 3 < img.pixeles.len() {
                let (r, g, b, a) = (img.pixeles[i] as u64, img.pixeles[i+1] as u64, img.pixeles[i+2] as u64, img.pixeles[i+3]);
                if a > 128 {
                    suma += (r * 3 + g * 6 + b) / 10;
                    cuenta += 1;
                    if r > 225 && g > 225 && b > 225 { blancos += 1; }
                }
                i += 16;
            }
            let muy_blanca = cuenta > 0 && suma / cuenta > 170 && blancos * 100 / cuenta > 30;
            if muy_blanca {
                let oscurecer = |c: u32, f: u32| {
                    let r = ((c >> 16) & 0xff) * f / 100;
                    let g = ((c >> 8) & 0xff) * f / 100;
                    let b = (c & 0xff) * f / 100;
                    (r << 16) | (g << 8) | b
                };
                degradado_v(buffer, px, py, pw, ph, oscurecer(cuerpo, 84), oscurecer(cuerpo, 76));
            }
        }
    }
    // Columna fuente de cada dx, calculada una vez (antes era una
    // division flotante por pixel y por tarjeta).
    let columnas: Vec<u32> = (0..dw)
        .map(|dx| (rx0 + (dx as f32 / escala) as u32).min(img.ancho - 1))
        .collect();
    for dy in 0..dh {
        let y = y0 + dy;
        if y < 0 || y as usize >= ALTO { continue; }
        let sy = (ry0 + (dy as f32 / escala) as u32).min(img.alto - 1);
        let fila_src = (sy * img.ancho * 4) as usize;
        let fila_dst = y as usize * ANCHO;
        for (dx, &sx) in columnas.iter().enumerate() {
            let x = x0 + dx as i32;
            if x < 0 || x as usize >= ANCHO { continue; }
            let i = fila_src + (sx * 4) as usize;
            let a = img.pixeles[i + 3] as u32;
            if a < 16 { continue; }
            let (r, g, b) = (img.pixeles[i] as u32, img.pixeles[i + 1] as u32,
                             img.pixeles[i + 2] as u32);
            if a >= 255 {
                buffer[fila_dst + x as usize] = (r << 16) | (g << 8) | b;
            } else {
                let fondo = buffer[fila_dst + x as usize];
                let mezclar = |frente: u32, atras: u32| (frente * a + atras * (255 - a) + 128) >> 8;
                buffer[fila_dst + x as usize] = (mezclar(r, (fondo >> 16) & 0xff) << 16)
                    | (mezclar(g, (fondo >> 8) & 0xff) << 8)
                    | mezclar(b, fondo & 0xff);
            }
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
                    // Fuera metadatos que no son juegos (gamelist.xml
                    // contaba como juego 61 en Jaguar).
                    let ext = ruta
                        .extension()
                        .map(|e| e.to_string_lossy().to_lowercase())
                        .unwrap_or_default();
                    let no_es_juego = matches!(
                        ext.as_str(),
                        "xml" | "txt" | "md" | "png" | "jpg" | "jpeg" | "gif"
                            | "srm" | "state" | "bak" | "rtc" | "nfo" | "diz"
                    );
                    if !nombre_archivo.starts_with('.') && !no_es_juego {
                        juegos.push(nombre_archivo.to_string());
                    }
                }
            }
        }
    }
    juegos.sort();
    juegos
}

// --- Favoritos: juegos marcados de cualquier consola ---
// Se guardan en favoritos.txt (carpeta de datos, fuera de git), una
// linea por juego: carpeta<TAB>archivo. Al lanzar desde Favoritos se
// usa la cadena de nucleos de la consola real de cada juego.
fn cargar_favoritos() -> Vec<(String, String)> {
    let mut lista: Vec<(String, String)> = Vec::new();
    if let Ok(texto) = std::fs::read_to_string(rutas::en_datos("favoritos.txt")) {
        for linea in texto.lines() {
            if let Some((carpeta, juego)) = linea.split_once('\t') {
                let entrada = (carpeta.trim().to_string(), juego.trim().to_string());
                // Solo entradas que siguen existiendo, sin duplicados.
                if entrada.0.starts_with("juegos/")
                    && rutas::en_base(&format!("{}/{}", entrada.0, entrada.1)).is_file()
                    && !lista.contains(&entrada)
                {
                    lista.push(entrada);
                }
            }
        }
    }
    lista
}

fn guardar_favoritos(favoritos: &[(String, String)]) {
    let texto: String = favoritos
        .iter()
        .map(|(c, j)| format!("{c}\t{j}\n"))
        .collect();
    let destino = rutas::en_datos("favoritos.txt");
    let temporal = rutas::en_datos("favoritos.txt.tmp");
    if std::fs::write(&temporal, texto).is_ok() {
        std::fs::rename(&temporal, &destino).ok();
    }
}

fn es_favorito(favoritos: &[(String, String)], carpeta: &str, juego: &str) -> bool {
    favoritos.iter().any(|(c, j)| c == carpeta && j == juego)
}

// --- Recientes: ultimos juegos jugados de cualquier consola ---
// Mismo formato que favoritos.txt (carpeta<TAB>archivo en la carpeta
// de datos), el mas reciente primero, sin duplicados y con tope.
const MAX_RECIENTES: usize = 20;

fn cargar_recientes() -> Vec<(String, String)> {
    let mut lista: Vec<(String, String)> = Vec::new();
    if let Ok(texto) = std::fs::read_to_string(rutas::en_datos("recientes.txt")) {
        for linea in texto.lines() {
            if let Some((carpeta, juego)) = linea.split_once('\t') {
                let entrada = (carpeta.trim().to_string(), juego.trim().to_string());
                if entrada.0.starts_with("juegos/")
                    && rutas::en_base(&format!("{}/{}", entrada.0, entrada.1)).is_file()
                    && !lista.contains(&entrada)
                {
                    lista.push(entrada);
                }
            }
        }
    }
    lista.truncate(MAX_RECIENTES);
    lista
}

fn guardar_recientes(recientes: &[(String, String)]) {
    let texto: String = recientes
        .iter()
        .map(|(c, j)| format!("{c}\t{j}\n"))
        .collect();
    let destino = rutas::en_datos("recientes.txt");
    let temporal = rutas::en_datos("recientes.txt.tmp");
    if std::fs::write(&temporal, texto).is_ok() {
        std::fs::rename(&temporal, &destino).ok();
    }
}

// El mas reciente primero, sin duplicados y con tope.
fn registrar_en_recientes(
    recientes: &mut Vec<(String, String)>,
    carpeta: &str,
    juego: &str,
) {
    recientes.retain(|(c, j)| !(c == carpeta && j == juego));
    recientes.insert(0, (carpeta.to_string(), juego.to_string()));
    recientes.truncate(MAX_RECIENTES);
}

/// Nombre visible de una tarjeta: Favoritos se traduce, el resto no.
fn nombre_tarjeta(consola: &Consola, ingles: bool) -> String {
    if consola.carpeta == "favoritos" && ingles {
        "Favorites".to_string()
    } else if consola.carpeta == "recientes" && ingles {
        "Recent".to_string()
    } else {
        consola.nombre.clone()
    }
}

/// Juegos del selector como (carpeta real, archivo): en una consola
/// todos comparten carpeta; en Favoritos cada uno trae la suya.
fn juegos_de_tarjeta(
    cache: &mut CacheSelector,
    consola: &Consola,
    favoritos: &[(String, String)],
    recientes: &[(String, String)],
) -> Vec<(String, String)> {
    if consola.carpeta == "favoritos" {
        favoritos.to_vec()
    } else if consola.carpeta == "recientes" {
        recientes.to_vec()
    } else {
        cache
            .juegos(consola.carpeta)
            .into_iter()
            .map(|j| (consola.carpeta.to_string(), j))
            .collect()
    }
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
    rectangulo_i(buffer, x, y + 8, 64, 4, tema().borde);
}


// Todos los juegos de todas las consolas reales (sin Favoritos ni
// Recientes, que ya mezclan), como (carpeta, archivo). Para el
// buscador global con la tecla /.
fn todos_los_juegos(
    cache: &mut CacheSelector,
    consolas: &[Consola],
) -> Vec<(String, String)> {
    let mut todos = Vec::new();
    for consola in consolas {
        if consola.carpeta == "favoritos" || consola.carpeta == "recientes" {
            continue;
        }
        for juego in cache.juegos(consola.carpeta) {
            todos.push((consola.carpeta.to_string(), juego));
        }
    }
    todos
}

fn filtrar_juegos(todos: &[(String, String)], busqueda: &str) -> Vec<(String, String)> {
    if busqueda.is_empty() {
        return todos.to_vec();
    }
    let b = busqueda.to_lowercase();
    todos
        .iter()
        .filter(|(c, j)| j.to_lowercase().contains(&b) || c.to_lowercase().contains(&b))
        .cloned()
        .collect()
}

fn rutas_portada(carpeta: &str, stem: &str) -> [String; 10] {
    [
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
    ]
}

// Cache en memoria del selector de juegos. Antes cada frame leia de
// disco: el datos/<titulo>.txt del juego elegido y, si el juego no
// tenia portada, reintentaba las 10 rutas candidatas en cada frame
// (la cache de portada solo guardaba aciertos); ademas ordenar por
// multijugador releia el .txt en cada comparacion del sort. Ahora
// lista por consola, datos y existencia de portada se leen una sola
// vez por sesion del selector, y cambiar de consola dentro del
// selector reusa lo ya cargado. Se invalida al entrar al selector
// desde el carrusel, para recoger ROMs, portadas o datos nuevos
// (p. ej. tras correr buscar_portadas/datos, binarios externos que
// la GUI no lanza) sin tener que reabrir la app.
#[derive(Default)]
struct CacheSelector {
    juegos_por_consola: HashMap<&'static str, Vec<String>>,
    datos_por_titulo: HashMap<String, Option<String>>,
    // clave "carpeta/juego" -> ruta de la portada, None si no tiene
    portada_por_juego: HashMap<String, Option<String>>,
}

impl CacheSelector {
    fn invalidar(&mut self) {
        self.juegos_por_consola.clear();
        self.datos_por_titulo.clear();
        self.portada_por_juego.clear();
    }

    fn juegos(&mut self, carpeta: &'static str) -> Vec<String> {
        self.juegos_por_consola
            .entry(carpeta)
            .or_insert_with(|| listar_juegos(carpeta))
            .clone()
    }

    fn datos(&mut self, stem: &str) -> Option<&str> {
        if !self.datos_por_titulo.contains_key(stem) {
            let texto =
                std::fs::read_to_string(rutas::en_base(&format!("datos/{stem}.txt"))).ok();
            self.datos_por_titulo.insert(stem.to_string(), texto);
        }
        self.datos_por_titulo.get(stem).and_then(|d| d.as_deref())
    }

    fn jugadores(&mut self, nombre: &str) -> u32 {
        let stem = nombre.rsplit_once('.').map(|(s, _)| s).unwrap_or(nombre);
        self.datos(stem)
            .and_then(|d| d.lines().nth(2).and_then(|l| l.trim().parse().ok()))
            .unwrap_or(1)
    }

    // Imagen de la portada, si tiene. La primera vez se prueban las
    // rutas candidatas y se recuerda cual funciono (o que ninguna);
    // despues se carga directo de esa ruta, sin sondear el disco.
    fn portada(&mut self, carpeta: &str, juego: &str) -> Option<Imagen> {
        let clave = format!("{carpeta}/{juego}");
        if let Some(ruta) = self.portada_por_juego.get(&clave) {
            return ruta
                .as_ref()
                .and_then(|r| cargar_imagen(&rutas::en_base(r)));
        }
        let stem = juego.rsplit_once('.').map(|(s, _)| s).unwrap_or(juego);
        for ruta in rutas_portada(carpeta, stem) {
            if let Some(img) = cargar_imagen(&rutas::en_base(&ruta)) {
                self.portada_por_juego.insert(clave, Some(ruta));
                return Some(img);
            }
        }
        self.portada_por_juego.insert(clave, None);
        None
    }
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

fn ordenar_juegos(
    juegos: &mut Vec<(String, String)>,
    modo: u8,
    cache: &mut CacheSelector,
    carpeta_tarjeta: &str,
) {
    // Recientes conserva su orden: el mas reciente primero.
    if carpeta_tarjeta == "recientes" {
        return;
    }
    match modo {
        0 => juegos.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0))),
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
            let rango = |nombre: &str| {
                let n = nombre.to_lowercase();
                FAMOSOS.iter().position(|f| n.contains(f)).unwrap_or(usize::MAX)
            };
            juegos.sort_by(|a, b| {
                rango(&a.1).cmp(&rango(&b.1)).then_with(|| a.1.cmp(&b.1))
            });
        }
        _ => {
            // Multijugador primero, segun datos/<titulo>.txt linea 3.
            // Se lee una vez por juego (con cache), no por comparacion.
            let mut con_jugadores: Vec<(u32, (String, String))> = juegos
                .drain(..)
                .map(|entrada| (cache.jugadores(&entrada.1), entrada))
                .collect();
            con_jugadores
                .sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1 .1.cmp(&b.1 .1)));
            juegos.extend(con_jugadores.into_iter().map(|(_, entrada)| entrada));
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
    // Tampoco un tile alto/angosto de Sway (p. ej. 472x518): la ventana
    // normal es 16:9 como el buffer, asi que solo se guarda eso.
    let proporcion = ancho as f32 / alto.max(1) as f32;
    (ancho as f32) < monitor.ancho as f32 * 0.95
        && (alto as f32) < monitor.alto as f32 * 0.95
        && (1.55..=2.0).contains(&proporcion)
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
        // Ignorar tamanos envenenados que no sean ~16:9 (tiles de Sway).
        (Some(a), Some(h))
            if a >= 320 && h >= 180 && (1.55..=2.0).contains(&(a as f32 / h as f32)) =>
        {
            Some((a, h))
        }
        _ => None,
    }
}

// config.txt guarda varias claves (ancho, alto, tema): al escribir una
// se conservan las demas.
fn guardar_clave_config(clave: &str, valor: &str) {
    let ruta = rutas::en_datos("config.txt");
    let texto = std::fs::read_to_string(&ruta).unwrap_or_default();
    let mut lineas: Vec<String> = Vec::new();
    let mut puesta = false;
    for linea in texto.lines() {
        if let Some((c, _)) = linea.split_once('=') {
            if c.trim() == clave {
                lineas.push(format!("{clave}={valor}"));
                puesta = true;
                continue;
            }
        }
        if !linea.trim().is_empty() {
            lineas.push(linea.to_string());
        }
    }
    if !puesta {
        lineas.push(format!("{clave}={valor}"));
    }
    let _ = std::fs::write(&ruta, lineas.join("\n") + "\n");
}

fn guardar_config_ventana(ancho: usize, alto: usize) {
    guardar_clave_config("ancho", &ancho.to_string());
    guardar_clave_config("alto", &alto.to_string());
}

fn leer_tema_config() -> usize {
    if let Ok(texto) = std::fs::read_to_string(rutas::en_datos("config.txt")) {
        for linea in texto.lines() {
            if let Some((clave, valor)) = linea.split_once('=') {
                if clave.trim() == "tema" {
                    if let Some(i) = TEMAS.iter().position(|t| t.id == valor.trim()) {
                        return i;
                    }
                }
            }
        }
    }
    2 // sin config: GAME BOY VERDE
}

// minifb no tiene pantalla completa nativa: es una ventana sin bordes
// del tamano del monitor; el buffer 1280x720 se escala solo.
fn crear_ventana(ancho: usize, alto: usize, pantalla_completa: bool) -> Window {
    let mut opciones = WindowOptions::default();
    opciones.resize = !pantalla_completa;
    opciones.borderless = pantalla_completa;
    opciones.scale_mode = if pantalla_completa { minifb::ScaleMode::AspectRatioStretch } else { minifb::ScaleMode::Center };
    let mut ventana =
        Window::new("Óxido", ancho, alto, opciones).expect("No se pudo abrir la ventana");
    ventana.set_target_fps(60);
    // Icono: en Wayland minifb no permite icono en runtime; lo da oxido.desktop
    ventana
}

fn centrar_ventana(ventana: &mut Window, monitor: &Monitor, ancho: usize, alto: usize) {
    ventana.set_position(
        monitor.x as isize + (monitor.ancho as isize - ancho as isize) / 2,
        monitor.y as isize + (monitor.alto as isize - alto as isize) / 2,
    );
}

// Numero presionado en la fila superior o en el teclado numerico.
// Sin teclas F: en la laptop de Julian son brillo/volumen.
fn numero_presionado(ventana: &Window, n: u8) -> bool {
    let (arriba, numerico) = match n {
        0 => (Key::Key0, Key::NumPad0),
        1 => (Key::Key1, Key::NumPad1),
        2 => (Key::Key2, Key::NumPad2),
        3 => (Key::Key3, Key::NumPad3),
        4 => (Key::Key4, Key::NumPad4),
        5 => (Key::Key5, Key::NumPad5),
        6 => (Key::Key6, Key::NumPad6),
        7 => (Key::Key7, Key::NumPad7),
        8 => (Key::Key8, Key::NumPad8),
        9 => (Key::Key9, Key::NumPad9),
        _ => return false,
    };
    ventana.is_key_pressed(arriba, KeyRepeat::No)
        || ventana.is_key_pressed(numerico, KeyRepeat::No)
}

// Ranuras de guardado: 10 por juego. La ranura 1 es el .state de
// siempre (compatibilidad con guardados ya hechos); 2..10 van como
// <juego>.2.state .. <juego>.10.state en guardados/.
const RANURAS: usize = 10;

fn ruta_ranura(nombre_juego: &str, ranura: usize) -> String {
    let archivo = if ranura == 0 {
        format!("guardados/{nombre_juego}.state")
    } else {
        format!("guardados/{nombre_juego}.{}.state", ranura + 1)
    };
    rutas::en_datos(&archivo).to_string_lossy().into_owned()
}

fn ruta_miniatura(nombre_juego: &str, ranura: usize) -> String {
    format!("{}.png", ruta_ranura(nombre_juego, ranura))
}

// Guarda el frame actual como miniatura de la ranura, para ver de
// que partida se trata sin cargarla.
fn guardar_miniatura(nombre_juego: &str, ranura: usize) {
    let frame = juego::FRAME.lock().unwrap_or_else(|e| e.into_inner());
    let Some(f) = &*frame else { return };
    let mut img = image::RgbImage::new(f.ancho as u32, f.alto as u32);
    for (i, px) in f.pixeles.iter().enumerate() {
        img.put_pixel(
            (i % f.ancho) as u32,
            (i / f.ancho) as u32,
            image::Rgb([(px >> 16) as u8, (px >> 8) as u8, *px as u8]),
        );
    }
    drop(frame);
    let _ = img.save(ruta_miniatura(nombre_juego, ranura));
}

// Miniaturas de las 10 ranuras, cargadas una vez al abrir el menu
// (no en cada frame). None = ranura sin miniatura todavia.
fn cargar_miniaturas(nombre_juego: &str) -> Vec<Option<Imagen>> {
    (0..RANURAS)
        .map(|i| cargar_imagen(Path::new(&ruta_miniatura(nombre_juego, i))))
        .collect()
}

// Fecha corta DD/MM HH:MM (hora de Mexico, UTC-6) de un archivo.
fn fecha_corta(meta: &std::fs::Metadata) -> String {
    let Ok(modificado) = meta.modified() else { return String::new() };
    let Ok(duracion) = modificado.duration_since(std::time::UNIX_EPOCH) else {
        return String::new();
    };
    let secs = duracion.as_secs() as i64 - 6 * 3600;
    let dias = secs.div_euclid(86400);
    let resto = secs.rem_euclid(86400);
    // Civil desde dias (algoritmo de Howard Hinnant).
    let z = dias + 719468;
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{dia:02}/{mes:02} {:02}:{:02}", resto / 3600, (resto % 3600) / 60)
}

// Menu de ranuras dentro del juego (pausa): guardar o cargar.
fn dibujar_ranuras(
    buffer: &mut [u32],
    nombre_juego: &str,
    guardar: bool,
    sel: usize,
    confirmar: bool,
    ingles: bool,
    miniaturas: &[Option<Imagen>],
) {
    let t = tema();
    let titulo = match (guardar, ingles) {
        (true, false) => "GUARDAR PARTIDA",
        (true, true) => "SAVE STATE",
        (false, false) => "CARGAR PARTIDA",
        (false, true) => "LOAD STATE",
    };
    ventana_vintage(buffer, 290, 60, 700, 600, titulo, true);
    let nombre: String = nombre_juego.chars().take(34).collect();
    dibujar_texto_i(buffer, 330, 105, 3, acento_ventana(), &nombre.to_uppercase());
    for i in 0..RANURAS {
        let y = 150 + i as i32 * 40;
        if i == sel {
            rectangulo_i(buffer, 320, y - 7, 640, 36, t.fila_seleccion);
        }
        let meta = std::fs::metadata(ruta_ranura(nombre_juego, i)).ok()
            .filter(|m| m.len() > 0);
        let estado = match &meta {
            Some(m) => format!(
                "{}  {} KB  {}",
                if ingles { "USED" } else { "OCUPADA" },
                (m.len() + 1023) / 1024,
                fecha_corta(m)
            ),
            None => if ingles { "EMPTY".into() } else { "VACIA".into() },
        };
        dibujar_texto_i(buffer, 345, y, 3, t.texto_ventana,
            &format!("{} {}", if i == sel { ">" } else { " " }, i + 1));
        dibujar_texto_i(buffer, 450, y, 3, t.texto_ventana, &estado);
        if let Some(Some(img)) = miniaturas.get(i) {
            dibujar_imagen(buffer, img, 925, y + 14, 34, None);
        }
    }
    let pie = if confirmar {
        if ingles { "ENTER AGAIN TO REPLACE" } else { "ENTER OTRA VEZ PARA REEMPLAZAR" }
    } else if ingles {
        "ARROWS PICK  ENTER OK  TAB SAVE/LOAD  ESC CLOSE"
    } else {
        "FLECHAS ELEGIR  ENTER OK  TAB GUARDAR/CARGAR"
    };
    dibujar_texto_i(buffer, 330, 575, 2, acento_ventana(), pie);
    if !confirmar && !ingles {
        dibujar_texto_i(buffer, 330, 605, 2, t.texto_ventana,
            "NUMERO ELIGE DIRECTO  ESC CERRAR");
    }
}


#[derive(Clone)]
struct Truco {
    descripcion: String,
    codigo: String,
    activo: bool,
}

/// Lee trucos/<juego>.cht (formato libretro: cheatN_desc / cheatN_code)
/// y marca activos los codigos guardados en guardados/<juego>.trucos.txt.
fn cargar_trucos(nombre_juego: &str) -> Vec<Truco> {
    let activos: Vec<String> = std::fs::read_to_string(
        rutas::en_base(&format!("guardados/{nombre_juego}.trucos.txt")))
        .map(|t| t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default();
    let Ok(texto) = std::fs::read_to_string(
        rutas::en_base(&format!("trucos/{nombre_juego}.cht"))) else {
        return Vec::new();
    };
    parsear_trucos(&texto, &activos)
}

fn parsear_trucos(texto: &str, activos: &[String]) -> Vec<Truco> {
    let mut descripciones: std::collections::BTreeMap<usize, String> = Default::default();
    let mut codigos: std::collections::BTreeMap<usize, String> = Default::default();
    for linea in texto.lines() {
        let linea = linea.trim();
        let Some(resto) = linea.strip_prefix("cheat") else { continue };
        let Some((numero, resto)) = resto.split_once('_') else { continue };
        let Ok(numero) = numero.parse::<usize>() else { continue };
        if let Some(valor) = resto.strip_prefix("desc = \"") {
            descripciones.insert(numero, valor.trim_end_matches('"').to_string());
        } else if let Some(valor) = resto.strip_prefix("code = \"") {
            codigos.insert(numero, valor.trim_end_matches('"').to_string());
        }
    }
    codigos.into_iter().map(|(n, codigo)| Truco {
        descripcion: descripciones.get(&n).cloned()
            .unwrap_or_else(|| format!("Truco {}", n + 1)),
        activo: activos.iter().any(|a| a == &codigo),
        codigo,
    }).collect()
}

fn guardar_trucos_activos(nombre_juego: &str, trucos: &[Truco]) {
    let ruta = rutas::en_base(&format!("guardados/{nombre_juego}.trucos.txt"));
    if let Some(padre) = ruta.parent() { let _ = std::fs::create_dir_all(padre); }
    let contenido: String = trucos.iter().filter(|t| t.activo)
        .map(|t| t.codigo.clone() + "\n").collect();
    let temporal = ruta.with_extension("txt.tmp");
    if std::fs::write(&temporal, contenido).is_ok() {
        let _ = std::fs::rename(&temporal, &ruta);
    }
}

fn aplicar_trucos_elegidos(juego_actual: &juego::Juego, trucos: &[Truco]) {
    let codigos: Vec<String> = trucos.iter().filter(|t| t.activo)
        .map(|t| t.codigo.clone()).collect();
    println!("Trucos activos: {}/{}", codigos.len(), trucos.len());
    juego_actual.aplicar_trucos(&codigos);
}

fn dibujar_trucos(buffer: &mut [u32], nombre_juego: &str, trucos: &[Truco],
                  sel: usize, ingles: bool) {
    let t = tema();
    ventana_vintage(buffer, 190, 46, 900, 628,
        if ingles { "CHEATS" } else { "TRUCOS" }, true);
    let nombre: String = nombre_juego.chars().take(40).collect();
    dibujar_texto_i(buffer, 230, 92, 3, acento_ventana(), &nombre.to_uppercase());
    let activos = trucos.iter().filter(|t| t.activo).count();
    dibujar_texto_i(buffer, 850, 92, 3, t.texto_ventana,
        &format!("{activos}/{}", trucos.len()));
    if trucos.is_empty() {
        texto_centrado(buffer, 640, 300, 3, t.texto_ventana,
            if ingles { "NO CHEATS FOR THIS GAME" } else { "SIN TRUCOS PARA ESTE JUEGO" });
        texto_centrado(buffer, 640, 350, 2, acento_ventana(),
            if ingles { "ESC CLOSE" } else { "ESC CERRAR" });
        return;
    }
    const VISIBLES: usize = 11;
    let inicio = sel.saturating_sub(VISIBLES - 1).min(trucos.len().saturating_sub(VISIBLES));
    for (fila, truco) in trucos.iter().skip(inicio).take(VISIBLES).enumerate() {
        let i = inicio + fila;
        let y = 140 + fila as i32 * 42;
        if i == sel {
            rectangulo_i(buffer, 215, y - 8, 850, 38, t.fila_seleccion);
        }
        // Casilla y chip SI/NO
        rectangulo_i(buffer, 232, y, 22, 22, if truco.activo { 0x1db954 } else { 0x3a4356 });
        if truco.activo {
            dibujar_texto_i(buffer, 236, y + 3, 2, 0xffffff, "X");
        }
        let desc: String = truco.descripcion.to_uppercase().chars().take(54).collect();
        dibujar_texto_i(buffer, 268, y + 2, 2,
            if truco.activo { t.texto_ventana } else { mezclar_color(t.texto_ventana, t.cuerpo, 0.45) },
            &desc);
        let codigo: String = truco.codigo.chars().take(20).collect();
        dibujar_texto_i(buffer, 268, y + 22, 1, acento_ventana(), &codigo);
        dibujar_texto_i(buffer, 1000, y + 2, 2,
            if truco.activo { 0x1db954 } else { 0x8a94a6 },
            if truco.activo { "SI" } else { "NO" });
    }
    // Barra de desplazamiento
    if trucos.len() > VISIBLES {
        let alto_barra = 462;
        rectangulo_i(buffer, 1078, 140, 6, alto_barra, 0x2a3448);
        let pulgar = (alto_barra * VISIBLES as i32 / trucos.len() as i32).max(30);
        let pos = inicio as i32 * (alto_barra - pulgar) / (trucos.len() - VISIBLES).max(1) as i32;
        rectangulo_i(buffer, 1078, 140 + pos, 6, pulgar, t.acento);
    }
    dibujar_texto_i(buffer, 230, 612, 2, acento_ventana(),
        if ingles { "ENTER TOGGLE  A ALL  N NONE  ESC CLOSE" }
        else { "ENTER SI/NO  A TODOS  N NINGUNO  ESC CERRAR" });
    dibujar_texto_i(buffer, 230, 640, 2, t.texto_ventana,
        &format!("{} {}/{}",
            if ingles { "CHEAT" } else { "TRUCO" }, sel + 1, trucos.len()));
}

// Volumen guardado en config.txt (clave volumen=0..100).
fn leer_volumen_config() -> u32 {
    let texto = std::fs::read_to_string(rutas::en_datos("config.txt"))
        .unwrap_or_default();
    for linea in texto.lines() {
        if let Some(valor) = linea.trim().strip_prefix("volumen=") {
            if let Ok(v) = valor.trim().parse::<u32>() {
                return v.min(100);
            }
        }
    }
    100
}

// Captura del frame actual a capturas/<juego>-<segundos>.png en la
// carpeta de datos.
fn guardar_captura(nombre_juego: &str) -> bool {
    let frame = juego::FRAME.lock().unwrap_or_else(|e| e.into_inner());
    let Some(f) = &*frame else { return false };
    let mut img = image::RgbImage::new(f.ancho as u32, f.alto as u32);
    for (i, px) in f.pixeles.iter().enumerate() {
        let x = (i % f.ancho) as u32;
        let y = (i / f.ancho) as u32;
        img.put_pixel(x, y, image::Rgb([
            (px >> 16) as u8, (px >> 8) as u8, *px as u8,
        ]));
    }
    drop(frame);
    let carpeta = rutas::en_datos("capturas");
    if std::fs::create_dir_all(&carpeta).is_err() {
        return false;
    }
    let segundos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let ruta = carpeta.join(format!("{nombre_juego}-{segundos}.png"));
    let ok = img.save(&ruta).is_ok();
    if ok {
        println!("Captura guardada: {}", ruta.display());
    }
    ok
}

// ---- Paneles extras en juego (N notas, L OCR, G accesibilidad,
// J retos, P online): pausan el juego como trucos/ranuras. ----
#[derive(Clone, Copy, PartialEq)]
enum PanelExtra { Notas, Ocr, Accesibilidad, Retos, Online, OpcionesNucleo, Logros }

fn envolver_texto(texto: &str, max: usize) -> Vec<String> {
    let mut lineas: Vec<String> = Vec::new();
    for parrafo in texto.lines() {
        let mut actual = String::new();
        for palabra in parrafo.split_whitespace() {
            if !actual.is_empty() && actual.len() + 1 + palabra.len() > max {
                lineas.push(actual.clone());
                actual.clear();
            }
            if !actual.is_empty() { actual.push(' '); }
            actual.push_str(palabra);
        }
        lineas.push(actual);
    }
    if lineas.is_empty() { lineas.push(String::new()); }
    lineas
}

fn dibujar_panel_extra(buffer: &mut [u32], titulo: &str, lineas: &[String],
                       pie: &str, ingles: bool) {
    let t = tema();
    ventana_vintage(buffer, 190, 60, 900, 600, titulo, true);
    for (i, linea) in lineas.iter().take(24).enumerate() {
        let texto: String = linea.chars().take(72).collect();
        dibujar_texto_i(buffer, 230, 115 + i as i32 * 21, 2,
            t.texto_ventana, &texto.to_uppercase());
    }
    dibujar_texto_i(buffer, 230, 625, 2, acento_ventana(), pie);
    let _ = ingles;
}

fn leer_clave_config(clave: &str) -> Option<String> {
    let texto = std::fs::read_to_string(rutas::en_datos("config.txt")).ok()?;
    for linea in texto.lines() {
        if let Some((c, v)) = linea.split_once('=') {
            if c.trim() == clave {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}


// Capturas del carrusel por tema, sin ventana: --capturar-temas <carpeta>
// Renderiza el mismo carrusel del menu principal en un buffer y guarda
// un PNG por tema (para el README). No toca config ni la instancia abierta.
fn capturar_temas(carpeta: &std::path::Path) -> bool {
    let consolas = cargar_consolas();
    let favoritos = cargar_favoritos();
    let seleccion = consolas.iter()
        .position(|c| c.carpeta == "juegos/gameboy").unwrap_or(2);
    let desplazamiento = seleccion as f32;
    let tiempo = 1.0f32;
    if std::fs::create_dir_all(carpeta).is_err() { return false; }
    for (indice, t) in TEMAS.iter().enumerate() {
        poner_tema(indice);
        let mut buffer = vec![tema().fondo; ANCHO * ALTO];
        dibujar_fondo(&mut buffer, tiempo);
        dibujar_texto(&mut buffer, 118, 35, 6, tema().acento, "Óxido");
        dibujar_texto(&mut buffer, 118, 95, 3, tema().texto, "ELIGE TU CONSOLA");
        let ultra = matches!(tema().estilo, Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico);
        if ultra {
            rect_redondeado(&mut buffer, 452, 34, 150, 34, 17, 0xff7a1a, 235);
            texto_centrado(&mut buffer, 527, 43, 2, 0xffffff,
                match tema().estilo { Estilo::Gpu => "PLANETA", Estilo::GpuClasico => "CLASICO", _ => "OXIDO" });
            for dx in 118..760 {
                let c = mezclar_color(0xff7a1a, 0xff3d7e, (dx - 118) as f32 / 642.0);
                pixel_alpha(&mut buffer, dx, 132, c, 170);
            }
            let total = consolas.len() as i32;
            let inicio_puntos = ANCHO as i32 / 2 - total * 11;
            for i in 0..total {
                if i as usize == seleccion {
                    rect_redondeado(&mut buffer, inicio_puntos + i * 22 - 4, 642, 26, 8, 4, 0xff7a1a, 255);
                } else {
                    circulo(&mut buffer, inicio_puntos + i * 22 + 4, 646, 4, 0x8aa0c8, 170);
                }
            }
        }
        for (i, c) in consolas.iter().enumerate() {
            let distancia = i as f32 - desplazamiento;
            if distancia.abs() > if ultra { 3.2 } else { 2.6 } { continue; }
            let cx = ANCHO as i32 / 2 + (distancia * if ultra { 345.0 } else { 390.0 }) as i32;
            let activa = i == seleccion;
            let cerca = (1.0 - distancia.abs().min(1.0)).powf(1.5);
            let (w, h) = if ultra {
                ((252.0 + 132.0 * cerca) as i32, (336.0 + 108.0 * cerca) as i32)
            } else {
                ((300.0 + 50.0 * cerca) as i32, (370.0 + 60.0 * cerca) as i32)
            };
            let x = cx - w / 2;
            let y = (if ultra { 146 } else { 150 })
                + ((1.0 - cerca) * if ultra { 52.0 } else { 30.0 }) as i32;
            if ultra && activa {
                elipse(&mut buffer, cx, y + h + 26, 190, 20, 0xff7a1a, 62);
                elipse(&mut buffer, cx, y + h + 26, 110, 12, 0xffb03d, 70);
            }
            if activa {
                elipse(&mut buffer, cx, y + h + 22, 130, 14, 0x000000, 46);
            }
            ventana_vintage(&mut buffer, x, y, w, h,
                &nombre_tarjeta(c, false).to_uppercase(), activa);
            if c.carpeta == "favoritos" {
                corazon(&mut buffer, cx - 72, y + h / 2 - 90, 18);
                estrella(&mut buffer, cx + 44, y + h / 2 - 118, 6);
                let conteo = format!("{} JUEGOS", favoritos.len());
                dibujar_texto_i(&mut buffer, cx - conteo.len() as i32 * 9,
                    y + h / 2 + 52, 3, tema().texto_ventana, &conteo);
            } else if let Some(img) = &c.arte {
                dibujar_imagen(&mut buffer, img, cx, y + h / 2 + 8,
                    if ultra { (238.0 + 66.0 * cerca) as i32 }
                    else { (228.0 + 32.0 * cerca) as i32 },
                    Some((x + 3, y + 30, w - 6, h - 33)));
            } else {
                dibujar_consola(&mut buffer, cx, y + h / 2 + 20, &c.nombre, activa);
            }
            if c.carpeta != "favoritos" && c.carpeta != "recientes"
                && !consola_tiene_nucleo(c) {
                texto_centrado(&mut buffer, cx, y + h - 58, 2, tema().acento,
                    "SIN NUCLEO TODAVIA");
            }
            if ultra && !activa {
                rect_alpha(&mut buffer, x, y, w, h, 0x04060d,
                    ((1.0 - cerca) * 105.0) as u32);
            }
            if activa {
                dibujar_texto_i(&mut buffer, cx - 60, y + h - 35, 2,
                    tema().acento, "PRESS START");
            }
        }
        dibujar_barra_tareas(&mut buffer,
            "ENTER JUGAR  CTRL+T TEMAS  O ORDEN  D DESCARGAS  U NUBE  I AYUDA");
        if !matches!(tema().estilo,
            Estilo::Dark | Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico) {
            scanlines(&mut buffer);
        }
        let mut img = image::RgbImage::new(ANCHO as u32, ALTO as u32);
        for (i, px) in buffer.iter().enumerate() {
            img.put_pixel((i % ANCHO) as u32, (i / ANCHO) as u32,
                image::Rgb([(px >> 16) as u8, (px >> 8) as u8, *px as u8]));
        }
        let ruta = carpeta.join(format!("tema-{}.png", t.id));
        if img.save(&ruta).is_err() {
            println!("No se pudo guardar {}", ruta.display());
            return false;
        }
        println!("Captura tema {} -> {}", t.id, ruta.display());
    }
    true
}

// Captura del selector clasico con portada, sin ventana:
// --capturar-juegos <ruta.png>. Tema Game Boy, consola Game Boy,
// juego elegido con portada si existe. No toca config ni instancia.
fn capturar_juegos(ruta: &std::path::Path) -> bool {
    let consolas = cargar_consolas();
    let Some(consola) = consolas.iter().find(|c| c.carpeta == "juegos/gameboy") else {
        return false;
    };
    let mut cache = CacheSelector::default();
    let nombres = cache.juegos(consola.carpeta);
    if nombres.is_empty() { return false; }
    let mut juegos: Vec<(String, String)> = nombres.iter()
        .map(|n| (consola.carpeta.to_string(), n.clone())).collect();
    ordenar_juegos(&mut juegos, 0, &mut cache, consola.carpeta);
    // Elegir un juego conocido con portada, si esta.
    let preferidos = ["tetris", "pokemon", "kirby", "zelda", "mario"];
    let mut sel = 0usize;
    for pref in preferidos {
        if let Some(i) = juegos.iter().position(|(_, n)| {
            n.to_lowercase().contains(pref)
                && cache.portada(consola.carpeta, n).is_some()
        }) { sel = i; break; }
    }
    if let Some(indice) = TEMAS.iter().position(|t| t.id == "gameboy") {
        poner_tema(indice);
    }
    let mut buffer = vec![tema().fondo; ANCHO * ALTO];
    dibujar_fondo(&mut buffer, 1.0);
    dibujar_texto(&mut buffer, 118, 35, 6, tema().acento, "TUS JUEGOS");
    dibujar_texto(&mut buffer, 118, 95, 3, tema().texto,
        &nombre_tarjeta(consola, false).to_uppercase());
    dibujar_texto(&mut buffer, 760, 95, 2, tema().texto, "ORDEN: ALFABETICO (TAB)");
    ventana_vintage(&mut buffer, 80, 150, 760, 470, "GAME", true);
    carpeta_icono(&mut buffer, 120, 190);
    dibujar_texto(&mut buffer, 200, 200, 3, tema().texto_ventana, "JUEGOS/GAMEBOY");
    let visibles = 8usize;
    let inicio = if sel >= visibles { sel + 1 - visibles } else { 0 };
    for (fila, i) in (inicio..juegos.len().min(inicio + visibles)).enumerate() {
        let y = 285 + fila as i32 * 38;
        if i == sel {
            rectangulo_i(&mut buffer, 110, y - 6, 700, 34, tema().fila_seleccion);
        }
        let titulo = juegos[i].1.rsplit_once('.')
            .map(|(t, _)| t).unwrap_or(&juegos[i].1).to_uppercase();
        let titulo: String = titulo.chars().take(38).collect();
        dibujar_texto_i(&mut buffer, 130, y, 3, tema().texto_ventana, &titulo);
    }
    if juegos.len() > visibles {
        dibujar_texto(&mut buffer, 720, 245, 2, tema().texto_ventana,
            &format!("{}/{}", sel + 1, juegos.len()));
    }
    if let Some(img) = cache.portada(consola.carpeta, &juegos[sel].1) {
        ventana_vintage(&mut buffer, 880, 150, 320, 470, "PORTADA", true);
        dibujar_imagen(&mut buffer, &img, 1040, 370, 260, None);
    }
    dibujar_barra_tareas(&mut buffer,
        "ENTER JUGAR  CTRL+T TEMAS  CTRL+F FAVORITO  BORRAR VOLVER");
    scanlines(&mut buffer);
    let mut img = image::RgbImage::new(ANCHO as u32, ALTO as u32);
    for (i, px) in buffer.iter().enumerate() {
        img.put_pixel((i % ANCHO) as u32, (i / ANCHO) as u32,
            image::Rgb([(px >> 16) as u8, (px >> 8) as u8, *px as u8]));
    }
    println!("Captura juegos {} -> {}", juegos[sel].1, ruta.display());
    img.save(ruta).is_ok()
}

fn main() {
    // Modo prueba sin ventana: mi-emulador --probar <nucleo> <juego>
    let args: Vec<String> = std::env::args().collect();
    // Capturas del carrusel por tema, sin ventana (README).
    if args.len() == 3 && args[1] == "--capturar-juegos" {
        let ok = capturar_juegos(std::path::Path::new(&args[2]));
        std::process::exit(if ok { 0 } else { 1 });
    }
    if args.len() == 3 && args[1] == "--capturar-temas" {
        let ok = capturar_temas(std::path::Path::new(&args[2]));
        std::process::exit(if ok { 0 } else { 1 });
    }
    // Nube headless: --nube-estado / --nube-subir / --nube-bajar
    if args.len() == 2 && args[1].starts_with("--nube") {
        match args[1].as_str() {
            "--nube-estado" => {
                let estado = match nube::estado() {
                    nube::EstadoNube::SinRclone => "SIN_RCLONE",
                    nube::EstadoNube::SinCuenta => "SIN_CUENTA",
                    nube::EstadoNube::Listo => "LISTO",
                };
                println!("NUBE {estado} remotos={:?}", nube::remotos());
            }
            "--nube-subir" => match nube::sincronizar_bloqueante(true) {
                Ok(m) => println!("NUBE_OK {m}"),
                Err(e) => println!("NUBE_ERROR {e}"),
            },
            "--nube-cuenta" => match nube::cuenta() {
                Some((nombre, correo)) => println!("CUENTA {nombre} {correo}"),
                None => println!("CUENTA sin_sesion"),
            },
            "--nube-bajar" => match nube::sincronizar_bloqueante(false) {
                Ok(m) => println!("NUBE_OK {m}"),
                Err(e) => println!("NUBE_ERROR {e}"),
            },
            _ => println!("NUBE_ERROR uso: --nube-estado|--nube-cuenta|--nube-subir|--nube-bajar"),
        }
        return;
    }
    // Contador anonimo headless: --contador-estado
    if args.len() == 2 && args[1] == "--contador-estado" {
        println!("{}", contador::estado_texto());
        return;
    }
    if args.len() == 2 && args[1] == "--contador-activar" {
        println!("{}", contador::activar_bloqueante());
        return;
    }
    // Logros headless: --logros-estado (sin tocar la cuenta de nadie)
    if args.len() == 2 && args[1] == "--logros-estado" {
        match logros::sesion_guardada() {
            Some((usuario, _)) => println!("LOGROS sesion_guardada={usuario}"),
            None => println!("LOGROS sin_sesion"),
        }
        return;
    }
    // Hash RA headless: --logros-hash <ruta del juego>
    if args.len() == 3 && args[1] == "--logros-hash" {
        let ruta = std::path::Path::new(&args[2]);
        let carpeta = ruta.parent().and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let archivo = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match logros::consola_ra(&carpeta, &archivo) {
            Some(consola) => match logros::hash_juego(consola, &args[2]) {
                Some(hash) => println!("LOGROS_HASH consola={consola} hash={hash}"),
                None => println!("LOGROS_HASH sin_hash consola={consola}"),
            },
            None => println!("LOGROS_HASH consola_no_soportada"),
        }
        return;
    }
    // Opciones del nucleo headless: --opciones <nucleo> <juego> [clave=valor]
    if args.len() >= 4 && args[1] == "--opciones" {
        match juego::Juego::cargar(&args[2], &args[3]) {
            Ok(j) => {
                for _ in 0..30 { j.correr_frame(); }
                if let Some(cambio) = args.get(4) {
                    if let Some((clave, valor)) = cambio.split_once('=') {
                        println!("OPCION_CAMBIO {}={} ok={}", clave, valor,
                            juego::cambiar_opcion_nucleo(clave, valor));
                        for _ in 0..30 { j.correr_frame(); }
                    }
                }
                let lista = juego::opciones_nucleo();
                println!("OPCIONES {} nucleo={}", lista.len(), juego::nombre_nucleo_actual());
                for opcion in &lista {
                    println!("OPCION {} = {} [{}] {}", opcion.clave, opcion.valor,
                        opcion.permitidos.join("|"), opcion.descripcion);
                }
            }
            Err(e) => println!("OPCIONES_ERROR {e}"),
        }
        return;
    }
    // OCR headless: --ocr <imagen> (verificacion y modelos 1a vez)
    if args.len() == 3 && args[1] == "--ocr" {
        match image::open(&args[2]) {
            Ok(img) => {
                let rgb = img.to_rgb8();
                let (ancho, alto) = (rgb.width() as usize, rgb.height() as usize);
                let pixeles: Vec<u32> = rgb.pixels().map(|px| {
                    ((px[0] as u32) << 16) | ((px[1] as u32) << 8) | px[2] as u32
                }).collect();
                match extras::ocr_frame(&pixeles, ancho, alto) {
                    Ok(texto) => {
                        println!("OCR_OK: {texto}");
                        println!("EN_ES: {}", texto.lines()
                            .map(extras::traducir_en_es)
                            .collect::<Vec<_>>().join(" | "));
                    }
                    Err(e) => println!("OCR_ERROR {e}"),
                }
            }
            Err(e) => println!("OCR_ERROR {e}"),
        }
        return;
    }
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
    // Modo prueba de guardado: --probar-guardado <nucleo> <juego> <ruta.state> [frames]
    if args.len() >= 5 && args[1] == "--probar-guardado" {
        let frames: u32 = args.get(5).and_then(|v| v.parse().ok()).unwrap_or(120);
        match juego::Juego::cargar(&args[2], &args[3]) {
            Ok(j) => {
                for _ in 0..frames { j.correr_frame(); }
                let g1 = j.guardar_estado(&args[4]);
                let tam = std::fs::metadata(&args[4]).map(|m| m.len()).unwrap_or(0);
                for _ in 0..frames { j.correr_frame(); }
                let c1 = j.cargar_estado(&args[4]);
                for _ in 0..10 { j.correr_frame(); }
                let ruta2 = format!("{}.2", args[4]);
                let g2 = j.guardar_estado(&ruta2);
                let c2 = j.cargar_estado(&ruta2);
                for _ in 0..10 { j.correr_frame(); }
                let frame = juego::FRAME.lock().unwrap();
                let fr = match &*frame { Some(f) => format!("{}x{}", f.ancho, f.alto), None => "SIN_FRAME".into() };
                if g1 && c1 && g2 && c2 && tam > 0 {
                    println!("GUARDADO_OK tam={tam} frame={fr}");
                } else {
                    println!("GUARDADO_FALLO guardar={g1} cargar={c1} guardar2={g2} cargar2={c2} tam={tam} frame={fr}");
                }
            }
            Err(e) => println!("GUARDADO_ERROR {e}"),
        }
        return;
    }
    // Cargar un guardado en proceso nuevo: --cargar-guardado <nucleo> <juego> <ruta.state>
    if args.len() == 5 && args[1] == "--cargar-guardado" {
        match juego::Juego::cargar(&args[2], &args[3]) {
            Ok(j) => {
                for _ in 0..30 { j.correr_frame(); }
                let c = j.cargar_estado(&args[4]);
                for _ in 0..60 { j.correr_frame(); }
                let frame = juego::FRAME.lock().unwrap();
                let fr = match &*frame { Some(f) => format!("{}x{}", f.ancho, f.alto), None => "SIN_FRAME".into() };
                println!("{}", if c { format!("CARGA_OK frame={fr}") } else { format!("CARGA_FALLO frame={fr}") });
            }
            Err(e) => println!("CARGA_ERROR {e}"),
        }
        return;
    }
    // Prueba de guardado interno: --probar-sram <nucleo> <juego> [frames] [marcar]
    if args.len() >= 4 && args[1] == "--probar-sram" {
        let frames: u32 = args.get(4).and_then(|v| v.parse().ok()).unwrap_or(120);
        let marcar = args.iter().any(|a| a == "marcar");
        match juego::Juego::cargar(&args[2], &args[3]) {
            Ok(j) => {
                for _ in 0..frames { j.correr_frame(); }
                if marcar {
                    println!("Marcar SRAM: {}", j.marcar_sram_prueba());
                }
                let (tam, hash) = j.info_sram();
                let ruta = j.ruta_srm().display().to_string();
                let frame = juego::FRAME.lock().unwrap();
                let fr = match &*frame { Some(f) => format!("{}x{}", f.ancho, f.alto), None => "SIN_FRAME".into() };
                drop(frame);
                // Al soltar el juego, Drop escribe el .srm.
                drop(j);
                let archivo = std::fs::metadata(&ruta).map(|m| m.len()).unwrap_or(0);
                println!("SRAM_OK tam={tam} checksum={hash:016x} archivo={archivo} ruta={ruta} frame={fr}");
            }
            Err(e) => println!("SRAM_ERROR {e}"),
        }
        return;
    }
    // Captura headless: --capturar <nucleo> <juego> <frames> <salida.ppm> [auto-a]
    if args.len() >= 6 && args[1] == "--capturar" {
        let frames: u32 = args[4].parse().unwrap_or(120);
        let auto_a = args.iter().any(|a| a == "auto-a");
        let auto_start = args.iter().any(|a| a == "auto-start");
        match juego::Juego::cargar(&args[2], &args[3]) {
            Ok(j) => {
                for i in 0..frames {
                    if auto_a {
                        // Pulsar A cada segundo para avanzar dialogos.
                        juego::BOTONES.lock().unwrap()[0][8] = i % 60 < 10; // A libretro = 8
                    }
                    if auto_start {
                        juego::BOTONES.lock().unwrap()[0][3] = i % 60 < 10; // Start libretro = 3
                    }
                    j.correr_frame();
                }
                juego::BOTONES.lock().unwrap()[0][8] = false;
                juego::BOTONES.lock().unwrap()[0][3] = false;
                let (va, vl, pitch, formato) = *juego::ULTIMO_VIDEO.lock().unwrap();
                let frame = juego::FRAME.lock().unwrap();
                match &*frame {
                    Some(f) => {
                        let mut ppm = format!("P6\n{} {}\n255\n", f.ancho, f.alto).into_bytes();
                        for px in &f.pixeles {
                            ppm.extend_from_slice(&[(px >> 16) as u8, (px >> 8) as u8, *px as u8]);
                        }
                        std::fs::write(&args[5], ppm).ok();
                        println!("CAPTURA_OK {}x{} pitch={pitch} formato={formato} video={va}x{vl} -> {}", f.ancho, f.alto, args[5]);
                    }
                    None => println!("CAPTURA_SIN_FRAME pitch={pitch} formato={formato}"),
                }
            }
            Err(e) => println!("CAPTURA_ERROR {e}"),
        }
        return;
    }
    let mut consolas = cargar_consolas();
    if consolas.is_empty() {
        println!(
            "No se encontraron nucleos .{EXTENSION_NUCLEO} en {}",
            rutas::en_base("cores").display()
        );
        println!("Pon los nucleos de tu sistema en esa carpeta y vuelve a abrir.");
    }
    println!("Nucleos cargados: {}", consolas.len() - 1);
    for c in consolas.iter().skip(1) {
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
    let mut ventana = crear_ventana(monitor.ancho, monitor.alto, true);
    ventana.set_position(monitor.x as isize, monitor.y as isize);
    let mut pantalla_completa = true;
    let mut tamano_estable = (ventana_ancho, ventana_alto);
    let mut frames_estable: u32 = 0;

    let reloj = std::time::Instant::now();
    // Favoritos y Recientes son las tarjetas 0 y 1 (a la izquierda);
    // se arranca en la primera consola de verdad, como antes.
    let mut seleccion: usize = if consolas.len() > 2 { 2 } else { 0 };
    let mut desplazamiento: f32 = seleccion as f32;
    let mut en_juegos = false;
    let mut juegos: Vec<(String, String)> = Vec::new();
    let mut favoritos = cargar_favoritos();
    println!("Favoritos: {}", favoritos.len());
    let mut recientes = cargar_recientes();
    println!("Recientes: {}", recientes.len());
    let mut juego_sel: usize = 0;
    let mut jugando: Option<juego::Juego> = None;
    let mut ultimo_autoguardado = std::time::Instant::now();
    let mut velocidad: u32 = 1;
    // Ritmo segun fps del nucleo: proximo instante de correr frame.
    let mut proximo_frame = std::time::Instant::now();
    let mut juego_actual_nombre = String::new();
    let mut juego_actual_ruta = String::new();
    let mut juego_actual_carpeta = String::new();
    let mut juego_actual_archivo = String::new();
    // Consola real del juego en curso (desde Favoritos no es la tarjeta).
    let mut consola_actual_nombre = String::new();
    let mut trucos: Vec<Truco> = Vec::new();
    let mut menu_trucos = false;
    let mut truco_sel: usize = 0;
    let mut enter_listo = true;
    let mut juegos_todos: Vec<(String, String)> = Vec::new();
    let mut busqueda = String::new();
    // Buscador global (/): la lista trae juegos de las 25 consolas.
    let mut busqueda_global = false;
    // (clave, imagen): None dentro = ese juego no tiene portada,
    // para no reintentar buscarla en cada frame.
    let mut portada_cache: Option<(String, Option<Imagen>)> = None;
    // Carrusel Ultra de juegos: desplazamiento suave y portadas vecinas
    // decodificadas una sola vez (la cache de rutas no guarda la imagen).
    let mut desplazamiento_juego: f32 = 0.0;
    let mut portadas_carrusel: HashMap<String, Option<Imagen>> = HashMap::new();
    let mut cache_selector = CacheSelector::default();
    let mut modo_orden: u8 = 0; // 0 alfabetico, 1 al azar, 2 famosos
    let mut ingles = false;
    poner_tema(leer_tema_config());
    juego::sonido::poner_volumen(leer_volumen_config());
    let mut en_temas = false;
    let mut en_orden = false;
    let mut orden_sel: usize = 2;
    let mut orden_agarrada = false;
    let mut en_descargas = false;
    let mut en_nube = false;
    let mut nube_sel: usize = 0;
    let nube_estado = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    // Cuenta de Drive conectada (nombre/correo), se busca al abrir U.
    let nube_cuenta = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let mut nube_cuenta_pedida = false;
    // Contador anonimo automatico: cuenta una vez al abrir, sin
    // preguntar. Se apaga en el menu Nube (U).
    let contador_estado = std::sync::Arc::new(std::sync::Mutex::new(contador::cargar()));
    contador::refrescar_en_fondo(contador_estado.clone());
    // Juegos de la semana pasada: solo nombres, sin usuario.
    contador::enviar_juegos_en_fondo();
    // Nucleos solos al abrir: si faltan, se bajan en segundo plano
    // con aviso en pantalla, sin picar D ni bloquear el carrusel.
    // Se apaga en Nube (U) o con nucleos_auto=no en config.txt.
    let mut nucleos_auto: bool = leer_clave_config("nucleos_auto")
        .map(|v| v != "no").unwrap_or(true);
    let auto_nucleos: std::sync::Arc<std::sync::Mutex<Option<(usize, usize, u8)>>> =
        std::sync::Arc::new(std::sync::Mutex::new(None));
    {
        let bases: Vec<String> = consolas.iter().skip(2)
            .flat_map(|c| c.nucleos.iter().map(|n| n.base.to_string()))
            .collect();
        let dir_cores = rutas::en_base("cores");
        let pendientes = nucleos::faltantes(&bases, &dir_cores, nucleos::EXTENSION);
        if nucleos::debe_instalar_auto(nucleos_auto, pendientes.len()) {
            let estado_auto = auto_nucleos.clone();
            std::thread::spawn(move || {
                let total = pendientes.len();
                let mut fallos = 0usize;
                for (i, base) in pendientes.iter().enumerate() {
                    if let Ok(mut e) = estado_auto.lock() {
                        *e = Some((i, total, 0));
                    }
                    if nucleos::descargar(base, &dir_cores).is_err() {
                        fallos += 1;
                    }
                }
                if let Ok(mut e) = estado_auto.lock() {
                    *e = Some((total - fallos, total, if fallos == 0 { 1 } else { 2 }));
                }
                std::thread::sleep(std::time::Duration::from_secs(5));
                if let Ok(mut e) = estado_auto.lock() { *e = None; }
            });
        }
    }
    let mut descarga_sel: usize = 0;
    let mut descarga_marcadas = [true, false, false, false, false, false, false];
    let mut descarga_todas = true;
    let descarga_estado = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let descarga_progreso = std::sync::Arc::new(std::sync::Mutex::new((0usize, 0usize)));
    let mut tema_sel = indice_tema_actual();
    let mut tema_previo = indice_tema_actual();
    let _t_con_flecha = false; // FIXME: Eliminar en refactor futura.

    let mut en_instrucciones = false;
    let mut ayuda_en_juego = false;
    let mut aviso_en_juego: Option<(String, std::time::Instant)> = None;
    // Aviso temporal fuera de juego (p. ej. falta el nucleo).
    let mut aviso_menu: Option<(String, std::time::Instant)> = None;
    // Menu de ranuras: Some(true) guardar, Some(false) cargar.
    let mut menu_ranuras: Option<bool> = None;
    let mut ranura_sel: usize = 0;
    let mut confirmar_reemplazo = false;
    let mut miniaturas_ranuras: Vec<Option<Imagen>> = Vec::new();
    let mut mandos = mando::Mandos::new();
    let mut en_remapeo = false;
    let mut remapeo_sel: usize = 0;
    let mut capturando_boton = false;
    // Como enter_listo pero para el mando: el A/Start que lanzo el
    // juego no debe entrar como pulsacion dentro del juego.
    let mut mando_listo = true;
    // Extras: rebobinar, retomar, notas, OCR, accesibilidad, retos, online.
    let mut panel_extra: Option<PanelExtra> = None;
    let mut rebobinado = extras::Rebobinado::nuevo(0);
    let mut ultimo_rebobinado = std::time::Instant::now();
    let mut ultimo_paso_rebobinar = std::time::Instant::now();
    let mut ultimo_retomar = std::time::Instant::now();
    let mut notas: Vec<String> = Vec::new();
    let mut nota_nueva = String::new();
    let ocr_resultado: std::sync::Arc<std::sync::Mutex<Option<Result<String, String>>>> =
        std::sync::Arc::new(std::sync::Mutex::new(None));
    let mut ocr_en_curso = false;
    let mut filtro_color: u8 = leer_clave_config("filtro")
        .and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut camara_lenta: f32 = leer_clave_config("camara_lenta")
        .and_then(|v| v.parse::<u32>().ok())
        .map(|v| v as f32 / 1000.0).unwrap_or(1.0);
    let mut retomar_activo: bool = leer_clave_config("retomar")
        .map(|v| v != "no").unwrap_or(true);
    let mut acumulador_frames: f32 = 0.0;
    let mut retos: Vec<extras::Reto> = Vec::new();
    let mut reto_sel: usize = 0;
    let mut reto_activo: Option<(String, std::time::Instant)> = None;
    let mut online = extras::Online::default();
    let mut ip_online = String::new();
    let mut extra_sel: usize = 0;
    let mut opcion_sel: usize = 0;
    let mut ra_usuario = String::new();
    let mut ra_contrasena = String::new();
    let mut ra_campo: usize = 0; // 0 usuario, 1 contrasena
    let mut ra_sel: usize = 0;
    let mut ra_carga_pedida = false;
    while ventana.is_open() && (en_juegos || en_temas || en_orden || en_descargas || en_nube || en_instrucciones || en_remapeo || !ventana.is_key_down(Key::Escape)) {
        let nav = mandos.actualizar();
        if !mandos.jugadores[0].botones[mando::A]
            && !mandos.jugadores[0].botones[mando::START]
        {
            mando_listo = true;
        }
        // M abre el remapeo desde el carrusel o las instrucciones
        // (en el selector la M es para buscar juegos).
        if jugando.is_none() && !en_juegos && !en_temas && !en_remapeo
            && ventana.is_key_pressed(Key::M, KeyRepeat::No)
        {
            en_remapeo = true;
            en_instrucciones = false;
            capturando_boton = false;
        }
        if en_remapeo {
            if capturando_boton {
                if let Some(boton) = mandos.crudo_recien {
                    let accion = mando::ORDEN_PANTALLA[remapeo_sel];
                    mandos.reasignar(accion, Some(boton));
                    capturando_boton = false;
                    blip_menu(880.0);
                } else if ventana.is_key_pressed(Key::Escape, KeyRepeat::No)
                    || ventana.is_key_pressed(Key::Backspace, KeyRepeat::No)
                {
                    capturando_boton = false;
                }
            } else {
                if ventana.is_key_pressed(Key::Down, KeyRepeat::Yes) || nav.abajo {
                    remapeo_sel = (remapeo_sel + 1) % 16;
                }
                if ventana.is_key_pressed(Key::Up, KeyRepeat::Yes) || nav.arriba {
                    remapeo_sel = (remapeo_sel + 15) % 16;
                }
                if ventana.is_key_pressed(Key::Right, KeyRepeat::No) || nav.derecha {
                    remapeo_sel = (remapeo_sel + 8) % 16;
                }
                if ventana.is_key_pressed(Key::Left, KeyRepeat::No) || nav.izquierda {
                    remapeo_sel = (remapeo_sel + 8) % 16;
                }
                if ventana.is_key_pressed(Key::Enter, KeyRepeat::No) || nav.confirmar {
                    capturando_boton = true;
                }
                if ventana.is_key_pressed(Key::Delete, KeyRepeat::No) {
                    let accion = mando::ORDEN_PANTALLA[remapeo_sel];
                    mandos.reasignar(accion, None);
                }
                if ventana.is_key_pressed(Key::R, KeyRepeat::No) {
                    mandos.restablecer();
                    blip_menu(660.0);
                }
                if ventana.is_key_pressed(Key::Minus, KeyRepeat::No) {
                    mandos.ajustar_zona_muerta(-0.05);
                }
                if ventana.is_key_pressed(Key::Equal, KeyRepeat::No) {
                    mandos.ajustar_zona_muerta(0.05);
                }
                if ventana.is_key_pressed(Key::Escape, KeyRepeat::No)
                    || ventana.is_key_pressed(Key::Backspace, KeyRepeat::No)
                    || nav.volver
                {
                    en_remapeo = false;
                }
            }
        }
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
        if jugando.is_none() && !en_remapeo && (ventana.is_key_pressed(Key::F2, KeyRepeat::No) || numero_presionado(&ventana, 0)) {
            ingles = !ingles;
        }
        // Apartado de temas: T desde el carrusel. Flechas eligen con
        // vista previa en vivo, Enter aplica y guarda, Borrar/Escape
        // vuelve sin aplicar.
        if !en_juegos && !en_temas && !en_instrucciones && !en_remapeo && jugando.is_none()
            && (ventana.is_key_pressed(Key::I, KeyRepeat::No) || nav.ayuda)
        {
            en_instrucciones = true;
        } else if en_instrucciones
            && (ventana.is_key_pressed(Key::I, KeyRepeat::No)
                || ventana.is_key_pressed(Key::Backspace, KeyRepeat::No)
                || ventana.is_key_pressed(Key::Escape, KeyRepeat::No)
                || nav.ayuda
                || nav.volver)
        {
            en_instrucciones = false;
        }
        // Temas: Ctrl+T abre el menu (carrusel o selector). T sola no
        // hace nada en el carrusel; T+flechas cambia de tema al
        // instante y lo guarda, sin mover la consola.
        let ctrl_temas = ventana.is_key_down(Key::LeftCtrl) || ventana.is_key_down(Key::RightCtrl);
        if !en_temas && !en_orden && !en_descargas && !en_instrucciones && !en_remapeo && jugando.is_none()
            && ctrl_temas && ventana.is_key_pressed(Key::T, KeyRepeat::No)
        {
            en_temas = true;
            tema_sel = indice_tema_actual();
            tema_previo = indice_tema_actual();
            blip_menu(880.0);
        }
        if !en_juegos && !en_temas && !en_orden && !en_descargas && !en_nube && !en_instrucciones && !en_remapeo
            && jugando.is_none() && !ctrl_temas && ventana.is_key_down(Key::T)
        {
            let siguiente = ventana.is_key_pressed(Key::Right, KeyRepeat::Yes)
                || ventana.is_key_pressed(Key::Down, KeyRepeat::Yes);
            let anterior = ventana.is_key_pressed(Key::Left, KeyRepeat::Yes)
                || ventana.is_key_pressed(Key::Up, KeyRepeat::Yes);
            if siguiente || anterior {
                let n = TEMAS.len();
                let nuevo = if siguiente {
                    (indice_tema_actual() + 1) % n
                } else {
                    (indice_tema_actual() + n - 1) % n
                };
                poner_tema(nuevo);
                guardar_clave_config("tema", TEMAS[nuevo].id);
                blip_menu(990.0);
                println!("Tema aplicado: {}", TEMAS[nuevo].id);
            }
        }
        // Menu ORDEN (O): acomodar consolas del carrusel a gusto.
        if !en_juegos && !en_temas && !en_orden && !en_descargas && !en_nube && !en_instrucciones && !en_remapeo && jugando.is_none()
            && ventana.is_key_pressed(Key::O, KeyRepeat::No)
        {
            en_orden = true;
            orden_sel = seleccion.max(2);
            orden_agarrada = false;
            blip_menu(880.0);
        }
        if en_orden {
            let n = consolas.len();
            let mover = |sel: usize, delta: i32| -> usize {
                (sel as i32 + delta).clamp(2, (n - 1) as i32) as usize
            };
            let mut destino: Option<usize> = None;
            if ventana.is_key_pressed(Key::Down, KeyRepeat::Yes) || nav.abajo { destino = Some(mover(orden_sel, 1)); }
            if ventana.is_key_pressed(Key::Up, KeyRepeat::Yes) || nav.arriba { destino = Some(mover(orden_sel, -1)); }
            if ventana.is_key_pressed(Key::Right, KeyRepeat::Yes) || nav.derecha { destino = Some(mover(orden_sel, 13)); }
            if ventana.is_key_pressed(Key::Left, KeyRepeat::Yes) || nav.izquierda { destino = Some(mover(orden_sel, -13)); }
            if let Some(d) = destino {
                if orden_agarrada && d != orden_sel {
                    let consola = consolas.remove(orden_sel);
                    consolas.insert(d, consola);
                    guardar_orden_consolas(&consolas);
                }
                orden_sel = d;
                blip_menu(660.0);
            }
            if ventana.is_key_pressed(Key::Enter, KeyRepeat::No) || nav.confirmar {
                orden_agarrada = !orden_agarrada;
                if !orden_agarrada { guardar_orden_consolas(&consolas); }
                blip_menu(990.0);
            }
            if ventana.is_key_pressed(Key::R, KeyRepeat::No) {
                // Restablecer: borrar orden y recargar lista original
                guardar_clave_config("orden", "");
                consolas = cargar_consolas();
                orden_sel = 2;
                orden_agarrada = false;
            }
            if ventana.is_key_pressed(Key::Backspace, KeyRepeat::No)
                || ventana.is_key_pressed(Key::Escape, KeyRepeat::No) || nav.volver
            {
                seleccion = orden_sel;
                desplazamiento = seleccion as f32;
                en_orden = false;
                orden_agarrada = false;
            }
        }
        // Menu DESCARGAS (D): elegir que bajar (portadas/datos/titulos/trucos/nucleos).
        if !en_juegos && !en_temas && !en_orden && !en_descargas && !en_nube && !en_instrucciones && !en_remapeo && jugando.is_none()
            && ventana.is_key_pressed(Key::D, KeyRepeat::No)
        {
            en_descargas = true;
            descarga_sel = 0;
            blip_menu(880.0);
        }
        if en_descargas {
            // Filas: 0..6 que descargar/detectar, 7 alcance, 8 DESCARGAR.
            // A marca todo, N nada; flechas laterales marcan/cambian.
            if (ventana.is_key_pressed(Key::Down, KeyRepeat::Yes) || nav.abajo) && descarga_sel < 8 { descarga_sel += 1; }
            if (ventana.is_key_pressed(Key::Up, KeyRepeat::Yes) || nav.arriba) && descarga_sel > 0 { descarga_sel -= 1; }
            if ventana.is_key_pressed(Key::A, KeyRepeat::No) {
                descarga_marcadas = [true; 7];
                blip_menu(990.0);
            }
            if ventana.is_key_pressed(Key::N, KeyRepeat::No) {
                descarga_marcadas = [false; 7];
                blip_menu(660.0);
            }
            if ventana.is_key_pressed(Key::Left, KeyRepeat::No)
                || ventana.is_key_pressed(Key::Right, KeyRepeat::No)
                || nav.izquierda || nav.derecha
            {
                match descarga_sel {
                    0..=6 => descarga_marcadas[descarga_sel] = !descarga_marcadas[descarga_sel],
                    7 => descarga_todas = !descarga_todas,
                    _ => {}
                }
                blip_menu(880.0);
            }
            if ventana.is_key_pressed(Key::Enter, KeyRepeat::No)
                || ventana.is_key_pressed(Key::Space, KeyRepeat::No) || nav.confirmar
            {
                match descarga_sel {
                    0..=6 => descarga_marcadas[descarga_sel] = !descarga_marcadas[descarga_sel],
                    7 => descarga_todas = !descarga_todas,
                    _ => {
                        let bins = ["buscar_portadas", "portadas_faltantes", "datos", "titulos", "trucos"];
                        let elegidos: Vec<&str> = bins.iter().enumerate()
                            .filter(|(i, _)| descarga_marcadas[*i]).map(|(_, b)| *b).collect();
                        let filtro = if descarga_todas { None } else {
                            consolas.get(seleccion)
                                .map(|c| c.carpeta.trim_start_matches("juegos/").to_string())
                                .filter(|c| c != "favoritos" && c != "recientes")
                        };
                        // Nucleos a instalar segun alcance: todas las
                        // consolas o solo la elegida en el carrusel.
                        let bases_nucleos: Vec<String> = if !descarga_marcadas[5] {
                            Vec::new()
                        } else if descarga_todas {
                            consolas.iter().skip(2)
                                .flat_map(|c| c.nucleos.iter().map(|n| n.base.to_string()))
                                .collect()
                        } else {
                            consolas.get(seleccion)
                                .map(|c| c.nucleos.iter().map(|n| n.base.to_string()).collect())
                                .unwrap_or_default()
                        };
                        let dir_cores = rutas::en_base("cores");
                        let faltan_nucleos = nucleos::faltantes(
                            &bases_nucleos, &dir_cores, nucleos::EXTENSION).len();
                        let total_descargas = elegidos.len() + faltan_nucleos;
                        let estado = descarga_estado.clone();
                        let progreso = descarga_progreso.clone();
                        if let Ok(mut pr) = progreso.lock() { *pr = (0, total_descargas); }
                        let ya = estado.lock().map(|e| e.starts_with("DESCARGANDO") || e.starts_with("DETECTANDO")).unwrap_or(false);
                        if elegidos.is_empty() && !descarga_marcadas[5] && !descarga_marcadas[6] {
                            if let Ok(mut e) = estado.lock() { *e = "ELIGE AL MENOS UNA".into(); }
                        } else if elegidos.is_empty() && bases_nucleos.is_empty() && !descarga_marcadas[6] {
                            if let Ok(mut e) = estado.lock() { *e = "ELIGE UNA CONSOLA O TODAS".into(); }
                        } else if elegidos.is_empty() && faltan_nucleos == 0 && !descarga_marcadas[6] {
                            if let Ok(mut e) = estado.lock() { *e = "NUCLEOS YA INSTALADOS".into(); }
                        } else if ya {
                            if let Ok(mut e) = estado.lock() { *e = "YA HAY UNA DESCARGA EN CURSO".into(); }
                        } else {
                            if let Ok(mut e) = estado.lock() { *e = "DESCARGANDO...".into(); }
                            std::thread::spawn(move || {
                                let exe = std::env::current_exe().unwrap_or_default();
                                let dir = exe.parent().map(|d| d.to_path_buf()).unwrap_or_default();
                                // En desarrollo van junto al exe (target/release);
                                // instalado van en herramientas/ de la base.
                                let dir_herramientas = rutas::en_base("herramientas");
                                let mut hechos = 0;
                                for bin in &elegidos {
                                    if let Ok(mut e) = estado.lock() {
                                        *e = format!("DESCARGANDO {} ({}/{})", bin.to_uppercase(), hechos + 1, total_descargas);
                                    }
                                    if let Ok(mut pr) = progreso.lock() { *pr = (hechos, total_descargas); }
                                    let ruta_bin = [dir.join(bin), dir.join(format!("{bin}.exe")),
                                                    dir_herramientas.join(bin),
                                                    dir_herramientas.join(format!("{bin}.exe"))]
                                        .into_iter().find(|r| r.exists())
                                        .unwrap_or_else(|| dir_herramientas.join(bin));
                                    let mut cmd = std::process::Command::new(ruta_bin);
                                    cmd.current_dir(rutas::base());
                                    if let Some(f) = &filtro { cmd.arg(f); }
                                    let _ = cmd.output();
                                    hechos += 1;
                                }
                                let detectar = descarga_marcadas[6];
                                let (nucleos_ok, nucleos_mal) = if bases_nucleos.is_empty() {
                                    (0, 0)
                                } else {
                                    nucleos::instalar(&bases_nucleos, &dir_cores,
                                        &estado, &progreso, hechos, total_descargas)
                                };
                                if let Ok(mut pr) = progreso.lock() {
                                    *pr = (hechos + nucleos_ok + nucleos_mal, total_descargas);
                                }
                                // Detector de juegos: escanea la carpeta
                                // personal y COPIA las ROMs halladas a
                                // Documentos/Oxido/juegos/<consola>/.
                                // Nunca corta los originales.
                                let resumen_detector = if detectar {
                                    if let Ok(mut e) = estado.lock() {
                                        *e = "DETECTANDO JUEGOS...".into();
                                    }
                                    match rutas::carpeta_personal() {
                                        Some(raiz) => {
                                            let destino = rutas::en_base("juegos");
                                            // Solo el destino: buscar en
                                            // todas las carpetas, incluido
                                            // el proyecto/instalacion.
                                            let excluir = vec![destino.clone()];
                                            Some(detector::detectar(
                                                &raiz, &destino, &excluir,
                                                &estado, &progreso))
                                        }
                                        None => None,
                                    }
                                } else {
                                    None
                                };
                                if let Ok(mut e) = estado.lock() {
                                    *e = if let Some(r) = &resumen_detector {
                                        format!("JUEGOS: {} COPIADO(S), {} YA ESTABAN, {} DUDOSO(S)",
                                            r.copiados, r.ya_estaban, r.dudosos)
                                    } else if nucleos_mal > 0 {
                                        format!("LISTO: {} DESCARGA(S), {} NUCLEO(S), {} FALLO(S)",
                                            hechos, nucleos_ok, nucleos_mal)
                                    } else if nucleos_ok > 0 {
                                        format!("LISTO: {} DESCARGA(S), {} NUCLEO(S) INSTALADO(S)",
                                            hechos, nucleos_ok)
                                    } else {
                                        format!("LISTO: {} DESCARGA(S) TERMINADA(S)", hechos)
                                    };
                                }
                            });
                        }
                    }
                }
                blip_menu(990.0);
            }
            if ventana.is_key_pressed(Key::Backspace, KeyRepeat::No)
                || ventana.is_key_pressed(Key::Escape, KeyRepeat::No) || nav.volver
            {
                en_descargas = false;
            }
        }
        // Menu NUBE (U): Google Drive con rclone, cada quien su cuenta.
        if !en_juegos && !en_temas && !en_orden && !en_descargas && !en_nube && !en_instrucciones && !en_remapeo && jugando.is_none()
            && ventana.is_key_pressed(Key::U, KeyRepeat::No)
        {
            en_nube = true;
            nube_sel = 0;
            blip_menu(880.0);
            // Confirmar con que cuenta se inicio sesion (nombre/correo)
            // y traer el total del contador si esta activo.
            if !nube_cuenta_pedida && nube::estado() == nube::EstadoNube::Listo {
                nube_cuenta_pedida = true;
                let destino = nube_cuenta.clone();
                std::thread::spawn(move || {
                    let texto = match nube::cuenta() {
                        Some((nombre, correo)) if !correo.is_empty() => {
                            format!("SESION: {} ({})", texto_pantalla(&nombre), texto_pantalla(&correo))
                        }
                        Some((nombre, _)) => format!("SESION: {}", texto_pantalla(&nombre)),
                        None => "SESION: NO SE PUDO LEER TU CUENTA".to_string(),
                    };
                    if let Ok(mut e) = destino.lock() { *e = texto; }
                });
            }
            contador::refrescar_en_fondo(contador_estado.clone());
        }
        if en_nube {
            if (ventana.is_key_pressed(Key::Down, KeyRepeat::Yes) || nav.abajo) && nube_sel < 4 { nube_sel += 1; }
            if (ventana.is_key_pressed(Key::Up, KeyRepeat::Yes) || nav.arriba) && nube_sel > 0 { nube_sel -= 1; }
            if ventana.is_key_pressed(Key::Enter, KeyRepeat::No) || nav.confirmar {
                match nube_sel {
                    0 => {
                        let mensaje = nube::abrir_login()
                            .unwrap_or_else(|e| e);
                        if let Ok(mut e) = nube_estado.lock() { *e = mensaje; }
                        // Al volver a abrir U se relee la cuenta, por si
                        // el login cambio de cuenta.
                        nube_cuenta_pedida = false;
                        if let Ok(mut e) = nube_cuenta.lock() { e.clear(); }
                    }
                    1 => nube::sincronizar_en_fondo(true, nube_estado.clone()),
                    2 => nube::sincronizar_en_fondo(false, nube_estado.clone()),
                    3 => contador::alternar(contador_estado.clone()),
                    _ => {
                        nucleos_auto = !nucleos_auto;
                        guardar_clave_config("nucleos_auto",
                            if nucleos_auto { "si" } else { "no" });
                    }
                }
                blip_menu(990.0);
            }
            if ventana.is_key_pressed(Key::Backspace, KeyRepeat::No)
                || ventana.is_key_pressed(Key::Escape, KeyRepeat::No) || nav.volver
            {
                en_nube = false;
                // Si bajo favoritos/recientes, refrescar las tarjetas.
                favoritos = cargar_favoritos();
                recientes = cargar_recientes();
            }
        }
        if en_temas {
            if (ventana.is_key_pressed(Key::Down, KeyRepeat::Yes) || nav.abajo) && tema_sel + 1 < TEMAS.len() {
                tema_sel += 1;
                poner_tema(tema_sel);
            }
            if (ventana.is_key_pressed(Key::Up, KeyRepeat::Yes) || nav.arriba) && tema_sel > 0 {
                tema_sel -= 1;
                poner_tema(tema_sel);
            }
            if (ventana.is_key_pressed(Key::Right, KeyRepeat::Yes) || nav.derecha) && tema_sel + 1 < TEMAS.len() {
                tema_sel += 1;
                poner_tema(tema_sel);
            }
            if (ventana.is_key_pressed(Key::Left, KeyRepeat::Yes) || nav.izquierda) && tema_sel > 0 {
                tema_sel -= 1;
                poner_tema(tema_sel);
            }
            if ventana.is_key_pressed(Key::Backspace, KeyRepeat::No)
                || ventana.is_key_pressed(Key::Escape, KeyRepeat::No)
                || nav.volver
            {
                poner_tema(tema_previo);
                en_temas = false;
            }
        }
        if !en_juegos && !en_temas && !en_orden && !en_descargas && !en_nube && !en_instrucciones && !en_remapeo && jugando.is_none() && !ventana.is_key_down(Key::T) && (ventana.is_key_pressed(Key::Right, KeyRepeat::Yes) || nav.derecha) && seleccion + 1 < consolas.len() {
            seleccion += 1;
            blip_menu(660.0);
        }
        if !en_juegos && !en_temas && !en_orden && !en_descargas && !en_nube && !en_instrucciones && !en_remapeo && jugando.is_none() && !ventana.is_key_down(Key::T) && (ventana.is_key_pressed(Key::Left, KeyRepeat::Yes) || nav.izquierda) && seleccion > 0 {
            seleccion -= 1;
            blip_menu(560.0);
        }
        if !ventana.is_key_down(Key::Enter) {
            enter_listo = true;
        }
        if enter_listo && en_temas && (ventana.is_key_pressed(Key::Enter, KeyRepeat::No) || nav.confirmar) {
            enter_listo = false;
            poner_tema(tema_sel);
            guardar_clave_config("tema", TEMAS[tema_sel].id);
            tema_previo = tema_sel;
            en_temas = false;
            println!("Tema aplicado: {}", TEMAS[tema_sel].id);
        }
        if enter_listo && !en_juegos && !en_temas && !en_orden && !en_descargas && !en_nube && !en_instrucciones && !en_remapeo && (ventana.is_key_pressed(Key::Enter, KeyRepeat::No) || nav.confirmar) {
            enter_listo = false;
            if let Some(c) = consolas.get(seleccion) {
                cache_selector.invalidar();
                portada_cache = None;
                busqueda_global = false;
                juegos_todos = juegos_de_tarjeta(&mut cache_selector, c, &favoritos, &recientes);
                ordenar_juegos(&mut juegos_todos, modo_orden, &mut cache_selector, consolas[seleccion].carpeta);
                busqueda.clear();
                juegos = juegos_todos.clone();
                juego_sel = 0;
                en_juegos = true;
                blip_menu(880.0);
                println!("Abriendo juegos de {}: {}", c.nombre, juegos.len());
            }
        }
        // / en el carrusel: buscador global entre las 25 consolas.
        if !en_juegos && !en_temas && !en_instrucciones && !en_remapeo
            && jugando.is_none()
            && ventana.is_key_pressed(Key::Slash, KeyRepeat::No)
        {
            cache_selector.invalidar();
            portada_cache = None;
            busqueda_global = true;
            juegos_todos = todos_los_juegos(&mut cache_selector, &consolas);
            ordenar_juegos(&mut juegos_todos, 0, &mut cache_selector, "global");
            busqueda.clear();
            juegos = juegos_todos.clone();
            juego_sel = 0;
            en_juegos = true;
            blip_menu(880.0);
            println!("Buscador global: {} juegos", juegos.len());
        }
        if en_juegos && !en_temas && jugando.is_none() {
            if (ventana.is_key_pressed(Key::Down, KeyRepeat::Yes) || nav.abajo) && juego_sel + 1 < juegos.len() {
                juego_sel += 1;
                blip_menu(620.0);
            }
            if (ventana.is_key_pressed(Key::Up, KeyRepeat::Yes) || nav.arriba) && juego_sel > 0 {
                juego_sel -= 1;
                blip_menu(540.0);
            }
            if matches!(tema().estilo, Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico) {
                if (ventana.is_key_pressed(Key::Right, KeyRepeat::Yes) || nav.derecha) && juego_sel + 1 < juegos.len() {
                    juego_sel += 1;
                    blip_menu(620.0);
                }
                if (ventana.is_key_pressed(Key::Left, KeyRepeat::Yes) || nav.izquierda) && juego_sel > 0 {
                    juego_sel -= 1;
                    blip_menu(540.0);
                }
            }
            // Marcar/desmarcar favorito: Ctrl+F o Y del mando. En la
            // propia seccion Favoritos la lista se refresca al momento.
            let ctrl = ventana.is_key_down(Key::LeftCtrl) || ventana.is_key_down(Key::RightCtrl);
            if (ctrl && ventana.is_key_pressed(Key::F, KeyRepeat::No)) || nav.favorito {
                if let Some((carpeta, juego)) = juegos.get(juego_sel).cloned() {
                    if es_favorito(&favoritos, &carpeta, &juego) {
                        favoritos.retain(|(c, j)| !(c == &carpeta && j == &juego));
                        println!("Favorito quitado: {juego}");
                    } else {
                        favoritos.push((carpeta, juego.clone()));
                        println!("Favorito agregado: {juego}");
                    }
                    guardar_favoritos(&favoritos);
                    blip_menu(990.0);
                    if consolas[seleccion].carpeta == "favoritos" {
                        juegos_todos =
                            juegos_de_tarjeta(&mut cache_selector, &consolas[seleccion], &favoritos, &recientes);
                        ordenar_juegos(&mut juegos_todos, modo_orden, &mut cache_selector, consolas[seleccion].carpeta);
                        juegos = filtrar_juegos(&juegos_todos, &busqueda);
                        if juego_sel >= juegos.len() && juego_sel > 0 {
                            juego_sel -= 1;
                        }
                    }
                }
            }
            if jugando.is_none() && !ctrl {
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
            // / alterna entre buscar en todas las consolas o solo en
            // la tarjeta actual; el texto buscado se conserva.
            if jugando.is_none() && ventana.is_key_pressed(Key::Slash, KeyRepeat::No) {
                busqueda_global = !busqueda_global;
                juegos_todos = if busqueda_global {
                    todos_los_juegos(&mut cache_selector, &consolas)
                } else {
                    juegos_de_tarjeta(
                        &mut cache_selector,
                        &consolas[seleccion],
                        &favoritos,
                        &recientes,
                    )
                };
                ordenar_juegos(
                    &mut juegos_todos,
                    if busqueda_global { 0 } else { modo_orden },
                    &mut cache_selector,
                    if busqueda_global { "global" } else { consolas[seleccion].carpeta },
                );
                juegos = filtrar_juegos(&juegos_todos, &busqueda);
                juego_sel = 0;
                blip_menu(990.0);
            }
            if jugando.is_none() && ventana.is_key_pressed(Key::Tab, KeyRepeat::No) {
                modo_orden = (modo_orden + 1) % 4;
                ordenar_juegos(&mut juegos_todos, modo_orden, &mut cache_selector, consolas[seleccion].carpeta);
                juegos = filtrar_juegos(&juegos_todos, &busqueda);
                juego_sel = 0;
            }
            if nav.volver && !busqueda.is_empty() {
                busqueda.clear();
                juegos = filtrar_juegos(&juegos_todos, &busqueda);
                juego_sel = 0;
            } else if ventana.is_key_pressed(Key::Backspace, KeyRepeat::No) || nav.volver {
                if busqueda.is_empty() {
                    en_juegos = false;
                } else {
                    busqueda.pop();
                    juegos = filtrar_juegos(&juegos_todos, &busqueda);
                    juego_sel = 0;
                }
            }
            // Izquierda/derecha cambia de consola sin salir del selector
            if jugando.is_none() && (ventana.is_key_pressed(Key::Right, KeyRepeat::Yes) || nav.derecha) && seleccion + 1 < consolas.len() {
                seleccion += 1;
                busqueda_global = false;
                juegos_todos =
                    juegos_de_tarjeta(&mut cache_selector, &consolas[seleccion], &favoritos, &recientes);
                ordenar_juegos(&mut juegos_todos, modo_orden, &mut cache_selector, consolas[seleccion].carpeta);
                busqueda.clear();
                juegos = juegos_todos.clone();
                juego_sel = 0;
            }
            if jugando.is_none() && (ventana.is_key_pressed(Key::Left, KeyRepeat::Yes) || nav.izquierda) && seleccion > 0 {
                seleccion -= 1;
                busqueda_global = false;
                juegos_todos =
                    juegos_de_tarjeta(&mut cache_selector, &consolas[seleccion], &favoritos, &recientes);
                ordenar_juegos(&mut juegos_todos, modo_orden, &mut cache_selector, consolas[seleccion].carpeta);
                busqueda.clear();
                juegos = juegos_todos.clone();
                juego_sel = 0;
            }
            if enter_listo && jugando.is_none() && (ventana.is_key_pressed(Key::Enter, KeyRepeat::No) || nav.confirmar) {
                enter_listo = false;
                if let Some((carpeta_juego, j)) = juegos.get(juego_sel).cloned() {
                    // Desde Favoritos, la consola real es la del juego.
                    let c = consolas
                        .iter()
                        .find(|c| c.carpeta == carpeta_juego)
                        .unwrap_or(&consolas[seleccion]);
                    let ruta_juego = rutas::en_base(&format!("{carpeta_juego}/{j}"));
                    // Cadena de respaldo: si el nucleo preferido no carga,
                    // se prueba el siguiente y se avisa cual se uso.
                    let mut cargado = None;
                    for opcion in &c.nucleos {
                        let ruta_nucleo =
                            rutas::en_base(&format!("cores/{}.{EXTENSION_NUCLEO}", opcion.base));
                        if !ruta_nucleo.exists() {
                            continue;
                        }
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
                            juego_actual_ruta = ruta_juego.to_string_lossy().into_owned();
                            juego_actual_carpeta = carpeta_juego.clone();
                            juego_actual_archivo = j.clone();
                            consola_actual_nombre = c.nombre.clone();
                            velocidad = 1;
                            trucos = cargar_trucos(&juego_actual_nombre);
                            aplicar_trucos_elegidos(&juego_cargado, &trucos);
                            menu_trucos = false;
                            truco_sel = 0;
                            menu_ranuras = None;
                            confirmar_reemplazo = false;
                            mando_listo = false;
                            proximo_frame = std::time::Instant::now();
                            registrar_en_recientes(&mut recientes, &carpeta_juego, &j);
                            guardar_recientes(&recientes);
                            // Para el envio semanal anonimo de nombres.
                            contador::registrar_juego(&carpeta_juego, &j);
                            // Retomar donde quedaste: estado autoguardado
                            // al salir (y cada 30 s). 4 reinicia de cero.
                            rebobinado = extras::Rebobinado::nuevo(
                                juego_cargado.tamano_estado());
                            ultimo_rebobinado = std::time::Instant::now();
                            ultimo_retomar = std::time::Instant::now();
                            panel_extra = None;
                            reto_activo = None;
                            notas = extras::cargar_notas(&juego_actual_nombre);
                            retos = extras::cargar_retos(&juego_actual_nombre);
                            if retomar_activo {
                                let ruta = extras::ruta_retomar(&juego_actual_nombre);
                                if std::path::Path::new(&ruta).exists()
                                    && juego_cargado.cargar_estado(&ruta)
                                {
                                    println!("Retomado donde quedaste: {ruta}");
                                    aviso_en_juego = Some((
                                        if ingles { "RESUMED - 4 RESTARTS".into() }
                                        else { "RETOMADO - 4 REINICIA".into() },
                                        std::time::Instant::now()
                                            + std::time::Duration::from_secs(3),
                                    ));
                                }
                            }
                            // Logros RA: identificar por hash y cargar
                            // el set (solo si hay sesion guardada).
                            if let Some(consola_ra) = logros::consola_ra(&carpeta_juego, &j) {
                                logros::cargar_juego(consola_ra,
                                    &ruta_juego.to_string_lossy(), &juego_cargado);
                            }
                            jugando = Some(juego_cargado);
                        }
                        None => {
                            println!("No se pudo cargar {j} con ningun nucleo de {}", c.nombre);
                            aviso_menu = Some((
                                if consola_tiene_nucleo(c) {
                                    if ingles { "COULD NOT LOAD THE GAME".into() }
                                    else { "NO SE PUDO CARGAR EL JUEGO".into() }
                                } else if ingles {
                                    "NO CORE YET: PUT IT IN THE CORES FOLDER".into()
                                } else {
                                    "SIN NUCLEO TODAVIA: PONLO EN LA CARPETA CORES".into()
                                },
                                std::time::Instant::now()
                                    + std::time::Duration::from_secs(4),
                            ));
                        }
                    }
                }
            }
        }
        // Deslizamiento suave hacia la consola elegida
        let objetivo = seleccion as f32;
        desplazamiento += (objetivo - desplazamiento) * 0.16;
        if (objetivo - desplazamiento).abs() < 0.001 { desplazamiento = objetivo; }
        let objetivo_juego = juego_sel as f32;
        if (objetivo_juego - desplazamiento_juego).abs() > 3.0 {
            desplazamiento_juego = objetivo_juego;
        } else {
            desplazamiento_juego += (objetivo_juego - desplazamiento_juego) * 0.18;
            if (objetivo_juego - desplazamiento_juego).abs() < 0.001 {
                desplazamiento_juego = objetivo_juego;
            }
        }
        let tiempo = reloj.elapsed().as_secs_f32();

        dibujar_fondo(&mut buffer, tiempo);
        if let Some(juego_actual) = &jugando {
            // Ayuda dentro del juego con I: pausa y panel sin cerrar el juego.
            if ventana.is_key_pressed(Key::I, KeyRepeat::No) {
                ayuda_en_juego = !ayuda_en_juego;
            }
            if ayuda_en_juego {
                ventana.set_target_fps(60);
                dibujar_fondo(&mut buffer, tiempo);
                dibujar_instrucciones(&mut buffer, &consola_actual_nombre, ingles, &mandos);
                if !matches!(tema().estilo, Estilo::Dark | Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico) { scanlines(&mut buffer); }
                ventana.update_with_buffer(&buffer, ANCHO, ALTO).expect("Error al dibujar");
                if ventana.is_key_pressed(Key::Escape, KeyRepeat::No)
                    || ventana.is_key_pressed(Key::Backspace, KeyRepeat::No)
                    || nav.volver
                {
                    ayuda_en_juego = false;
                }
                continue;
            }
            // Menu de ranuras (5 guardar / 8 cargar): pausa el juego.
            if let Some(guardar) = menu_ranuras {
                ventana.set_target_fps(60);
                let mut accion: Option<usize> = None;
                if ventana.is_key_pressed(Key::Down, KeyRepeat::Yes) || nav.abajo {
                    ranura_sel = (ranura_sel + 1) % RANURAS;
                    confirmar_reemplazo = false;
                }
                if ventana.is_key_pressed(Key::Up, KeyRepeat::Yes) || nav.arriba {
                    ranura_sel = (ranura_sel + RANURAS - 1) % RANURAS;
                    confirmar_reemplazo = false;
                }
                if ventana.is_key_pressed(Key::Tab, KeyRepeat::No)
                    || ventana.is_key_pressed(Key::Left, KeyRepeat::No)
                    || ventana.is_key_pressed(Key::Right, KeyRepeat::No)
                    || nav.izquierda
                    || nav.derecha
                {
                    menu_ranuras = Some(!guardar);
                    confirmar_reemplazo = false;
                }
                // Numero directo: 1..9 y 0 = ranura 10.
                for n in 0..=9u8 {
                    if numero_presionado(&ventana, n) {
                        ranura_sel = if n == 0 { 9 } else { (n - 1) as usize };
                        accion = Some(ranura_sel);
                    }
                }
                if ventana.is_key_pressed(Key::Enter, KeyRepeat::No) || nav.confirmar {
                    accion = Some(ranura_sel);
                }
                if let Some(ranura) = accion {
                    let ruta = ruta_ranura(&juego_actual_nombre, ranura);
                    let ocupada = std::fs::metadata(&ruta).map(|m| m.len() > 0).unwrap_or(false);
                    if guardar && ocupada && !confirmar_reemplazo {
                        // No pisar una ranura ocupada sin confirmar.
                        confirmar_reemplazo = true;
                    } else if !guardar && !ocupada {
                        aviso_en_juego = Some((
                            format!("RANURA {} VACIA", ranura + 1),
                            std::time::Instant::now() + std::time::Duration::from_secs(2),
                        ));
                        menu_ranuras = None;
                    } else {
                        let ok = if guardar {
                            juego_actual.guardar_estado(&ruta)
                        } else {
                            juego_actual.cargar_estado(&ruta)
                        };
                        if guardar && ok {
                            guardar_miniatura(&juego_actual_nombre, ranura);
                        }
                        println!("{} ranura {}: {ok}",
                            if guardar { "Guardar" } else { "Cargar" }, ranura + 1);
                        aviso_en_juego = Some((
                            if ok {
                                format!("{} RANURA {}",
                                    if guardar { "GUARDADO" } else { "CARGADO" }, ranura + 1)
                            } else if guardar {
                                "NO SE PUDO GUARDAR".into()
                            } else {
                                "NO SE PUDO CARGAR".into()
                            },
                            std::time::Instant::now() + std::time::Duration::from_secs(2),
                        ));
                        menu_ranuras = None;
                        confirmar_reemplazo = false;
                        // Que el Enter/A de confirmar no entre como Start/A.
                        enter_listo = false;
                        mando_listo = false;
                    }
                }
                if ventana.is_key_pressed(Key::Escape, KeyRepeat::No)
                    || ventana.is_key_pressed(Key::Backspace, KeyRepeat::No)
                    || nav.volver
                {
                    menu_ranuras = None;
                    confirmar_reemplazo = false;
                    // No seguir este frame: el mismo ESC cerraria el juego.
                    continue;
                }
                if menu_ranuras.is_none() {
                    // La accion cerro el menu: no seguir este frame, o el
                    // numero elegido (1/2/3/5/6/8) dispararia velocidad,
                    // guardado interno o reabriria el menu.
                    continue;
                }
                if let Some(guardar_ahora) = menu_ranuras {
                    dibujar_fondo(&mut buffer, tiempo);
                    dibujar_ranuras(&mut buffer, &juego_actual_nombre,
                        guardar_ahora, ranura_sel, confirmar_reemplazo, ingles,
                        &miniaturas_ranuras);
                    if !matches!(tema().estilo, Estilo::Dark | Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico) { scanlines(&mut buffer); }
                    ventana.update_with_buffer(&buffer, ANCHO, ALTO)
                        .expect("Error al dibujar");
                    continue;
                }
            }
            // Menu de trucos (C): pausa, elegir uno por uno.
            if menu_trucos {
                ventana.set_target_fps(60);
                let total = trucos.len();
                if total > 0 {
                    if ventana.is_key_pressed(Key::Down, KeyRepeat::Yes) || nav.abajo {
                        truco_sel = (truco_sel + 1) % total;
                    }
                    if ventana.is_key_pressed(Key::Up, KeyRepeat::Yes) || nav.arriba {
                        truco_sel = (truco_sel + total - 1) % total;
                    }
                    if ventana.is_key_pressed(Key::PageDown, KeyRepeat::Yes) {
                        truco_sel = (truco_sel + 10).min(total - 1);
                    }
                    if ventana.is_key_pressed(Key::PageUp, KeyRepeat::Yes) {
                        truco_sel = truco_sel.saturating_sub(10);
                    }
                    if ventana.is_key_pressed(Key::Home, KeyRepeat::No) { truco_sel = 0; }
                    if ventana.is_key_pressed(Key::End, KeyRepeat::No) { truco_sel = total - 1; }
                    let alternar = ventana.is_key_pressed(Key::Enter, KeyRepeat::No)
                        || ventana.is_key_pressed(Key::Space, KeyRepeat::No)
                        || ventana.is_key_pressed(Key::Left, KeyRepeat::No)
                        || ventana.is_key_pressed(Key::Right, KeyRepeat::No)
                        || nav.confirmar || nav.izquierda || nav.derecha;
                    if alternar {
                        trucos[truco_sel].activo = !trucos[truco_sel].activo;
                        aplicar_trucos_elegidos(juego_actual, &trucos);
                        guardar_trucos_activos(&juego_actual_nombre, &trucos);
                        blip_menu(if trucos[truco_sel].activo { 990.0 } else { 440.0 });
                    }
                    if ventana.is_key_pressed(Key::A, KeyRepeat::No) {
                        for truco in trucos.iter_mut() { truco.activo = true; }
                        aplicar_trucos_elegidos(juego_actual, &trucos);
                        guardar_trucos_activos(&juego_actual_nombre, &trucos);
                    }
                    if ventana.is_key_pressed(Key::N, KeyRepeat::No) {
                        for truco in trucos.iter_mut() { truco.activo = false; }
                        aplicar_trucos_elegidos(juego_actual, &trucos);
                        guardar_trucos_activos(&juego_actual_nombre, &trucos);
                    }
                }
                if ventana.is_key_pressed(Key::Escape, KeyRepeat::No)
                    || ventana.is_key_pressed(Key::Backspace, KeyRepeat::No)
                    || ventana.is_key_pressed(Key::C, KeyRepeat::No)
                    || nav.volver
                {
                    menu_trucos = false;
                    let activos = trucos.iter().filter(|t| t.activo).count();
                    aviso_en_juego = Some((
                        if ingles { format!("CHEATS {activos}/{}", trucos.len()) }
                        else { format!("TRUCOS {activos}/{}", trucos.len()) },
                        std::time::Instant::now() + std::time::Duration::from_secs(2),
                    ));
                    enter_listo = false;
                    mando_listo = false;
                    continue;
                }
                dibujar_fondo(&mut buffer, tiempo);
                dibujar_trucos(&mut buffer, &juego_actual_nombre, &trucos, truco_sel, ingles);
                if !matches!(tema().estilo, Estilo::Dark | Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico) { scanlines(&mut buffer); }
                ventana.update_with_buffer(&buffer, ANCHO, ALTO).expect("Error al dibujar");
                continue;
            }

            // Paneles extras (N/L/G/J/P): pausa, como trucos.
            if let Some(panel) = panel_extra {
                ventana.set_target_fps(60);
                let cerrar = ventana.is_key_pressed(Key::Escape, KeyRepeat::No)
                    || nav.volver;
                let (titulo, lineas, pie): (String, Vec<String>, String) = match panel {
                    PanelExtra::Notas => {
                        // Escribir nota nueva: letras como en el buscador.
                        let teclas: [(Key, char); 37] = [
                            (Key::A,'a'),(Key::B,'b'),(Key::C,'c'),(Key::D,'d'),
                            (Key::E,'e'),(Key::F,'f'),(Key::G,'g'),(Key::H,'h'),
                            (Key::I,'i'),(Key::J,'j'),(Key::K,'k'),(Key::L,'l'),
                            (Key::M,'m'),(Key::N,'n'),(Key::O,'o'),(Key::P,'p'),
                            (Key::Q,'q'),(Key::R,'r'),(Key::S,'s'),(Key::T,'t'),
                            (Key::U,'u'),(Key::V,'v'),(Key::W,'w'),(Key::X,'x'),
                            (Key::Y,'y'),(Key::Z,'z'),(Key::Space,' '),
                            (Key::Key0,'0'),(Key::Key1,'1'),(Key::Key2,'2'),
                            (Key::Key3,'3'),(Key::Key4,'4'),(Key::Key5,'5'),
                            (Key::Key6,'6'),(Key::Key7,'7'),(Key::Key8,'8'),
                            (Key::Key9,'9'),
                        ];
                        for (tecla, ch) in teclas {
                            if ventana.is_key_pressed(tecla, KeyRepeat::No)
                                && nota_nueva.len() < 70
                            {
                                nota_nueva.push(ch);
                            }
                        }
                        if ventana.is_key_pressed(Key::Backspace, KeyRepeat::Yes) {
                            nota_nueva.pop();
                        }
                        if ventana.is_key_pressed(Key::Enter, KeyRepeat::No)
                            && !nota_nueva.trim().is_empty()
                        {
                            notas.push(nota_nueva.trim().to_string());
                            extras::guardar_notas(&juego_actual_nombre, &notas);
                            nota_nueva.clear();
                        }
                        if ventana.is_key_pressed(Key::Delete, KeyRepeat::No)
                            && !notas.is_empty()
                        {
                            notas.pop();
                            extras::guardar_notas(&juego_actual_nombre, &notas);
                        }
                        let mut l: Vec<String> = notas.clone();
                        if l.is_empty() {
                            l.push(if ingles { "NO NOTES YET. TYPE AND PRESS ENTER.".into() }
                                   else { "SIN NOTAS. ESCRIBE Y DA ENTER.".into() });
                        }
                        l.push(String::new());
                        l.push(format!("> {}_", nota_nueva));
                        l.push(format!("{}: {} (9)",
                            if ingles { "SCREENSHOTS OF THIS GAME" }
                            else { "CAPTURAS DE ESTE JUEGO" },
                            extras::contar_capturas(&juego_actual_nombre)));
                        (if ingles { "NOTES / GUIDE".into() } else { "NOTAS / GUIA".into() },
                         l,
                         if ingles { "ENTER ADD  DEL DELETE LAST  ESC CLOSE".into() }
                         else { "ENTER AGREGAR  SUPR BORRAR ULTIMA  ESC CERRAR".into() })
                    }
                    PanelExtra::Ocr => {
                        let resultado = ocr_resultado.lock().unwrap().clone();
                        let l = match &resultado {
                            None if ocr_en_curso => vec![
                                if ingles { "READING SCREEN... FIRST TIME DOWNLOADS MODELS".into() }
                                else { "LEYENDO PANTALLA... LA 1A VEZ DESCARGA MODELOS".into() }],
                            None => vec![
                                if ingles { "PRESS ENTER TO READ THE SCREEN (OCR)".into() }
                                else { "ENTER PARA LEER LA PANTALLA (OCR)".into() },
                                if ingles { "LATIN LETTERS ONLY, NO JAPANESE".into() }
                                else { "SOLO LETRAS LATINAS, NO JAPONES".into() }],
                            Some(Err(e)) => vec![format!("OCR: {e}")],
                            Some(Ok(texto)) if texto.trim().is_empty() => vec![
                                if ingles { "NO TEXT FOUND ON SCREEN".into() }
                                else { "NO SE ENCONTRO TEXTO EN PANTALLA".into() }],
                            Some(Ok(texto)) => {
                                let mut l = vec![if ingles { "ORIGINAL:".into() }
                                                 else { "ORIGINAL:".into() }];
                                l.extend(envolver_texto(texto, 68).into_iter().take(9));
                                l.push(String::new());
                                l.push("EN -> ES:".into());
                                let traducido: Vec<String> = texto.lines()
                                    .map(extras::traducir_en_es).collect();
                                l.extend(envolver_texto(&traducido.join("\n"), 68)
                                    .into_iter().take(9));
                                l
                            }
                        };
                        if ventana.is_key_pressed(Key::Enter, KeyRepeat::No)
                            && !ocr_en_curso
                        {
                            if let Some(frame) = &*juego::FRAME.lock().unwrap() {
                                ocr_en_curso = true;
                                *ocr_resultado.lock().unwrap() = None;
                                let pixeles = frame.pixeles.clone();
                                let (ancho, alto) = (frame.ancho, frame.alto);
                                let destino = ocr_resultado.clone();
                                std::thread::spawn(move || {
                                    let r = extras::ocr_frame(&pixeles, ancho, alto);
                                    *destino.lock().unwrap() = Some(r);
                                });
                            }
                        }
                        if ocr_en_curso && ocr_resultado.lock().unwrap().is_some() {
                            ocr_en_curso = false;
                        }
                        (if ingles { "OCR TRANSLATE".into() } else { "OCR TRADUCIR".into() },
                         l,
                         if ingles { "ENTER READ AGAIN  ESC CLOSE".into() }
                         else { "ENTER LEER OTRA VEZ  ESC CERRAR".into() })
                    }
                    PanelExtra::Accesibilidad => {
                        let opciones = 4usize;
                        if ventana.is_key_pressed(Key::Down, KeyRepeat::Yes) || nav.abajo {
                            extra_sel = (extra_sel + 1) % opciones;
                        }
                        if ventana.is_key_pressed(Key::Up, KeyRepeat::Yes) || nav.arriba {
                            extra_sel = (extra_sel + opciones - 1) % opciones;
                        }
                        let cambiar = ventana.is_key_pressed(Key::Enter, KeyRepeat::No)
                            || ventana.is_key_pressed(Key::Right, KeyRepeat::No)
                            || nav.confirmar || nav.derecha;
                        if cambiar {
                            match extra_sel {
                                0 => {
                                    camara_lenta = if camara_lenta >= 1.0 { 0.5 }
                                        else if camara_lenta >= 0.5 { 0.25 } else { 1.0 };
                                    guardar_clave_config("camara_lenta",
                                        &((camara_lenta * 1000.0) as u32).to_string());
                                }
                                1 => {
                                    filtro_color = (filtro_color + 1) % 5;
                                    guardar_clave_config("filtro",
                                        &filtro_color.to_string());
                                }
                                2 => {
                                    retomar_activo = !retomar_activo;
                                    guardar_clave_config("retomar",
                                        if retomar_activo { "si" } else { "no" });
                                }
                                _ => { panel_extra = None; en_remapeo = true; }
                            }
                        }
                        let marca = |i: usize| if i == extra_sel { "> " } else { "  " };
                        let l = vec![
                            format!("{}{}: x{}", marca(0),
                                if ingles { "SLOW MOTION" } else { "CAMARA LENTA" },
                                camara_lenta),
                            format!("{}{}: {}", marca(1),
                                if ingles { "COLOR FILTER" } else { "FILTRO DE COLOR" },
                                extras::FILTROS[filtro_color as usize]),
                            format!("{}{}: {}", marca(2),
                                if ingles { "RESUME ON OPEN" } else { "RETOMAR AL ABRIR" },
                                if retomar_activo { "SI" } else { "NO" }),
                            format!("{}{}", marca(3),
                                if ingles { "REMAP GAMEPAD (TOTAL)" }
                                else { "REMAPEAR MANDO (TOTAL)" }),
                            String::new(),
                            if ingles { "SLOW MOTION MAY DISTORT AUDIO".into() }
                            else { "LA CAMARA LENTA PUEDE DISTORSIONAR EL AUDIO".into() },
                        ];
                        (if ingles { "ACCESSIBILITY".into() } else { "ACCESIBILIDAD".into() },
                         l,
                         if ingles { "ARROWS CHOOSE  ENTER CHANGE  ESC CLOSE".into() }
                         else { "FLECHAS ELEGIR  ENTER CAMBIAR  ESC CERRAR".into() })
                    }
                    PanelExtra::Retos => {
                        // Filas: crear, cargar/terminar por reto.
                        let filas = retos.len() + 1;
                        if ventana.is_key_pressed(Key::Down, KeyRepeat::Yes) || nav.abajo {
                            reto_sel = (reto_sel + 1) % filas;
                        }
                        if ventana.is_key_pressed(Key::Up, KeyRepeat::Yes) || nav.arriba {
                            reto_sel = (reto_sel + filas - 1) % filas;
                        }
                        if ventana.is_key_pressed(Key::Enter, KeyRepeat::No) || nav.confirmar {
                            if reto_sel == 0 {
                                // Crear reto desde el estado actual: todos
                                // arrancan de aqui y compiten por tiempo.
                                let nombre = format!("RETO {}", retos.len() + 1);
                                let ruta = extras::ruta_estado_reto(
                                    &juego_actual_nombre, &nombre);
                                if juego_actual.guardar_estado(&ruta) {
                                    retos.push(extras::Reto {
                                        nombre, mejor_ms: None });
                                    extras::guardar_marcas(&juego_actual_nombre, &retos);
                                }
                            } else if let Some((nombre, inicio)) = reto_activo.clone() {
                                if retos[reto_sel - 1].nombre == nombre {
                                    let ms = inicio.elapsed().as_millis() as u64;
                                    let reto = &mut retos[reto_sel - 1];
                                    if reto.mejor_ms.map(|m| ms < m).unwrap_or(true) {
                                        reto.mejor_ms = Some(ms);
                                    }
                                    extras::guardar_marcas(&juego_actual_nombre, &retos);
                                    reto_activo = None;
                                    aviso_en_juego = Some((
                                        format!("RETO {} {}",
                                            if ingles { "TIME" } else { "TIEMPO" },
                                            extras::formato_tiempo(ms)),
                                        std::time::Instant::now()
                                            + std::time::Duration::from_secs(3)));
                                }
                            } else {
                                let nombre = retos[reto_sel - 1].nombre.clone();
                                let ruta = extras::ruta_estado_reto(
                                    &juego_actual_nombre, &nombre);
                                if juego_actual.cargar_estado(&ruta) {
                                    reto_activo = Some((nombre,
                                        std::time::Instant::now()));
                                    rebobinado.limpiar();
                                    panel_extra = None;
                                }
                            }
                        }
                        let mut l = vec![format!("{} {}",
                            if reto_sel == 0 { ">" } else { " " },
                            if ingles { "CREATE CHALLENGE FROM HERE" }
                            else { "CREAR RETO DESDE AQUI" })];
                        for (i, reto) in retos.iter().enumerate() {
                            let activo = reto_activo.as_ref()
                                .map(|(n, _)| n == &reto.nombre).unwrap_or(false);
                            l.push(format!("{} {}  {}: {}{}",
                                if reto_sel == i + 1 { ">" } else { " " },
                                reto.nombre,
                                if ingles { "BEST" } else { "MEJOR" },
                                reto.mejor_ms.map(extras::formato_tiempo)
                                    .unwrap_or_else(|| "--".into()),
                                if activo {
                                    if ingles { "  RUNNING: ENTER FINISHES" }
                                    else { "  CORRIENDO: ENTER TERMINA" }
                                } else { "" }));
                        }
                        if retos.is_empty() {
                            l.push(if ingles { "EVERYONE STARTS FROM THE SAME STATE".into() }
                                   else { "TODOS ARRANCAN DEL MISMO ESTADO".into() });
                            l.push(if ingles { "LOCAL TIMES, FOR FRIENDS ONLY".into() }
                                   else { "MARCAS LOCALES, SOLO ENTRE CONOCIDOS".into() });
                        }
                        (if ingles { "CHALLENGES".into() } else { "RETOS".into() },
                         l,
                         if ingles { "ENTER CREATE / START / FINISH  ESC CLOSE".into() }
                         else { "ENTER CREAR / ARRANCAR / TERMINAR  ESC CERRAR".into() })
                    }
                    PanelExtra::Online => {
                        // IP del anfitrion se teclea con numeros y punto.
                        for n in 0..=9u8 {
                            if numero_presionado(&ventana, n)
                                && ip_online.len() < 15
                            {
                                ip_online.push(char::from_digit(n as u32, 10).unwrap());
                            }
                        }
                        if ventana.is_key_pressed(Key::Period, KeyRepeat::No)
                            && ip_online.len() < 15
                        {
                            ip_online.push('.');
                        }
                        if ventana.is_key_pressed(Key::Backspace, KeyRepeat::Yes) {
                            ip_online.pop();
                        }
                        if ventana.is_key_pressed(Key::H, KeyRepeat::No) {
                            online.hospedar();
                        }
                        if ventana.is_key_pressed(Key::Enter, KeyRepeat::No)
                            && !ip_online.is_empty()
                        {
                            online.conectar(&ip_online);
                        }
                        if ventana.is_key_pressed(Key::Delete, KeyRepeat::No) {
                            online.cerrar();
                        }
                        online.aceptar(juego_actual.estado_bytes());
                        let l = vec![
                            format!("{}: {}", if ingles { "STATUS" } else { "ESTADO" },
                                online.estado),
                            String::new(),
                            if ingles { "H HOST A GAME (YOU ARE PLAYER 1)".into() }
                            else { "H HOSPEDAR (ERES JUGADOR 1)".into() },
                            format!("{}: {}:{ }", if ingles { "YOUR IP" } else { "TU IP" },
                                extras::ip_local(), extras::PUERTO_ONLINE),
                            String::new(),
                            format!("{}: {}_", if ingles { "HOST IP" } else { "IP DEL ANFITRION" },
                                ip_online),
                            if ingles { "ENTER JOIN (YOU ARE PLAYER 2)".into() }
                            else { "ENTER UNIRTE (ERES JUGADOR 2)".into() },
                            String::new(),
                            if ingles { "SAME GAME, CORE AND VERSION. LOCAL NETWORK.".into() }
                            else { "MISMO JUEGO, NUCLEO Y VERSION. RED LOCAL.".into() },
                            if ingles { "BETA: MAY DESYNC IF NETWORK LAGS".into() }
                            else { "BETA: SE PUEDE DESINCRONIZAR SI LA RED SE ATRASA".into() },
                        ];
                        (if ingles { "ONLINE (BETA)".into() } else { "ONLINE (BETA)".into() },
                         l,
                         if ingles { "H HOST  ENTER JOIN  DEL DISCONNECT  ESC CLOSE".into() }
                         else { "H HOSPEDAR  ENTER UNIRTE  SUPR DESCONECTAR  ESC CERRAR".into() })
                    }
                    PanelExtra::OpcionesNucleo => {
                        // Opciones propias del nucleo (libretro): flechas
                        // eligen, izquierda/derecha o Enter cambian el
                        // valor y se guarda por nucleo al instante.
                        let opciones = juego::opciones_nucleo();
                        if !opciones.is_empty() {
                            opcion_sel = opcion_sel.min(opciones.len() - 1);
                            if ventana.is_key_pressed(Key::Down, KeyRepeat::Yes) || nav.abajo {
                                opcion_sel = (opcion_sel + 1) % opciones.len();
                            }
                            if ventana.is_key_pressed(Key::Up, KeyRepeat::Yes) || nav.arriba {
                                opcion_sel = (opcion_sel + opciones.len() - 1) % opciones.len();
                            }
                            if ventana.is_key_pressed(Key::PageDown, KeyRepeat::Yes) {
                                opcion_sel = (opcion_sel + 10).min(opciones.len() - 1);
                            }
                            if ventana.is_key_pressed(Key::PageUp, KeyRepeat::Yes) {
                                opcion_sel = opcion_sel.saturating_sub(10);
                            }
                            let paso: i32 = if ventana.is_key_pressed(Key::Right, KeyRepeat::No)
                                || ventana.is_key_pressed(Key::Enter, KeyRepeat::No) || nav.derecha {
                                1
                            } else if ventana.is_key_pressed(Key::Left, KeyRepeat::No) || nav.izquierda {
                                -1
                            } else { 0 };
                            if paso != 0 {
                                let opcion = &opciones[opcion_sel];
                                let actual = opcion.permitidos.iter()
                                    .position(|v| v == &opcion.valor).unwrap_or(0) as i32;
                                let total = opcion.permitidos.len() as i32;
                                let nuevo = &opcion.permitidos[((actual + paso).rem_euclid(total)) as usize];
                                juego::cambiar_opcion_nucleo(&opcion.clave, nuevo);
                            }
                        }
                        let opciones = juego::opciones_nucleo();
                        let mut l = vec![format!("{}: {} ({} {})",
                            if ingles { "CORE" } else { "NUCLEO" },
                            juego::nombre_nucleo_actual().to_uppercase(),
                            opciones.len(),
                            if ingles { "OPTIONS" } else { "OPCIONES" })];
                        if opciones.is_empty() {
                            l.push(if ingles { "THIS CORE HAS NO OPTIONS".into() }
                                   else { "ESTE NUCLEO NO TIENE OPCIONES".into() });
                        }
                        const VISIBLES: usize = 16;
                        let inicio = opcion_sel.saturating_sub(VISIBLES - 1)
                            .min(opciones.len().saturating_sub(VISIBLES));
                        for (fila, opcion) in opciones.iter().skip(inicio).take(VISIBLES).enumerate() {
                            let i = inicio + fila;
                            let desc: String = opcion.descripcion.chars().take(38).collect();
                            let valor: String = opcion.valor.chars().take(22).collect();
                            l.push(format!("{} {:38} < {} >",
                                if i == opcion_sel { ">" } else { " " }, desc, valor));
                        }
                        l.push(String::new());
                        l.push(if ingles { "SAVED PER CORE. SOME APPLY ON REOPENING THE GAME.".into() }
                               else { "SE GUARDA POR NUCLEO. ALGUNAS APLICAN AL REABRIR EL JUEGO.".into() });
                        (if ingles { "CORE OPTIONS".into() } else { "OPCIONES DEL NUCLEO".into() },
                         l,
                         if ingles { "ARROWS CHOOSE  LEFT/RIGHT CHANGE  ESC CLOSE".into() }
                         else { "FLECHAS ELEGIR  IZQ/DER CAMBIAR  ESC CERRAR".into() })
                    }
                    PanelExtra::Logros => {
                        logros::en_pausa();
                        let usuario = logros::usuario();
                        let sesion = logros::sesion_guardada();
                        // Con sesion y juego sin cargar: identificarlo.
                        if !usuario.is_empty() && !logros::juego_cargado() && !ra_carga_pedida {
                            ra_carga_pedida = true;
                            if let Some(consola_ra) = logros::consola_ra(
                                &juego_actual_carpeta, &juego_actual_archivo) {
                                logros::cargar_juego(consola_ra,
                                    &juego_actual_ruta, juego_actual);
                            }
                        }
                        let mut l: Vec<String> = Vec::new();
                        if usuario.is_empty() && sesion.is_none() {
                            // Login: teclear usuario y contrasena (no se
                            // guarda la contrasena, solo el token).
                            let teclas: [(Key, char); 37] = [
                                (Key::A,'a'),(Key::B,'b'),(Key::C,'c'),(Key::D,'d'),
                                (Key::E,'e'),(Key::F,'f'),(Key::G,'g'),(Key::H,'h'),
                                (Key::I,'i'),(Key::J,'j'),(Key::K,'k'),(Key::L,'l'),
                                (Key::M,'m'),(Key::N,'n'),(Key::O,'o'),(Key::P,'p'),
                                (Key::Q,'q'),(Key::R,'r'),(Key::S,'s'),(Key::T,'t'),
                                (Key::U,'u'),(Key::V,'v'),(Key::W,'w'),(Key::X,'x'),
                                (Key::Y,'y'),(Key::Z,'z'),(Key::Space,' '),
                                (Key::Key0,'0'),(Key::Key1,'1'),(Key::Key2,'2'),
                                (Key::Key3,'3'),(Key::Key4,'4'),(Key::Key5,'5'),
                                (Key::Key6,'6'),(Key::Key7,'7'),(Key::Key8,'8'),
                                (Key::Key9,'9'),
                            ];
                            let mayus = ventana.is_key_down(Key::LeftShift)
                                || ventana.is_key_down(Key::RightShift);
                            for (tecla, ch) in teclas {
                                if ventana.is_key_pressed(tecla, KeyRepeat::No) {
                                    let ch = if mayus { ch.to_ascii_uppercase() } else { ch };
                                    if ra_campo == 0 && ra_usuario.len() < 32 {
                                        ra_usuario.push(ch);
                                    } else if ra_campo == 1 && ra_contrasena.len() < 64 {
                                        ra_contrasena.push(ch);
                                    }
                                }
                            }
                            if ventana.is_key_pressed(Key::Backspace, KeyRepeat::Yes) {
                                if ra_campo == 0 { ra_usuario.pop(); }
                                else { ra_contrasena.pop(); }
                            }
                            if ventana.is_key_pressed(Key::Tab, KeyRepeat::No)
                                || ventana.is_key_pressed(Key::Down, KeyRepeat::No)
                                || ventana.is_key_pressed(Key::Up, KeyRepeat::No)
                            {
                                ra_campo = 1 - ra_campo;
                            }
                            if ventana.is_key_pressed(Key::Enter, KeyRepeat::No) {
                                if ra_campo == 0 {
                                    ra_campo = 1;
                                } else if !ra_usuario.trim().is_empty()
                                    && !ra_contrasena.is_empty()
                                {
                                    logros::login_contrasena(
                                        ra_usuario.trim(), &ra_contrasena);
                                    ra_contrasena.clear();
                                }
                            }
                            l.push(if ingles { "RETROACHIEVEMENTS: YOUR OWN ACCOUNT".into() }
                                   else { "RETROACHIEVEMENTS: TU PROPIA CUENTA".into() });
                            l.push(if ingles { "SOFTCORE MODE (CHEATS/REWIND EXIST HERE)".into() }
                                   else { "MODO SOFTCORE (AQUI HAY TRUCOS Y REBOBINAR)".into() });
                            l.push(String::new());
                            l.push(format!("{} {}: {}_",
                                if ra_campo == 0 { ">" } else { " " },
                                if ingles { "USER" } else { "USUARIO" }, ra_usuario));
                            l.push(format!("{} {}: {}_",
                                if ra_campo == 1 { ">" } else { " " },
                                if ingles { "PASSWORD" } else { "CONTRASENA" },
                                "*".repeat(ra_contrasena.len())));
                            l.push(String::new());
                            l.push(if ingles { "PASSWORD IS NEVER SAVED, ONLY THE TOKEN".into() }
                                   else { "LA CONTRASENA NUNCA SE GUARDA, SOLO EL TOKEN".into() });
                            l.push(if ingles { "NO ACCOUNT? CREATE ONE AT RETROACHIEVEMENTS.ORG".into() }
                                   else { "SIN CUENTA? CREALA EN RETROACHIEVEMENTS.ORG".into() });
                        } else {
                            if ventana.is_key_pressed(Key::Delete, KeyRepeat::No) {
                                logros::cerrar_sesion();
                                ra_usuario.clear();
                            }
                            let nombre = if usuario.is_empty() {
                                sesion.as_ref().map(|(u, _)| u.clone()).unwrap_or_default()
                            } else { usuario.clone() };
                            l.push(format!("{}: {}",
                                if ingles { "USER" } else { "USUARIO" },
                                nombre.to_uppercase()));
                            if logros::consola_ra(&juego_actual_carpeta,
                                &juego_actual_archivo).is_none() {
                                l.push(if ingles { "RA HAS NO ACHIEVEMENTS FOR THIS CONSOLE".into() }
                                       else { "RA NO TIENE LOGROS PARA ESTA CONSOLA".into() });
                            }
                            let lista = logros::lista_logros();
                            if !lista.is_empty() {
                                let hechos = lista.iter().filter(|x| x.desbloqueado).count();
                                l.push(format!("{}/{} {}",
                                    hechos, lista.len(),
                                    if ingles { "UNLOCKED" } else { "DESBLOQUEADOS" }));
                                if ventana.is_key_pressed(Key::Down, KeyRepeat::Yes) || nav.abajo {
                                    ra_sel = (ra_sel + 1).min(lista.len() - 1);
                                }
                                if ventana.is_key_pressed(Key::Up, KeyRepeat::Yes) || nav.arriba {
                                    ra_sel = ra_sel.saturating_sub(1);
                                }
                                const VISIBLES: usize = 9;
                                let inicio = ra_sel.saturating_sub(VISIBLES - 1)
                                    .min(lista.len().saturating_sub(VISIBLES));
                                for (fila, logro) in lista.iter().skip(inicio).take(VISIBLES).enumerate() {
                                    let i = inicio + fila;
                                    let titulo: String = logro.titulo.chars().take(44).collect();
                                    l.push(format!("{} [{}] {} ({} PTS)",
                                        if i == ra_sel { ">" } else { " " },
                                        if logro.desbloqueado { "X" } else { " " },
                                        titulo, logro.puntos));
                                }
                                if let Some(logro) = lista.get(ra_sel) {
                                    l.push(String::new());
                                    l.extend(envolver_texto(&logro.descripcion, 68)
                                        .into_iter().take(3));
                                }
                            }
                        }
                        let mensaje = logros::mensaje();
                        if !mensaje.is_empty() {
                            l.push(String::new());
                            l.extend(envolver_texto(&mensaje, 68).into_iter().take(2));
                        }
                        (if ingles { "ACHIEVEMENTS".into() } else { "LOGROS".into() },
                         l,
                         if ingles { "TAB FIELD  ENTER LOGIN  DEL LOGOUT  ESC CLOSE".into() }
                         else { "TAB CAMPO  ENTER ENTRAR  SUPR SALIR DE LA CUENTA  ESC CERRAR".into() })
                    }
                };
                if cerrar {
                    panel_extra = None;
                    enter_listo = false;
                    mando_listo = false;
                    continue;
                }
                if panel_extra.is_none() {
                    // Accesibilidad -> remapeo, o reto arrancado.
                    continue;
                }
                dibujar_fondo(&mut buffer, tiempo);
                dibujar_panel_extra(&mut buffer, &titulo, &lineas, &pie, ingles);
                if !matches!(tema().estilo, Estilo::Dark | Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico) { scanlines(&mut buffer); }
                ventana.update_with_buffer(&buffer, ANCHO, ALTO).expect("Error al dibujar");
                continue;
            }
            // RetroPad como RetroArch: un control virtual para todas las consolas.
            // Cada nucleo decide que botones usa su consola.
            {
                let pad = &mandos.jugadores[0].botones;
                let mut b = juego::BOTONES.lock().unwrap();
                // IDs libretro RetroPad: B=0, Y=1, Select=2, Start=3,
                // flechas=4-7, A=8, X=9, L=10, R=11, L2=12, R2=13,
                // L3=14, R3=15. Teclado y mando 1 se suman en el puerto 0.
                b[0][0] = ventana.is_key_down(Key::Z) || pad[0]; // B
                b[0][1] = ventana.is_key_down(Key::A) || pad[1]; // Y
                b[0][2] = ventana.is_key_down(Key::LeftShift) || pad[2]; // Select
                b[0][3] = (enter_listo && ventana.is_key_down(Key::Enter))
                    || (mando_listo && pad[3]); // Start
                b[0][4] = ventana.is_key_down(Key::Up) || pad[4];
                b[0][5] = ventana.is_key_down(Key::Down) || pad[5];
                b[0][6] = ventana.is_key_down(Key::Left) || pad[6];
                b[0][7] = ventana.is_key_down(Key::Right) || pad[7];
                b[0][8] = ventana.is_key_down(Key::X) || ventana.is_key_down(Key::Space)
                    || (mando_listo && pad[8]); // A
                b[0][9] = ventana.is_key_down(Key::S) || pad[9]; // X
                b[0][10] = ventana.is_key_down(Key::Q) || pad[10]; // L
                b[0][11] = ventana.is_key_down(Key::W) || pad[11]; // R
                b[0][12] = ventana.is_key_down(Key::E) || pad[12]; // L2
                b[0][13] = ventana.is_key_down(Key::R) || pad[13]; // R2
                b[0][14] = pad[14]; // L3
                b[0][15] = pad[15]; // R3
                for puerto in 1..4 {
                    b[puerto] = mandos.jugadores[puerto].botones;
                }
                // Online beta: se intercambian los botones cada frame.
                // Anfitrion = jugador 1, invitado = jugador 2.
                if online.conectado() || online.es_anfitrion {
                    let locales = b[0];
                    online.aceptar(juego_actual.estado_bytes());
                    online.intercambiar(&locales);
                    if let Some(estado) = online.estado_recibido.take() {
                        juego_actual.cargar_estado_bytes(&estado);
                        rebobinado.limpiar();
                    }
                    if online.conectado() {
                        if online.es_anfitrion {
                            b[1] = online.remoto;
                        } else {
                            b[1] = locales;
                            b[0] = online.remoto;
                        }
                    }
                }
                drop(b);
                let mut ejes = juego::EJES.lock().unwrap();
                for puerto in 0..4 {
                    ejes[puerto] = mandos.jugadores[puerto].ejes;
                }
            }
            // Velocidad x1 x2 x3 con teclas 1 2 3 (fila o numerico, sin F)
            for n in 1..=3u8 {
                if numero_presionado(&ventana, n) {
                    velocidad = n as u32;
                    aviso_en_juego = Some((
                        format!("VELOCIDAD X{n}"),
                        std::time::Instant::now() + std::time::Duration::from_secs(2),
                    ));
                }
            }
            // Guardar con 5 y cargar con 8 abren el menu de ranuras.
            // Sin F: en esta laptop son brillo/volumen.
            if numero_presionado(&ventana, 5) {
                menu_ranuras = Some(true);
                confirmar_reemplazo = false;
                miniaturas_ranuras = cargar_miniaturas(&juego_actual_nombre);
            }
            if numero_presionado(&ventana, 8) {
                menu_ranuras = Some(false);
                confirmar_reemplazo = false;
                miniaturas_ranuras = cargar_miniaturas(&juego_actual_nombre);
            }
            // Flush manual del guardado interno (.srm) con 6, como BizHawk
            if numero_presionado(&ventana, 6) {
                let ok = juego_actual.guardar_sram();
                println!("Guardado interno a disco: {ok}");
                aviso_en_juego = Some((
                    if ok { "GUARDADO INTERNO".into() } else { "SIN GUARDADO INTERNO".into() },
                    std::time::Instant::now() + std::time::Duration::from_secs(2),
                ));
            }
            // Captura de pantalla con 9: PNG en capturas/.
            if numero_presionado(&ventana, 9) {
                let ok = guardar_captura(&juego_actual_nombre);
                aviso_en_juego = Some((
                    if ok {
                        if ingles { "SCREENSHOT SAVED".into() }
                        else { "CAPTURA GUARDADA".into() }
                    } else if ingles { "SCREENSHOT FAILED".into() }
                    else { "NO SE PUDO CAPTURAR".into() },
                    std::time::Instant::now() + std::time::Duration::from_secs(2),
                ));
            }
            // Volumen con - y +, silencio con M. Se guarda en config.
            {
                let actual = juego::sonido::volumen();
                let nuevo = if ventana.is_key_pressed(Key::Minus, KeyRepeat::Yes) {
                    Some(actual.saturating_sub(10))
                } else if ventana.is_key_pressed(Key::Equal, KeyRepeat::Yes) {
                    Some((actual + 10).min(100))
                } else if ventana.is_key_pressed(Key::M, KeyRepeat::No) {
                    Some(if actual == 0 { 100 } else { 0 })
                } else {
                    None
                };
                if let Some(v) = nuevo {
                    juego::sonido::poner_volumen(v);
                    guardar_clave_config("volumen", &v.to_string());
                    aviso_en_juego = Some((
                        if v == 0 {
                            if ingles { "MUTED".into() } else { "SILENCIO".into() }
                        } else if ingles { format!("VOLUME {v}%") }
                        else { format!("VOLUMEN {v}%") },
                        std::time::Instant::now() + std::time::Duration::from_secs(2),
                    ));
                }
            }
            // Trucos con C: menu para elegir uno por uno (pausa).
            if ventana.is_key_pressed(Key::C, KeyRepeat::No) {
                menu_trucos = true;
                truco_sel = truco_sel.min(trucos.len().saturating_sub(1));
            }
            // Paneles extras: N notas, L OCR, G accesibilidad,
            // J retos, P online. Pausan el juego.
            for (tecla, panel) in [
                (Key::N, PanelExtra::Notas),
                (Key::L, PanelExtra::Ocr),
                (Key::G, PanelExtra::Accesibilidad),
                (Key::J, PanelExtra::Retos),
                (Key::P, PanelExtra::Online),
                (Key::O, PanelExtra::OpcionesNucleo),
                (Key::T, PanelExtra::Logros),
            ] {
                if ventana.is_key_pressed(tecla, KeyRepeat::No) {
                    panel_extra = Some(panel);
                    extra_sel = 0;
                    opcion_sel = 0;
                    ra_carga_pedida = false;
                    if panel == PanelExtra::Logros && logros::usuario().is_empty() {
                        logros::login_token_guardado();
                    }
                }
            }
            // Reiniciar de cero con 4 (borra el retomar).
            if numero_presionado(&ventana, 4) {
                juego_actual.reiniciar();
                rebobinado.limpiar();
                reto_activo = None;
                let _ = std::fs::remove_file(
                    extras::ruta_retomar(&juego_actual_nombre));
                aviso_en_juego = Some((
                    if ingles { "RESTARTED".into() } else { "REINICIADO".into() },
                    std::time::Instant::now() + std::time::Duration::from_secs(2),
                ));
            }
            // Rebobinar manteniendo Borrar: un paso cada 100 ms.
            if ventana.is_key_down(Key::Backspace) {
                if ultimo_paso_rebobinar.elapsed()
                    >= std::time::Duration::from_millis(100)
                {
                    ultimo_paso_rebobinar = std::time::Instant::now();
                    match rebobinado.atras() {
                        Some(estado) => {
                            juego_actual.cargar_estado_bytes(&estado);
                            aviso_en_juego = Some((
                                format!("{} -{}S",
                                    if ingles { "REWIND" } else { "REBOBINANDO" },
                                    rebobinado.segundos()),
                                std::time::Instant::now()
                                    + std::time::Duration::from_millis(600),
                            ));
                        }
                        None => {
                            aviso_en_juego = Some((
                                if !rebobinado.soportado {
                                    if ingles { "REWIND NOT SUPPORTED HERE".into() }
                                    else { "REBOBINAR NO DISPONIBLE AQUI".into() }
                                } else if ingles { "NO MORE REWIND".into() }
                                else { "SIN MAS REBOBINADO".into() },
                                std::time::Instant::now()
                                    + std::time::Duration::from_millis(600),
                            ));
                        }
                    }
                }
            }
            // Ritmo del nucleo (PAL 50, 59.94...), no 60 fijos: se
            // duerme hasta el proximo frame y la ventana no limita
            // (target 0); en menus/pausa vuelve a 60. x2/x3 corren
            // varios frames por periodo, sin saltos de reloj.
            ventana.set_target_fps(0);
            let periodo = std::time::Duration::from_secs_f64(1.0 / juego_actual.fps());
            let ahora = std::time::Instant::now();
            if proximo_frame > ahora {
                std::thread::sleep(proximo_frame - ahora);
            }
            // Camara lenta (accesibilidad): fraccion de frame por
            // periodo; x1/x2/x3 de velocidad se multiplica igual.
            acumulador_frames += velocidad as f32 * camara_lenta;
            let frames_ahora = acumulador_frames as u32;
            acumulador_frames -= frames_ahora as f32;
            for _ in 0..frames_ahora {
                juego_actual.correr_frame();
                logros::por_frame();
            }
            for aviso in logros::tomar_avisos() {
                aviso_en_juego = Some((aviso,
                    std::time::Instant::now() + std::time::Duration::from_secs(4)));
            }
            // Rebobinar: guardar estado cada intervalo (segun tamano).
            if rebobinado.soportado
                && ultimo_rebobinado.elapsed() >= rebobinado.intervalo
                && !ventana.is_key_down(Key::Backspace)
            {
                ultimo_rebobinado = std::time::Instant::now();
                if let Some(estado) = juego_actual.estado_bytes() {
                    rebobinado.guardar(estado);
                }
            }
            // Retomar: autoguardar cada 30 s por si se cierra de golpe
            // (solo estados que no pesen demasiado).
            if retomar_activo
                && ultimo_retomar.elapsed() >= std::time::Duration::from_secs(30)
                && juego_actual.tamano_estado() > 0
                && juego_actual.tamano_estado() <= 64 * 1024 * 1024
            {
                ultimo_retomar = std::time::Instant::now();
                juego_actual.guardar_estado(
                    &extras::ruta_retomar(&juego_actual_nombre));
            }
            proximo_frame += periodo;
            if proximo_frame < std::time::Instant::now() - periodo {
                // Muy atras (pausa, carga): no recuperar de golpe.
                proximo_frame = std::time::Instant::now() + periodo;
            }
            // Autoguardado interno cada 10 s: si la app se cierra de golpe,
            // el .srm no se pierde (tambien se escribe al salir con ESC).
            if ultimo_autoguardado.elapsed() >= std::time::Duration::from_secs(10) {
                juego_actual.guardar_sram();
                ultimo_autoguardado = std::time::Instant::now();
            }
            for p in buffer.iter_mut() { *p = 0x1a1208; }
            if let Some(frame) = &*juego::FRAME.lock().unwrap() {
                let escala = (ANCHO / frame.ancho).min(ALTO / frame.alto);
                if escala >= 1 {
                    let ox = (ANCHO - frame.ancho * escala) / 2;
                    let oy = (ALTO - frame.alto * escala) / 2;
                    for y in 0..frame.alto {
                        for x in 0..frame.ancho {
                            let color = extras::filtrar_color(frame.pixeles[y * frame.ancho + x], filtro_color);
                            for dy in 0..escala {
                                for dx in 0..escala {
                                    buffer[(oy + y * escala + dy) * ANCHO + ox + x * escala + dx] = color;
                                }
                            }
                        }
                    }
                } else {
                    // Frame mas grande que el buffer: ajustar manteniendo
                    // aspecto con vecino mas cercano, como un viewport.
                    let ajuste = (ANCHO as f32 / frame.ancho as f32)
                        .min(ALTO as f32 / frame.alto as f32);
                    let dw = ((frame.ancho as f32 * ajuste) as usize).max(1).min(ANCHO);
                    let dh = ((frame.alto as f32 * ajuste) as usize).max(1).min(ALTO);
                    let ox = (ANCHO - dw) / 2;
                    let oy = (ALTO - dh) / 2;
                    for y in 0..dh {
                        let sy = y * frame.alto / dh;
                        for x in 0..dw {
                            let sx = x * frame.ancho / dw;
                            buffer[(oy + y) * ANCHO + ox + x] =
                                extras::filtrar_color(frame.pixeles[sy * frame.ancho + sx], filtro_color);
                        }
                    }
                }
            }
            if let Some((nombre, inicio)) = &reto_activo {
                let texto = format!("{} {}",
                    nombre,
                    extras::formato_tiempo(inicio.elapsed().as_millis() as u64));
                let ancho_texto = texto.chars().count() * 6 * 3;
                let w = (ancho_texto + 40) as i32;
                rect_alpha(&mut buffer, 24, 24, w, 52, 0x000000, 190);
                rectangulo_i(&mut buffer, 24, 24, w, 3, 0xf2a007);
                dibujar_texto_i(&mut buffer, 44, 38, 3, 0xffffff, &texto);
            }
            if let Some((texto, hasta)) = &aviso_en_juego {
                if std::time::Instant::now() < *hasta {
                    let escala = 4usize;
                    let ancho_texto = texto.chars().count() * 6 * escala;
                    let w = (ancho_texto + 48) as i32;
                    let x = (ANCHO as i32 - w) / 2;
                    rect_alpha(&mut buffer, x, 28, w, 64, 0x000000, 200);
                    rectangulo_i(&mut buffer, x, 28, w, 3, 0xf2a007);
                    rectangulo_i(&mut buffer, x, 89, w, 3, 0xf2a007);
                    dibujar_texto_i(&mut buffer, x + 24, 46, escala, 0xffffff, texto);
                }
            }
            ventana.update_with_buffer(&buffer, ANCHO, ALTO).expect("Error al dibujar");
            if ventana.is_key_pressed(Key::Escape, KeyRepeat::No) || nav.menu {
                ventana.set_target_fps(60);
                // Retomar donde quedaste: estado al salir (el .srm se
                // escribe en Drop, como siempre).
                if retomar_activo
                    && juego_actual.tamano_estado() > 0
                    && juego_actual.tamano_estado() <= 64 * 1024 * 1024
                {
                    juego_actual.guardar_estado(
                        &extras::ruta_retomar(&juego_actual_nombre));
                }
                panel_extra = None;
                reto_activo = None;
                rebobinado.limpiar();
                logros::descargar_juego();
                jugando = None;
                *juego::BOTONES.lock().unwrap() = [[false; 16]; 4];
                *juego::EJES.lock().unwrap() = [[[0; 2]; 2]; 4];
                ayuda_en_juego = false;
                aviso_en_juego = None;
                menu_ranuras = None;
                menu_trucos = false;
                confirmar_reemplazo = false;
            }
            continue;
        }
        if en_juegos && !en_temas && matches!(tema().estilo, Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico) {
            // ---- Selector Ultra: carrusel horizontal de portadas ----
            let consola = &consolas[seleccion];
            dibujar_texto(&mut buffer, 64, 30, 3, 0xff9a3d,
                if ingles { "YOUR GAMES" } else { "TUS JUEGOS" });
            let nombre_selector = nombre_tarjeta(consola, ingles).to_uppercase();
            let escala_nombre = if nombre_selector.len() > 24 { 3 } else { 4 };
            dibujar_texto(&mut buffer, 64, 62, escala_nombre, 0xffffff, &nombre_selector);
            let modo_texto = match modo_orden {
                0 => if ingles { "SORT A-Z TAB" } else { "ORDEN ALFABETICO TAB" },
                1 => if ingles { "SORT RANDOM TAB" } else { "ORDEN AL AZAR TAB" },
                2 => if ingles { "SORT FAMOUS TAB" } else { "ORDEN FAMOSOS TAB" },
                _ => if ingles { "SORT MULTIPLAYER TAB" } else { "ORDEN MULTIJUGADOR TAB" },
            };
            let ancho_chip = modo_texto.len() as i32 * 12 + 34;
            rect_redondeado(&mut buffer, ANCHO as i32 - 64 - ancho_chip, 38, ancho_chip, 36, 18, 0x121c30, 220);
            texto_centrado(&mut buffer, ANCHO as i32 - 64 - ancho_chip / 2, 48, 2, 0xdbe6ff, modo_texto);
            if !busqueda.is_empty() {
                let texto_busqueda = format!("{}: {}", if ingles { "SEARCH" } else { "BUSCAR" }, busqueda.to_uppercase());
                let ancho_b = texto_busqueda.len() as i32 * 12 + 34;
                rect_redondeado(&mut buffer, 64, 112, ancho_b, 34, 17, 0xff7a1a, 235);
                dibujar_texto_i(&mut buffer, 81, 121, 2, 0xffffff, &texto_busqueda);
            }
            if juegos.is_empty() {
                panel_ultra(&mut buffer, 340, 210, 600, 260, true);
                texto_centrado(&mut buffer, 640, 300, 3, 0xffffff,
                    if consola.carpeta == "favoritos" {
                        if ingles { "NO FAVORITES YET" } else { "SIN FAVORITOS TODAVIA" }
                    } else if ingles { "NO GAMES YET" } else { "NO HAY JUEGOS TODAVIA" });
                texto_centrado(&mut buffer, 640, 350, 2, 0xaec2e8,
                    if consola.carpeta == "favoritos" {
                        if ingles { "MARK GAMES WITH CTRL+F OR PAD Y" } else { "MARCA JUEGOS CON CTRL+F O LA Y DEL MANDO" }
                    } else if ingles { "PUT YOUR GAMES IN THAT FOLDER" } else { "PON TUS JUEGOS EN ESA CARPETA" });
            } else {
                // Portadas vecinas decodificadas una sola vez
                let desde = juego_sel.saturating_sub(3);
                let hasta = (juego_sel + 4).min(juegos.len());
                for i in desde..hasta {
                    let (carpeta_juego, nombre_juego) = juegos[i].clone();
                    let clave = format!("{carpeta_juego}/{nombre_juego}");
                    if !portadas_carrusel.contains_key(&clave) {
                        let img = cache_selector.portada(&carpeta_juego, &nombre_juego);
                        portadas_carrusel.insert(clave, img);
                    }
                }
                if portadas_carrusel.len() > 240 { portadas_carrusel.clear(); }
                let mut orden: Vec<usize> = (desde..hasta).collect();
                orden.sort_by(|a, b| {
                    let da = (*a as f32 - desplazamiento_juego).abs();
                    let db = (*b as f32 - desplazamiento_juego).abs();
                    db.partial_cmp(&da).unwrap_or(std::cmp::Ordering::Equal)
                });
                for i in orden {
                    let distancia = i as f32 - desplazamiento_juego;
                    if distancia.abs() > 3.2 { continue; }
                    let cerca = (1.0 - distancia.abs().min(1.0)).powf(1.4);
                    let cx = ANCHO as i32 / 2 + (distancia * 305.0) as i32;
                    let w = (218.0 + 104.0 * cerca) as i32;
                    let h = (304.0 + 96.0 * cerca) as i32;
                    let x = cx - w / 2;
                    let flote = if i == juego_sel { (tiempo * 2.0).sin() * 4.0 } else { 0.0 };
                    let y = 158 + ((1.0 - cerca) * 44.0) as i32 + flote as i32;
                    if i == juego_sel {
                        elipse(&mut buffer, cx, y + h + 24, 180, 19, 0xff7a1a, 66);
                        elipse(&mut buffer, cx, y + h + 24, 105, 11, 0xffb03d, 72);
                    }
                    panel_ultra(&mut buffer, x, y, w, h, i == juego_sel);
                    let (carpeta_juego, nombre_juego) = &juegos[i];
                    let clave = format!("{carpeta_juego}/{nombre_juego}");
                    let mut dibujo = false;
                    if let Some(Some(img)) = portadas_carrusel.get(&clave) {
                        dibujar_imagen(&mut buffer, img, cx, y + h / 2 + 4, w - 34, None);
                        dibujo = true;
                    }
                    if !dibujo {
                        let arte_real = consolas.iter()
                            .find(|c| c.carpeta == *carpeta_juego)
                            .and_then(|c| c.arte.as_ref())
                            .or(consola.arte.as_ref());
                        if let Some(img) = arte_real {
                            dibujar_imagen(&mut buffer, img, cx, y + h / 2 + 4, w - 44, None);
                        } else if consola.carpeta == "favoritos" {
                            corazon(&mut buffer, cx - 64, y + h / 2 - 56, 16);
                        }
                    }
                    if es_favorito(&favoritos, carpeta_juego, nombre_juego) {
                        circulo(&mut buffer, x + w - 26, y + 26, 17, 0x0a101f, 215);
                        corazon(&mut buffer, x + w - 34, y + 19, 2);
                    }
                    if i != juego_sel {
                        rect_alpha(&mut buffer, x, y, w, h, 0x04060d, ((1.0 - cerca) * 118.0) as u32);
                    } else {
                        let avance = (tiempo % 3.4) / 3.4;
                        let centro = x as f32 - 70.0 + avance * (w as f32 + 140.0);
                        for columna in x + 6..x + w - 6 {
                            let d = (columna as f32 - centro).abs();
                            if d < 42.0 {
                                rect_alpha(&mut buffer, columna, y + 8, 1, h - 16, 0xffffff,
                                    ((1.0 - d / 42.0) * 34.0) as u32);
                            }
                        }
                    }
                }
                if juego_sel > 0 { flecha_ultra(&mut buffer, 52, 360, -1); }
                if juego_sel + 1 < juegos.len() { flecha_ultra(&mut buffer, ANCHO as i32 - 52, 360, 1); }
                // Titulo y datos del juego elegido, centrados
                if let Some((carpeta_juego, j)) = juegos.get(juego_sel) {
                    let titulo_completo = j.rsplit_once('.').map(|(t, _)| t).unwrap_or(j).to_uppercase();
                    let titulo: String = if titulo_completo.chars().count() > 42 {
                        format!("{}..", titulo_completo.chars().take(40).collect::<String>())
                    } else { titulo_completo };
                    let escala_titulo = if titulo.len() > 30 { 2 } else { 3 };
                    texto_centrado(&mut buffer, 640, 574, escala_titulo, 0xffffff, &titulo);
                    let stem = j.rsplit_once('.').map(|(t, _)| t).unwrap_or(j);
                    let datos = cache_selector.datos(stem).map(|d| {
                        let mut lineas = d.lines();
                        let ano = lineas.next().unwrap_or("").to_string();
                        let descripcion = lineas.collect::<Vec<_>>().join(" ").to_uppercase();
                        (ano, descripcion)
                    });
                    let mut meta = String::new();
                    if consola.carpeta == "favoritos" {
                        if let Some(real) = consolas.iter().find(|c| c.carpeta == *carpeta_juego) {
                            meta.push_str(&real.nombre.to_uppercase());
                        }
                    }
                    if let Some((ano, descripcion)) = datos {
                        let descripcion = if ingles { descripcion } else { traducir_genero(&descripcion) };
                        for parte in [ano, descripcion] {
                            if !parte.is_empty() {
                                if !meta.is_empty() { meta.push_str("  -  "); }
                                meta.push_str(&parte);
                            }
                        }
                    }
                    if !meta.is_empty() {
                        let meta: String = meta.chars().take(72).collect();
                        texto_centrado(&mut buffer, 640, 612, 2, 0xaec2e8, &meta);
                    }
                    let conteo = format!("{} / {}", juego_sel + 1, juegos.len());
                    texto_centrado(&mut buffer, 640, 640, 2, 0xff9a3d, &conteo);
                    // Barra de progreso del carrusel
                    rect_redondeado(&mut buffer, 490, 662, 300, 6, 3, 0x263650, 255);
                    let avance = if juegos.len() > 1 {
                        juego_sel as f32 / (juegos.len() - 1) as f32
                    } else { 1.0 };
                    rect_redondeado(&mut buffer, 490, 662, (300.0 * avance).max(14.0) as i32, 6, 3, 0xff7a1a, 255);
                }
            }
            dibujar_aviso_menu(&mut buffer, &aviso_menu);
            dibujar_aviso_auto(&mut buffer, &auto_nucleos, ingles);
            dibujar_barra_tareas(&mut buffer, if ingles { "ARROWS CAROUSEL  ENTER PLAY  CTRL+T THEMES  CTRL+F FAVORITE  BACKSPACE BACK" } else { "FLECHAS CARRUSEL  ENTER JUGAR  CTRL+T TEMAS  CTRL+F FAVORITO  BORRAR VOLVER" });
            ventana.update_with_buffer(&buffer, ANCHO, ALTO).expect("Error al dibujar");
            continue;
        }
        if en_juegos && !en_temas {
            let consola = &consolas[seleccion];
            dibujar_texto(&mut buffer, 118, 35, 6, tema().acento, if ingles { "YOUR GAMES" } else { "TUS JUEGOS" });
            let nombre_selector = nombre_tarjeta(consola, ingles).to_uppercase();
            let escala_nombre = if nombre_selector.len() > 20 { 2 } else { 3 };
            dibujar_texto(&mut buffer, 118, 95, escala_nombre, tema().texto, &nombre_selector);
            let modo_texto = match modo_orden {
                0 => if ingles { "SORT: A-Z (TAB)" } else { "ORDEN: ALFABETICO (TAB)" },
                1 => if ingles { "SORT: RANDOM (TAB)" } else { "ORDEN: AL AZAR (TAB)" },
                2 => if ingles { "SORT: FAMOUS (TAB)" } else { "ORDEN: FAMOSOS (TAB)" },
                _ => if ingles { "SORT: MULTIPLAYER (TAB)" } else { "ORDEN: MULTIJUGADOR (TAB)" },
            };
            dibujar_texto(&mut buffer, 760, 95, 2, tema().texto, modo_texto);
            ventana_vintage(&mut buffer, 80, 150, 760, 470, "GAME", true);
            carpeta_icono(&mut buffer, 120, 190);
            let ruta_texto = if consola.carpeta == "favoritos" {
                if ingles { "FAVORITES FROM EVERY CONSOLE".to_string() }
                else { "FAVORITOS DE TODAS LAS CONSOLAS".to_string() }
            } else {
                consola.carpeta.to_uppercase()
            };
            dibujar_texto(&mut buffer, 200, 200, 3, tema().texto_ventana, &ruta_texto);
            if !busqueda.is_empty() {
                dibujar_texto(&mut buffer, 130, 245, 2, acento_ventana(), &format!("{}: {}", if ingles { "SEARCH" } else { "BUSCAR" }, busqueda.to_uppercase()));
            }
            if juegos.is_empty() && consola.carpeta == "favoritos" {
                dibujar_texto(&mut buffer, 130, 300, 3, tema().texto_ventana, if ingles { "NO FAVORITES YET" } else { "SIN FAVORITOS TODAVIA" });
                dibujar_texto(&mut buffer, 130, 345, 2, tema().texto_ventana, if ingles { "MARK GAMES WITH CTRL+F OR PAD Y" } else { "MARCA JUEGOS CON CTRL+F O LA Y DEL MANDO" });
                dibujar_texto(&mut buffer, 130, 380, 2, tema().texto_ventana, if ingles { "FROM ANY CONSOLE LIST" } else { "DESDE LA LISTA DE CUALQUIER CONSOLA" });
            } else if juegos.is_empty() {
                dibujar_texto(&mut buffer, 130, 300, 3, tema().texto_ventana, if ingles { "NO GAMES YET" } else { "NO HAY JUEGOS TODAVIA" });
                dibujar_texto(&mut buffer, 130, 345, 2, tema().texto_ventana, if ingles { "PUT YOUR GAMES IN THAT FOLDER" } else { "PON TUS JUEGOS EN ESA CARPETA" });
                dibujar_texto(&mut buffer, 130, 380, 2, tema().texto_ventana, if ingles { "AND REOPEN THE APP" } else { "Y VUELVE A ABRIR LA APP" });
            } else {
                let visibles = 8usize;
                let inicio = if juego_sel >= visibles { juego_sel + 1 - visibles } else { 0 };
                for (fila, i) in (inicio..juegos.len().min(inicio + visibles)).enumerate() {
                    let y = 285 + fila as i32 * 38;
                    if i == juego_sel {
                        rectangulo_i(&mut buffer, 110, y - 6, 700, 34, tema().fila_seleccion);
                    }
                    let (carpeta_juego, nombre_juego) = &juegos[i];
                    let mut x_texto = 130;
                    if es_favorito(&favoritos, carpeta_juego, nombre_juego) {
                        corazon(&mut buffer, 118, y + 2, 2);
                        x_texto = 142;
                    }
                    let titulo = nombre_juego
                        .rsplit_once(".")
                        .map(|(s, _)| s)
                        .unwrap_or(nombre_juego)
                        .to_uppercase();
                    // La fila vive dentro de la ventana (80..840):
                    // titulo recortado con ".." si no cabe, y en
                    // Favoritos la consola va a la derecha en chico,
                    // con su espacio reservado para que no se encimen.
                    let etiqueta_consola = if consola.carpeta == "favoritos" {
                        consolas
                            .iter()
                            .find(|c| c.carpeta == *carpeta_juego)
                            .map(|real| real.nombre.to_uppercase())
                    } else {
                        None
                    };
                    let ancho_etiqueta = etiqueta_consola
                        .as_ref()
                        .map(|e| e.len() as i32 * 12 + 18)
                        .unwrap_or(0);
                    let max_titulo = ((825 - x_texto - ancho_etiqueta) / 18).max(4) as usize;
                    let titulo = if titulo.chars().count() > max_titulo {
                        let corte: String = titulo.chars().take(max_titulo - 2).collect();
                        format!("{corte}..")
                    } else {
                        titulo
                    };
                    dibujar_texto_i(&mut buffer, x_texto, y, 3, tema().texto_ventana, &titulo);
                    if let Some(etiqueta) = etiqueta_consola {
                        let x_etiqueta = 825 - etiqueta.len() as i32 * 12;
                        dibujar_texto_i(&mut buffer, x_etiqueta, y + 5, 2, acento_ventana(), &etiqueta);
                    }
                }
                if juegos.len() > visibles {
                    dibujar_texto(&mut buffer, 720, 245, 2, tema().texto_ventana, &format!("{}/{}", juego_sel + 1, juegos.len()));
                }
            }
            let mut dibujo_portada = false;
            if let Some((carpeta_juego, j)) = juegos.get(juego_sel) {
                let clave = format!("{carpeta_juego}/{j}");
                if portada_cache.as_ref().map(|(k, _)| k) != Some(&clave) {
                    let img = cache_selector.portada(carpeta_juego, j);
                    portada_cache = Some((clave, img));
                }
                if let Some((_, Some(img))) = &portada_cache {
                    ventana_vintage(&mut buffer, 880, 150, 320, 470, if ingles { "COVER" } else { "PORTADA" }, true);
                    dibujar_imagen(&mut buffer, img, 1040, 370, 260, None);
                    dibujo_portada = true;
                }
            }
            if !dibujo_portada {
                // Sin portada: arte de la consola real del juego, o
                // corazon grande en Favoritos.
                let arte_real = juegos
                    .get(juego_sel)
                    .and_then(|(carpeta_juego, _)| {
                        consolas.iter().find(|c| c.carpeta == *carpeta_juego)
                    })
                    .and_then(|c| c.arte.as_ref())
                    .or(consola.arte.as_ref());
                if let Some(img) = arte_real {
                    dibujar_imagen(&mut buffer, img, 1040, 380, 320, None);
                } else if consola.carpeta == "favoritos" {
                    corazon(&mut buffer, 1040 - 72, 380 - 63, 18);
                }
            }
            // Ano y descripcion abajo de la portada
            if let Some((_, j)) = juegos.get(juego_sel) {
                let stem = j.rsplit_once('.').map(|(s, _)| s).unwrap_or(j);
                // El texto vive en la cache: parsear sin leer disco
                // en cada frame.
                let parseado = cache_selector.datos(stem).map(|datos| {
                    let mut lineas = datos.lines();
                    let ano = lineas.next().unwrap_or("").to_string();
                    let descripcion =
                        lineas.collect::<Vec<_>>().join(" ").to_uppercase();
                    (ano, descripcion)
                });
                if let Some((ano, descripcion)) = parseado {
                    let descripcion = if ingles { descripcion } else { traducir_genero(&descripcion) };
                    if !ano.is_empty() {
                        dibujar_texto(&mut buffer, 905, 545, 3, acento_ventana(), &ano);
                    }
                    // Envolver por palabras para que no se salga de la ventana
                    let mut linea = String::new();
                    let mut y = 580;
                    for palabra in descripcion.split_whitespace() {
                        if linea.len() + palabra.len() + 1 > 24 {
                            if y < 640 {
                                dibujar_texto_i(&mut buffer, 905, y, 2, tema().texto_ventana, &linea);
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
                        dibujar_texto_i(&mut buffer, 905, y, 2, tema().texto_ventana, &linea);
                    }
                }
            }
            dibujar_aviso_menu(&mut buffer, &aviso_menu);
            dibujar_aviso_auto(&mut buffer, &auto_nucleos, ingles);
            dibujar_barra_tareas(&mut buffer, if ingles { "ENTER PLAY  CTRL+T THEMES  CTRL+F FAVORITE  BACKSPACE BACK" } else { "ENTER JUGAR  CTRL+T TEMAS  CTRL+F FAVORITO  BORRAR VOLVER" });
            if !matches!(tema().estilo, Estilo::Dark | Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico) { scanlines(&mut buffer); }
            ventana.update_with_buffer(&buffer, ANCHO, ALTO).expect("Error al dibujar");
            continue;
        }
        if en_temas {
            dibujar_texto(&mut buffer, 118, 35, 6, tema().acento, if ingles { "THEMES" } else { "TEMAS" });
            dibujar_texto(&mut buffer, 118, 95, 3, tema().texto, if ingles { "CHOOSE A THEME" } else { "ELIGE UN TEMA" });
            ventana_vintage(&mut buffer, 240, 122, 800, 520, if ingles { "THEMES" } else { "TEMAS" }, true);
            for (i, t) in TEMAS.iter().enumerate() {
                let y = 156 + i as i32 * 38;
                if i == tema_sel {
                    rectangulo_i(&mut buffer, 280, y - 6, 720, 36, tema().fila_seleccion);
                }
                // Muestras de color del tema: fondo, barra y acento
                rectangulo_i(&mut buffer, 310, y, 30, 30, t.fondo);
                rectangulo_i(&mut buffer, 310, y, 30, 3, t.borde);
                rectangulo_i(&mut buffer, 348, y, 30, 30, t.barra);
                rectangulo_i(&mut buffer, 386, y, 30, 30, t.acento);
                let nombre = if ingles { t.nombre_en } else { t.nombre_es };
                dibujar_texto_i(&mut buffer, 440, y + 5, 3, tema().texto_ventana, nombre);
                if i == tema_previo {
                    dibujar_texto_i(&mut buffer, 880, y + 8, 2, tema().acento,
                        if ingles { "CURRENT" } else { "ACTUAL" });
                }
            }
            texto_centrado(&mut buffer, 640, 592, 2, tema().acento,
                if ingles { "YOU CAN ALSO CHANGE WITH T+ARROWS" }
                else { "TAMBIEN PUEDES CAMBIAR CON T+FLECHAS" });
            dibujar_barra_tareas(&mut buffer, if ingles { "ARROWS CHOOSE  ENTER APPLY  BACKSPACE BACK" } else { "FLECHAS ELEGIR  ENTER APLICAR  BORRAR VOLVER" });
            if !matches!(tema().estilo, Estilo::Dark | Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico) { scanlines(&mut buffer); }
            ventana.update_with_buffer(&buffer, ANCHO, ALTO).expect("Error al dibujar");
            continue;
        }
        if en_orden {
            dibujar_texto(&mut buffer, 118, 35, 6, tema().acento, if ingles { "ORDER" } else { "ORDEN" });
            dibujar_texto(&mut buffer, 118, 95, 3, tema().texto,
                if ingles { "ARRANGE YOUR CONSOLES" } else { "ACOMODA TUS CONSOLAS" });
            ventana_vintage(&mut buffer, 140, 132, 1000, 500, if ingles { "CONSOLE ORDER" } else { "ORDEN DE CONSOLAS" }, true);
            for i in 2..consolas.len() {
                let col = (i - 2) / 13;
                let fila = (i - 2) % 13;
                let x = 180 + col as i32 * 500;
                let y = 162 + fila as i32 * 35;
                if i == orden_sel {
                    rectangulo_i(&mut buffer, x - 12, y - 6, 470, 32,
                        if orden_agarrada { tema().acento } else { tema().fila_seleccion });
                }
                dibujar_texto_i(&mut buffer, x, y, 2, tema().acento, &format!("{:02}", i - 1));
                dibujar_texto_i(&mut buffer, x + 42, y, 2, tema().texto_ventana, &consolas[i].nombre.to_uppercase());
                if i == orden_sel && orden_agarrada {
                    dibujar_texto_i(&mut buffer, x + 400, y, 2, tema().texto_ventana, "<>");
                }
            }
            dibujar_barra_tareas(&mut buffer, if ingles { "ARROWS CHOOSE  ENTER GRAB/DROP  R FAME ORDER  BACKSPACE BACK" } else { "FLECHAS ELEGIR  ENTER AGARRAR/SOLTAR  R ORDEN POR FAMA  BORRAR VOLVER" });
            if !matches!(tema().estilo, Estilo::Dark | Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico) { scanlines(&mut buffer); }
            ventana.update_with_buffer(&buffer, ANCHO, ALTO).expect("Error al dibujar");
            continue;
        }
        if en_descargas {
            dibujar_texto(&mut buffer, 118, 35, 6, tema().acento, if ingles { "DOWNLOADS" } else { "DESCARGAS" });
            dibujar_texto(&mut buffer, 118, 95, 3, tema().texto,
                if ingles { "CHOOSE WHAT TO DOWNLOAD" } else { "ELIGE QUE DESCARGAR" });
            ventana_vintage(&mut buffer, 240, 132, 800, 500, if ingles { "DOWNLOADS" } else { "DESCARGAS" }, true);
            let elegidas = descarga_marcadas.iter().filter(|m| **m).count();
            let consola_actual = consolas.get(seleccion)
                .map(|c| c.nombre.to_uppercase()).unwrap_or_default();
            dibujar_texto_i(&mut buffer, 310, 172, 2, tema().acento, &format!(
                "{} {} - {}",
                elegidas,
                if ingles { "OF 7 CHOSEN" } else { "DE 7 ELEGIDAS" },
                if descarga_todas {
                    if ingles { "ALL CONSOLES".to_string() } else { "TODAS LAS CONSOLAS".to_string() }
                } else { consola_actual.clone() }));
            rectangulo_i(&mut buffer, 310, 190, 680, 2, tema().borde_inactivo);
            let items: [(&str, &str); 7] = if ingles {
                [("BOX COVERS", "BOX ART FOR YOUR GAMES"), ("MISSING COVERS", "HACKS AND RARE GAMES"),
                 ("GAME DATA", "YEAR GENRE DEVELOPER PLAYERS"), ("TITLES", "CLEAN TITLE LISTS"),
                 ("CHEATS", "CHEAT CODES PER GAME"), ("CORES", "EMULATORS, AUTO-INSTALLED"),
                 ("DETECT GAMES", "FINDS ROMS AT HOME AND COPIES THEM")]
            } else {
                [("PORTADAS", "CAJAS DE TUS JUEGOS"), ("PORTADAS FALTANTES", "HACKS Y JUEGOS RAROS"),
                 ("DATOS DE JUEGOS", "ANO GENERO DESARROLLADOR JUGADORES"), ("TITULOS", "LISTAS DE TITULOS LIMPIOS"),
                 ("TRUCOS", "CODIGOS POR JUEGO"), ("NUCLEOS", "EMULADORES, SE INSTALAN SOLOS"),
                 ("DETECTAR JUEGOS", "BUSCA ROMS EN CASA Y LAS COPIA")]
            };
            for (i, (nombre, desc)) in items.iter().enumerate() {
                let y = 196 + i as i32 * 38;
                if i == descarga_sel {
                    rectangulo_i(&mut buffer, 280, y - 6, 720, 40, tema().fila_seleccion);
                }
                // Casilla con borde completo y X si esta marcada
                rectangulo_i(&mut buffer, 310, y, 30, 30, tema().cuerpo);
                rectangulo_i(&mut buffer, 310, y, 30, 3, tema().borde);
                rectangulo_i(&mut buffer, 310, y + 27, 30, 3, tema().borde);
                rectangulo_i(&mut buffer, 310, y, 3, 30, tema().borde);
                rectangulo_i(&mut buffer, 337, y, 3, 30, tema().borde);
                if descarga_marcadas[i] {
                    dibujar_texto_i(&mut buffer, 318, y + 4, 3, tema().acento, "X");
                }
                dibujar_texto_i(&mut buffer, 365, y, 3, tema().texto_ventana, nombre);
                dibujar_texto_i(&mut buffer, 365, y + 25, 2, mezclar_color(tema().texto_ventana, tema().cuerpo, 0.35), desc);
                let chip_x = 852;
                if descarga_marcadas[i] {
                    rectangulo_i(&mut buffer, chip_x, y, 84, 30, tema().acento);
                } else {
                    rectangulo_i(&mut buffer, chip_x, y, 84, 30, tema().cuerpo);
                    rectangulo_i(&mut buffer, chip_x, y, 84, 3, tema().borde_inactivo);
                    rectangulo_i(&mut buffer, chip_x, y + 27, 84, 3, tema().borde_inactivo);
                    rectangulo_i(&mut buffer, chip_x, y, 3, 30, tema().borde_inactivo);
                    rectangulo_i(&mut buffer, chip_x + 81, y, 3, 30, tema().borde_inactivo);
                }
                let chip_texto = if descarga_marcadas[i] {
                    if ingles { "YES" } else { "SI" }
                } else { "NO" };
                dibujar_texto_i(&mut buffer,
                    chip_x + (84 - chip_texto.len() as i32 * 18) / 2, y + 4, 3,
                    if descarga_marcadas[i] { texto_sobre(tema().acento) } else { tema().texto_ventana },
                    chip_texto);
            }
            let y5 = 196 + 7 * 38;
            if descarga_sel == 7 {
                rectangulo_i(&mut buffer, 280, y5 - 6, 720, 40, tema().fila_seleccion);
            }
            let alcance = if descarga_todas {
                if ingles { "SCOPE: < ALL CONSOLES >".to_string() } else { "ALCANCE: < TODAS LAS CONSOLAS >".to_string() }
            } else if ingles {
                format!("SCOPE: < ONLY {} >", consola_actual)
            } else {
                format!("ALCANCE: < SOLO {} >", consola_actual)
            };
            let escala_alcance = if alcance.len() > 38 { 2 } else { 3 };
            dibujar_texto_i(&mut buffer, 310, y5 + if escala_alcance == 2 { 7 } else { 4 },
                escala_alcance, tema().texto_ventana, &alcance);
            let y6 = 196 + 8 * 38;
            let estado = descarga_estado.lock().map(|e| e.clone()).unwrap_or_default();
            let descargando = estado.starts_with("DESCARGANDO") || estado.starts_with("DETECTANDO");
            let boton_activo = descarga_sel == 8 && elegidas > 0 && !descargando;
            if boton_activo {
                rectangulo_i(&mut buffer, 280, y6 - 6, 720, 40, tema().acento);
            } else if descarga_sel == 8 {
                rectangulo_i(&mut buffer, 280, y6 - 6, 720, 40, tema().fila_seleccion);
            }
            let color_boton = if boton_activo {
                texto_sobre(tema().acento)
            } else {
                tema().texto_ventana
            };
            dibujar_texto_i(&mut buffer, 310, y6 + 4, 3, color_boton, &(
                if descargando {
                    if ingles { "DOWNLOADING... PLEASE WAIT".to_string() } else { "DESCARGANDO... ESPERA".to_string() }
                } else if elegidas == 0 {
                    if ingles { "CHOOSE AT LEAST ONE ABOVE".to_string() } else { "ELIGE AL MENOS UNA ARRIBA".to_string() }
                } else if ingles {
                    format!(">> DOWNLOAD SELECTED ({})", elegidas)
                } else {
                    format!(">> DESCARGAR LO ELEGIDO ({})", elegidas)
                }));
            if !estado.is_empty() {
                for (i, linea) in envolver_texto(&estado, 58).iter().take(2).enumerate() {
                    dibujar_texto_i(&mut buffer, 310, y6 + 38 + i as i32 * 18, 2, tema().acento, linea);
                }
            }
            // Barra de progreso de la descarga en curso/terminada
            let (hechos, total) = descarga_progreso.lock().map(|pr| *pr).unwrap_or((0, 0));
            if total > 0 {
                let ancho = 680i32;
                rectangulo_i(&mut buffer, 310, y6 + 76, ancho, 12, tema().cuerpo);
                rectangulo_i(&mut buffer, 310, y6 + 76, ancho * hechos as i32 / total as i32, 12, tema().acento);
                dibujar_texto_i(&mut buffer, 310 + ancho + 12, y6 + 74, 2, tema().acento,
                    &format!("{}/{}", hechos, total));
            }
            dibujar_barra_tareas(&mut buffer, if ingles { "ARROWS CHOOSE  ENTER MARK  A ALL  N NONE  BACKSPACE BACK" } else { "FLECHAS ELEGIR  ENTER MARCAR  A TODO  N NADA  BORRAR VOLVER" });
            if !matches!(tema().estilo, Estilo::Dark | Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico) { scanlines(&mut buffer); }
            ventana.update_with_buffer(&buffer, ANCHO, ALTO).expect("Error al dibujar");
            continue;
        }
        if en_nube {
            dibujar_texto(&mut buffer, 118, 35, 6, tema().acento, if ingles { "CLOUD" } else { "NUBE" });
            dibujar_texto(&mut buffer, 118, 95, 3, tema().texto,
                if ingles { "YOUR SAVES IN YOUR GOOGLE DRIVE" } else { "TUS GUARDADOS EN TU GOOGLE DRIVE" });
            ventana_vintage(&mut buffer, 240, 132, 800, 500, if ingles { "CLOUD - GOOGLE DRIVE" } else { "NUBE - GOOGLE DRIVE" }, true);
            let estado_nube = nube::estado();
            let linea_estado = match estado_nube {
                nube::EstadoNube::SinRclone => if ingles {
                    "RCLONE MISSING: INSTALL IT (FREE) FROM RCLONE.ORG".to_string()
                } else {
                    "FALTA RCLONE: INSTALALO GRATIS DE RCLONE.ORG".to_string()
                },
                nube::EstadoNube::SinCuenta => if ingles {
                    "NO ACCOUNT YET: SIGN IN WITH YOUR OWN GOOGLE".to_string()
                } else {
                    "SIN CUENTA TODAVIA: ENTRA CON TU PROPIO GOOGLE".to_string()
                },
                nube::EstadoNube::Listo => if ingles {
                    "CONNECTED: REMOTE OXIDO IN YOUR DRIVE".to_string()
                } else {
                    "CONECTADO: REMOTO OXIDO EN TU DRIVE".to_string()
                },
            };
            dibujar_texto_i(&mut buffer, 310, 156, 2, tema().acento, &linea_estado);
            // Con que cuenta se inicio sesion: nombre y correo.
            let cuenta = nube_cuenta.lock().map(|e| e.clone()).unwrap_or_default();
            let linea_cuenta = if !cuenta.is_empty() {
                cuenta.chars().take(58).collect::<String>()
            } else if estado_nube == nube::EstadoNube::Listo {
                if ingles { "ACCOUNT: CHECKING...".to_string() } else { "SESION: CONSULTANDO TU CUENTA...".to_string() }
            } else {
                String::new()
            };
            if !linea_cuenta.is_empty() {
                dibujar_texto_i(&mut buffer, 310, 178, 2, tema().texto_ventana, &linea_cuenta);
            }
            let contador = contador_estado.lock()
                .map(|e| (e.activo, e.contado, e.total, e.mensaje.clone()))
                .unwrap_or((false, false, None, String::new()));
            let contador_desc = if !contador.0 {
                if ingles { "OFF: NOTHING IS SENT".to_string() } else { "APAGADO: NO SE MANDA NADA".to_string() }
            } else if let Some(total) = contador.2 {
                if ingles { format!("USERS: {}", total) }
                else { format!("USUARIOS: {}", total) }
            } else if contador.1 {
                if ingles { "COUNTED".to_string() }
                else { "YA CONTASTE".to_string() }
            } else if ingles {
                "ON: COUNTS ONCE".to_string()
            } else {
                "PRENDIDO: 1 VEZ".to_string()
            };
            let items: Vec<(String, String)> = if ingles {
                vec![("SIGN IN WITH GOOGLE".into(), "OPENS TERMINAL + BROWSER, YOUR ACCOUNT".into()),
                 ("UPLOAD SAVES".into(), "SAVES NOTES CHALLENGES FAVORITES OPTIONS".into()),
                 ("DOWNLOAD SAVES".into(), "BRINGS THEM FROM YOUR DRIVE, DELETES NOTHING".into()),
                 (format!("ANONYMOUS COUNTER: {}", if contador.0 { "YES" } else { "NO" }), contador_desc),
                 (format!("AUTO CORES: {}", if nucleos_auto { "YES" } else { "NO" }),
                  "DOWNLOAD BY THEMSELVES ON LAUNCH".into())]
            } else {
                vec![("INICIAR SESION CON GOOGLE".into(), "ABRE TERMINAL Y NAVEGADOR, TU CUENTA".into()),
                 ("SUBIR GUARDADOS".into(), "GUARDADOS NOTAS RETOS FAVORITOS OPCIONES".into()),
                 ("BAJAR GUARDADOS".into(), "LOS TRAE DE TU DRIVE, NO BORRA NADA".into()),
                 (format!("CONTADOR ANONIMO: {}", if contador.0 { "SI" } else { "NO" }), contador_desc),
                 (format!("NUCLEOS AUTOMATICOS: {}", if nucleos_auto { "SI" } else { "NO" }),
                  "SE BAJAN SOLOS AL ABRIR LA APP".into())]
            };
            for (i, (nombre, desc)) in items.iter().enumerate() {
                let y = 206 + i as i32 * 54;
                if i == nube_sel {
                    rectangulo_i(&mut buffer, 280, y - 8, 720, 56, tema().fila_seleccion);
                }
                dibujar_texto_i(&mut buffer, 310, y, 3, tema().texto_ventana, nombre);
                dibujar_texto_i(&mut buffer, 310, y + 28, 2, tema().acento, desc);
            }
            dibujar_texto_i(&mut buffer, 310, 486, 2, tema().texto_ventana,
                if ingles { "EACH PERSON USES THEIR OWN DRIVE. FREE." }
                else { "CADA QUIEN USA SU PROPIO DRIVE. GRATIS." });
            dibujar_texto_i(&mut buffer, 310, 508, 2, tema().texto_ventana,
                if ingles { "ONLY FILES THIS APP UPLOADS ARE TOUCHED." }
                else { "SOLO SE TOCAN LOS ARCHIVOS QUE SUBE ESTA APP." });
            let estado = nube_estado.lock().map(|e| e.clone()).unwrap_or_default();
            let mensaje = if !contador.3.is_empty() && nube_sel == 3 {
                contador.3.clone()
            } else {
                estado
            };
            if !mensaje.is_empty() {
                for (i, linea) in envolver_texto(&mensaje, 58).iter().take(2).enumerate() {
                    dibujar_texto_i(&mut buffer, 310, 536 + i as i32 * 22, 2, tema().acento, linea);
                }
            }
            dibujar_barra_tareas(&mut buffer, if ingles { "ARROWS CHOOSE  ENTER DO IT  BACKSPACE BACK" } else { "FLECHAS ELEGIR  ENTER HACERLO  BORRAR VOLVER" });
            if !matches!(tema().estilo, Estilo::Dark | Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico) { scanlines(&mut buffer); }
            ventana.update_with_buffer(&buffer, ANCHO, ALTO).expect("Error al dibujar");
            continue;
        }
        if en_remapeo {
            dibujar_remapeo(&mut buffer, &mandos, remapeo_sel, capturando_boton, ingles);
            dibujar_barra_tareas(&mut buffer, if ingles { "ENTER ASSIGN  ESC EXIT" } else { "ENTER ASIGNAR  ESC SALIR" });
            if !matches!(tema().estilo, Estilo::Dark | Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico) { scanlines(&mut buffer); }
            ventana.update_with_buffer(&buffer, ANCHO, ALTO).expect("Error al dibujar");
            continue;
        }
        if en_instrucciones {
            if let Some(c) = consolas.get(seleccion) {
                let nombre = if c.carpeta == "favoritos" {
                    nombre_tarjeta(c, ingles)
                } else {
                    c.nombre.clone()
                };
                dibujar_instrucciones(&mut buffer, &nombre, ingles, &mandos);
            }
            dibujar_barra_tareas(&mut buffer, if ingles { "I CLOSE  BACKSPACE CLOSE" } else { "I CERRAR  BORRAR CERRAR" });
            if !matches!(tema().estilo, Estilo::Dark | Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico) { scanlines(&mut buffer); }
            ventana.update_with_buffer(&buffer, ANCHO, ALTO).expect("Error al dibujar");
            continue;
        }
        dibujar_texto(&mut buffer, 118, 35, 6, tema().acento, "Óxido");
        dibujar_texto(&mut buffer, 118, 95, 3, tema().texto, if ingles { "CHOOSE YOUR CONSOLE" } else { "ELIGE TU CONSOLA" });
        if consolas.is_empty() {
            dibujar_texto(&mut buffer, 50, 300, 3, tema().acento, if ingles { "NO CORES FOUND" } else { "NO SE ENCONTRARON NUCLEOS" });
            dibujar_texto(&mut buffer, 50, 345, 2, tema().texto, if ingles { "PUT YOUR SYSTEM CORES IN THE CORES FOLDER" } else { "PON LOS NUCLEOS DE TU SISTEMA EN LA CARPETA CORES" });
        }

        // Carrusel horizontal de ventanas vintage, con vida: la tarjeta
        // crece al acercarse al centro, la activa flota, respira un
        // brillo que la recorre y su borde pulsa suave.
        let ultra = matches!(tema().estilo, Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico);
        if ultra {
            rect_redondeado(&mut buffer, 452, 34, 150, 34, 17, 0xff7a1a, 235);
            texto_centrado(&mut buffer, 527, 43, 2, 0xffffff, match tema().estilo { Estilo::Gpu => "PLANETA", Estilo::GpuClasico => "CLASICO", _ => "OXIDO" });
            for dx in 118..760 {
                let c = mezclar_color(0xff7a1a, 0xff3d7e, (dx - 118) as f32 / 642.0);
                pixel_alpha(&mut buffer, dx, 132, c, 170);
            }
            // Puntos de paginacion del carrusel
            let total = consolas.len() as i32;
            let inicio_puntos = ANCHO as i32 / 2 - total * 11;
            for i in 0..total {
                if i as usize == seleccion {
                    rect_redondeado(&mut buffer, inicio_puntos + i * 22 - 4, 642, 26, 8, 4, 0xff7a1a, 255);
                } else {
                    circulo(&mut buffer, inicio_puntos + i * 22 + 4, 646, 4, 0x8aa0c8, 170);
                }
            }
        }
        for (i, c) in consolas.iter().enumerate() {
            let distancia = i as f32 - desplazamiento;
            if distancia.abs() > if ultra { 3.2 } else { 2.6 } { continue; }
            let cx = ANCHO as i32 / 2 + (distancia * if ultra { 345.0 } else { 390.0 }) as i32;
            let activa = i == seleccion;
            let cerca = (1.0 - distancia.abs().min(1.0)).powf(1.5);
            let (w, h) = if ultra {
                ((252.0 + 132.0 * cerca) as i32, (336.0 + 108.0 * cerca) as i32)
            } else {
                ((300.0 + 50.0 * cerca) as i32, (370.0 + 60.0 * cerca) as i32)
            };
            let x = cx - w / 2;
            let flote = if activa { (tiempo * 2.0).sin() * 4.0 } else { 0.0 };
            let y = (if ultra { 146 } else { 150 }) + ((1.0 - cerca) * if ultra { 52.0 } else { 30.0 }) as i32 + flote as i32;
            if ultra && activa {
                elipse(&mut buffer, cx, y + h + 26, 190, 20, 0xff7a1a, 62);
                elipse(&mut buffer, cx, y + h + 26, 110, 12, 0xffb03d, 70);
            }
            if activa {
                let sombra = 46.0 + (tiempo * 2.0).sin() * 12.0;
                elipse(&mut buffer, cx, y + h + 22, 130, 14, 0x000000, sombra as u32);
            }
            ventana_vintage(&mut buffer, x, y, w, h, &nombre_tarjeta(c, ingles).to_uppercase(), activa);
            if c.carpeta == "favoritos" {
                corazon(&mut buffer, cx - 72, y + h / 2 - 90, 18);
                estrella(&mut buffer, cx + 44, y + h / 2 - 118, 6);
                let conteo = format!(
                    "{} {}",
                    favoritos.len(),
                    if ingles { "GAMES" } else { "JUEGOS" }
                );
                dibujar_texto_i(&mut buffer, cx - conteo.len() as i32 * 9, y + h / 2 + 52, 3, tema().texto_ventana, &conteo);
            } else if let Some(img) = &c.arte {
                dibujar_imagen(&mut buffer, img, cx, y + h / 2 + 8, if ultra { (238.0 + 66.0 * cerca) as i32 } else { (228.0 + 32.0 * cerca) as i32 }, Some((x + 3, y + 30, w - 6, h - 33)));
            } else {
                dibujar_consola(&mut buffer, cx, y + h / 2 + 20, &c.nombre, activa);
            }
            if c.carpeta != "favoritos" && c.carpeta != "recientes"
                && !consola_tiene_nucleo(c)
            {
                texto_centrado(&mut buffer, cx, y + h - 58, 2, tema().acento,
                    if ingles { "NO CORE YET" } else { "SIN NUCLEO TODAVIA" });
            }
            if ultra && !activa {
                rect_alpha(&mut buffer, x, y, w, h, 0x04060d, ((1.0 - cerca) * 105.0) as u32);
            }
            if activa {
                // Borde que pulsa siguiendo la esquina redondeada de
                // la tarjeta (antes eran tiras rectas: glow cuadrado
                // que cortaba las esquinas curvas).
                let pulso = 0.5 + 0.5 * (tiempo * 2.6).sin();
                let alfa = 50.0 + 70.0 * pulso;
                let radio = if ultra { 22 } else { 6 };
                for grosor in 0..4 {
                    let a = (alfa / (grosor as f32 + 1.0)).round() as u32;
                    // Anillo: cobertura de la tarjeta crecida menos la
                    // de la tarjeta, pixel a pixel con antialias.
                    for yy in y - grosor - 1..y + h + grosor + 1 {
                        // Solo la banda del borde: en filas centrales
                        // el interior tiene anillo cero y se salta.
                        let rangos: [(i32, i32); 2] =
                            if yy >= y + 4 && yy < y + h - 4 {
                                [(x - grosor - 1, x + 4), (x + w - 4, x + w + grosor + 1)]
                            } else {
                                [(x - grosor - 1, x + w + grosor + 1), (0, 0)]
                            };
                        for (xa, xb) in rangos {
                        for xx in xa..xb {
                            let fuera = cobertura_redondeado(
                                xx, yy, x - grosor, y - grosor,
                                w + grosor * 2, h + grosor * 2, radio + grosor);
                            let dentro = cobertura_redondeado(
                                xx, yy, x - grosor + 2, y - grosor + 2,
                                w + grosor * 2 - 4, h + grosor * 2 - 4,
                                (radio + grosor - 2).max(1));
                            let anillo = (fuera - dentro).clamp(0.0, 1.0);
                            if anillo > 0.0 {
                                pixel_alpha(&mut buffer, xx, yy, tema().acento,
                                    (a as f32 * anillo).round() as u32);
                            }
                        }
                        }
                    }
                }
                // Brillo diagonal que recorre la tarjeta cada ~3 s,
                // recortado a la curva para no salirse por las esquinas.
                let avance = (tiempo % 3.2) / 3.2;
                let centro = x as f32 - 80.0 + avance * (w as f32 + 160.0);
                for columna in x + 3..x + w - 3 {
                    let d = (columna as f32 - centro).abs();
                    if d < 46.0 {
                        let a = ((1.0 - d / 46.0) * 42.0) as u32;
                        for fila in y + 32..y + h - 4 {
                            if dentro_redondeado(columna, fila, x, y, w, h, radio) {
                                pixel_alpha(&mut buffer, columna, fila, 0xffffff, a);
                            }
                        }
                    }
                }
                // PRESS START parpadea suave
                let color = mezclar_color(tema().texto_ventana, tema().acento, pulso * 0.65);
                dibujar_texto_i(&mut buffer, cx - 60, y + h - 35, 2, color, "PRESS START");
            }
        }

        dibujar_aviso_menu(&mut buffer, &aviso_menu);
            dibujar_aviso_auto(&mut buffer, &auto_nucleos, ingles);
        dibujar_barra_tareas(&mut buffer, if ingles { "ENTER PLAY  CTRL+T THEMES  O ORDER  D DOWNLOADS  U CLOUD  I HELP" } else { "ENTER JUGAR  CTRL+T TEMAS  O ORDEN  D DESCARGAS  U NUBE  I AYUDA" });
        if !matches!(tema().estilo, Estilo::Dark | Estilo::Ultra | Estilo::Gpu | Estilo::GpuClasico) { scanlines(&mut buffer); }
        ventana.update_with_buffer(&buffer, ANCHO, ALTO).expect("Error al dibujar");
    }
    if !pantalla_completa {
        let (a, h) = ventana.get_size();
        if es_tamano_guardable(a, h, &monitor) {
            guardar_config_ventana(a, h);
        }
    }
}

#[cfg(test)]
mod pruebas_consolas {
    use super::*;

    #[test]
    fn carrusel_trae_las_25_consolas_siempre() {
        let consolas = cargar_consolas();
        assert_eq!(consolas.len(), 27);
        assert_eq!(consolas[0].carpeta, "favoritos");
        assert_eq!(consolas[1].carpeta, "recientes");
        let reales: Vec<&str> = consolas[2..].iter().map(|c| c.carpeta).collect();
        assert_eq!(reales.len(), 25);
        for carpeta in ["juegos/ps2", "juegos/nes", "juegos/jaguar"] {
            assert!(reales.contains(&carpeta), "falta {carpeta}");
        }
        // Cada consola real conserva su cadena de nucleos aunque el
        // archivo no exista todavia en cores/.
        assert!(consolas[2..].iter().all(|c| !c.nucleos.is_empty()));
    }
}

#[cfg(test)]
mod pruebas_recientes {
    use super::*;

    #[test]
    fn recientes_sin_duplicados_y_con_tope() {
        let mut lista: Vec<(String, String)> = Vec::new();
        for i in 0..25 {
            registrar_en_recientes(&mut lista, "juegos/nes", &format!("Juego{i}.nes"));
        }
        assert_eq!(lista.len(), MAX_RECIENTES);
        assert_eq!(lista[0].1, "Juego24.nes");
        // Volver a jugar uno viejo lo sube al frente sin duplicarlo.
        registrar_en_recientes(&mut lista, "juegos/nes", "Juego10.nes");
        assert_eq!(lista.len(), MAX_RECIENTES);
        assert_eq!(lista[0].1, "Juego10.nes");
        assert_eq!(lista.iter().filter(|(_, j)| j == "Juego10.nes").count(), 1);
    }

    #[test]
    fn busqueda_global_filtra_entre_consolas() {
        let todos = vec![
            ("juegos/gameboy".to_string(), "Tetris.gb".to_string()),
            ("juegos/nes".to_string(), "Super Mario Bros.nes".to_string()),
            ("juegos/snes".to_string(), "Mario Kart.sfc".to_string()),
        ];
        assert_eq!(filtrar_juegos(&todos, "mario").len(), 2);
        assert_eq!(filtrar_juegos(&todos, "TETRIS").len(), 1);
        assert_eq!(filtrar_juegos(&todos, "").len(), 3);
        assert!(filtrar_juegos(&todos, "zelda").is_empty());
    }

    #[test]
    fn mismo_titulo_en_dos_consolas_no_se_confunde() {
        let mut lista: Vec<(String, String)> = Vec::new();
        registrar_en_recientes(&mut lista, "juegos/gameboy", "Tetris.gb");
        registrar_en_recientes(&mut lista, "juegos/nes", "Tetris.nes");
        registrar_en_recientes(&mut lista, "juegos/gameboy", "Tetris.gb");
        assert_eq!(lista.len(), 2);
        assert_eq!(lista[0].0, "juegos/gameboy");
        assert_eq!(lista[1].0, "juegos/nes");
    }
}
