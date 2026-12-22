// Mando (gamepad) USB/Bluetooth via gilrs: hasta 4 jugadores, mapeo
// tipo RetroPad remapeable y sticks analogicos con zona muerta radial
// para el dispositivo analogico libretro (RETRO_DEVICE_ANALOG).
//
// El mapeo y la zona muerta se guardan en config.txt (carpeta de
// datos, fuera de git) con claves mando_<accion>=<boton> y
// mando_zona_muerta=<0.00-0.40>. Sin mando conectado gilrs simplemente
// no reporta ninguno y la app sigue con teclado, sin crash.

use gilrs::{Axis, Button, EventType, Gamepad, GamepadId, Gilrs};
use std::time::{Duration, Instant};

// Indices RetroPad libretro (los mismos de juego::BOTONES):
// B=0, Y=1, Select=2, Start=3, cruceta=4-7, A=8, X=9, L=10, R=11,
// L2=12, R2=13, L3=14, R3=15.
pub const A: usize = 8;
pub const B: usize = 0;
pub const SELECT: usize = 2;
pub const Y: usize = 1;
pub const START: usize = 3;

// (clave en config.txt, nombre para la pantalla) por indice RetroPad.
pub const ACCIONES: [(&str, &str); 16] = [
    ("b", "B"),
    ("y", "Y"),
    ("select", "SELECT"),
    ("start", "START"),
    ("arriba", "CRUCETA ARRIBA"),
    ("abajo", "CRUCETA ABAJO"),
    ("izquierda", "CRUCETA IZQ"),
    ("derecha", "CRUCETA DER"),
    ("a", "A"),
    ("x", "X"),
    ("l", "L"),
    ("r", "R"),
    ("l2", "L2"),
    ("r2", "R2"),
    ("l3", "L3"),
    ("r3", "R3"),
];

// Orden en que se listan las acciones en la pantalla de remapeo.
pub const ORDEN_PANTALLA: [usize; 16] = [8, 0, 9, 1, 10, 11, 12, 13, 3, 2, 4, 5, 6, 7, 14, 15];

// Mapeo por defecto por etiqueta tipo Xbox: A abajo, B derecha,
// X izquierda, Y arriba. Quien prefiera posiciones Nintendo
// (A derecha, B abajo) lo cambia en la pantalla de remapeo (tecla M).
fn mapeo_defecto() -> [Option<Button>; 16] {
    let mut m = [None; 16];
    m[0] = Some(Button::East); // B
    m[1] = Some(Button::North); // Y
    m[2] = Some(Button::Select);
    m[3] = Some(Button::Start);
    m[4] = Some(Button::DPadUp);
    m[5] = Some(Button::DPadDown);
    m[6] = Some(Button::DPadLeft);
    m[7] = Some(Button::DPadRight);
    m[8] = Some(Button::South); // A
    m[9] = Some(Button::West); // X
    m[10] = Some(Button::LeftTrigger); // L
    m[11] = Some(Button::RightTrigger); // R
    m[12] = Some(Button::LeftTrigger2); // L2
    m[13] = Some(Button::RightTrigger2); // R2
    m[14] = Some(Button::LeftThumb); // L3
    m[15] = Some(Button::RightThumb); // R3
    m
}

const ZONA_MUERTA_DEFECTO: f32 = 0.15;

// Botones fisicos asignables: (boton gilrs, id en config, etiqueta UI).
// Mode queda fuera: es el boton de salir del juego, no se remapea.
const BOTONES_FISICOS: [(Button, &str, &str); 18] = [
    (Button::South, "south", "A"),
    (Button::East, "east", "B"),
    (Button::West, "west", "X"),
    (Button::North, "north", "Y"),
    (Button::C, "c", "C"),
    (Button::Z, "z", "Z"),
    (Button::LeftTrigger, "lb", "LB"),
    (Button::RightTrigger, "rb", "RB"),
    (Button::LeftTrigger2, "lt", "LT"),
    (Button::RightTrigger2, "rt", "RT"),
    (Button::Select, "select", "SELECT"),
    (Button::Start, "start", "START"),
    (Button::LeftThumb, "l3", "L3"),
    (Button::RightThumb, "r3", "R3"),
    (Button::DPadUp, "dpad_up", "CRUCETA ARRIBA"),
    (Button::DPadDown, "dpad_down", "CRUCETA ABAJO"),
    (Button::DPadLeft, "dpad_left", "CRUCETA IZQ"),
    (Button::DPadRight, "dpad_right", "CRUCETA DER"),
];

