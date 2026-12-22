// Extras pedidos por Julian (lista de Claude, 2026-12-22):
// rebobinar, retomar, notas/guias, OCR + traduccion, accesibilidad,
// retos entre amigos y online (beta, sincroniza controles por TCP).
// Todo en Rust y local: el OCR usa ocrs (Rust puro) con modelos que
// se descargan una sola vez; la traduccion EN->ES es un diccionario
// local de vocabulario de videojuegos, sin internet.

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

use crate::rutas;

// ---------- Rebobinar (regresar en el tiempo) ----------
// Anillo de estados en memoria. En consolas pesadas el estado pesa
// decenas de MB, asi que el intervalo y la cantidad se limitan segun
// el tamano: nunca mas de ~192 MB de RAM en rebobinado.
pub struct Rebobinado {
    estados: VecDeque<Vec<u8>>,
    bytes: usize,
    pub intervalo: Duration,
    pub maximo: usize,
    pub soportado: bool,
}

impl Rebobinado {
    pub fn nuevo(tamano_estado: usize) -> Self {
        let (intervalo, maximo, soportado) = if tamano_estado == 0 {
            (Duration::from_secs(1), 0, false)
        } else if tamano_estado <= 1024 * 1024 {
            (Duration::from_secs(1), 60, true)
        } else if tamano_estado <= 8 * 1024 * 1024 {
            (Duration::from_secs(2), 30, true)
        } else if tamano_estado <= 32 * 1024 * 1024 {
            (Duration::from_secs(5), 12, true)
        } else {
            // GameCube/Wii/PS2: el estado solo ya pasa de 32 MB.
            (Duration::from_secs(5), 0, false)
        };
        Rebobinado {
            estados: VecDeque::new(),
            bytes: 0,
            intervalo,
            maximo,
            soportado,
        }
    }

    pub fn guardar(&mut self, estado: Vec<u8>) {
        if !self.soportado || estado.is_empty() {
            return;
        }
        self.bytes += estado.len();
        self.estados.push_back(estado);
        while self.estados.len() > self.maximo || self.bytes > 192 * 1024 * 1024 {
            if let Some(viejo) = self.estados.pop_front() {
                self.bytes -= viejo.len();
            } else {
                break;
            }
        }
    }

    // Saca el estado mas reciente (el de hace `intervalo`).
    pub fn atras(&mut self) -> Option<Vec<u8>> {
        let estado = self.estados.pop_back()?;
        self.bytes -= estado.len();
        Some(estado)
    }

    pub fn segundos(&self) -> u64 {
        self.estados.len() as u64 * self.intervalo.as_secs()
    }

    pub fn limpiar(&mut self) {
        self.estados.clear();
        self.bytes = 0;
    }
}

// ---------- Retomar donde quedaste ----------
pub fn ruta_retomar(nombre_juego: &str) -> String {
    rutas::en_datos(&format!("guardados/{nombre_juego}.retomar.state"))
        .to_string_lossy()
        .into_owned()
}

// ---------- Notas y guias propias por juego ----------
// Texto del propio Julian (nada copiado de guias ajenas): se guarda en
// notas/<juego>.txt y las capturas del juego viven en capturas/.
pub fn ruta_notas(nombre_juego: &str) -> PathBuf {
    rutas::en_datos(&format!("notas/{nombre_juego}.txt"))
}

pub fn cargar_notas(nombre_juego: &str) -> Vec<String> {
    std::fs::read_to_string(ruta_notas(nombre_juego))
        .map(|t| t.lines().map(|l| l.to_string()).collect())
        .unwrap_or_default()
}

pub fn guardar_notas(nombre_juego: &str, lineas: &[String]) -> bool {
    let ruta = ruta_notas(nombre_juego);
    if let Some(padre) = ruta.parent() {
        let _ = std::fs::create_dir_all(padre);
    }
    std::fs::write(&ruta, lineas.join("\n")).is_ok()
}

