// Logros RetroAchievements con rcheevos 12.5 (externo/rcheevos, MIT):
// la libreria oficial identifica el juego por su hash, evalua los
// logros leyendo la memoria del nucleo (mapeo rc_libretro) y sube los
// desbloqueos. Cada quien entra con su cuenta: la contrasena se teclea
// una vez en el panel T, nunca se guarda; solo quedan usuario + token
// en logros.txt (fuera del repo, permisos 600 en Linux).
//
// Modo SOFTCORE siempre: Oxido tiene trucos, rebobinar y estados, asi
// que hardcore (que rcheevos trae encendido por defecto) se apaga al
// crear el cliente y no se ofrece.
use std::ffi::{c_char, c_int, c_uint, c_void, CString};
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::Mutex;

#[repr(C)]
struct Cliente {
    _privado: [u8; 0],
}
#[repr(C)]
struct Peticion {
    url: *const c_char,
    post_data: *const c_char,
    content_type: *const c_char,
    buffer: [usize; 4], // rc_buffer_t opaco, no se toca
}
#[repr(C)]
struct Respuesta {
    body: *const c_char,
    body_length: usize,
    http_status_code: c_int,
}
#[repr(C)]
struct Usuario {
    display_name: *const c_char,
    username: *const c_char,
    token: *const c_char,
    score: u32,
    score_softcore: u32,
    num_unread_messages: u32,
    avatar_url: *const c_char,
    avatar_last_updated: i64,
}
#[repr(C)]
struct JuegoRa {
    id: u32,
    console_id: u32,
    title: *const c_char,
    hash: *const c_char,
    badge_name: *const c_char,
    badge_url: *const c_char,
}
#[repr(C)]
struct Resumen {
    num_core: u32,
    num_unofficial: u32,
    num_unlocked: u32,
    num_unsupported: u32,
    points_core: u32,
    points_unlocked: u32,
    beaten_time: i64,
    completed_time: i64,
}
#[repr(C)]
struct LogroRa {
    title: *const c_char,
    description: *const c_char,
    badge_name: [c_char; 8],
    measured_progress: [c_char; 24],
    measured_percent: f32,
    id: u32,
    points: u32,
    unlock_time: i64,
    state: u8,
    category: u8,
    bucket: u8,
    unlocked: u8,
    rarity: f32,
    rarity_hardcore: f32,
    tipo: u8,
    badge_url: *const c_char,
    badge_locked_url: *const c_char,
}
#[repr(C)]
struct Cubeta {
    achievements: *const *const LogroRa,
    num_achievements: u32,
    label: *const c_char,
    subset_id: u32,
    bucket_type: u8,
}
#[repr(C)]
struct ListaLogros {
    buckets: *const Cubeta,
    num_buckets: u32,
}
#[repr(C)]
struct Evento {
    tipo: u32,
    achievement: *mut LogroRa,
    leaderboard: *mut c_void,
    leaderboard_tracker: *mut c_void,
    leaderboard_scoreboard: *mut c_void,
    server_error: *mut c_void,
    subset: *mut c_void,
}
#[repr(C)]
struct Regiones {
    data: [*mut u8; 32],
    size: [usize; 32],
    total_size: usize,
    count: u32,
}
#[repr(C)]
struct InfoMemoria {
    data: *mut u8,
    size: usize,
}
#[repr(C)]
struct MapaMemoria {
    descriptors: *const crate::juego::DescriptorMemoria,
    num_descriptors: c_uint,
}

type LeerMemoria = unsafe extern "C" fn(u32, *mut u8, u32, *mut Cliente) -> u32;
type LlamadaServidor = unsafe extern "C" fn(
    *const Peticion,
    unsafe extern "C" fn(*const Respuesta, *mut c_void),
    *mut c_void,
    *mut Cliente,
);
type Callback = unsafe extern "C" fn(c_int, *const c_char, *mut Cliente, *mut c_void);