pub fn etiqueta_boton(boton: Option<Button>) -> &'static str {
    match boton {
        None => "SIN ASIGNAR",
        Some(b) => BOTONES_FISICOS
            .iter()
            .find(|(fisico, _, _)| *fisico == b)
            .map(|(_, _, etiqueta)| *etiqueta)
            .unwrap_or("OTRO"),
    }
}

fn boton_desde_id(id: &str) -> Option<Option<Button>> {
    if id == "ninguno" {
        return Some(None);
    }
    BOTONES_FISICOS
        .iter()
        .find(|(_, nombre, _)| *nombre == id)
        .map(|(boton, _, _)| Some(*boton))
}

// Lee el mapeo de un texto de config; lo que falte queda por defecto.
fn parsear_config(texto: &str) -> ([Option<Button>; 16], f32) {
    let mut mapeo = mapeo_defecto();
    let mut zona = ZONA_MUERTA_DEFECTO;
    for linea in texto.lines() {
        let Some((clave, valor)) = linea.split_once('=') else { continue };
        let (clave, valor) = (clave.trim(), valor.trim());
        if clave == "mando_zona_muerta" {
            if let Ok(z) = valor.parse::<f32>() {
                zona = z.clamp(0.0, 0.40);
            }
            continue;
        }
        if let Some(accion) = clave.strip_prefix("mando_") {
            if let Some(i) = ACCIONES.iter().position(|(c, _)| *c == accion) {
                if let Some(boton) = boton_desde_id(valor) {
                    mapeo[i] = boton;
                }
            }
        }
    }
    (mapeo, zona)
}

fn lineas_config(mapeo: &[Option<Button>; 16], zona: f32) -> Vec<String> {
    let mut lineas: Vec<String> = ACCIONES
        .iter()
        .enumerate()
        .map(|(i, (clave, _))| {
            let id = match mapeo[i] {
                None => "ninguno",
                Some(b) => BOTONES_FISICOS
                    .iter()
                    .find(|(fisico, _, _)| *fisico == b)
                    .map(|(_, nombre, _)| *nombre)
                    .unwrap_or("ninguno"),
            };
            format!("mando_{clave}={id}")
        })
        .collect();
    lineas.push(format!("mando_zona_muerta={zona:.2}"));
    lineas
}

// Zona muerta radial: dentro del radio, (0,0); fuera, se reescala la
// magnitud para que el borde de la zona muerta sea 0 y el tope 32767
// (rango libretro). Y positivo = abajo, como gilrs y libretro.
pub fn aplicar_zona_muerta(x: f32, y: f32, zona: f32) -> (i16, i16) {
    let magnitud = x.hypot(y);
    if magnitud <= zona || magnitud == 0.0 {
        return (0, 0);
    }
    let reescalada = ((magnitud - zona) / (1.0 - zona)).min(1.0);
    let escala = reescalada / magnitud;
    let convertir = |v: f32| (v * escala * 32767.0).round().clamp(-32768.0, 32767.0) as i16;
    (convertir(x), convertir(y))
}

#[derive(Clone, Default)]
pub struct EstadoJugador {
    pub botones: [bool; 16],
    // [stick izquierdo/derecho][x/y] ya con zona muerta, rango libretro.
    pub ejes: [[i16; 2]; 2],
    pub conectado: bool,
    pub nombre: String,
}

// Eventos de navegacion de menus del mando 1 (flanco, con repeticion
// en direcciones al mantener). Confirmar = A o Start ya remapeados,
// volver = B remapeado, ayuda = Select, menu = Mode fisico.
#[derive(Clone, Copy, Default)]
pub struct Nav {
    pub arriba: bool,
    pub abajo: bool,
    pub izquierda: bool,
    pub derecha: bool,
    pub confirmar: bool,
    pub volver: bool,
    pub ayuda: bool,
    pub menu: bool,
    // Y remapeado: marcar/desmarcar favorito en el selector.
    pub favorito: bool,
}