pub fn contar_capturas(nombre_juego: &str) -> usize {
    let carpeta = rutas::en_datos("capturas");
    let prefijo = format!("{nombre_juego}-");
    std::fs::read_dir(carpeta)
        .map(|entradas| {
            entradas
                .filter_map(|e| e.ok())
                .filter(|e| e.file_name().to_string_lossy().starts_with(&prefijo))
                .count()
        })
        .unwrap_or(0)
}

// ---------- Accesibilidad: filtros de color ----------
// 0 ninguno, 1 protanopia, 2 deuteranopia, 3 tritanopia,
// 4 alto contraste. Matrices de simulacion clasicas (Brettel/Vienot
// simplificadas) aplicadas al dibujar el frame del juego.
pub const FILTROS: [&str; 5] = [
    "NINGUNO",
    "PROTANOPIA",
    "DEUTERANOPIA",
    "TRITANOPIA",
    "ALTO CONTRASTE",
];

pub fn filtrar_color(px: u32, filtro: u8) -> u32 {
    if filtro == 0 {
        return px;
    }
    let r = ((px >> 16) & 0xff) as f32;
    let g = ((px >> 8) & 0xff) as f32;
    let b = (px & 0xff) as f32;
    let (r2, g2, b2) = match filtro {
        1 => (
            0.567 * r + 0.433 * g,
            0.558 * r + 0.442 * g,
            0.242 * g + 0.758 * b,
        ),
        2 => (
            0.625 * r + 0.375 * g,
            0.700 * r + 0.300 * g,
            0.300 * g + 0.700 * b,
        ),
        3 => (
            0.950 * r + 0.050 * g,
            0.433 * g + 0.567 * b,
            0.475 * g + 0.525 * b,
        ),
        _ => {
            // Alto contraste: estirar alrededor del gris medio.
            let f = |v: f32| ((v - 128.0) * 1.6 + 128.0).clamp(0.0, 255.0);
            (f(r), f(g), f(b))
        }
    };
    let c = |v: f32| v.clamp(0.0, 255.0) as u32;
    (c(r2) << 16) | (c(g2) << 8) | c(b2)
}

// ---------- OCR + traduccion EN->ES ----------
// ocrs solo lee alfabeto latino (ingles/espanol), no japones. Las
// letras pixeladas se leen mal: se escala x3 y se sube el contraste
// antes de pasar el frame al motor.
const URL_DETECCION: &str =
    "https://ocrs-models.s3-accelerate.amazonaws.com/text-detection.onnx";
const URL_RECONOCIMIENTO: &str =
    "https://ocrs-models.s3-accelerate.amazonaws.com/text-recognition.onnx";

fn ruta_modelo(nombre: &str) -> PathBuf {
    rutas::en_datos(&format!("ocr/{nombre}"))
}

fn descargar(url: &str, destino: &PathBuf) -> Result<(), String> {
    if let Some(padre) = destino.parent() {
        std::fs::create_dir_all(padre).map_err(|e| e.to_string())?;
    }
    // curl viene en Garuda y en Windows 10+ (curl.exe). Una sola vez:
    // despues el OCR trabaja 100% offline.
    let estado = std::process::Command::new("curl")
        .args(["-L", "--fail", "-o"])
        .arg(destino)
        .arg(url)
        .status()
        .map_err(|e| format!("sin curl: {e}"))?;
    if estado.success() {
        Ok(())
    } else {
        Err("no se pudo descargar el modelo OCR".into())
    }
}