extern "C" {
    fn rc_client_create(leer: LeerMemoria, servidor: LlamadaServidor) -> *mut Cliente;
    fn rc_client_set_hardcore_enabled(cliente: *mut Cliente, enabled: c_int);
    fn rc_client_set_event_handler(
        cliente: *mut Cliente,
        handler: unsafe extern "C" fn(*const Evento, *mut Cliente),
    );
    fn rc_client_get_user_agent_clause(cliente: *mut Cliente, buffer: *mut c_char, tam: usize) -> usize;
    fn rc_client_begin_login_with_password(
        cliente: *mut Cliente, usuario: *const c_char, contrasena: *const c_char,
        callback: Callback, userdata: *mut c_void,
    ) -> *mut c_void;
    fn rc_client_begin_login_with_token(
        cliente: *mut Cliente, usuario: *const c_char, token: *const c_char,
        callback: Callback, userdata: *mut c_void,
    ) -> *mut c_void;
    fn rc_client_logout(cliente: *mut Cliente);
    fn rc_client_get_user_info(cliente: *const Cliente) -> *const Usuario;
    fn rc_client_begin_identify_and_load_game(
        cliente: *mut Cliente, console_id: u32, file_path: *const c_char,
        data: *const u8, data_size: usize, callback: Callback, userdata: *mut c_void,
    ) -> *mut c_void;
    fn rc_client_is_game_loaded(cliente: *const Cliente) -> c_int;
    fn rc_client_unload_game(cliente: *mut Cliente);
    fn rc_client_get_game_info(cliente: *const Cliente) -> *const JuegoRa;
    fn rc_client_get_user_game_summary(cliente: *const Cliente, resumen: *mut Resumen);
    fn rc_client_create_achievement_list(cliente: *mut Cliente, categoria: c_int, agrupado: c_int) -> *mut ListaLogros;
    fn rc_client_destroy_achievement_list(lista: *mut ListaLogros);
    fn rc_client_do_frame(cliente: *mut Cliente);
    fn rc_client_idle(cliente: *mut Cliente);
    fn rc_libretro_memory_init(
        regiones: *mut Regiones, mmap: *const MapaMemoria,
        get_info: unsafe extern "C" fn(u32, *mut InfoMemoria), console_id: u32,
    ) -> c_int;
    fn rc_libretro_memory_read(regiones: *const Regiones, address: u32, buffer: *mut u8, num: u32) -> u32;
}

struct Estado {
    cliente: usize, // *mut Cliente como entero para el Mutex
    mensaje: String,
    usuario: String,
    avisos: Vec<String>,
    juego_cargado: bool,
}
static ESTADO: Mutex<Estado> = Mutex::new(Estado {
    cliente: 0,
    mensaje: String::new(),
    usuario: String::new(),
    avisos: Vec::new(),
    juego_cargado: false,
});
// Los punteros apuntan a la RAM del nucleo cargado; solo se leen en
// el hilo principal (do_frame) y se limpian al salir del juego.
unsafe impl Send for Regiones {}
static REGIONES: Mutex<Option<Box<Regiones>>> = Mutex::new(None);
// Memorias crudas del nucleo por id libretro (para rc_libretro).
static MEMORIAS_NUCLEO: Mutex<Vec<(u32, usize, usize)>> = Mutex::new(Vec::new());

fn leer_cstr(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned()
    }
}

unsafe extern "C" fn leer_memoria(direccion: u32, buffer: *mut u8, num: u32, _c: *mut Cliente) -> u32 {
    let regiones = REGIONES.lock().unwrap();
    match regiones.as_ref() {
        Some(r) => rc_libretro_memory_read(&**r, direccion, buffer, num),
        None => 0,
    }
}

unsafe extern "C" fn info_memoria_nucleo(id: u32, info: *mut InfoMemoria) {
    let memorias = MEMORIAS_NUCLEO.lock().unwrap();
    let (ptr, tam) = memorias
        .iter()
        .find(|(i, _, _)| *i == id)
        .map(|(_, p, t)| (*p as *mut u8, *t))
        .unwrap_or((std::ptr::null_mut(), 0));
    (*info).data = ptr;
    (*info).size = tam;
}

