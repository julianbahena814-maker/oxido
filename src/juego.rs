// Ejecucion de juegos via libretro: callbacks de video, controles y entorno.
mod sonido;
use libloading::{Library, Symbol};
use std::ffi::{c_char, c_uint, c_void, CString};
use std::sync::{Mutex, OnceLock};

pub struct Frame {
    pub ancho: usize,
    pub alto: usize,
    pub pixeles: Vec<u32>,
}

pub static FRAME: Mutex<Option<Frame>> = Mutex::new(None);
pub static BOTONES: Mutex<[bool; 16]> = Mutex::new([false; 16]);
static FORMATO_PIXEL: Mutex<u32> = Mutex::new(0); // 0 = 0RGB1555, 1 = XRGB8888, 2 = RGB565

type VideoRefresh = unsafe extern "C" fn(*const c_void, c_uint, c_uint, usize);
type AudioSample = unsafe extern "C" fn(i16, i16);
type AudioBatch = unsafe extern "C" fn(*const i16, usize) -> usize;
type InputPoll = unsafe extern "C" fn();
type InputState = unsafe extern "C" fn(c_uint, c_uint, c_uint, c_uint) -> i16;
type Environment = unsafe extern "C" fn(c_uint, *mut c_void) -> bool;

unsafe extern "C" fn video_refresh(data: *const c_void, ancho: c_uint, alto: c_uint, pitch: usize) {
    if data.is_null() || ancho == 0 || alto == 0 {
        return;
    }
    // Algunos nucleos no avisan el formato: se deduce del pitch
    let formato = if pitch >= ancho as usize * 4 { 1 } else { *FORMATO_PIXEL.lock().unwrap() };
    let mut pixeles = vec![0u32; ancho as usize * alto as usize];
    let base = data as *const u8;
    for y in 0..alto as usize {
        for x in 0..ancho as usize {
            let fila = base.add(y * pitch);
            pixeles[y * ancho as usize + x] = match formato {
                1 => {
                    let p = fila.add(x * 4) as *const u32;
                    *p & 0x00ff_ffff
                }
                2 => {
                    let p = *(fila.add(x * 2) as *const u16) as u32;
                    let r = ((p >> 11) & 0x1f) * 255 / 31;
                    let g = ((p >> 5) & 0x3f) * 255 / 63;
                    let b = (p & 0x1f) * 255 / 31;
                    (r << 16) | (g << 8) | b
                }
                _ => {
                    let p = *(fila.add(x * 2) as *const u16) as u32;
                    let r = ((p >> 10) & 0x1f) * 255 / 31;
                    let g = ((p >> 5) & 0x1f) * 255 / 31;
                    let b = (p & 0x1f) * 255 / 31;
                    (r << 16) | (g << 8) | b
                }
            };
        }
    }
    *FRAME.lock().unwrap() = Some(Frame { ancho: ancho as usize, alto: alto as usize, pixeles });
}

unsafe extern "C" fn audio_sample(l: i16, r: i16) {
    sonido::empujar(l, r);
}
unsafe extern "C" fn audio_batch(data: *const i16, frames: usize) -> usize {
    if !data.is_null() && frames > 0 {
        sonido::empujar_lote(std::slice::from_raw_parts(data, frames * 2));
    }
    frames
}
unsafe extern "C" fn input_poll() {}
unsafe extern "C" fn input_state(_puerto: c_uint, _dispositivo: c_uint, _indice: c_uint, id: c_uint) -> i16 {
    let botones = BOTONES.lock().unwrap();
    if (id as usize) < 16 && botones[id as usize] { 1 } else { 0 }
}

// Funcion de log para los nucleos que la piden: ignora los mensajes.
// Rust no deja definir funciones variadicas; se transmuta una normal de
// dos argumentos, los demas los ignora la ABI al llamar.
unsafe extern "C" fn log_nulo(_nivel: c_uint, _formato: *const c_char) {}