pub struct Mandos {
    gilrs: Option<Gilrs>,
    mapeo: [Option<Button>; 16],
    zona_muerta: f32,
    pub jugadores: [EstadoJugador; 4],
    // Orden estable de conexion: el primero es el jugador 1, etc.
    orden: Vec<GamepadId>,
    stick_izq_crudo: (f32, f32),
    prev_confirmar: bool,
    prev_volver: bool,
    prev_ayuda: bool,
    prev_menu: bool,
    prev_favorito: bool,
    // Direcciones mantenidas y cuando toca repetir cada una.
    prev_direcciones: [bool; 4],
    repetir_en: [Option<Instant>; 4],
    // Botones fisicos mantenidos en el mando 1 y el recien pulsado
    // (para capturar en la pantalla de remapeo).
    prev_crudos: Vec<Button>,
    pub crudo_recien: Option<Button>,
}

impl Mandos {
    pub fn new() -> Mandos {
        let texto = std::fs::read_to_string(crate::rutas::en_datos("config.txt"))
            .unwrap_or_default();
        let (mapeo, zona_muerta) = parsear_config(&texto);
        let gilrs = match Gilrs::new() {
            Ok(g) => {
                let nombres: Vec<String> =
                    g.gamepads().map(|(_, p)| p.name().to_string()).collect();
                if nombres.is_empty() {
                    println!("Mando: ninguno detectado (teclado sigue activo)");
                } else {
                    println!("Mando: {} conectado(s): {}", nombres.len(), nombres.join(", "));
                }
                Some(g)
            }
            Err(e) => {
                println!("Mando: gilrs no pudo iniciar ({e}); solo teclado");
                None
            }
        };
        Mandos {
            gilrs,
            mapeo,
            zona_muerta,
            jugadores: Default::default(),
            orden: Vec::new(),
            stick_izq_crudo: (0.0, 0.0),
            prev_confirmar: false,
            prev_volver: false,
            prev_ayuda: false,
            prev_menu: false,
            prev_favorito: false,
            prev_direcciones: [false; 4],
            repetir_en: [None; 4],
            prev_crudos: Vec::new(),
            crudo_recien: None,
        }
    }

    pub fn mapeo(&self) -> &[Option<Button>; 16] {
        &self.mapeo
    }

    pub fn zona_muerta(&self) -> f32 {
        self.zona_muerta
    }

    pub fn conectados(&self) -> usize {
        self.jugadores.iter().filter(|j| j.conectado).count()
    }

    pub fn reasignar(&mut self, accion: usize, boton: Option<Button>) {
        self.mapeo[accion] = boton;
        self.guardar();
    }

    pub fn restablecer(&mut self) {
        self.mapeo = mapeo_defecto();
        self.zona_muerta = ZONA_MUERTA_DEFECTO;
        self.guardar();
    }

    pub fn ajustar_zona_muerta(&mut self, delta: f32) {
        self.zona_muerta = (self.zona_muerta + delta).clamp(0.0, 0.40);
        self.guardar();
    }

    // Guarda en config.txt conservando las demas claves (ventana, tema).
    fn guardar(&self) {
        let ruta = crate::rutas::en_datos("config.txt");
        let texto = std::fs::read_to_string(&ruta).unwrap_or_default();
        let mut lineas: Vec<String> = texto
            .lines()
            .filter(|linea| {
                !linea.trim().is_empty()
                    && !linea
                        .split_once('=')
                        .map(|(clave, _)| clave.trim().starts_with("mando_"))
                        .unwrap_or(false)
            })
            .map(|linea| linea.to_string())
            .collect();
        lineas.extend(lineas_config(&self.mapeo, self.zona_muerta));
        let _ = std::fs::write(&ruta, lineas.join("\n") + "\n");
    }