// Peticion HTTPS con curl (viene en Linux y Windows): los datos POST
// van por stdin, nunca como argumento (la contrasena no se ve en ps).
unsafe extern "C" fn llamada_servidor(
    peticion: *const Peticion,
    callback: unsafe extern "C" fn(*const Respuesta, *mut c_void),
    callback_data: *mut c_void,
    cliente: *mut Cliente,
) {
    let url = leer_cstr((*peticion).url);
    let post = if (*peticion).post_data.is_null() {
        None
    } else {
        Some(leer_cstr((*peticion).post_data))
    };
    let tipo = leer_cstr((*peticion).content_type);
    let mut agente = String::from("Oxido/0.1.0 (");
    agente.push_str(std::env::consts::OS);
    agente.push(')');
    if !cliente.is_null() {
        let mut buffer = [0 as c_char; 128];
        let escritos = rc_client_get_user_agent_clause(cliente, buffer.as_mut_ptr(), buffer.len());
        if escritos > 0 {
            agente.push(' ');
            agente.push_str(&leer_cstr(buffer.as_ptr()));
        }
    }
    let callback_data = callback_data as usize;
    std::thread::spawn(move || {
        let mut cmd = Command::new("curl");
        cmd.args(["-sS", "--max-time", "30", "-A", &agente]);
        if post.is_some() {
            if !tipo.is_empty() {
                cmd.args(["-H", &format!("Content-Type: {tipo}")]);
            }
            cmd.args(["--data-binary", "@-"]);
        }
        cmd.args(["-w", "\n%{http_code}", &url]);
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let resultado = (|| -> Option<(String, i32)> {
            let mut hijo = cmd.spawn().ok()?;
            if let Some(datos) = &post {
                let _ = hijo.stdin.as_mut()?.write_all(datos.as_bytes());
            }
            drop(hijo.stdin.take());
            let salida = hijo.wait_with_output().ok()?;
            let texto = String::from_utf8_lossy(&salida.stdout).into_owned();
            let (cuerpo, codigo) = texto.rsplit_once('\n')?;
            Some((cuerpo.to_string(), codigo.trim().parse().unwrap_or(0)))
        })();
        let (cuerpo, codigo) = resultado.unwrap_or_else(|| (String::new(), -1));
        let cuerpo_c = CString::new(cuerpo).unwrap_or_default();
        let respuesta = Respuesta {
            body: cuerpo_c.as_ptr(),
            body_length: cuerpo_c.as_bytes().len(),
            http_status_code: codigo,
        };
        callback(&respuesta, callback_data as *mut c_void);
    });
}

unsafe extern "C" fn al_evento(evento: *const Evento, _cliente: *mut Cliente) {
    if evento.is_null() {
        return;
    }
    let mut estado = ESTADO.lock().unwrap();
    match (*evento).tipo {
        1 if !(*evento).achievement.is_null() => {
            // RC_CLIENT_EVENT_ACHIEVEMENT_TRIGGERED
            let logro = &*(*evento).achievement;
            let aviso = format!(
                "LOGRO: {} (+{} PTS)",
                leer_cstr(logro.title).to_uppercase(),
                logro.points
            );
            println!("{aviso}");
            estado.avisos.push(aviso);
        }
        15 => estado.avisos.push("JUEGO COMPLETADO EN RETROACHIEVEMENTS".into()),
        16 => estado.mensaje = "ERROR DEL SERVIDOR DE LOGROS".into(),
        17 => estado.mensaje = "SIN CONEXION: LOGRO PENDIENTE DE SUBIR".into(),
        18 => estado.mensaje = "CONEXION RECUPERADA: LOGROS SUBIDOS".into(),
        _ => {}
    }
}

fn cliente() -> *mut Cliente {
    let mut estado = ESTADO.lock().unwrap();
    if estado.cliente == 0 {
        let c = unsafe { rc_client_create(leer_memoria, llamada_servidor) };
        if c.is_null() {
            return c;
        }
        unsafe {
            // Softcore siempre (trucos/rebobinar/estados en Oxido).
            rc_client_set_hardcore_enabled(c, 0);
            rc_client_set_event_handler(c, al_evento);
        }
        estado.cliente = c as usize;
    }
    estado.cliente as *mut Cliente
}

