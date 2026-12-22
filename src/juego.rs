// Ejecucion de juegos via libretro: callbacks de video, controles y entorno.
//
// El callback de entorno sigue libretro.h al pie: cada comando que se
// acepta llena la estructura que el nucleo espera. Aceptar un comando
// sin llenarla (como se hacia con GET_GAME_INFO_EXT o la version de
// opciones) hacia que varios nucleos leyeran punteros basura y
// crashearan al cargar (Genesis Plus GX, Beetle PCE, Dolphin, MAME).
pub mod sonido;
use libloading::{Library, Symbol};
use std::collections::HashMap;
use std::ffi::{c_char, c_uint, c_void, CString};
use std::sync::{Mutex, OnceLock};

pub struct Frame {
    pub ancho: usize,
    pub alto: usize,
    pub pixeles: Vec<u32>,
}

pub static FRAME: Mutex<Option<Frame>> = Mutex::new(None);
// Botones RetroPad por puerto (hasta 4 jugadores): el puerto 0 mezcla
// teclado y mando 1, los demas son solo mando. EJES es el dispositivo
// analogico libretro: [puerto][stick izquierdo/derecho][x/y], ya con
// zona muerta y en rango -32768..32767.
pub static BOTONES: Mutex<[[bool; 16]; 4]> = Mutex::new([[false; 16]; 4]);
pub static EJES: Mutex<[[[i16; 2]; 2]; 4]> = Mutex::new([[[0; 2]; 2]; 4]);
// Formato declarado por el nucleo con SET_PIXEL_FORMAT, como RetroArch:
// 0 = 0RGB1555 (default libretro), 1 = XRGB8888, 2 = RGB565.
// None = el nucleo no declaro nada; solo ahi se deduce del pitch.
static FORMATO_PIXEL: Mutex<Option<u32>> = Mutex::new(None);
// Ultimo frame recibido: (ancho, alto, pitch, formato usado), para diagnostico.
pub static ULTIMO_VIDEO: Mutex<(usize, usize, usize, u32)> = Mutex::new((0, 0, 0, 0));

// Opciones del nucleo: se llenan con SET_VARIABLES /
// SET_CORE_OPTIONS(_V2) y se responden en GET_VARIABLE; sin esto cada
// nucleo inventaba sus defaults o leia basura. El menu OPCIONES (O en
// juego) las muestra y la eleccion del usuario se guarda por nucleo en
// opciones_nucleo.txt (nucleo<TAB>clave<TAB>valor), como RetroArch.
#[derive(Clone)]
struct DefOpcion {
    descripcion: String,
    defecto: String,
    permitidos: Vec<String>,
}
static OPCIONES: Mutex<Option<HashMap<String, DefOpcion>>> = Mutex::new(None);
// Elecciones guardadas del nucleo cargado: clave -> valor.
static ELEGIDAS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
// GET_VARIABLE_UPDATE: true una vez tras cambiar una opcion en el menu,
// para que el nucleo la reaplique sin reiniciar si sabe hacerlo.
static OPCIONES_CAMBIARON: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub struct OpcionNucleo {
    pub clave: String,
    pub descripcion: String,
    pub valor: String,
    pub permitidos: Vec<String>,
}

fn ruta_opciones() -> std::path::PathBuf {
    crate::rutas::en_datos("opciones_nucleo.txt")
}

fn cargar_elegidas(nucleo: &str) {
    let mut mapa = HashMap::new();
    if let Ok(texto) = std::fs::read_to_string(ruta_opciones()) {
        for linea in texto.lines() {
            let mut partes = linea.split('\t');
            if let (Some(n), Some(clave), Some(valor)) =
                (partes.next(), partes.next(), partes.next())
            {
                if n == nucleo {
                    mapa.insert(clave.to_string(), valor.to_string());
                }
            }
        }
    }
    *ELEGIDAS.lock().unwrap() = Some(mapa);
}

fn guardar_elegidas() {
    let nucleo = NOMBRE_NUCLEO.lock().unwrap().clone();
    let elegidas = ELEGIDAS.lock().unwrap().clone().unwrap_or_default();
    // Conservar las elecciones de los demas nucleos.
    let mut lineas: Vec<String> = Vec::new();
    if let Ok(texto) = std::fs::read_to_string(ruta_opciones()) {
        for linea in texto.lines() {
            if linea.split('\t').next() != Some(nucleo.as_str()) && !linea.trim().is_empty() {
                lineas.push(linea.to_string());
            }
        }
    }
    let mut claves: Vec<&String> = elegidas.keys().collect();
    claves.sort();
    for clave in claves {
        lineas.push(format!("{nucleo}\t{clave}\t{}", elegidas[clave]));
    }
    let ruta = ruta_opciones();
    let temporal = ruta.with_extension("txt.tmp");
    if std::fs::write(&temporal, lineas.join("\n") + "\n").is_ok() {
        let _ = std::fs::rename(&temporal, &ruta);
    }
}

// Valor efectivo: eleccion del usuario si es valida; si no, el ajuste
// de software de la casa; si no, el defecto del nucleo.
fn valor_efectivo(clave: &str, def: &DefOpcion) -> String {
    if let Some(valor) = ELEGIDAS.lock().unwrap().as_ref().and_then(|m| m.get(clave)) {
        if def.permitidos.iter().any(|v| v == valor) {
            return valor.clone();
        }
    }
    ajuste_software(clave, &def.permitidos).unwrap_or_else(|| def.defecto.clone())
}

pub fn opciones_nucleo() -> Vec<OpcionNucleo> {
    let opciones = OPCIONES.lock().unwrap();
    let mut lista: Vec<OpcionNucleo> = opciones
        .as_ref()
        .map(|mapa| {
            mapa.iter()
                .filter(|(_, def)| def.permitidos.len() > 1)
                .map(|(clave, def)| OpcionNucleo {
                    clave: clave.clone(),
                    descripcion: if def.descripcion.is_empty() {
                        clave.clone()
                    } else {
                        def.descripcion.clone()
                    },
                    valor: valor_efectivo(clave, def),
                    permitidos: def.permitidos.clone(),
                })
                .collect()
        })
        .unwrap_or_default();
    lista.sort_by(|a, b| {
        a.descripcion.to_lowercase().cmp(&b.descripcion.to_lowercase())
            .then_with(|| a.clave.cmp(&b.clave))
    });
    lista
}

pub fn cambiar_opcion_nucleo(clave: &str, valor: &str) -> bool {
    let valido = OPCIONES.lock().unwrap().as_ref()
        .and_then(|m| m.get(clave))
        .map(|def| def.permitidos.iter().any(|v| v == valor))
        .unwrap_or(false);
    if !valido {
        return false;
    }
    ELEGIDAS.lock().unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(clave.to_string(), valor.to_string());
    guardar_elegidas();
    OPCIONES_CAMBIARON.store(true, std::sync::atomic::Ordering::SeqCst);
    println!("Opcion del nucleo: {clave} = {valor}");
    true
}

pub fn nombre_nucleo_actual() -> String {
    NOMBRE_NUCLEO.lock().unwrap().clone()
}

// Mapa de memoria que declara el nucleo (SET_MEMORY_MAPS): lo usa
// RetroAchievements (rc_libretro) para leer la RAM del juego.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DescriptorMemoria {
    pub flags: u64,
    pub ptr: *mut c_void,
    pub offset: usize,
    pub start: usize,
    pub select: usize,
    pub disconnect: usize,
    pub len: usize,
    pub addrspace: *const c_char,
}
unsafe impl Send for DescriptorMemoria {}
static MAPA_MEMORIA: Mutex<Vec<DescriptorMemoria>> = Mutex::new(Vec::new());
pub fn mapa_memoria() -> Vec<DescriptorMemoria> {
    MAPA_MEMORIA.lock().unwrap().clone()
}
// CStrings ya entregados al nucleo: deben vivir mientras el los use.
static VALORES: Mutex<Option<HashMap<String, CString>>> = Mutex::new(None);
// Ruta del nucleo cargado (GET_LIBRETRO_PATH) y su nombre de archivo,
// para saber a que nucleo aplicarle ajustes de render por software.
static RUTA_NUCLEO: Mutex<Option<CString>> = Mutex::new(None);
static NOMBRE_NUCLEO: Mutex<String> = Mutex::new(String::new());
// SET_CONTENT_INFO_OVERRIDE: extension -> need_fullpath que pide el
// nucleo para ese tipo de archivo (Genesis Plus GX pide los cartuchos
// en memoria aunque su info general diga need_fullpath).
static OVERRIDES: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

fn log_activo() -> bool {
    static ACTIVO: OnceLock<bool> = OnceLock::new();
    *ACTIVO.get_or_init(|| std::env::var_os("MI_EMULADOR_LOG").is_some())
}

type VideoRefresh = unsafe extern "C" fn(*const c_void, c_uint, c_uint, usize);
type AudioSample = unsafe extern "C" fn(i16, i16);
type AudioBatch = unsafe extern "C" fn(*const i16, usize) -> usize;
type InputPoll = unsafe extern "C" fn();
type InputState = unsafe extern "C" fn(c_uint, c_uint, c_uint, c_uint) -> i16;
type Environment = unsafe extern "C" fn(c_uint, *mut c_void) -> bool;