unsafe extern "C" fn environment(cmd: c_uint, data: *mut c_void) -> bool {
    match cmd {
        10 => { // SET_PIXEL_FORMAT
            if !data.is_null() {
                *FORMATO_PIXEL.lock().unwrap() = *(data as *const u32);
            }
            true
        }
        3 => {      // GET_CAN_DUPE
            if !data.is_null() {
                *(data as *mut bool) = true;
            }
            true
        }
        // SET_* que se aceptan y se ignoran: opciones del nucleo,
        // descripciones de controles, latencia minima, etc. Negarlos
        // hacia que algunos nucleos (gambatte) no cargaran el juego.
        8 | 11 | 13 | 16 | 35 | 59 | 64 | 66 | 69 | 70 => true,
        15 => false, // GET_VARIABLE: sin opciones, el nucleo usa su default
        17 => {      // GET_VARIABLE_UPDATE: sin cambios
            if !data.is_null() {
                *(data as *mut bool) = false;
            }
            true
        }
        27 => {      // GET_LOG_INTERFACE
            if !data.is_null() {
                let f: unsafe extern "C" fn(c_uint, *const c_char, ...) =
                    std::mem::transmute(log_nulo as unsafe extern "C" fn(c_uint, *const c_char));
                *(data as *mut unsafe extern "C" fn(c_uint, *const c_char, ...)) = f;
            }
            true
        }
        39 => {      // GET_LANGUAGE: 3 = espanol
            if !data.is_null() {
                *(data as *mut c_uint) = 3;
            }
            true
        }
        52 => {      // GET_INPUT_BITMASKS: se lee boton por boton
            if !data.is_null() {
                *(data as *mut bool) = false;
            }
            true
        }
        9 => {      // GET_SYSTEM_DIRECTORY: carpeta base (ahi iria la BIOS)
            if !data.is_null() {
                *(data as *mut *const c_char) = dir_sistema();
            }
            true
        }
        31 => {     // GET_SAVE_DIRECTORY: carpeta de datos escribible
            if !data.is_null() {
                *(data as *mut *const c_char) = dir_guardado();
            }
            true
        }
        32 => {     // SET_SYSTEM_AV_INFO: el nucleo avisa nueva frecuencia
            if !data.is_null() {
                let av = &*(data as *const RetroSystemAvInfo);
                if let Some(frecuencia) = frecuencia_valida(av.timing.sample_rate) {
                    sonido::cambiar_frecuencia_nucleo(frecuencia);
                }
            }
            true
        }
        _ => false,
    }
}

// Las rutas que se le prestan al nucleo deben vivir todo el proceso.
static DIR_SISTEMA: OnceLock<std::ffi::CString> = OnceLock::new();
static DIR_GUARDADO: OnceLock<std::ffi::CString> = OnceLock::new();

fn dir_sistema() -> *const c_char {
    DIR_SISTEMA
        .get_or_init(|| {
            std::ffi::CString::new(crate::rutas::base().to_string_lossy().as_bytes())
                .unwrap_or_default()
        })
        .as_ptr()
}

fn dir_guardado() -> *const c_char {
    DIR_GUARDADO
        .get_or_init(|| {
            let dir = crate::rutas::en_datos("guardados");
            let _ = std::fs::create_dir_all(&dir);
            std::ffi::CString::new(dir.to_string_lossy().as_bytes()).unwrap_or_default()
        })
        .as_ptr()
}

#[repr(C)]
struct RetroSystemInfo {
    library_name: *const c_char,
    library_version: *const c_char,
    valid_extensions: *const c_char,
    need_fullpath: bool,
    block_extract: bool,
}

#[repr(C)]
struct RetroGameInfo {
    path: *const c_char,
    data: *const c_void,
    size: usize,
    meta: *const c_char,
}

// Lo que el nucleo reporta de video y sonido (libretro.h)
#[repr(C)]
struct RetroGameGeometry {
    base_width: c_uint,
    base_height: c_uint,
    max_width: c_uint,
    max_height: c_uint,
    aspect_ratio: f32,
}