    // Un boton fisico cuenta como pulsado tambien si llega como eje:
    // gatillos analogicos (LT/RT) y cruceta como eje en algunos mandos.
    fn fisico_pulsado(pad: &Gamepad, boton: Button) -> bool {
        if pad.is_pressed(boton) {
            return true;
        }
        match boton {
            Button::LeftTrigger2 => pad.value(Axis::LeftZ) > 0.30,
            Button::RightTrigger2 => pad.value(Axis::RightZ) > 0.30,
            Button::DPadUp => pad.value(Axis::DPadY) < -0.5,
            Button::DPadDown => pad.value(Axis::DPadY) > 0.5,
            Button::DPadLeft => pad.value(Axis::DPadX) < -0.5,
            Button::DPadRight => pad.value(Axis::DPadX) > 0.5,
            _ => false,
        }
    }

    // Llamar una vez por frame: drena eventos (conexion en caliente),
    // actualiza los 4 jugadores y devuelve la navegacion de menus.
    pub fn actualizar(&mut self) -> Nav {
        self.crudo_recien = None;
        let Some(gilrs) = &mut self.gilrs else {
            return Nav::default();
        };
        while let Some(evento) = gilrs.next_event() {
            match evento.event {
                EventType::Connected => {
                    println!("Mando conectado: {}", gilrs.gamepad(evento.id).name());
                }
                EventType::Disconnected => println!("Mando desconectado"),
                _ => {}
            }
        }
        // Orden estable: se conservan los que siguen y se anaden los
        // nuevos al final, para que el jugador 1 no cambie de mando.
        let actuales: Vec<GamepadId> = gilrs.gamepads().map(|(id, _)| id).collect();
        self.orden.retain(|id| actuales.contains(id));
        for id in actuales {
            if !self.orden.contains(&id) {
                self.orden.push(id);
            }
        }

        let mut crudos: Vec<Button> = Vec::new();
        let mut menu_pulsado = false;
        self.stick_izq_crudo = (0.0, 0.0);
        for (slot, jugador) in self.jugadores.iter_mut().enumerate() {
            let Some(id) = self.orden.get(slot) else {
                *jugador = EstadoJugador::default();
                continue;
            };
            let pad = gilrs.gamepad(*id);
            jugador.conectado = pad.is_connected();
            jugador.nombre = pad.name().to_string();
            for (accion, boton) in self.mapeo.iter().enumerate() {
                jugador.botones[accion] =
                    boton.map(|b| Self::fisico_pulsado(&pad, b)).unwrap_or(false);
            }
            let (lx, ly) = (pad.value(Axis::LeftStickX), pad.value(Axis::LeftStickY));
            let (rx, ry) = (pad.value(Axis::RightStickX), pad.value(Axis::RightStickY));
            let (ex, ey) = aplicar_zona_muerta(lx, ly, self.zona_muerta);
            let (dx, dy) = aplicar_zona_muerta(rx, ry, self.zona_muerta);
            jugador.ejes = [[ex, ey], [dx, dy]];
            if slot == 0 {
                self.stick_izq_crudo = (lx, ly);
                menu_pulsado = pad.is_pressed(Button::Mode);
                crudos = BOTONES_FISICOS
                    .iter()
                    .map(|(boton, _, _)| *boton)
                    .filter(|boton| Self::fisico_pulsado(&pad, *boton))
                    .collect();
            }
        }
        self.crudo_recien = crudos
            .iter()
            .find(|boton| !self.prev_crudos.contains(boton))
            .copied();
        self.prev_crudos = crudos;

        // Navegacion: cruceta ya remapeada o stick izquierdo.
        let b = self.jugadores[0].botones;
        let (sx, sy) = self.stick_izq_crudo;
        let mantenidas = [
            b[4] || sy < -0.5, // arriba
            b[5] || sy > 0.5,  // abajo
            b[6] || sx < -0.5, // izquierda
            b[7] || sx > 0.5,  // derecha
        ];
        let ahora = Instant::now();
        let mut direcciones = [false; 4];
        for i in 0..4 {
            if mantenidas[i] && !self.prev_direcciones[i] {
                direcciones[i] = true;
                self.repetir_en[i] = Some(ahora + Duration::from_millis(400));
            } else if mantenidas[i] {
                if let Some(cuando) = self.repetir_en[i] {
                    if ahora >= cuando {
                        direcciones[i] = true;
                        self.repetir_en[i] = Some(ahora + Duration::from_millis(120));
                    }
                }
            } else {
                self.repetir_en[i] = None;
            }
        }
        self.prev_direcciones = mantenidas;

        let confirmar = b[A] || b[START];
        let volver = b[B];
        let ayuda = b[SELECT];
        let favorito = b[Y];
        let nav = Nav {
            arriba: direcciones[0],
            abajo: direcciones[1],
            izquierda: direcciones[2],
            derecha: direcciones[3],
            confirmar: confirmar && !self.prev_confirmar,
            volver: volver && !self.prev_volver,
            ayuda: ayuda && !self.prev_ayuda,
            menu: menu_pulsado && !self.prev_menu,
            favorito: favorito && !self.prev_favorito,
        };
        self.prev_confirmar = confirmar;
        self.prev_volver = volver;
        self.prev_ayuda = ayuda;
        self.prev_menu = menu_pulsado;
        self.prev_favorito = favorito;
        nav
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn zona_muerta_centro_y_dentro() {
        assert_eq!(aplicar_zona_muerta(0.0, 0.0, 0.15), (0, 0));
        assert_eq!(aplicar_zona_muerta(0.10, -0.05, 0.15), (0, 0));
        assert_eq!(aplicar_zona_muerta(0.15, 0.0, 0.15), (0, 0));
    }

    #[test]
    fn zona_muerta_topes_y_escala() {
        // Tope a la derecha y abajo: maximo libretro.
        assert_eq!(aplicar_zona_muerta(1.0, 0.0, 0.15), (32767, 0));
        assert_eq!(aplicar_zona_muerta(0.0, 1.0, 0.15), (0, 32767));
        assert_eq!(aplicar_zona_muerta(-1.0, 0.0, 0.15).0, -32767);
        // Justo fuera de la zona muerta: valor chico, no un salto.
        let (x, _) = aplicar_zona_muerta(0.20, 0.0, 0.15);
        assert!(x > 0 && x < 3000, "x={x}");
        // Mitad de recorrido reescalado: (0.575-0.15)/0.85 = 0.5.
        let (x, _) = aplicar_zona_muerta(0.575, 0.0, 0.15);
        assert!((x as i32 - 16384).abs() <= 2, "x={x}");
        // Sin zona muerta, lineal.
        let (x, _) = aplicar_zona_muerta(0.5, 0.0, 0.0);
        assert!((x as i32 - 16384).abs() <= 2, "x={x}");
    }

    #[test]
    fn zona_muerta_diagonal_no_pasa_del_tope() {
        let (x, y) = aplicar_zona_muerta(1.0, 1.0, 0.15);
        assert!(x > 20000 && y > 20000 && x <= 32767 && y <= 32767);
        // La magnitud reescalada no pasa de 32767.
        let magnitud = ((x as f32).powi(2) + (y as f32).powi(2)).sqrt();
        assert!(magnitud <= 32768.0, "magnitud={magnitud}");
    }

    #[test]
    fn config_ida_y_vuelta() {
        let mut mapeo = mapeo_defecto();
        mapeo[A] = Some(Button::East); // posicion Nintendo
        mapeo[B] = Some(Button::South);
        mapeo[12] = None; // L2 sin asignar
        let texto = lineas_config(&mapeo, 0.20).join("\n");
        let (leido, zona) = parsear_config(&texto);
        assert_eq!(leido, mapeo);
        assert!((zona - 0.20).abs() < 0.001);
    }

    #[test]
    fn config_vacia_o_basura_da_defecto() {
        let (mapeo, zona) = parsear_config("ancho=1280\nmando_a=inventado\nbasura\n");
        assert_eq!(mapeo, mapeo_defecto());
        assert!((zona - ZONA_MUERTA_DEFECTO).abs() < 0.001);
        // Zona muerta fuera de rango se acota.
        let (_, zona) = parsear_config("mando_zona_muerta=9\n");
        assert!((zona - 0.40).abs() < 0.001);
    }

    #[test]
    fn defecto_es_retropad_completo() {
        let m = mapeo_defecto();
        assert!(m.iter().all(|b| b.is_some()));
        assert_eq!(m[A], Some(Button::South));
        assert_eq!(m[B], Some(Button::East));
        assert_eq!(m[9], Some(Button::West)); // X
        assert_eq!(m[1], Some(Button::North)); // Y
    }
}