unsafe extern "C" fn video_refresh(data: *const c_void, ancho: c_uint, alto: c_uint, pitch: usize) {
    hw::tomar_contexto();
    // NULL = frame duplicado; (void*)-1 = framebuffer de hardware, que
    // este frontend no tiene: no hay pixeles que copiar.
    if ancho == 0 || alto == 0 {
        return;
    }
    if data as usize == usize::MAX {
        // RETRO_HW_FRAME_BUFFER_VALID: el nucleo dibujo en el FBO.
        hw::leer_frame(ancho as usize, alto as usize);
        return;
    }
    if data.is_null() || pitch == 0 {
        return;
    }
    // Como RetroArch: el formato declarado manda y el pitch es solo el
    // stride en bytes entre filas. Deducir del pitch rompe nucleos
    // RGB565/0RGB1555 con framebuffer mas ancho que lo visible
    // (pitch >= ancho*4) leyendolos como XRGB8888: patron repetido.
    // Solo si el nucleo no declaro formato se deduce del pitch.
    let formato = match *FORMATO_PIXEL.lock().unwrap() {
        Some(f) => f,
        None if pitch >= ancho as usize * 4 => 1,
        None => 0,
    };
    *ULTIMO_VIDEO.lock().unwrap() = (ancho as usize, alto as usize, pitch, formato);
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
                    let r5 = (p >> 11) & 0x1f;
                    let g6 = (p >> 5) & 0x3f;
                    let b5 = p & 0x1f;
                    let r = (r5 << 3) | (r5 >> 2);
                    let g = (g6 << 2) | (g6 >> 4);
                    let b = (b5 << 3) | (b5 >> 2);
                    (r << 16) | (g << 8) | b
                }
                _ => {
                    let p = *(fila.add(x * 2) as *const u16) as u32;
                    let r5 = (p >> 10) & 0x1f;
                    let g5 = (p >> 5) & 0x1f;
                    let b5 = p & 0x1f;
                    let r = (r5 << 3) | (r5 >> 2);
                    let g = (g5 << 3) | (g5 >> 2);
                    let b = (b5 << 3) | (b5 >> 2);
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
unsafe extern "C" fn input_poll() {
    hw::tomar_contexto();
}
unsafe extern "C" fn input_state(puerto: c_uint, dispositivo: c_uint, indice: c_uint, id: c_uint) -> i16 {
    if puerto >= 4 {
        return 0;
    }
    let puerto = puerto as usize;
    // El tipo de dispositivo va en el byte bajo; arriba van subclases.
    match dispositivo & 0xff {
        1 => {
            // RETRO_DEVICE_JOYPAD
            let botones = BOTONES.lock().unwrap();
            if id == 256 {
                // RETRO_DEVICE_ID_JOYPAD_MASK: bit N = boton N
                let mut mascara: i16 = 0;
                for (i, presionado) in botones[puerto].iter().enumerate() {
                    if *presionado { mascara |= 1 << i; }
                }
                return mascara;
            }
            if (id as usize) < 16 && botones[puerto][id as usize] { 1 } else { 0 }
        }
        5 => {
            // RETRO_DEVICE_ANALOG: indice 0/1 = stick izquierdo/derecho
            // (id 0 = X, 1 = Y), indice 2 = botones como joypad. Los
            // nucleos con analogico (N64, PS1, PSP, GameCube...) lo
            // consultan asi aunque el puerto se declare joypad.
            match indice {
                0 | 1 if id < 2 => EJES.lock().unwrap()[puerto][indice as usize][id as usize],
                2 if (id as usize) < 16 => {
                    if BOTONES.lock().unwrap()[puerto][id as usize] { 1 } else { 0 }
                }
                _ => 0,
            }
        }
        _ => 0,
    }
}

// Log del nucleo: se muestra solo con MI_EMULADOR_LOG=1. Rust no deja
// definir funciones variadicas; se transmuta una normal de dos
// argumentos y el formato se imprime tal cual.
unsafe extern "C" fn log_nucleo(
    _nivel: c_uint,
    formato: *const c_char,
    a1: usize,
    a2: usize,
    a3: usize,
    a4: usize,
    a5: usize,
    a6: usize,
) {
    if !log_activo() || formato.is_null() {
        return;
    }
    let texto = std::ffi::CStr::from_ptr(formato).to_string_lossy();
    let args = [a1, a2, a3, a4, a5, a6];
    let mut salida = String::new();
    let mut chars = texto.chars().peekable();
    let mut i = 0;
    while let Some(c) = chars.next() {
        if c != '%' {
            salida.push(c);
            continue;
        }
        // Saltar banderas/ancho/precision hasta la letra de conversion.
        let mut conv = None;
        for c2 in chars.by_ref() {
            if c2.is_ascii_alphabetic() || c2 == '%' {
                conv = Some(c2);
                break;
            }
        }
        let Some(conv) = conv else { break };
        if conv == '%' {
            salida.push('%');
            continue;
        }
        let arg = args.get(i).copied().unwrap_or(0);
        i += 1;
        match conv {
            's' => {
                if arg == 0 {
                    salida.push_str("(null)");
                } else {
                    salida.push_str(&leer_cstr(arg as *const c_char));
                }
            }
            'd' | 'i' => salida.push_str(&(arg as i64).to_string()),
            'u' => salida.push_str(&arg.to_string()),
            'x' | 'X' | 'p' => salida.push_str(&format!("{arg:x}")),
            'c' => salida.push((arg as u8) as char),
            _ => salida.push_str(&arg.to_string()),
        }
    }
    eprintln!("[nucleo] {}", salida.trim_end());
}

unsafe fn leer_cstr(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

fn registrar_opcion(clave: String, descripcion: String, defecto: String, permitidos: Vec<String>) {
    if clave.is_empty() || permitidos.is_empty() {
        return;
    }
    if log_activo() {
        eprintln!("[opcion] {clave} = {defecto} ({})", permitidos.join("|"));
    }
    let mut opciones = OPCIONES.lock().unwrap();
    let mapa = opciones.get_or_insert_with(HashMap::new);
    // SET_VARIABLES y SET_CORE_OPTIONS pueden declarar lo mismo: la
    // descripcion buena (no vacia) gana.
    match mapa.get_mut(&clave) {
        Some(def) => {
            if def.descripcion.is_empty() && !descripcion.is_empty() {
                def.descripcion = descripcion;
            }
            if def.permitidos.len() <= 1 && permitidos.len() > 1 {
                def.defecto = defecto;
                def.permitidos = permitidos;
            }
        }
        None => {
            mapa.insert(clave, DefOpcion { descripcion, defecto, permitidos });
        }
    }
}

// Este frontend no crea contexto de hardware (OpenGL/Vulkan): a los
// nucleos que pueden renderizar por software se les pide ese modo.
fn ajuste_software(clave: &str, permitidos: &[String]) -> Option<String> {
    let nucleo = NOMBRE_NUCLEO.lock().unwrap().to_lowercase();
    // Gambatte: su correccion de color "accurate" (default) imita el LCD
    // real de Game Boy Color; en un monitor moderno se ve lavada/pastel
    // y Julian la vio rara en Pokemon Crystal. Sin correccion quedan los
    // colores crudos y vivos de las capturas de referencia.
    if nucleo.contains("gambatte") && clave == "gambatte_gbc_color_correction" {
        return permitidos.iter().find(|v| v.eq_ignore_ascii_case("disabled")).cloned();
    }
    let es_de_hardware = ["mupen64plus", "dolphin", "citra", "flycast", "play_libretro"]
        .iter()
        .any(|n| nucleo.contains(n));
    if !es_de_hardware {
        return None;
    }
    let candidatos: &[&str] = match clave {
        "mupen64plus-rdp-plugin" => &["angrylion"],
        "citra_use_hw_renderer" | "citra_use_hw_shader" => &["disabled"],
        // Sin BIOS de Dreamcast: Flycast puede emularla por HLE.
        "reicast_hle_bios" => &["enabled"],
        _ if clave.contains("renderer")
            || clave.contains("gfx_backend")
            || clave.contains("gs_handler")
            || clave.contains("video_driver") =>
        {
            &["software", "Software", "SOFTWARE"]
        }
        _ => return None,
    };
    for candidato in candidatos {
        if let Some(v) = permitidos.iter().find(|v| v.eq_ignore_ascii_case(candidato)) {
            return Some(v.clone());
        }
    }
    None
}

#[repr(C)]
struct RetroVariable {
    key: *const c_char,
    value: *const c_char,
}

#[repr(C)]
struct RetroCoreOptionValue {
    value: *const c_char,
    label: *const c_char,
}

#[repr(C)]
struct RetroCoreOptionDefinition {
    key: *const c_char,
    desc: *const c_char,
    info: *const c_char,
    values: [RetroCoreOptionValue; 128],
    default_value: *const c_char,
}

#[repr(C)]
struct RetroCoreOptionsIntl {
    us: *const RetroCoreOptionDefinition,
    local: *const RetroCoreOptionDefinition,
}

#[repr(C)]
struct RetroCoreOptionV2Definition {
    key: *const c_char,
    desc: *const c_char,
    desc_categorized: *const c_char,
    info: *const c_char,
    info_categorized: *const c_char,
    category_key: *const c_char,
    values: [RetroCoreOptionValue; 128],
    default_value: *const c_char,
}

#[repr(C)]
struct RetroCoreOptionsV2 {
    categories: *const c_void,
    definitions: *const RetroCoreOptionV2Definition,
}

#[repr(C)]
struct RetroCoreOptionsV2Intl {
    us: *const RetroCoreOptionsV2,
    local: *const RetroCoreOptionsV2,
}

unsafe fn valores_de(valores: &[RetroCoreOptionValue; 128]) -> Vec<String> {
    let mut lista = Vec::new();
    for v in valores {
        if v.value.is_null() {
            break;
        }
        lista.push(leer_cstr(v.value));
    }
    lista
}

unsafe fn registrar_definiciones(mut def: *const RetroCoreOptionDefinition) {
    while !def.is_null() && !(*def).key.is_null() {
        let permitidos = valores_de(&(*def).values);
        let defecto = if (*def).default_value.is_null() {
            permitidos.first().cloned().unwrap_or_default()
        } else {
            leer_cstr((*def).default_value)
        };
        registrar_opcion(leer_cstr((*def).key), leer_cstr((*def).desc), defecto, permitidos);
        def = def.add(1);
    }
}

unsafe fn registrar_definiciones_v2(mut def: *const RetroCoreOptionV2Definition) {
    while !def.is_null() && !(*def).key.is_null() {
        let permitidos = valores_de(&(*def).values);
        let defecto = if (*def).default_value.is_null() {
            permitidos.first().cloned().unwrap_or_default()
        } else {
            leer_cstr((*def).default_value)
        };
        registrar_opcion(leer_cstr((*def).key), leer_cstr((*def).desc), defecto, permitidos);
        def = def.add(1);
    }
}

// Info del juego actual para GET_GAME_INFO_EXT: las cadenas y los bytes
// viven en Juego, aqui solo se guardan copias para responder.
struct InfoJuego {
    ruta: CString,
    carpeta: CString,
    nombre: CString,
    extension: CString,
    datos: usize,
    tamano: usize,
}
static JUEGO_ACTUAL: Mutex<Option<InfoJuego>> = Mutex::new(None);

#[repr(C)]
struct RetroGameInfoExt {
    full_path: *const c_char,
    archive_path: *const c_char,
    archive_file: *const c_char,
    dir: *const c_char,
    name: *const c_char,
    ext: *const c_char,
    meta: *const c_char,
    data: *const c_void,
    size: usize,
    file_in_archive: bool,
    persistent_data: bool,
}

// GET_GAME_INFO_EXT recibe un puntero a puntero: el frontend deja aqui
// la estructura y le pasa su direccion al nucleo.
struct ExtGuardada(RetroGameInfoExt);
unsafe impl Send for ExtGuardada {}
static EXT_ACTUAL: Mutex<Option<Box<ExtGuardada>>> = Mutex::new(None);

const EXP: c_uint = 0x10000; // RETRO_ENVIRONMENT_EXPERIMENTAL

unsafe extern "C" fn environment(cmd: c_uint, data: *mut c_void) -> bool {
    match cmd {
        1 => true, // SET_ROTATION: se acepta y se ignora
        2 => {     // GET_OVERSCAN
            if !data.is_null() {
                *(data as *mut bool) = false;
            }
            true
        }
        3 => { // GET_CAN_DUPE
            if !data.is_null() {
                *(data as *mut bool) = true;
            }
            true
        }
        6 => { // SET_MESSAGE
            if log_activo() && !data.is_null() {
                eprintln!("[mensaje] {}", leer_cstr(*(data as *const *const c_char)));
            }
            true
        }
        7 => true, // SHUTDOWN
        8 => true, // SET_PERFORMANCE_LEVEL
        9 => {     // GET_SYSTEM_DIRECTORY: carpeta base (ahi va la BIOS)
            if !data.is_null() {
                *(data as *mut *const c_char) = dir_sistema();
            }
            true
        }
        10 => { // SET_PIXEL_FORMAT: solo los 3 formatos libretro
            if data.is_null() {
                return false;
            }
            let formato = *(data as *const u32);
            if formato > 2 {
                return false;
            }
            *FORMATO_PIXEL.lock().unwrap() = Some(formato);
            println!("Formato de pixel declarado por el nucleo: {formato}");
            true
        }
        // SET_* que se aceptan y se ignoran: descripciones de controles,
        // teclado, control de disco, subsistemas, info de controles.
        11 | 12 | 13 | 18 | 34 | 35 | 37 | 44 | 58 | 62 | 63 | 64 | 69 => true,
        14 => hw::set_hw_render(data), // SET_HW_RENDER (EGL sin ventana)
        15 => {      // GET_VARIABLE
            if data.is_null() {
                return false;
            }
            let variable = &mut *(data as *mut RetroVariable);
            let clave = leer_cstr(variable.key);
            let opciones = OPCIONES.lock().unwrap();
            match opciones.as_ref().and_then(|o| o.get(&clave)) {
                Some(def) => {
                    let valor = valor_efectivo(&clave, def);
                    drop(opciones);
                    let mut valores = VALORES.lock().unwrap();
                    let mapa = valores.get_or_insert_with(HashMap::new);
                    let c = mapa
                        .entry(clave)
                        .or_insert_with(|| CString::new(valor.clone()).unwrap_or_default());
                    if c.to_string_lossy() != valor {
                        *c = CString::new(valor).unwrap_or_default();
                    }
                    variable.value = c.as_ptr();
                    true
                }
                None => {
                    variable.value = std::ptr::null();
                    false
                }
            }
        }
        16 => { // SET_VARIABLES: "descripcion; defecto|opcion|opcion"
            if !data.is_null() {
                let mut variable = data as *const RetroVariable;
                while !(*variable).key.is_null() {
                    let texto = leer_cstr((*variable).value);
                    let descripcion = texto.split_once(';').map(|(d, _)| d.trim().to_string())
                        .unwrap_or_default();
                    let lista = texto.split_once(';').map(|(_, l)| l.trim()).unwrap_or("");
                    let permitidos: Vec<String> =
                        lista.split('|').map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect();
                    let defecto = permitidos.first().cloned().unwrap_or_default();
                    registrar_opcion(leer_cstr((*variable).key), descripcion, defecto, permitidos);
                    variable = variable.add(1);
                }
            }
            true
        }
        17 => { // GET_VARIABLE_UPDATE: true una vez tras el menu O
            if !data.is_null() {
                *(data as *mut bool) = OPCIONES_CAMBIARON
                    .swap(false, std::sync::atomic::Ordering::SeqCst);
            }
            true
        }
        19 => { // GET_LIBRETRO_PATH
            if data.is_null() {
                return false;
            }
            let ruta = RUTA_NUCLEO.lock().unwrap();
            match ruta.as_ref() {
                Some(c) => {
                    *(data as *mut *const c_char) = c.as_ptr();
                    true
                }
                None => false,
            }
        }
        21 | 22 | 23 | 28 => false, // frame time / audio cb / rumble / perf
        24 => {                     // GET_INPUT_DEVICE_CAPABILITIES: joypad + analogico
            if !data.is_null() {
                *(data as *mut u64) = (1 << 1) | (1 << 5);
            }
            true
        }
        27 => { // GET_LOG_INTERFACE
            if !data.is_null() {
                let f: unsafe extern "C" fn(c_uint, *const c_char, ...) =
                    std::mem::transmute(
                        log_nucleo
                            as unsafe extern "C" fn(
                                c_uint,
                                *const c_char,
                                usize,
                                usize,
                                usize,
                                usize,
                                usize,
                                usize,
                            ),
                    );
                *(data as *mut unsafe extern "C" fn(c_uint, *const c_char, ...)) = f;
            }
            true
        }
        30 | 79 | 80 => { // GET_CORE_ASSETS / PLAYLIST / FILE_BROWSER dir
            if !data.is_null() {
                *(data as *mut *const c_char) = dir_sistema();
            }
            true
        }
        31 => { // GET_SAVE_DIRECTORY: carpeta de datos escribible
            if !data.is_null() {
                *(data as *mut *const c_char) = dir_guardado();
            }
            true
        }
        32 => { // SET_SYSTEM_AV_INFO: el nucleo avisa nueva frecuencia
            if !data.is_null() {
                let av = &*(data as *const RetroSystemAvInfo);
                if let Some(frecuencia) = frecuencia_valida(av.timing.sample_rate) {
                    sonido::cambiar_frecuencia_nucleo(frecuencia);
                }
                if let Some(fps) = fps_valido(av.timing.fps) {
                    *FPS_NUCLEO.lock().unwrap() = fps;
                }
            }
            true
        }
        x if x == 36 | EXP => { // SET_MEMORY_MAPS: guardar para logros
            if !data.is_null() {
                #[repr(C)]
                struct MapaMemoria {
                    descriptors: *const DescriptorMemoria,
                    num_descriptors: c_uint,
                }
                let mapa = &*(data as *const MapaMemoria);
                if !mapa.descriptors.is_null() && mapa.num_descriptors > 0 {
                    let lista = std::slice::from_raw_parts(
                        mapa.descriptors, mapa.num_descriptors as usize).to_vec();
                    println!("Mapa de memoria del nucleo: {} regiones", lista.len());
                    *MAPA_MEMORIA.lock().unwrap() = lista;
                }
            }
            true
        }
        38 => {                     // GET_USERNAME
            if !data.is_null() {
                *(data as *mut *const c_char) = b"jugador\0".as_ptr() as *const c_char;
            }
            true
        }
        39 => { // GET_LANGUAGE: 3 = espanol
            if !data.is_null() {
                *(data as *mut c_uint) = 3;
            }
            true
        }
        x if x == 42 | EXP => true, // SET_SUPPORT_ACHIEVEMENTS
        x if x == 47 | EXP => {     // GET_AUDIO_VIDEO_ENABLE: video + audio
            if !data.is_null() {
                *(data as *mut c_uint) = 3;
            }
            true
        }
        x if x == 49 | EXP => { // GET_FASTFORWARDING
            if !data.is_null() {
                *(data as *mut bool) = false;
            }
            true
        }
        x if x == 50 | EXP => { // GET_TARGET_REFRESH_RATE
            if !data.is_null() {
                *(data as *mut f32) = 60.0;
            }
            true
        }
        x if x == 51 | EXP => { // GET_INPUT_BITMASKS: si, id 256
            if !data.is_null() {
                *(data as *mut bool) = true;
            }
            true
        }
        52 => { // GET_CORE_OPTIONS_VERSION: soportamos hasta v2
            if !data.is_null() {
                *(data as *mut c_uint) = 2;
            }
            true
        }
        53 => { // SET_CORE_OPTIONS
            registrar_definiciones(data as *const RetroCoreOptionDefinition);
            true
        }
        54 => { // SET_CORE_OPTIONS_INTL
            if !data.is_null() {
                registrar_definiciones((*(data as *const RetroCoreOptionsIntl)).us);
            }
            true
        }
        55 => true, // SET_CORE_OPTIONS_DISPLAY
        56 => {     // GET_PREFERRED_HW_RENDER: ninguno
            if !data.is_null() {
                *(data as *mut c_uint) = 0;
            }
            true
        }
        57 => { // GET_DISK_CONTROL_INTERFACE_VERSION
            if !data.is_null() {
                *(data as *mut c_uint) = 1;
            }
            true
        }
        59 => { // GET_MESSAGE_INTERFACE_VERSION
            if !data.is_null() {
                *(data as *mut c_uint) = 1;
            }
            true
        }
        60 => { // SET_MESSAGE_EXT
            if log_activo() && !data.is_null() {
                eprintln!("[mensaje] {}", leer_cstr(*(data as *const *const c_char)));
            }
            true
        }
        61 => { // GET_INPUT_MAX_USERS
            if !data.is_null() {
                *(data as *mut c_uint) = 4;
            }
            true
        }
        65 => { // SET_CONTENT_INFO_OVERRIDE
            if !data.is_null() {
                #[repr(C)]
                struct Override {
                    extensions: *const c_char,
                    need_fullpath: bool,
                    persistent_data: bool,
                }
                let mut mapa = HashMap::new();
                let mut ov = data as *const Override;
                while !(*ov).extensions.is_null() {
                    for ext in leer_cstr((*ov).extensions).split('|') {
                        mapa.insert(ext.trim().to_lowercase(), (*ov).need_fullpath);
                    }
                    ov = ov.add(1);
                }
                if log_activo() {
                    eprintln!("[override] {mapa:?}");
                }
                *OVERRIDES.lock().unwrap() = Some(mapa);
            }
            true
        }
        66 => {      // GET_GAME_INFO_EXT
            if data.is_null() {
                return false;
            }
            let actual = JUEGO_ACTUAL.lock().unwrap();
            match actual.as_ref() {
                Some(info) => {
                    let ext = Box::new(ExtGuardada(RetroGameInfoExt {
                        full_path: info.ruta.as_ptr(),
                        archive_path: std::ptr::null(),
                        archive_file: std::ptr::null(),
                        dir: info.carpeta.as_ptr(),
                        name: info.nombre.as_ptr(),
                        ext: info.extension.as_ptr(),
                        meta: std::ptr::null(),
                        data: info.datos as *const c_void,
                        size: info.tamano,
                        file_in_archive: false,
                        persistent_data: false,
                    }));
                    let direccion = &ext.0 as *const RetroGameInfoExt;
                    *EXT_ACTUAL.lock().unwrap() = Some(ext);
                    *(data as *mut *const RetroGameInfoExt) = direccion;
                    true
                }
                None => false,
            }
        }
        67 => { // SET_CORE_OPTIONS_V2
            if !data.is_null() {
                registrar_definiciones_v2((*(data as *const RetroCoreOptionsV2)).definitions);
            }
            true
        }
        68 => { // SET_CORE_OPTIONS_V2_INTL
            if !data.is_null() {
                let us = (*(data as *const RetroCoreOptionsV2Intl)).us;
                if !us.is_null() {
                    registrar_definiciones_v2((*us).definitions);
                }
            }
            true
        }
        70 => { // SET_VARIABLE
            if !data.is_null() {
                let variable = &*(data as *const RetroVariable);
                let clave = leer_cstr(variable.key);
                let valor = leer_cstr(variable.value);
                if !clave.is_empty() {
                    // El nucleo fija un valor: cuenta como eleccion,
                    // sin borrar la definicion (descripcion/valores).
                    ELEGIDAS.lock().unwrap()
                        .get_or_insert_with(HashMap::new)
                        .insert(clave, valor);
                }
            }
            true
        }
        x if x == 71 | EXP => { // GET_THROTTLE_STATE: sin limite
            if !data.is_null() {
                *(data as *mut u64) = 0;
            }
            true
        }
        74 => { // GET_JIT_CAPABLE
            if !data.is_null() {
                *(data as *mut bool) = true;
            }
            true
        }
        x if x == 81 | EXP => { // GET_TARGET_SAMPLE_RATE
            if !data.is_null() {
                *(data as *mut c_uint) = 44100;
            }
            true
        }
        _ => false,
    }
}

// Las rutas que se le prestan al nucleo deben vivir todo el proceso.
static DIR_SISTEMA: OnceLock<CString> = OnceLock::new();
static DIR_GUARDADO: OnceLock<CString> = OnceLock::new();

fn dir_sistema() -> *const c_char {
    // Carpeta system/ junto a la app: ahi pone el usuario sus archivos
    // de consola (BIOS/firmware/keys). No se incluye ninguno.
    DIR_SISTEMA
        .get_or_init(|| {
            let dir = crate::rutas::en_base("system");
            let _ = std::fs::create_dir_all(&dir);
            CString::new(dir.to_string_lossy().as_bytes()).unwrap_or_default()
        })
        .as_ptr()
}

fn dir_guardado() -> *const c_char {
    DIR_GUARDADO
        .get_or_init(|| {
            let dir = crate::rutas::en_datos("guardados");
            let _ = std::fs::create_dir_all(&dir);
            CString::new(dir.to_string_lossy().as_bytes()).unwrap_or_default()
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

fn frecuencia_valida(sample_rate: f64) -> Option<u32> {
    if sample_rate.is_finite() && (1000.0..=192000.0).contains(&sample_rate) {
        Some(sample_rate.round() as u32)
    } else {
        None
    }
}


// --- Render de hardware (OpenGL / OpenGL ES via EGL, sin ventana) ---
// Dolphin, Citra, Flycast y Play! no cargan sin contexto grafico.
// Se crea un contexto EGL surfaceless con un framebuffer propio; el
// nucleo dibuja ahi y el frontend lee los pixeles a FRAME, igual que
// con los nucleos por software. Solo Unix por ahora; en Windows el
// comando se rechaza y esos nucleos quedan como estaban.
#[cfg(all(unix, not(target_os = "android")))]
mod hw {
    use super::*;
    use std::ffi::c_void;

    #[repr(C)]
    pub struct RetroHwRenderCallback {
        pub context_type: c_uint,
        pub context_reset: Option<unsafe extern "C" fn()>,
        pub get_current_framebuffer: Option<unsafe extern "C" fn() -> usize>,
        pub get_proc_address:
            Option<unsafe extern "C" fn(*const c_char) -> Option<unsafe extern "C" fn()>>,
        pub depth: bool,
        pub stencil: bool,
        pub bottom_left_origin: bool,
        pub version_major: c_uint,
        pub version_minor: c_uint,
        pub cache_context: bool,
        pub context_destroy: Option<unsafe extern "C" fn()>,
        pub debug_context: bool,
    }

    pub struct Estado {
        display: usize,
        context: usize,
        surface: usize,
        fbo: u32,
        textura: u32,
        profundidad: u32,
        ancho: u32,
        alto: u32,
        bottom_left_origin: bool,
        context_reset: Option<unsafe extern "C" fn()>,
        context_destroy: Option<unsafe extern "C" fn()>,
        reset_llamado: bool,
        glx: bool,
    }
    unsafe impl Send for Estado {}
    pub static HW: Mutex<Option<Estado>> = Mutex::new(None);

    #[link(name = "EGL")]
    extern "C" {
        fn eglGetPlatformDisplay(platform: u32, native: *mut c_void, attribs: *const isize) -> *mut c_void;
        fn eglGetDisplay(native: *mut c_void) -> *mut c_void;
        fn eglInitialize(dpy: *mut c_void, major: *mut i32, minor: *mut i32) -> u32;
        fn eglBindAPI(api: u32) -> u32;
        fn eglChooseConfig(dpy: *mut c_void, attribs: *const i32, configs: *mut *mut c_void, size: i32, num: *mut i32) -> u32;
        fn eglCreateContext(dpy: *mut c_void, config: *mut c_void, share: *mut c_void, attribs: *const i32) -> *mut c_void;
        fn eglCreatePbufferSurface(dpy: *mut c_void, config: *mut c_void, attribs: *const i32) -> *mut c_void;
        fn eglMakeCurrent(dpy: *mut c_void, draw: *mut c_void, read: *mut c_void, ctx: *mut c_void) -> u32;
        fn eglGetProcAddress(name: *const c_char) -> *mut c_void;
        fn eglDestroyContext(dpy: *mut c_void, ctx: *mut c_void) -> u32;
        fn eglDestroySurface(dpy: *mut c_void, surface: *mut c_void) -> u32;
        fn eglTerminate(dpy: *mut c_void) -> u32;
        fn eglGetError() -> i32;
        fn eglGetCurrentContext() -> *mut c_void;
    }
    #[link(name = "GL")]
    extern "C" {
        fn glGenFramebuffers(n: i32, fbos: *mut u32);
        fn glBindFramebuffer(target: u32, fbo: u32);
        fn glFramebufferTexture2D(target: u32, attachment: u32, textarget: u32, texture: u32, level: i32);
        fn glGenTextures(n: i32, textures: *mut u32);
        fn glBindTexture(target: u32, texture: u32);
        fn glTexImage2D(target: u32, level: i32, internal: i32, w: i32, h: i32, border: i32, format: u32, tipo: u32, data: *const c_void);
        fn glTexParameteri(target: u32, pname: u32, param: i32);
        fn glGenRenderbuffers(n: i32, rbs: *mut u32);
        fn glBindRenderbuffer(target: u32, rb: u32);
        fn glRenderbufferStorage(target: u32, internal: u32, w: i32, h: i32);
        fn glFramebufferRenderbuffer(target: u32, attachment: u32, rbtarget: u32, rb: u32);
        fn glCheckFramebufferStatus(target: u32) -> u32;
        fn glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, tipo: u32, data: *mut c_void);
        fn glFinish();
    }

    #[link(name = "X11")]
    extern "C" {
        fn XOpenDisplay(nombre: *const c_char) -> *mut c_void;
        fn XCloseDisplay(dpy: *mut c_void) -> i32;
        fn XDefaultScreen(dpy: *mut c_void) -> i32;
    }
    extern "C" {
        fn glXChooseFBConfig(dpy: *mut c_void, screen: i32, attribs: *const i32, nelements: *mut i32) -> *mut *mut c_void;
        fn glXCreatePbuffer(dpy: *mut c_void, config: *mut c_void, attribs: *const i32) -> usize;
        fn glXMakeCurrent(dpy: *mut c_void, drawable: usize, ctx: *mut c_void) -> i32;
        fn glXDestroyContext(dpy: *mut c_void, ctx: *mut c_void);
        fn glXDestroyPbuffer(dpy: *mut c_void, pbuffer: usize);
        fn glXGetProcAddress(nombre: *const u8) -> *mut c_void;
        fn glXGetCurrentContext() -> *mut c_void;
    }

    const EGL_PLATFORM_SURFACELESS: u32 = 0x31DD;
    const EGL_OPENGL_API: u32 = 0x30A2;
    const EGL_OPENGL_ES_API: u32 = 0x30A0;

    unsafe fn crear_fbo(ancho: u32, alto: u32) -> (u32, u32, u32) {
        let (mut fbo, mut textura, mut profundidad) = (0u32, 0u32, 0u32);
        glGenFramebuffers(1, &mut fbo);
        glBindFramebuffer(0x8D40, fbo); // FRAMEBUFFER
        glGenTextures(1, &mut textura);
        glBindTexture(0x0DE1, textura); // TEXTURE_2D
        glTexParameteri(0x0DE1, 0x2801, 0x2600); // MIN_FILTER NEAREST
        glTexParameteri(0x0DE1, 0x2800, 0x2600); // MAG_FILTER NEAREST
        glTexImage2D(0x0DE1, 0, 0x8058, ancho as i32, alto as i32, 0, 0x1908, 0x1401, std::ptr::null());
        glFramebufferTexture2D(0x8D40, 0x8CE0, 0x0DE1, textura, 0); // COLOR_ATTACHMENT0
        glGenRenderbuffers(1, &mut profundidad);
        glBindRenderbuffer(0x8D41, profundidad); // RENDERBUFFER
        glRenderbufferStorage(0x8D41, 0x88F0, ancho as i32, alto as i32); // DEPTH24_STENCIL8
        glFramebufferRenderbuffer(0x8D40, 0x8D00, 0x8D41, profundidad); // DEPTH_STENCIL_ATTACHMENT
        (fbo, textura, profundidad)
    }

    unsafe fn crear_glx(cb: &RetroHwRenderCallback) -> bool {
        let nombre = std::env::var("DISPLAY").unwrap_or_else(|_| ":0".to_string());
        let Ok(nombre_c) = std::ffi::CString::new(nombre) else { return false };
        let dpy = XOpenDisplay(nombre_c.as_ptr());
        if dpy.is_null() {
            return false;
        }
        let screen = XDefaultScreen(dpy);
        // GLX_DRAWABLE_TYPE=PBUFFER_BIT, RENDER_TYPE=RGBA, DOUBLEBUFFER,
        // RED/GREEN/BLUE/ALPHA 8, DEPTH 24, STENCIL 8
        let attribs: [i32; 19] = [
            0x8010, 0x0004, 0x8011, 0x0001, 0x0005, 1,
            0x0008, 8, 0x0009, 8, 0x000A, 8, 0x000B, 8,
            0x000C, 24, 0x000D, 8, 0,
        ];
        let mut n: i32 = 0;
        let configs = glXChooseFBConfig(dpy, screen, attribs.as_ptr(), &mut n);
        if configs.is_null() || n == 0 {
            XCloseDisplay(dpy);
            return false;
        }
        let config = *configs;
        let (major, minor) = if cb.version_major > 0 {
            (cb.version_major as i32, cb.version_minor as i32)
        } else {
            (3, 3)
        };
        type CreateAttribs = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, i32, *const i32) -> *mut c_void;
        let crear: Option<CreateAttribs> = {
            let p = glXGetProcAddress(b"glXCreateContextAttribsARB\0".as_ptr());
            if p.is_null() { None } else { Some(std::mem::transmute(p)) }
        };
        let Some(crear) = crear else {
            XCloseDisplay(dpy);
            return false;
        };
        let mut ctx_attribs: Vec<i32> = vec![0x2091, major, 0x2092, minor];
        if cb.context_type == 3 {
            ctx_attribs.extend([0x9126, 0x0001]); // PROFILE_MASK = CORE
        }
        ctx_attribs.push(0);
        let context = crear(dpy, config, std::ptr::null_mut(), 1, ctx_attribs.as_ptr());
        if context.is_null() {
            XCloseDisplay(dpy);
            return false;
        }
        let pbuffer_attribs: [i32; 5] = [0x8041, 64, 0x8040, 64, 0]; // WIDTH/HEIGHT
        let pbuffer = glXCreatePbuffer(dpy, config, pbuffer_attribs.as_ptr());
        if glXMakeCurrent(dpy, pbuffer, context) == 0 {
            glXDestroyContext(dpy, context);
            XCloseDisplay(dpy);
            return false;
        }
        let (ancho, alto) = (1920u32, 1080u32);
        let (fbo, textura, profundidad) = crear_fbo(ancho, alto);
        if log_activo() {
            eprintln!("[hw] contexto GLX OpenGL {major}.{minor} creado, fbo {fbo}");
        }
        *HW.lock().unwrap() = Some(Estado {
            display: dpy as usize,
            context: context as usize,
            surface: pbuffer,
            fbo,
            textura,
            profundidad,
            ancho,
            alto,
            bottom_left_origin: cb.bottom_left_origin,
            context_reset: cb.context_reset,
            context_destroy: cb.context_destroy,
            reset_llamado: false,
            glx: true,
        });
        true
    }

    pub unsafe fn set_hw_render(data: *mut c_void) -> bool {
        if data.is_null() {
            return false;
        }
        let cb = &mut *(data as *mut RetroHwRenderCallback);
        if log_activo() {
            eprintln!("[hw] SET_HW_RENDER tipo {} version {}.{}", cb.context_type, cb.version_major, cb.version_minor);
        }
        // 1 OpenGL, 2 GLES2, 3 OpenGL Core, 4 GLES3, 5 GLES version
        let es_gles = matches!(cb.context_type, 2 | 4 | 5);
        if !matches!(cb.context_type, 1 | 2 | 3 | 4 | 5) {
            return false;
        }
        {
            let mut hw = HW.lock().unwrap();
            if let Some(e) = hw.as_mut() {
                e.context_reset = cb.context_reset;
                e.context_destroy = cb.context_destroy;
                e.bottom_left_origin = cb.bottom_left_origin;
                e.reset_llamado = false;
                cb.get_current_framebuffer = Some(get_current_framebuffer);
                cb.get_proc_address = Some(get_proc_address);
                return true;
            }
        }
        // Play! busca el display con glXGetCurrentDisplay: con EGL no
        // lo encuentra y truena. Para OpenGL de escritorio se prefiere
        // GLX si hay servidor X (Xwayland en la sesion de Julian).
        if !es_gles && crear_glx(cb) {
            cb.get_current_framebuffer = Some(get_current_framebuffer);
            cb.get_proc_address = Some(get_proc_address);
            return true;
        }
        let mut display = eglGetPlatformDisplay(EGL_PLATFORM_SURFACELESS, std::ptr::null_mut(), std::ptr::null());
        if display.is_null() {
            display = eglGetDisplay(std::ptr::null_mut());
        }
        if display.is_null() || eglInitialize(display, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
            if log_activo() {
                eprintln!("[hw] eglInitialize fallo: {:#x}", eglGetError());
            }
            return false;
        }
        eglBindAPI(if es_gles { EGL_OPENGL_ES_API } else { EGL_OPENGL_API });
        let renderable: i32 = if es_gles { 0x0040 } else { 0x0008 }; // ES3 / OpenGL
        let config_attribs: [i32; 19] = [
            0x3033, 0x0001, // SURFACE_TYPE = PBUFFER_BIT
            0x3040, renderable,
            0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, // RGBA8
            0x3025, 24, // DEPTH_SIZE
            0x3026, 8,  // STENCIL_SIZE
            0x3038,     // NONE
            0, 0,
        ];
        let mut config: *mut c_void = std::ptr::null_mut();
        let mut num: i32 = 0;
        if eglChooseConfig(display, config_attribs.as_ptr(), &mut config, 1, &mut num) == 0 || num == 0 {
            if log_activo() {
                eprintln!("[hw] eglChooseConfig fallo: {:#x}", eglGetError());
            }
            return false;
        }
        let (major, minor) = if cb.version_major > 0 {
            (cb.version_major as i32, cb.version_minor as i32)
        } else if es_gles {
            (3, 0)
        } else {
            (3, 3)
        };
        let mut ctx_attribs: Vec<i32> = vec![0x3098, major, 0x30FB, minor];
        if cb.context_type == 3 {
            ctx_attribs.extend([0x30FD, 0x0001]); // PROFILE_MASK = CORE
        }
        ctx_attribs.push(0x3038);
        let context = eglCreateContext(display, config, std::ptr::null_mut(), ctx_attribs.as_ptr());
        if context.is_null() {
            if log_activo() {
                eprintln!("[hw] eglCreateContext fallo: {:#x}", eglGetError());
            }
            return false;
        }
        let surface_attribs: [i32; 5] = [0x3057, 64, 0x3056, 64, 0x3038]; // WIDTH/HEIGHT
        let mut surface = eglCreatePbufferSurface(display, config, surface_attribs.as_ptr());
        if eglMakeCurrent(display, surface, surface, context) == 0 {
            // Probar sin superficie (surfaceless)
            surface = std::ptr::null_mut();
            if eglMakeCurrent(display, surface, surface, context) == 0 {
                if log_activo() {
                    eprintln!("[hw] eglMakeCurrent fallo: {:#x}", eglGetError());
                }
                return false;
            }
        }
        let (ancho, alto) = (1920u32, 1080u32);
        let (fbo, textura, profundidad) = crear_fbo(ancho, alto);
        if log_activo() {
            eprintln!(
                "[hw] contexto {} {}.{} creado, fbo {fbo} estado {:#x}",
                if es_gles { "GLES" } else { "OpenGL" },
                major,
                minor,
                glCheckFramebufferStatus(0x8D40)
            );
        }
        *HW.lock().unwrap() = Some(Estado {
            display: display as usize,
            context: context as usize,
            surface: surface as usize,
            fbo,
            textura,
            profundidad,
            ancho,
            alto,
            bottom_left_origin: cb.bottom_left_origin,
            context_reset: cb.context_reset,
            context_destroy: cb.context_destroy,
            reset_llamado: false,
            glx: false,
        });
        cb.get_current_framebuffer = Some(get_current_framebuffer);
        cb.get_proc_address = Some(get_proc_address);
        true
    }

    unsafe extern "C" fn get_current_framebuffer() -> usize {
        HW.lock().unwrap().as_ref().map(|e| e.fbo as usize).unwrap_or(0)
    }

    unsafe extern "C" fn get_proc_address(nombre: *const c_char) -> Option<unsafe extern "C" fn()> {
        let es_glx = HW.lock().unwrap().as_ref().map(|e| e.glx).unwrap_or(false);
        let p = if es_glx {
            glXGetProcAddress(nombre as *const u8)
        } else {
            eglGetProcAddress(nombre)
        };
        if p.is_null() {
            None
        } else {
            Some(std::mem::transmute(p))
        }
    }

    // Tras cargar el juego: avisar al nucleo que el contexto esta listo.
    pub fn llamar_context_reset() {
        let reset = {
            let mut hw = HW.lock().unwrap();
            match hw.as_mut() {
                Some(e) if !e.reset_llamado => {
                    e.reset_llamado = true;
                    e.context_reset
                }
                _ => None,
            }
        };
        if let Some(reset) = reset {
            unsafe { reset() };
        }
        soltar_contexto();
    }

    // El contexto solo puede estar activo en un hilo. Mupen dibuja en
    // su hilo de emulacion: se suelta tras context_reset y se toma en
    // los callbacks que el nucleo llama desde ese hilo.
    pub fn soltar_contexto() {
        let hw = HW.lock().unwrap();
        if let Some(e) = hw.as_ref() {
            unsafe {
                if e.glx {
                    glXMakeCurrent(e.display as *mut c_void, 0, std::ptr::null_mut());
                } else {
                    eglMakeCurrent(e.display as *mut c_void, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
                }
            }
        }
    }

    pub fn tomar_contexto() {
        let hw = HW.lock().unwrap();
        if let Some(e) = hw.as_ref() {
            unsafe {
                if e.glx {
                    if glXGetCurrentContext() as usize != e.context {
                        glXMakeCurrent(e.display as *mut c_void, e.surface, e.context as *mut c_void);
                    }
                } else if eglGetCurrentContext() as usize != e.context {
                    eglMakeCurrent(e.display as *mut c_void, e.surface as *mut c_void, e.surface as *mut c_void, e.context as *mut c_void);
                }
            }
        }
    }

    // El nucleo dibujo en nuestro FBO: leer los pixeles a FRAME.
    pub fn leer_frame(ancho: usize, alto: usize) {
        let mut hw = HW.lock().unwrap();
        let Some(e) = hw.as_mut() else { return };
        unsafe {
            if (ancho as u32) > e.ancho || (alto as u32) > e.alto {
                // Agrandar para los siguientes frames.
                e.ancho = e.ancho.max(ancho as u32);
                e.alto = e.alto.max(alto as u32);
                let (fbo, textura, profundidad) = crear_fbo(e.ancho, e.alto);
                e.fbo = fbo;
                e.textura = textura;
                e.profundidad = profundidad;
            }
            let w = (ancho as u32).min(e.ancho) as usize;
            let h = (alto as u32).min(e.alto) as usize;
            glBindFramebuffer(0x8D40, e.fbo);
            glFinish();
            let mut rgba = vec![0u8; w * h * 4];
            glReadPixels(0, 0, w as i32, h as i32, 0x1908, 0x1401, rgba.as_mut_ptr() as *mut c_void);
            let mut pixeles = vec![0u32; ancho * alto];
            for y in 0..h {
                let fila_origen = if e.bottom_left_origin { h - 1 - y } else { y };
                for x in 0..w {
                    let i = (fila_origen * w + x) * 4;
                    pixeles[y * ancho + x] =
                        ((rgba[i] as u32) << 16) | ((rgba[i + 1] as u32) << 8) | rgba[i + 2] as u32;
                }
            }
            *FRAME.lock().unwrap() = Some(Frame { ancho, alto, pixeles });
        }
    }

    // Antes de descargar el nucleo: Citra ya libera su contexto en
    // retro_deinit, y llamarlo despues es doble free.
    pub fn destruir_contexto_nucleo() {
        let destroy = {
            let mut hw = HW.lock().unwrap();
            hw.as_mut().and_then(|e| e.context_destroy.take())
        };
        if let Some(destroy) = destroy {
            unsafe { destroy() };
        }
    }

    pub fn destruir() {
        let estado = HW.lock().unwrap().take();
        if let Some(e) = estado {
            unsafe {
                let display = e.display as *mut c_void;
                if e.glx {
                    glXMakeCurrent(display, 0, std::ptr::null_mut());
                    if e.surface != 0 {
                        glXDestroyPbuffer(display, e.surface);
                    }
                    glXDestroyContext(display, e.context as *mut c_void);
                    XCloseDisplay(display);
                } else {
                    eglMakeCurrent(display, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
                    if e.surface != 0 {
                        eglDestroySurface(display, e.surface as *mut c_void);
                    }
                    eglDestroyContext(display, e.context as *mut c_void);
                    eglTerminate(display);
                }
            }
        }
    }
}

#[cfg(any(not(unix), target_os = "android"))]
#[allow(dead_code)]
mod hw {
    pub unsafe fn set_hw_render(_data: *mut std::ffi::c_void) -> bool {
        false
    }
    pub fn soltar_contexto() {}
    pub fn tomar_contexto() {}
    pub fn llamar_context_reset() {}
    pub fn leer_frame(_ancho: usize, _alto: usize) {}
    pub fn destruir_contexto_nucleo() {}
    pub fn destruir() {}
}

// Librerias de las que depende algun nucleo (libenet, libsfml, etc.)
// viven en cores/lib/ junto a los nucleos, sin instalar nada en el
// sistema: se precargan con RTLD_GLOBAL para que el nucleo las resuelva.
#[cfg(unix)]
fn precargar_dependencias(ruta_nucleo: &std::path::Path) -> Vec<Library> {
    use libloading::os::unix::Library as LibraryUnix;
    const RTLD_NOW: i32 = 2;
    const RTLD_GLOBAL: i32 = 0x100;
    let mut cargadas = Vec::new();
    let Some(carpeta) = ruta_nucleo.parent().map(|p| p.join("lib")) else {
        return cargadas;
    };
    let Ok(entradas) = std::fs::read_dir(&carpeta) else {
        return cargadas;
    };
    let mut rutas: Vec<std::path::PathBuf> = entradas
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().contains(".so"))
                .unwrap_or(false)
        })
        .collect();
    rutas.sort();
    // Dos pasadas: unas librerias dependen de otras (sfml-network de
    // sfml-system) y el orden alfabetico no siempre alcanza.
    for _ in 0..2 {
        let mut pendientes = Vec::new();
        for ruta in rutas {
            match unsafe { LibraryUnix::open(Some(&ruta), RTLD_NOW | RTLD_GLOBAL) } {
                Ok(lib) => cargadas.push(lib.into()),
                Err(_) => pendientes.push(ruta),
            }
        }
        if pendientes.is_empty() {
            break;
        }
        rutas = pendientes;
    }
    cargadas
}

#[cfg(not(unix))]
fn precargar_dependencias(_ruta_nucleo: &std::path::Path) -> Vec<Library> {
    Vec::new()
}

// Tipos de memoria libretro (retro_memory): RAM de guardado del
// cartucho/consola y reloj en tiempo real (Pokemon MBC3 y similares).
const RETRO_MEMORY_SAVE_RAM: c_uint = 0;
const RETRO_MEMORY_RTC: c_uint = 1;
// Tope de cordura: ningun guardado interno real pasa de aqui; si un
// nucleo reporta mas, no es SRAM y no se vuelca a disco.
const SRAM_MAX: usize = 128 * 1024 * 1024;

type GetMemoryData = unsafe extern "C" fn(c_uint) -> *mut c_void;
type GetMemorySize = unsafe extern "C" fn(c_uint) -> usize;

// Carga un archivo (.srm/.rtc) en la memoria del nucleo tras cargar el
// juego. Devuelve los bytes copiados.
fn cargar_archivo_memoria(
    get_data: Option<GetMemoryData>,
    get_size: Option<GetMemorySize>,
    tipo: c_uint,
    ruta: &std::path::Path,
) -> usize {
    let (Some(get_data), Some(get_size)) = (get_data, get_size) else { return 0 };
    unsafe {
        let tamano = get_size(tipo);
        let ptr = get_data(tipo);
        if tamano == 0 || tamano > SRAM_MAX || ptr.is_null() {
            return 0;
        }
        let Ok(datos) = std::fs::read(ruta) else { return 0 };
        let copiar = datos.len().min(tamano);
        std::ptr::copy_nonoverlapping(datos.as_ptr(), ptr as *mut u8, copiar);
        copiar
    }
}

// Escribe la memoria del nucleo a su archivo, de forma atomica
// (temporal + rename). Si esta todo en cero y no habia archivo, no crea
// un .srm vacio; si habia, lo sobrescribe (guardado borrado en el juego).
fn leer_memoria(
    get_data: Option<GetMemoryData>,
    get_size: Option<GetMemorySize>,
    tipo: c_uint,
) -> Option<Vec<u8>> {
    let (Some(get_data), Some(get_size)) = (get_data, get_size) else { return None };
    unsafe {
        let tamano = get_size(tipo);
        let ptr = get_data(tipo);
        if tamano == 0 || tamano > SRAM_MAX || ptr.is_null() {
            return None;
        }
        Some(std::slice::from_raw_parts(ptr as *const u8, tamano).to_vec())
    }
}

// Como el autosave de RetroArch: compara contra el ultimo snapshot y
// solo escribe a disco si la memoria cambio (memcmp), de forma atomica.
fn guardar_archivo_memoria(
    get_data: Option<GetMemoryData>,
    get_size: Option<GetMemorySize>,
    tipo: c_uint,
    ruta: &std::path::Path,
    snapshot: &Mutex<Vec<u8>>,
) -> bool {
    let Some(datos) = leer_memoria(get_data, get_size, tipo) else { return false };
    let mut ultimo = snapshot.lock().unwrap();
    if *ultimo == datos {
        return false;
    }
    if let Some(padre) = ruta.parent() {
        std::fs::create_dir_all(padre).ok();
    }
    if ruta.exists() {
        let respaldo = std::path::PathBuf::from(format!("{}.bak", ruta.display()));
        std::fs::copy(ruta, respaldo).ok();
    }
    let temporal = std::path::PathBuf::from(format!("{}.tmp", ruta.display()));
    if std::fs::write(&temporal, &datos).is_err() {
        return false;
    }
    if std::fs::rename(&temporal, ruta).is_err() {
        return false;
    }
    *ultimo = datos;
    true
}


// Como RetroArch: si el juego viene en .zip y el nucleo no pide
// block_extract, el frontend extrae el archivo interno con extension
// valida y le pasa ese al nucleo. Virtual Jaguar espera .j64, no .zip:
// sin esto ningun Jaguar en zip cargaba. MAME (block_extract) recibe
// el zip tal cual, como debe ser en Arcade.
fn extraer_zip_si_aplica(
    ruta: &std::path::Path,
    extensiones_validas: &str,
    block_extract: bool,
) -> std::path::PathBuf {
    use std::io::Read;
    let es_zip = ruta
        .extension()
        .map(|e| e.to_string_lossy().eq_ignore_ascii_case("zip"))
        .unwrap_or(false);
    if !es_zip || block_extract {
        return ruta.to_path_buf();
    }
    let validas: Vec<String> = extensiones_validas
        .split('|')
        .map(|e| e.trim().to_lowercase())
        .filter(|e| !e.is_empty() && e != "zip")
        .collect();
    let archivo = match std::fs::File::open(ruta) {
        Ok(a) => a,
        Err(_) => return ruta.to_path_buf(),
    };
    let mut zip = match zip::ZipArchive::new(archivo) {
        Ok(z) => z,
        Err(_) => return ruta.to_path_buf(),
    };
    // Elegir el archivo interno mas grande con extension valida
    // (o el mas grande a secas si el nucleo no declara extensiones).
    let mut elegido: Option<(usize, u64, String)> = None;
    for i in 0..zip.len() {
        if let Ok(entrada) = zip.by_index(i) {
            if !entrada.is_file() {
                continue;
            }
            let nombre = entrada.name().to_string();
            let ext = std::path::Path::new(&nombre)
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if !validas.is_empty() && !validas.contains(&ext) {
                continue;
            }
            let tamano = entrada.size();
            if elegido.as_ref().map(|(_, t, _)| tamano > *t).unwrap_or(true) {
                elegido = Some((i, tamano, nombre));
            }
        }
    }
    let (indice, tamano, nombre_interno) = match elegido {
        Some(e) => e,
        None => return ruta.to_path_buf(),
    };
    // Solo el nombre base, nunca rutas del zip (zip-slip).
    let base_interna = std::path::Path::new(&nombre_interno)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "juego.bin".to_string());
    let carpeta_cache = crate::rutas::en_datos("cache/zip");
    if std::fs::create_dir_all(&carpeta_cache).is_err() {
        return ruta.to_path_buf();
    }
    let destino = carpeta_cache.join(&base_interna);
    // Reusar si ya esta extraido con el mismo tamano.
    let ya_esta = std::fs::metadata(&destino)
        .map(|m| m.len() == tamano)
        .unwrap_or(false);
    if !ya_esta {
        let mut entrada = match zip.by_index(indice) {
            Ok(e) => e,
            Err(_) => return ruta.to_path_buf(),
        };
        let mut bytes = Vec::with_capacity(tamano as usize);
        if entrada.read_to_end(&mut bytes).is_err() {
            return ruta.to_path_buf();
        }
        let temporal = carpeta_cache.join(format!(".{base_interna}.tmp"));
        if std::fs::write(&temporal, &bytes).is_err()
            || std::fs::rename(&temporal, &destino).is_err()
        {
            return ruta.to_path_buf();
        }
    }
    println!(
        "Zip extraido para el nucleo: {} -> {}",
        ruta.display(),
        destino.display()
    );
    destino
}

// FPS declarado por el nucleo (retro_get_system_av_info y
// SET_SYSTEM_AV_INFO): marca el ritmo del bucle, PAL 50 y 59.94
// incluidos. Sin dato valido, 60.
static FPS_NUCLEO: Mutex<f64> = Mutex::new(60.0);

fn fps_valido(fps: f64) -> Option<f64> {
    (fps.is_finite() && (1.0..=240.0).contains(&fps)).then_some(fps)
}

pub struct Juego {
    _libreria: Library,
    _dependencias: Vec<Library>,
    _bytes: Vec<u8>,
    _sonido: sonido::Sonido,
    run: unsafe extern "C" fn(),
    reset: unsafe extern "C" fn(),
    unload: unsafe extern "C" fn(),
    deinit: unsafe extern "C" fn(),
    serialize_size: unsafe extern "C" fn() -> usize,
    serialize: unsafe extern "C" fn(*mut c_void, usize) -> bool,
    unserialize: unsafe extern "C" fn(*const c_void, usize) -> bool,
    cheat_reset: unsafe extern "C" fn(),
    cheat_set: unsafe extern "C" fn(c_uint, bool, *const c_char),
    get_memory_data: Option<GetMemoryData>,
    get_memory_size: Option<GetMemorySize>,
    ruta_srm: std::path::PathBuf,
    ruta_rtc: std::path::PathBuf,
    snapshot_srm: Mutex<Vec<u8>>,
    snapshot_rtc: Mutex<Vec<u8>>,
}

impl Juego {
    pub fn cargar(ruta_nucleo: &str, ruta_juego: &str) -> Result<Juego, String> {
        // Rutas absolutas: varios nucleos abren el juego por su cuenta
        // (need_fullpath) y una ruta relativa depende de donde se abrio.
        let ruta_nucleo_abs = std::fs::canonicalize(ruta_nucleo)
            .unwrap_or_else(|_| std::path::PathBuf::from(ruta_nucleo));
        let ruta_juego_abs = std::fs::canonicalize(ruta_juego)
            .unwrap_or_else(|_| std::path::PathBuf::from(ruta_juego));
        *FRAME.lock().unwrap() = None;
        *FORMATO_PIXEL.lock().unwrap() = None;
        *OPCIONES.lock().unwrap() = None;
        *VALORES.lock().unwrap() = None;
        MAPA_MEMORIA.lock().unwrap().clear();
        OPCIONES_CAMBIARON.store(false, std::sync::atomic::Ordering::SeqCst);
        *OVERRIDES.lock().unwrap() = None;
        *NOMBRE_NUCLEO.lock().unwrap() = ruta_nucleo_abs
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        *RUTA_NUCLEO.lock().unwrap() =
            CString::new(ruta_nucleo_abs.to_string_lossy().as_bytes()).ok();
        cargar_elegidas(&NOMBRE_NUCLEO.lock().unwrap().clone());

        let dependencias = precargar_dependencias(&ruta_nucleo_abs);
        unsafe {
            let libreria = Library::new(&ruta_nucleo_abs).map_err(|e| e.to_string())?;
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
            let reset = simbolo!(b"retro_reset\0", unsafe extern "C" fn());
            let serialize_size = simbolo!(b"retro_serialize_size\0", unsafe extern "C" fn() -> usize);
            let serialize = simbolo!(b"retro_serialize\0", unsafe extern "C" fn(*mut c_void, usize) -> bool);
            let unserialize = simbolo!(b"retro_unserialize\0", unsafe extern "C" fn(*const c_void, usize) -> bool);
            let cheat_reset = simbolo!(b"retro_cheat_reset\0", unsafe extern "C" fn());
            let cheat_set = simbolo!(b"retro_cheat_set\0", unsafe extern "C" fn(c_uint, bool, *const c_char));
            // SRAM/RTC son opcionales: no todos los nucleos los exponen.
            let get_memory_data = libreria
                .get::<GetMemoryData>(b"retro_get_memory_data\0")
                .ok()
                .map(|s| *s);
            let get_memory_size = libreria
                .get::<GetMemorySize>(b"retro_get_memory_size\0")
                .ok()
                .map(|s| *s);
            let set_controller_port = libreria
                .get::<unsafe extern "C" fn(c_uint, c_uint)>(
                    b"retro_set_controller_port_device\0",
                )
                .ok()
                .map(|s| *s);

            let api_version = simbolo!(b"retro_api_version\0", unsafe extern "C" fn() -> c_uint);
            println!("API libretro del nucleo: {}", api_version());
            // Pedir la info del sistema antes que nada, como RetroArch:
            // los nucleos hechos con rust-libretro (rustynes) inicializan
            // ahi su estado y si no, crashean en retro_set_environment.
            let mut need_fullpath = false;
            let mut block_extract = false;
            let mut extensiones_validas = String::new();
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
                need_fullpath = info.need_fullpath;
                block_extract = info.block_extract;
                extensiones_validas = leer_cstr(info.valid_extensions);
                println!(
                    "Nucleo: {} {}",
                    leer_cstr(info.library_name),
                    leer_cstr(info.library_version)
                );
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

            // Zip: extraer el juego interno si el nucleo no lo bloquea.
            let ruta_juego_abs =
                extraer_zip_si_aplica(&ruta_juego_abs, &extensiones_validas, block_extract);
            // Si el nucleo pide la ruta completa, el lo abre: pasarle
            // tambien los bytes confunde a algunos (MAME, Dolphin). Pero
            // si su content-info-override dice que esta extension va en
            // memoria, hay que darle los bytes o crashea (Genesis GX).
            let extension = ruta_juego_abs
                .extension()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            let need_fullpath = OVERRIDES
                .lock()
                .unwrap()
                .as_ref()
                .and_then(|m| m.get(&extension).copied())
                .unwrap_or(need_fullpath);
            let bytes = if need_fullpath {
                Vec::new()
            } else {
                std::fs::read(&ruta_juego_abs).map_err(|e| e.to_string())?
            };
            let ruta_c = CString::new(ruta_juego_abs.to_string_lossy().as_bytes())
                .map_err(|e| e.to_string())?;
            *JUEGO_ACTUAL.lock().unwrap() = Some(InfoJuego {
                ruta: ruta_c.clone(),
                carpeta: CString::new(
                    ruta_juego_abs
                        .parent()
                        .map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                )
                .unwrap_or_default(),
                nombre: CString::new(
                    ruta_juego_abs
                        .file_stem()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                )
                .unwrap_or_default(),
                extension: CString::new(
                    ruta_juego_abs
                        .extension()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                )
                .unwrap_or_default(),
                datos: if bytes.is_empty() { 0 } else { bytes.as_ptr() as usize },
                tamano: bytes.len(),
            });
            let info = RetroGameInfo {
                path: ruta_c.as_ptr(),
                data: if bytes.is_empty() {
                    std::ptr::null()
                } else {
                    bytes.as_ptr() as *const c_void
                },
                size: bytes.len(),
                meta: std::ptr::null(),
            };
            if !load_game(&info) {
                deinit();
                return Err("El nucleo no pudo cargar el juego".to_string());
            }
            // Como RetroArch: declarar joypad en cada puerto. Sin esto
            // algunos nucleos (Gambatte) ignoran el teclado por completo.
            if let Some(set_controller_port) = set_controller_port {
                for puerto in 0..4 {
                    set_controller_port(puerto, 1); // RETRO_DEVICE_JOYPAD
                }
            }
            hw::llamar_context_reset();
            // Guardado interno: cargar el .srm (y .rtc) en la memoria del
            // nucleo antes del primer frame, como RetroArch. Se escribe
            // de vuelta al cerrar (Drop) y en el autoguardado periodico.
            let nombre_juego = ruta_juego_abs
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let ruta_srm =
                crate::rutas::en_datos(&format!("guardados/{nombre_juego}.srm"));
            let ruta_rtc =
                crate::rutas::en_datos(&format!("guardados/{nombre_juego}.rtc"));
            let sram_cargada = cargar_archivo_memoria(
                get_memory_data,
                get_memory_size,
                RETRO_MEMORY_SAVE_RAM,
                &ruta_srm,
            );
            let rtc_cargado = cargar_archivo_memoria(
                get_memory_data,
                get_memory_size,
                RETRO_MEMORY_RTC,
                &ruta_rtc,
            );
            // Snapshot inicial post-carga: el autosave solo escribe si
            // la memoria cambia respecto a esto, como RetroArch.
            let snapshot_srm = Mutex::new(
                leer_memoria(get_memory_data, get_memory_size, RETRO_MEMORY_SAVE_RAM)
                    .unwrap_or_default(),
            );
            let snapshot_rtc = Mutex::new(
                leer_memoria(get_memory_data, get_memory_size, RETRO_MEMORY_RTC)
                    .unwrap_or_default(),
            );
            if sram_cargada > 0 || rtc_cargado > 0 {
                println!(
                    "Guardado interno cargado: srm={sram_cargada} bytes rtc={rtc_cargado} bytes"
                );
            }
            // Frecuencia de sonido del nucleo; si no la reporta, 44100.
            *FPS_NUCLEO.lock().unwrap() = 60.0;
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
                if let Some(fps) = fps_valido(av.timing.fps) {
                    *FPS_NUCLEO.lock().unwrap() = fps;
                }
                println!("Nucleo: {:.2} fps, sonido a {} Hz", av.timing.fps, frecuencia_nucleo);
            }
            let sonido = sonido::Sonido::nuevo(frecuencia_nucleo);
            Ok(Juego {
                _libreria: libreria,
                _dependencias: dependencias,
                _bytes: bytes,
                _sonido: sonido,
                run,
                reset,
                unload,
                deinit,
                serialize_size,
                serialize,
                unserialize,
                cheat_reset,
                cheat_set,
                get_memory_data,
                get_memory_size,
                ruta_srm,
                ruta_rtc,
                snapshot_srm,
                snapshot_rtc,
            })
        }
    }

    // Puntero crudo a una memoria del nucleo (0 SRAM, 1 RTC,
    // 2 RAM del sistema, 3 VRAM): lo usa RetroAchievements.
    pub fn memoria_cruda(&self, id: u32) -> (*mut u8, usize) {
        match (self.get_memory_data, self.get_memory_size) {
            (Some(datos), Some(tamano)) => unsafe {
                let ptr = datos(id);
                let tam = tamano(id);
                if ptr.is_null() { (std::ptr::null_mut(), 0) } else { (ptr as *mut u8, tam) }
            },
            _ => (std::ptr::null_mut(), 0),
        }
    }

    pub fn fps(&self) -> f64 {
        *FPS_NUCLEO.lock().unwrap()
    }

    pub fn correr_frame(&self) {
        unsafe { (self.run)() }
    }

    pub fn reiniciar(&self) {
        unsafe { (self.reset)() }
    }

    pub fn tamano_estado(&self) -> usize {
        unsafe { (self.serialize_size)() }
    }

    // Estado en memoria (rebobinar / online), sin pasar por disco.
    pub fn estado_bytes(&self) -> Option<Vec<u8>> {
        unsafe {
            let tamano = (self.serialize_size)();
            if tamano == 0 {
                return None;
            }
            let mut datos = vec![0u8; tamano];
            if (self.serialize)(datos.as_mut_ptr() as *mut c_void, tamano) {
                Some(datos)
            } else {
                None
            }
        }
    }

    pub fn cargar_estado_bytes(&self, datos: &[u8]) -> bool {
        // Igual que cargar_estado: no pisar la SRAM actual con la del
        // estado (el guardado interno de Pokemon se respeta).
        let sram_antes = leer_memoria(
            self.get_memory_data,
            self.get_memory_size,
            RETRO_MEMORY_SAVE_RAM,
        );
        let rtc_antes = leer_memoria(
            self.get_memory_data,
            self.get_memory_size,
            RETRO_MEMORY_RTC,
        );
        let ok = unsafe {
            (self.unserialize)(datos.as_ptr() as *const c_void, datos.len())
        };
        if ok {
            for (tipo, antes) in [
                (RETRO_MEMORY_SAVE_RAM, sram_antes),
                (RETRO_MEMORY_RTC, rtc_antes),
            ] {
                if let (Some(antes), Some(get_data), Some(get_size)) =
                    (antes, self.get_memory_data, self.get_memory_size)
                {
                    unsafe {
                        let tamano = get_size(tipo);
                        let ptr = get_data(tipo);
                        if tamano > 0 && tamano <= SRAM_MAX && !ptr.is_null() {
                            let copiar = antes.len().min(tamano);
                            std::ptr::copy_nonoverlapping(
                                antes.as_ptr(),
                                ptr as *mut u8,
                                copiar,
                            );
                        }
                    }
                }
            }
        }
        ok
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
        let Ok(datos) = std::fs::read(ruta) else { return false };
        // El state trae la SRAM de cuando se guardo; sin esto, cargar un
        // state viejo borraria el guardado interno actual (Pokemon).
        let sram_antes = leer_memoria(
            self.get_memory_data,
            self.get_memory_size,
            RETRO_MEMORY_SAVE_RAM,
        );
        let rtc_antes = leer_memoria(
            self.get_memory_data,
            self.get_memory_size,
            RETRO_MEMORY_RTC,
        );
        let ok = unsafe {
            (self.unserialize)(datos.as_ptr() as *const c_void, datos.len())
        };
        if ok {
            for (tipo, antes) in [
                (RETRO_MEMORY_SAVE_RAM, sram_antes),
                (RETRO_MEMORY_RTC, rtc_antes),
            ] {
                if let (Some(antes), Some(get_data), Some(get_size)) =
                    (antes, self.get_memory_data, self.get_memory_size)
                {
                    unsafe {
                        let tamano = get_size(tipo);
                        let ptr = get_data(tipo);
                        if tamano > 0 && tamano <= SRAM_MAX && !ptr.is_null() {
                            let copiar = antes.len().min(tamano);
                            std::ptr::copy_nonoverlapping(
                                antes.as_ptr(),
                                ptr as *mut u8,
                                copiar,
                            );
                        }
                    }
                }
            }
        }
        ok
    }

    // Escribe el guardado interno (.srm y .rtc) a guardados/.
    pub fn guardar_sram(&self) -> bool {
        let srm = guardar_archivo_memoria(
            self.get_memory_data,
            self.get_memory_size,
            RETRO_MEMORY_SAVE_RAM,
            &self.ruta_srm,
            &self.snapshot_srm,
        );
        let rtc = guardar_archivo_memoria(
            self.get_memory_data,
            self.get_memory_size,
            RETRO_MEMORY_RTC,
            &self.ruta_rtc,
            &self.snapshot_rtc,
        );
        srm || rtc
    }

    pub fn ruta_srm(&self) -> &std::path::Path {
        &self.ruta_srm
    }

    // Tamano y checksum FNV-1a de la SRAM en memoria (pruebas headless).
    pub fn info_sram(&self) -> (usize, u64) {
        let (Some(get_data), Some(get_size)) = (self.get_memory_data, self.get_memory_size)
        else {
            return (0, 0);
        };
        unsafe {
            let tamano = get_size(RETRO_MEMORY_SAVE_RAM);
            let ptr = get_data(RETRO_MEMORY_SAVE_RAM);
            if tamano == 0 || tamano > SRAM_MAX || ptr.is_null() {
                return (0, 0);
            }
            let datos = std::slice::from_raw_parts(ptr as *const u8, tamano);
            let mut hash: u64 = 0xcbf29ce484222325;
            for b in datos {
                hash ^= *b as u64;
                hash = hash.wrapping_mul(0x100000001b3);
            }
            (tamano, hash)
        }
    }

    // Solo para --probar-sram: voltea el ultimo byte de la SRAM para
    // comprobar que lo que cambia en memoria llega al .srm y vuelve.
    pub fn marcar_sram_prueba(&self) -> bool {
        let (Some(get_data), Some(get_size)) = (self.get_memory_data, self.get_memory_size)
        else {
            return false;
        };
        unsafe {
            let tamano = get_size(RETRO_MEMORY_SAVE_RAM);
            let ptr = get_data(RETRO_MEMORY_SAVE_RAM);
            if tamano == 0 || tamano > SRAM_MAX || ptr.is_null() {
                return false;
            }
            let ultimo = (ptr as *mut u8).add(tamano - 1);
            *ultimo ^= 0x5a;
            true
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
        // Guardado interno a disco antes de descargar el juego: despues
        // de unload la SRAM del nucleo ya no es valida.
        self.guardar_sram();
        hw::destruir_contexto_nucleo();
        unsafe {
            (self.unload)();
            (self.deinit)();
        }
        hw::destruir();
    }
}