pub fn ocr_frame(pixeles: &[u32], ancho: usize, alto: usize) -> Result<String, String> {
    let det = ruta_modelo("text-detection.onnx");
    let rec = ruta_modelo("text-recognition.onnx");
    if !det.exists() {
        descargar(URL_DETECCION, &det)?;
    }
    if !rec.exists() {
        descargar(URL_RECONOCIMIENTO, &rec)?;
    }
    // Escalar x3 con vecino cercano y contraste fuerte: el texto de
    // los juegos es pixelado y chico para el modelo.
    let escala = 3usize;
    let (w, h) = (ancho * escala, alto * escala);
    let mut rgb = vec![0u8; w * h * 3];
    for y in 0..h {
        for x in 0..w {
            let px = pixeles[(y / escala) * ancho + (x / escala)];
            let i = (y * w + x) * 3;
            for (canal, valor) in [(0, px >> 16), (1, px >> 8), (2, px)] {
                let v = (valor & 0xff) as f32;
                rgb[i + canal] = ((v - 128.0) * 1.5 + 128.0).clamp(0.0, 255.0) as u8;
            }
        }
    }
    let motor = ocrs::OcrEngine::new(ocrs::OcrEngineParams {
        detection_model: Some(
            rten::Model::load_file(&det).map_err(|e| e.to_string())?,
        ),
        recognition_model: Some(
            rten::Model::load_file(&rec).map_err(|e| e.to_string())?,
        ),
        ..Default::default()
    })
    .map_err(|e| e.to_string())?;
    let fuente = ocrs::ImageSource::from_bytes(&rgb, (w as u32, h as u32))
        .map_err(|e| e.to_string())?;
    let entrada = motor.prepare_input(fuente).map_err(|e| e.to_string())?;
    motor.get_text(&entrada).map_err(|e| e.to_string())
}