fn ruta_sesion() -> std::path::PathBuf {
    crate::rutas::en_datos("logros.txt")
}

pub fn sesion_guardada() -> Option<(String, String)> {
    let texto = std::fs::read_to_string(ruta_sesion()).ok()?;
    let mut usuario = String::new();
    let mut token = String::new();
    for linea in texto.lines() {
        if let Some(v) = linea.strip_prefix("usuario=") {
            usuario = v.trim().to_string();
        }
        if let Some(v) = linea.strip_prefix("token=") {
            token = v.trim().to_string();
        }
    }
    if usuario.is_empty() || token.is_empty() {
        None
    } else {
        Some((usuario, token))
    }
}

fn guardar_sesion(usuario: &str, token: &str) {
    let ruta = ruta_sesion();
    if std::fs::write(&ruta, format!("usuario={usuario}\ntoken={token}\n")).is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&ruta, std::fs::Permissions::from_mode(0o600));
        }
    }
}

unsafe extern "C" fn al_login(resultado: c_int, error: *const c_char, cliente: *mut Cliente, _u: *mut c_void) {
    let mut estado = ESTADO.lock().unwrap();
    if resultado == 0 {
        let info = rc_client_get_user_info(cliente);
        if !info.is_null() {
            let usuario = leer_cstr((*info).username);
            let token = leer_cstr((*info).token);
            if !usuario.is_empty() && !token.is_empty() {
                guardar_sesion(&usuario, &token);
            }
            estado.usuario = usuario.clone();
            estado.mensaje = format!("SESION INICIADA: {}", usuario.to_uppercase());
            println!("RetroAchievements: sesion de {usuario}");
            return;
        }
        estado.mensaje = "SESION INICIADA".into();
    } else {
        let detalle = leer_cstr(error);
        estado.mensaje = if detalle.is_empty() {
            "NO SE PUDO INICIAR SESION".into()
        } else {
            format!("LOGIN: {}", detalle.to_uppercase())
        };
    }
}

pub fn login_contrasena(usuario: &str, contrasena: &str) {
    let c = cliente();
    if c.is_null() {
        return;
    }
    ESTADO.lock().unwrap().mensaje = "INICIANDO SESION...".into();
    let u = CString::new(usuario).unwrap_or_default();
    let p = CString::new(contrasena).unwrap_or_default();
    unsafe {
        rc_client_begin_login_with_password(c, u.as_ptr(), p.as_ptr(), al_login, std::ptr::null_mut());
    }
}

pub fn login_token_guardado() -> bool {
    let Some((usuario, token)) = sesion_guardada() else { return false };
    let c = cliente();
    if c.is_null() {
        return false;
    }
    ESTADO.lock().unwrap().mensaje = "INICIANDO SESION...".into();
    let u = CString::new(usuario).unwrap_or_default();
    let t = CString::new(token).unwrap_or_default();
    unsafe {
        rc_client_begin_login_with_token(c, u.as_ptr(), t.as_ptr(), al_login, std::ptr::null_mut());
    }
    true
}

pub fn cerrar_sesion() {
    let c = cliente();
    if !c.is_null() {
        unsafe { rc_client_logout(c) };
    }
    let _ = std::fs::remove_file(ruta_sesion());
    let mut estado = ESTADO.lock().unwrap();
    estado.usuario.clear();
    estado.mensaje = "SESION CERRADA".into();
}