#[repr(C)]
struct RetroSystemTiming {
    fps: f64,
    sample_rate: f64,
}

#[repr(C)]
struct RetroSystemAvInfo {
    geometry: RetroGameGeometry,
    timing: RetroSystemTiming,
}

// Frecuencia de sonido del nucleo, si viene sana.
fn frecuencia_valida(sample_rate: f64) -> Option<u32> {
    if sample_rate.is_finite() && (1000.0..=192000.0).contains(&sample_rate) {
        Some(sample_rate.round() as u32)
    } else {
        None
    }
}

pub struct Juego {
    _libreria: Library,
    _sonido: sonido::Sonido,
    run: unsafe extern "C" fn(),
    unload: unsafe extern "C" fn(),
    deinit: unsafe extern "C" fn(),
    serialize_size: unsafe extern "C" fn() -> usize,
    serialize: unsafe extern "C" fn(*mut c_void, usize) -> bool,
    unserialize: unsafe extern "C" fn(*const c_void, usize) -> bool,
    cheat_reset: unsafe extern "C" fn(),
    cheat_set: unsafe extern "C" fn(c_uint, bool, *const c_char),
}

impl Juego {
    pub fn cargar(ruta_nucleo: &str, ruta_juego: &str) -> Result<Juego, String> {
        unsafe {
            let libreria = Library::new(ruta_nucleo).map_err(|e| e.to_string())?;
            macro_rules! simbolo {
                ($nombre:literal, $tipo:ty) => {{
                    let s: Symbol<$tipo> = libreria.get($nombre).map_err(|e| e.to_string())?;
                    *s
                }};
            }
            let set_environment = simbolo!(b"retro_set_environment\0", unsafe extern "C" fn(Environment));
            let set_video = simbolo!(b"retro_set_video_refresh\0", unsafe extern "C" fn(VideoRefresh));
            let set_audio = simbolo!(b"retro_set_audio_sample\0", unsafe extern "C" fn(AudioSample));
            let set_audio_batch = simbolo!(b"retro_set_audio_sample_batch\0", unsafe extern "C" fn(AudioBatch));
            let set_input_poll = simbolo!(b"retro_set_input_poll\0", unsafe extern "C" fn(InputPoll));
            let set_input_state = simbolo!(b"retro_set_input_state\0", unsafe extern "C" fn(InputState));
            let init = simbolo!(b"retro_init\0", unsafe extern "C" fn());
            let deinit = simbolo!(b"retro_deinit\0", unsafe extern "C" fn());
            let load_game = simbolo!(b"retro_load_game\0", unsafe extern "C" fn(*const RetroGameInfo) -> bool);
            let unload = simbolo!(b"retro_unload_game\0", unsafe extern "C" fn());
            let run = simbolo!(b"retro_run\0", unsafe extern "C" fn());
            let serialize_size = simbolo!(b"retro_serialize_size\0", unsafe extern "C" fn() -> usize);
            let serialize = simbolo!(b"retro_serialize\0", unsafe extern "C" fn(*mut c_void, usize) -> bool);
            let unserialize = simbolo!(b"retro_unserialize\0", unsafe extern "C" fn(*const c_void, usize) -> bool);
            let cheat_reset = simbolo!(b"retro_cheat_reset\0", unsafe extern "C" fn());
            let cheat_set = simbolo!(b"retro_cheat_set\0", unsafe extern "C" fn(c_uint, bool, *const c_char));

            let api_version = simbolo!(b"retro_api_version ", unsafe extern "C" fn() -> c_uint);
            println!("API libretro del nucleo: {}", api_version());
            // Pedir la info del sistema antes que nada, como RetroArch:
            // los nucleos hechos con rust-libretro (rustynes) inicializan
            // ahi su estado y si no, crashean en retro_set_environment.
            if let Ok(get_info) = libreria.get::<unsafe extern "C" fn(*mut RetroSystemInfo)>(
                b"retro_get_system_info\0",
            ) {
                let mut info = RetroSystemInfo {
                    library_name: std::ptr::null(),
                    library_version: std::ptr::null(),
                    valid_extensions: std::ptr::null(),
                    need_fullpath: false,
                    block_extract: false,
                };
                (*get_info)(&mut info);
                let leer = |p: *const c_char| -> String {
                    if p.is_null() {
                        String::new()
                    } else {
                        std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
                    }
                };
                println!("Nucleo: {} {}", leer(info.library_name), leer(info.library_version));
            }
            set_environment(environment);
            // init va antes que los demas callbacks: mesen crashea si
            // se le registra el video antes de inicializarlo.
            init();
            set_video(video_refresh);
            set_audio(audio_sample);
            set_audio_batch(audio_batch);
            set_input_poll(input_poll);
            set_input_state(input_state);

            let bytes = std::fs::read(ruta_juego).map_err(|e| e.to_string())?;
            let ruta_c = CString::new(ruta_juego).map_err(|e| e.to_string())?;
            let info = RetroGameInfo {
                path: ruta_c.as_ptr(),
                data: bytes.as_ptr() as *const c_void,
                size: bytes.len(),
                meta: std::ptr::null(),
            };
            if !load_game(&info) {
                deinit();
                return Err("El nucleo no pudo cargar el juego".to_string());
            }
            // Frecuencia de sonido del nucleo; si no la reporta, 44100.
            let mut frecuencia_nucleo = 44100;
            if let Ok(get_av) = libreria.get::<unsafe extern "C" fn(*mut RetroSystemAvInfo)>(
                b"retro_get_system_av_info\0",
            ) {
                let mut av = RetroSystemAvInfo {
                    geometry: RetroGameGeometry {
                        base_width: 0,
                        base_height: 0,
                        max_width: 0,
                        max_height: 0,
                        aspect_ratio: 0.0,
                    },
                    timing: RetroSystemTiming { fps: 0.0, sample_rate: 0.0 },
                };
                (*get_av)(&mut av);
                if let Some(frecuencia) = frecuencia_valida(av.timing.sample_rate) {
                    frecuencia_nucleo = frecuencia;
                }
                println!("Nucleo: {:.2} fps, sonido a {} Hz", av.timing.fps, frecuencia_nucleo);
            }
            let sonido = sonido::Sonido::nuevo(frecuencia_nucleo);
            Ok(Juego { _libreria: libreria, _sonido: sonido, run, unload, deinit, serialize_size, serialize, unserialize, cheat_reset, cheat_set })
        }
    }