// Traduccion local EN->ES por frases y palabras de videojuegos.
// No es un traductor general: lo que no conoce lo deja igual.
pub fn traducir_en_es(texto: &str) -> String {
    const FRASES: &[(&str, &str)] = &[
        ("press start", "pulsa start"),
        ("game over", "fin del juego"),
        ("new game", "juego nuevo"),
        ("continue", "continuar"),
        ("load game", "cargar juego"),
        ("save game", "guardar juego"),
        ("you got", "conseguiste"),
        ("you found", "encontraste"),
        ("level up", "subiste de nivel"),
        ("health", "salud"),
        ("inventory", "inventario"),
        ("options", "opciones"),
        ("settings", "ajustes"),
        ("back", "volver"),
        ("exit", "salir"),
        ("yes", "si"),
        ("no", "no"),
    ];
    const PALABRAS: &[(&str, &str)] = &[
        ("the", "el"), ("a", "un"), ("an", "un"), ("and", "y"),
        ("or", "o"), ("of", "de"), ("to", "a"), ("in", "en"),
        ("on", "en"), ("with", "con"), ("without", "sin"),
        ("you", "tu"), ("your", "tu"), ("is", "es"), ("are", "son"),
        ("was", "era"), ("have", "tienes"), ("has", "tiene"),
        ("get", "consigue"), ("got", "conseguiste"),
        ("find", "encuentra"), ("found", "encontraste"),
        ("use", "usa"), ("used", "usaste"), ("take", "toma"),
        ("give", "da"), ("go", "ve"), ("come", "ven"),
        ("open", "abre"), ("close", "cierra"), ("locked", "cerrado"),
        ("key", "llave"), ("door", "puerta"), ("sword", "espada"),
        ("shield", "escudo"), ("armor", "armadura"),
        ("potion", "pocion"), ("item", "objeto"), ("items", "objetos"),
        ("weapon", "arma"), ("enemy", "enemigo"), ("enemies", "enemigos"),
        ("boss", "jefe"), ("battle", "batalla"), ("fight", "pelea"),
        ("attack", "ataca"), ("defend", "defiende"), ("run", "huye"),
        ("magic", "magia"), ("spell", "hechizo"), ("level", "nivel"),
        ("experience", "experiencia"), ("points", "puntos"),
        ("score", "puntos"), ("coins", "monedas"), ("gold", "oro"),
        ("money", "dinero"), ("shop", "tienda"), ("buy", "compra"),
        ("sell", "vende"), ("price", "precio"), ("village", "pueblo"),
        ("town", "ciudad"), ("castle", "castillo"), ("cave", "cueva"),
        ("forest", "bosque"), ("mountain", "montana"),
        ("river", "rio"), ("bridge", "puente"), ("house", "casa"),
        ("king", "rey"), ("queen", "reina"), ("prince", "principe"),
        ("princess", "princesa"), ("hero", "heroe"),
        ("warrior", "guerrero"), ("wizard", "mago"),
        ("dragon", "dragon"), ("monster", "monstruo"),
        ("quest", "mision"), ("mission", "mision"),
        ("save", "guardar"), ("load", "cargar"), ("saved", "guardado"),
        ("welcome", "bienvenido"), ("hello", "hola"),
        ("thanks", "gracias"), ("please", "por favor"),
        ("help", "ayuda"), ("danger", "peligro"),
        ("warning", "cuidado"), ("secret", "secreto"),
        ("treasure", "tesoro"), ("chest", "cofre"),
        ("map", "mapa"), ("world", "mundo"), ("power", "poder"),
        ("strength", "fuerza"), ("speed", "velocidad"),
        ("life", "vida"), ("lives", "vidas"), ("death", "muerte"),
        ("dead", "muerto"), ("win", "ganas"), ("won", "ganaste"),
        ("lose", "pierdes"), ("lost", "perdiste"),
        ("start", "empezar"), ("pause", "pausa"), ("quit", "salir"),
        ("game", "juego"), ("player", "jugador"), ("players", "jugadores"),
        ("select", "elige"), ("choose", "elige"),
        ("press", "pulsa"), ("button", "boton"),
        ("left", "izquierda"), ("right", "derecha"),
        ("up", "arriba"), ("down", "abajo"), ("north", "norte"),
        ("south", "sur"), ("east", "este"), ("west", "oeste"),
        ("day", "dia"), ("night", "noche"), ("time", "tiempo"),
        ("water", "agua"), ("fire", "fuego"), ("earth", "tierra"),
        ("wind", "viento"), ("light", "luz"), ("dark", "oscuridad"),
        ("stone", "piedra"), ("wood", "madera"), ("iron", "hierro"),
        ("silver", "plata"), ("crystal", "cristal"),
        ("heart", "corazon"), ("star", "estrella"),
        ("moon", "luna"), ("sun", "sol"), ("sky", "cielo"),
        ("sea", "mar"), ("island", "isla"), ("desert", "desierto"),
        ("snow", "nieve"), ("rain", "lluvia"),
        ("talk", "habla"), ("speak", "habla"), ("listen", "escucha"),
        ("look", "mira"), ("search", "busca"), ("wait", "espera"),
        ("follow", "sigue"), ("return", "vuelve"),
        ("enter", "entra"), ("leave", "sal"),
        ("need", "necesitas"), ("must", "debes"),
        ("can", "puedes"), ("cannot", "no puedes"),
        ("will", "va a"), ("would", "haria"),
        ("this", "esto"), ("that", "eso"), ("here", "aqui"),
        ("there", "alli"), ("where", "donde"), ("when", "cuando"),
        ("what", "que"), ("who", "quien"), ("why", "por que"),
        ("how", "como"), ("all", "todo"), ("every", "cada"),
        ("first", "primero"), ("last", "ultimo"), ("new", "nuevo"),
        ("old", "viejo"), ("big", "grande"), ("small", "pequeno"),
        ("good", "bueno"), ("bad", "malo"), ("great", "gran"),
        ("only", "solo"), ("also", "tambien"), ("very", "muy"),
        ("more", "mas"), ("now", "ahora"), ("then", "entonces"),
        ("before", "antes"), ("after", "despues"),
        ("again", "otra vez"), ("never", "nunca"),
        ("always", "siempre"), ("if", "si"), ("but", "pero"),
        ("not", "no"), ("for", "para"), ("from", "desde"),
        ("at", "en"), ("by", "por"), ("into", "hacia"),
        ("over", "sobre"), ("under", "bajo"),
    ];
    let minusculas = texto.to_lowercase();
    for (en, es) in FRASES {
        if minusculas.trim() == *en {
            return es.to_string();
        }
    }
    // Frase dentro de la linea (el OCR pega letras: "INEW GAME").
    let mut parcial = minusculas.clone();
    for (en, es) in FRASES {
        if en.contains(' ') && parcial.contains(en) {
            parcial = parcial.replace(en, es);
        }
    }
    let base = if parcial != minusculas { parcial } else { texto.to_string() };
    base
        .split_whitespace()
        .map(|palabra| {
            let limpia: String = palabra
                .chars()
                .filter(|c| c.is_alphanumeric())
                .collect::<String>()
                .to_lowercase();
            match PALABRAS.iter().find(|(en, _)| *en == limpia) {
                Some((_, es)) => es.to_string(),
                None => palabra.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

// ---------- Retos entre amigos ----------
// Todos arrancan desde el mismo estado guardado y compiten por
// tiempo. Las marcas son locales (sin servidor no hay anti-trampas:
// es para conocidos, como dijo Claude).
pub struct Reto {
    pub nombre: String,
    pub mejor_ms: Option<u64>,
}

pub fn ruta_estado_reto(nombre_juego: &str, nombre_reto: &str) -> String {
    rutas::en_datos(&format!("retos/{nombre_juego}-{nombre_reto}.state"))
        .to_string_lossy()
        .into_owned()
}

fn ruta_marcas(nombre_juego: &str) -> PathBuf {
    rutas::en_datos(&format!("retos/{nombre_juego}.marcas.txt"))
}

pub fn cargar_retos(nombre_juego: &str) -> Vec<Reto> {
    let mut retos: Vec<Reto> = Vec::new();
    if let Ok(texto) = std::fs::read_to_string(ruta_marcas(nombre_juego)) {
        for linea in texto.lines() {
            if let Some((nombre, ms)) = linea.split_once('\t') {
                retos.push(Reto {
                    nombre: nombre.to_string(),
                    mejor_ms: ms.parse().ok(),
                });
            }
        }
    }
    retos
}

pub fn guardar_marcas(nombre_juego: &str, retos: &[Reto]) {
    let ruta = ruta_marcas(nombre_juego);
    if let Some(padre) = ruta.parent() {
        let _ = std::fs::create_dir_all(padre);
    }
    let texto: Vec<String> = retos
        .iter()
        .map(|r| format!("{}\t{}", r.nombre, r.mejor_ms.unwrap_or(0)))
        .collect();
    let _ = std::fs::write(&ruta, texto.join("\n"));
}

pub fn formato_tiempo(ms: u64) -> String {
    let total_seg = ms / 1000;
    format!(
        "{}:{:02}.{:03}",
        total_seg / 60,
        total_seg % 60,
        ms % 1000
    )
}

// ---------- Online (beta) ----------
// No hay API netplay en los nucleos: RetroArch lo hace sincronizando
// controles entre dos copias del mismo juego. Esto hace lo mismo por
// TCP en red local: el anfitrion manda su estado al conectar y luego
// cada frame se intercambian los botones (jugador 1 y 2). Sin
// rollback: si la red se atrasa o los nucleos no son identicos, se
// desincroniza. Mismo juego, mismo nucleo, misma version.
pub const PUERTO_ONLINE: u16 = 7777;

pub struct Online {
    listener: Option<TcpListener>,
    stream: Option<TcpStream>,
    pub es_anfitrion: bool,
    pub estado: String,
    entrada: Vec<u8>,
    pub remoto: [bool; 16],
    pub estado_recibido: Option<Vec<u8>>,
    esperando_estado: Option<usize>,
}

impl Default for Online {
    fn default() -> Self {
        Online {
            listener: None,
            stream: None,
            es_anfitrion: false,
            estado: "DESCONECTADO".into(),
            entrada: Vec::new(),
            remoto: [false; 16],
            estado_recibido: None,
            esperando_estado: None,
        }
    }
}

pub fn ip_local() -> String {
    // Truco estandar: conectar un UDP (sin enviar nada) revela la IP
    // de la interfaz que saldria a la red local.
    let socket = std::net::UdpSocket::bind("0.0.0.0:0");
    if let Ok(s) = socket {
        if s.connect("8.8.8.8:80").is_ok() {
            if let Ok(dir) = s.local_addr() {
                return dir.ip().to_string();
            }
        }
    }
    "127.0.0.1".into()
}

impl Online {
    pub fn conectado(&self) -> bool {
        self.stream.is_some()
    }

    pub fn hospedar(&mut self) {
        self.cerrar();
        match TcpListener::bind(("0.0.0.0", PUERTO_ONLINE)) {
            Ok(l) => {
                let _ = l.set_nonblocking(true);
                self.listener = Some(l);
                self.es_anfitrion = true;
                self.estado = format!("ESPERANDO EN {}:{PUERTO_ONLINE}", ip_local());
            }
            Err(e) => self.estado = format!("ERROR AL HOSPEDAR: {e}"),
        }
    }

    pub fn conectar(&mut self, ip: &str) {
        self.cerrar();
        let destino = format!("{}:{PUERTO_ONLINE}", ip.trim());
        match destino.parse::<std::net::SocketAddr>() {
            Ok(dir) => {
                match TcpStream::connect_timeout(&dir, Duration::from_secs(5)) {
                    Ok(s) => {
                        let _ = s.set_nonblocking(true);
                        let _ = s.set_nodelay(true);
                        self.stream = Some(s);
                        self.es_anfitrion = false;
                        self.esperando_estado = Some(usize::MAX);
                        self.estado = "CONECTADO: RECIBIENDO ESTADO...".into();
                    }
                    Err(e) => self.estado = format!("NO SE PUDO CONECTAR: {e}"),
                }
            }
            Err(_) => self.estado = "IP NO VALIDA (EJ 192.168.1.50)".into(),
        }
    }

    // Anfitrion: acepta si alguien llego y le manda el estado actual
    // para que ambos arranquen del mismo punto.
    pub fn aceptar(&mut self, estado_juego: Option<Vec<u8>>) {
        if self.stream.is_some() {
            return;
        }
        if let Some(l) = &self.listener {
            if let Ok((mut s, dir)) = l.accept() {
                let _ = s.set_nonblocking(true);
                let _ = s.set_nodelay(true);
                let datos = estado_juego.unwrap_or_default();
                let mut cabecera = b"OXIDO1".to_vec();
                cabecera.extend_from_slice(&(datos.len() as u32).to_le_bytes());
                let _ = s.write_all(&cabecera);
                let _ = s.write_all(&datos);
                self.stream = Some(s);
                self.estado = format!("CONECTADO CON {}", dir.ip());
            }
        }
    }

    // Cada frame: manda los botones locales (16 bits) y lee los del
    // otro lado sin bloquear el juego.
    pub fn intercambiar(&mut self, locales: &[bool; 16]) {
        let Some(stream) = &mut self.stream else { return };
        let mut bits: u16 = 0;
        for (i, b) in locales.iter().enumerate() {
            if *b {
                bits |= 1 << i;
            }
        }
        if stream.write_all(&bits.to_le_bytes()).is_err() {
            self.estado = "SE PERDIO LA CONEXION".into();
            self.stream = None;
            return;
        }
        let mut buf = [0u8; 8192];
        loop {
            match stream.read(&mut buf) {
                Ok(0) => {
                    self.estado = "EL OTRO SE DESCONECTO".into();
                    self.stream = None;
                    return;
                }
                Ok(n) => self.entrada.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(_) => {
                    self.estado = "SE PERDIO LA CONEXION".into();
                    self.stream = None;
                    return;
                }
            }
        }
        // Invitado: primero llega OXIDO1 + tamano + estado.
        if let Some(esperando) = self.esperando_estado {
            if esperando == usize::MAX {
                if self.entrada.len() >= 10 {
                    if &self.entrada[..6] != b"OXIDO1" {
                        self.estado = "EL OTRO NO ES OXIDO".into();
                        self.stream = None;
                        return;
                    }
                    let tam = u32::from_le_bytes(
                        self.entrada[6..10].try_into().unwrap(),
                    ) as usize;
                    self.entrada.drain(..10);
                    self.esperando_estado = Some(tam);
                } else {
                    return;
                }
            }
            if let Some(tam) = self.esperando_estado {
                if tam != usize::MAX && self.entrada.len() >= tam {
                    let estado: Vec<u8> = self.entrada.drain(..tam).collect();
                    if !estado.is_empty() {
                        self.estado_recibido = Some(estado);
                    }
                    self.esperando_estado = None;
                    self.estado = "CONECTADO (JUGADOR 2)".into();
                } else {
                    return;
                }
            }
        }
        // Botones remotos: quedarse con el paquete mas reciente.
        while self.entrada.len() >= 2 {
            let bits = u16::from_le_bytes([self.entrada[0], self.entrada[1]]);
            self.entrada.drain(..2);
            for i in 0..16 {
                self.remoto[i] = bits & (1 << i) != 0;
            }
        }
    }

    pub fn cerrar(&mut self) {
        self.listener = None;
        self.stream = None;
        self.entrada.clear();
        self.remoto = [false; 16];
        self.esperando_estado = None;
        self.estado = "DESCONECTADO".into();
    }
}

#[cfg(test)]
mod pruebas_extras {
    use super::*;

    #[test]
    fn rebobinado_limita_segun_tamano() {
        let mut r = Rebobinado::nuevo(100_000);
        for i in 0..100u8 {
            r.guardar(vec![i; 100_000]);
        }
        assert_eq!(r.estados.len(), 60);
        assert_eq!(r.segundos(), 60);
        assert_eq!(r.atras().unwrap()[0], 99);
        // Consola pesada: no soportado, no come RAM.
        let mut pesado = Rebobinado::nuevo(160 * 1024 * 1024);
        assert!(!pesado.soportado);
        pesado.guardar(vec![0; 10]);
        assert_eq!(pesado.segundos(), 0);
    }

    #[test]
    fn filtro_daltonismo_cambia_y_ninguno_no() {
        assert_eq!(filtrar_color(0xff0000, 0), 0xff0000);
        assert_ne!(filtrar_color(0xff0000, 1), 0xff0000);
        assert_ne!(filtrar_color(0x00ff00, 2), 0x00ff00);
        assert_eq!(filtrar_color(0x808080, 4), 0x808080);
    }

    #[test]
    fn traduccion_frases_y_palabras() {
        assert_eq!(traducir_en_es("Press Start"), "pulsa start");
        assert_eq!(traducir_en_es("Game Over"), "fin del juego");
        assert!(traducir_en_es("You found a sword").contains("espada"));
        assert_eq!(traducir_en_es("XYZABC"), "XYZABC");
    }

    #[test]
    fn online_loopback_intercambia_estado_y_botones() {
        // Puerto de prueba distinto al de juego para no chocar.
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let puerto = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        let mut anfitrion = Online::default();
        anfitrion.listener = Some(listener);
        anfitrion.es_anfitrion = true;
        let mut invitado = Online::default();
        // conectar() usa PUERTO_ONLINE; aqui se conecta a mano al
        // puerto efimero y se marca el mismo estado inicial.
        let stream = TcpStream::connect(("127.0.0.1", puerto)).unwrap();
        stream.set_nonblocking(true).unwrap();
        invitado.stream = Some(stream);
        invitado.esperando_estado = Some(usize::MAX);
        std::thread::sleep(Duration::from_millis(50));
        anfitrion.aceptar(Some(vec![7u8; 100]));
        assert!(anfitrion.conectado());
        let mut botones_host = [false; 16];
        botones_host[8] = true; // A
        let mut botones_guest = [false; 16];
        botones_guest[0] = true; // B
        for _ in 0..20 {
            anfitrion.intercambiar(&botones_host);
            invitado.intercambiar(&botones_guest);
            std::thread::sleep(Duration::from_millis(10));
            if invitado.estado_recibido.is_some() && anfitrion.remoto[0] {
                break;
            }
        }
        assert_eq!(invitado.estado_recibido.as_ref().map(|e| e.len()), Some(100));
        assert!(anfitrion.remoto[0], "anfitrion recibe B del invitado");
        assert!(invitado.remoto[8], "invitado recibe A del anfitrion");
    }

    #[test]
    fn formato_de_tiempo_de_reto() {
        assert_eq!(formato_tiempo(0), "0:00.000");
        assert_eq!(formato_tiempo(83_456), "1:23.456");
    }
}