unsafe extern "C" fn al_cargar_juego(resultado: c_int, error: *const c_char, cliente: *mut Cliente, _u: *mut c_void) {
    let mut estado = ESTADO.lock().unwrap();
    if resultado == 0 && rc_client_is_game_loaded(cliente) != 0 {
        estado.juego_cargado = true;
        let info = rc_client_get_game_info(cliente);
        let titulo = if info.is_null() { String::new() } else { leer_cstr((*info).title) };
        let mut resumen = Resumen {
            num_core: 0, num_unofficial: 0, num_unlocked: 0, num_unsupported: 0,
            points_core: 0, points_unlocked: 0, beaten_time: 0, completed_time: 0,
        };
        rc_client_get_user_game_summary(cliente, &mut resumen);
        estado.mensaje = format!(
            "LOGROS: {}/{} EN {}",
            resumen.num_unlocked,
            resumen.num_core,
            titulo.to_uppercase()
        );
        println!("RetroAchievements: {} {}/{}", titulo, resumen.num_unlocked, resumen.num_core);
    } else {
        estado.juego_cargado = false;
        let detalle = leer_cstr(error);
        estado.mensaje = if detalle.is_empty() {
            "ESTE JUEGO NO TIENE LOGROS O NO SE IDENTIFICO".into()
        } else {
            format!("LOGROS: {}", detalle.to_uppercase())
        };
    }
}

// Consola RA por carpeta de Oxido. None = RA no tiene esa consola
// (PS Vita, Neo Geo AES). Game Boy Color se decide por extension.
pub fn consola_ra(carpeta: &str, archivo: &str) -> Option<u32> {
    let id = match carpeta.trim_start_matches("juegos/") {
        "gameboy" => {
            if archivo.to_lowercase().ends_with(".gbc") { 6 } else { 4 }
        }
        "gba" => 5,
        "nes" => 7,
        "snes" => 3,
        "genesis" => 1,
        "n64" => 2,
        "psx" => 12,
        "psp" => 41,
        "nds" => 18,
        "gamecube" => 16,
        "wii" => 19,
        "dreamcast" => 40,
        "saturn" => 39,
        "arcade" => 27,
        "pce" => 8,
        "3ds" => 62,
        "atari2600" => 25,
        "gamegear" => 15,
        "wonderswan" => 53,
        "ps2" => 21,
        "xbox" => 22,
        "wiiu" => 20,
        "jaguar" => 17,
        _ => return None,
    };
    Some(id)
}

// Al abrir un juego: mapear su memoria y pedir a RA que lo identifique
// por hash y cargue su set. Sin sesion no hace nada (el panel T lo
// explica y ofrece login).
pub fn cargar_juego(consola: u32, ruta_juego: &str, juego: &crate::juego::Juego) {
    if sesion_guardada().is_none() && ESTADO.lock().unwrap().usuario.is_empty() {
        return;
    }
    let c = cliente();
    if c.is_null() {
        return;
    }
    // Memorias crudas del nucleo para el mapeo rc_libretro.
    {
        let mut memorias = MEMORIAS_NUCLEO.lock().unwrap();
        memorias.clear();
        for id in 0..=3u32 {
            let (ptr, tam) = juego.memoria_cruda(id);
            memorias.push((id, ptr as usize, tam));
        }
    }
    let descriptores = crate::juego::mapa_memoria();
    let mut regiones = Box::new(Regiones {
        data: [std::ptr::null_mut(); 32],
        size: [0; 32],
        total_size: 0,
        count: 0,
    });
    let mapa = MapaMemoria {
        descriptors: descriptores.as_ptr(),
        num_descriptors: descriptores.len() as c_uint,
    };
    let mapa_ptr = if descriptores.is_empty() {
        std::ptr::null()
    } else {
        &mapa as *const MapaMemoria
    };
    let ok = unsafe {
        rc_libretro_memory_init(&mut *regiones, mapa_ptr, info_memoria_nucleo, consola)
    };
    println!(
        "RetroAchievements: memoria mapeada ok={} regiones={} total={} bytes",
        ok, regiones.count, regiones.total_size
    );
    *REGIONES.lock().unwrap() = Some(regiones);
    ESTADO.lock().unwrap().mensaje = "IDENTIFICANDO JUEGO EN RETROACHIEVEMENTS...".into();
    let ruta = CString::new(ruta_juego).unwrap_or_default();
    unsafe {
        rc_client_begin_identify_and_load_game(
            c, consola, ruta.as_ptr(), std::ptr::null(), 0, al_cargar_juego, std::ptr::null_mut(),
        );
    }
}