    pub fn correr_frame(&self) {
        unsafe { (self.run)() }
    }

    pub fn guardar_estado(&self, ruta: &str) -> bool {
        unsafe {
            let tamano = (self.serialize_size)();
            if tamano == 0 {
                return false;
            }
            let mut datos = vec![0u8; tamano];
            if !(self.serialize)(datos.as_mut_ptr() as *mut c_void, tamano) {
                return false;
            }
            if let Some(padre) = std::path::Path::new(ruta).parent() {
                std::fs::create_dir_all(padre).ok();
            }
            std::fs::write(ruta, datos).is_ok()
        }
    }

    pub fn cargar_estado(&self, ruta: &str) -> bool {
        unsafe {
            let Ok(datos) = std::fs::read(ruta) else { return false };
            (self.unserialize)(datos.as_ptr() as *const c_void, datos.len())
        }
    }

    pub fn aplicar_trucos(&self, trucos: &[String]) {
        unsafe {
            (self.cheat_reset)();
            for (i, codigo) in trucos.iter().enumerate() {
                if let Ok(c) = CString::new(codigo.as_str()) {
                    (self.cheat_set)(i as c_uint, true, c.as_ptr());
                }
            }
        }
    }
}

impl Drop for Juego {
    fn drop(&mut self) {
        unsafe {
            (self.unload)();
            (self.deinit)();
        }
    }
}