pub fn descargar_juego() {
    let c = cliente();
    if !c.is_null() {
        unsafe { rc_client_unload_game(c) };
    }
    *REGIONES.lock().unwrap() = None;
    MEMORIAS_NUCLEO.lock().unwrap().clear();
    ESTADO.lock().unwrap().juego_cargado = false;
}

pub fn por_frame() {
    let estado = ESTADO.lock().unwrap();
    if estado.cliente != 0 && estado.juego_cargado {
        let c = estado.cliente as *mut Cliente;
        drop(estado);
        unsafe { rc_client_do_frame(c) };
    }
}

pub fn en_pausa() {
    let estado = ESTADO.lock().unwrap();
    if estado.cliente != 0 {
        let c = estado.cliente as *mut Cliente;
        drop(estado);
        unsafe { rc_client_idle(c) };
    }
}

pub fn mensaje() -> String {
    ESTADO.lock().unwrap().mensaje.clone()
}

pub fn usuario() -> String {
    ESTADO.lock().unwrap().usuario.clone()
}

pub fn juego_cargado() -> bool {
    ESTADO.lock().unwrap().juego_cargado
}

pub fn tomar_avisos() -> Vec<String> {
    std::mem::take(&mut ESTADO.lock().unwrap().avisos)
}

pub struct Logro {
    pub titulo: String,
    pub descripcion: String,
    pub puntos: u32,
    pub desbloqueado: bool,
}

pub fn lista_logros() -> Vec<Logro> {
    let c = cliente();
    if c.is_null() || !juego_cargado() {
        return Vec::new();
    }
    let mut lista = Vec::new();
    unsafe {
        // Categoria core (1), agrupado por bloqueado/desbloqueado (0).
        let creada = rc_client_create_achievement_list(c, 1, 0);
        if creada.is_null() {
            return lista;
        }
        for i in 0..(*creada).num_buckets as usize {
            let cubeta = &*(*creada).buckets.add(i);
            for j in 0..cubeta.num_achievements as usize {
                let logro = &**cubeta.achievements.add(j);
                lista.push(Logro {
                    titulo: leer_cstr(logro.title),
                    descripcion: leer_cstr(logro.description),
                    puntos: logro.points,
                    desbloqueado: logro.unlocked != 0,
                });
            }
        }
        rc_client_destroy_achievement_list(creada);
    }
    lista
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn consolas_ra_mapeadas() {
        assert_eq!(consola_ra("juegos/gameboy", "Tetris.gb"), Some(4));
        assert_eq!(consola_ra("juegos/gameboy", "Crystal.gbc"), Some(6));
        assert_eq!(consola_ra("juegos/snes", "Mario.sfc"), Some(3));
        assert_eq!(consola_ra("juegos/vita", "Juego.vpk"), None);
        assert_eq!(consola_ra("juegos/neogeo", "KOF.zip"), None);
    }
}

// Hash RA del archivo (para verificar identificacion sin sesion).
pub fn hash_juego(consola: u32, ruta: &str) -> Option<String> {
    extern "C" {
        fn rc_hash_initialize_iterator(it: *mut c_void, path: *const c_char, buffer: *const u8, tam: usize);
        fn rc_hash_destroy_iterator(it: *mut c_void);
        fn rc_hash_generate(hash: *mut c_char, consola: u32, it: *const c_void) -> c_int;
    }
    let ruta_c = CString::new(ruta).ok()?;
    // rc_hash_iterator_t cabe de sobra en 512 bytes alineados.
    let mut iterador = [0usize; 64];
    let mut hash = [0 as c_char; 33];
    unsafe {
        rc_hash_initialize_iterator(iterador.as_mut_ptr() as *mut c_void, ruta_c.as_ptr(), std::ptr::null(), 0);
        let ok = rc_hash_generate(hash.as_mut_ptr(), consola, iterador.as_ptr() as *const c_void);
        rc_hash_destroy_iterator(iterador.as_mut_ptr() as *mut c_void);
        if ok == 0 {
            return None;
        }
    }
    Some(leer_cstr(hash.as_ptr()))
}
