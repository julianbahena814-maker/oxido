// Oxido para Android: reutiliza el motor libretro de escritorio
// (src/juego.rs y src/rutas.rs tal cual) y lo expone por JNI a la
// interfaz Java tactil. Sin reescribir el emulador: el mismo Juego,
// los mismos callbacks, el mismo sonido (buffer a 48 kHz que Java
// consume con AudioTrack, ver sonido.rs cfg android).

mod juego;
pub mod rutas;

use jni::objects::{JClass, JIntArray, JString};
use jni::sys::{jdouble, jint, jshortArray, jstring};
use jni::JNIEnv;
use std::sync::Mutex;

static JUEGO: Mutex<Option<juego::Juego>> = Mutex::new(None);

fn texto(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s)
        .map(|v| v.to_string_lossy().into_owned())
        .unwrap_or_default()
}

// Carga nucleo + juego. Devuelve null si todo bien, o el error.
#[no_mangle]
pub extern "system" fn Java_com_oxido_emulador_Nativo_cargar(
    mut env: JNIEnv,
    _clase: JClass,
    nucleo: JString,
    ruta_juego: JString,
    base: JString,
) -> jstring {
    let nucleo = texto(&mut env, &nucleo);
    let ruta_juego = texto(&mut env, &ruta_juego);
    let base = texto(&mut env, &base);
    if !base.is_empty() {
        // rutas::base() lo lee una sola vez; Java lo pasa siempre
        // antes del primer cargar.
        std::env::set_var("OXIDO_BASE", &base);
        let _ = std::fs::create_dir_all(format!("{base}/guardados"));
        let _ = std::fs::create_dir_all(format!("{base}/system"));
        let _ = std::fs::create_dir_all(format!("{base}/cache/zip"));
    }
    // Cierra el juego anterior guardando su SRAM.
    if let Some(anterior) = JUEGO.lock().unwrap().take() {
        anterior.guardar_sram();
        drop(anterior);
    }
    match juego::Juego::cargar(&nucleo, &ruta_juego) {
        Ok(j) => {
            *JUEGO.lock().unwrap() = Some(j);
            std::ptr::null_mut()
        }
        Err(e) => env
            .new_string(e)
            .map(|s| s.into_raw())
            .unwrap_or(std::ptr::null_mut()),
    }
}

// Corre un frame y copia los pixeles ARGB a buf (reutilizado por
// Java); dims[0]=ancho, dims[1]=alto. Sin frame todavia: dims 0,0.
#[no_mangle]
pub extern "system" fn Java_com_oxido_emulador_Nativo_correrFrame(
    env: JNIEnv,
    _clase: JClass,
    buf: JIntArray,
    dims: JIntArray,
) {
    if let Some(j) = JUEGO.lock().unwrap().as_ref() {
        j.correr_frame();
    }
    let frame = juego::FRAME.lock().unwrap_or_else(|e| e.into_inner());
    let (ancho, alto) = match &*frame {
        Some(f) => (f.ancho, f.alto),
        None => (0, 0),
    };
    let _ = env.set_int_array_region(&dims, 0, &[ancho as jint, alto as jint]);
    if let Some(f) = &*frame {
        let total = (f.ancho * f.alto).min(f.pixeles.len());
        let capacidad = env.get_array_length(&buf).unwrap_or(0) as usize;
        let n = total.min(capacidad);
        if n > 0 {
            let datos: Vec<jint> = f.pixeles[..n]
                .iter()
                .map(|p| (0xFF00_0000u32 | (p & 0x00FF_FFFF)) as jint)
                .collect();
            let _ = env.set_int_array_region(&buf, 0, &datos);
        }
    }
}

// Mascara de botones RetroPad del jugador 1: bit i = boton i
// (B=0 Y=1 SELECT=2 START=3 ARRIBA=4 ABAJO=5 IZQ=6 DER=7 A=8 X=9
// L=10 R=11 L2=12 R2=13).
#[no_mangle]
pub extern "system" fn Java_com_oxido_emulador_Nativo_botones(
    _env: JNIEnv,
    _clase: JClass,
    mascara: jint,
) {
    let mut botones = juego::BOTONES.lock().unwrap_or_else(|e| e.into_inner());
    for i in 0..16 {
        botones[0][i] = mascara & (1 << i) != 0;
    }
}

// Drena hasta `maximo` muestras estereo i16 entrelazadas a 48 kHz.
#[no_mangle]
pub extern "system" fn Java_com_oxido_emulador_Nativo_audio(
    env: JNIEnv,
    _clase: JClass,
    maximo: jint,
) -> jshortArray {
    let muestras = juego::sonido::tomar_i16(maximo.max(0) as usize);
    match env.new_short_array(muestras.len() as jint) {
        Ok(arreglo) => {
            let _ = env.set_short_array_region(&arreglo, 0, &muestras);
            arreglo.into_raw()
        }
        Err(_) => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_oxido_emulador_Nativo_fps(
    _env: JNIEnv,
    _clase: JClass,
) -> jdouble {
    JUEGO
        .lock()
        .unwrap()
        .as_ref()
        .map(|j| j.fps())
        .filter(|f| *f > 1.0 && *f < 240.0)
        .unwrap_or(60.0)
}

// Guarda SRAM y suelta el juego (volver al menu / salir).
#[no_mangle]
pub extern "system" fn Java_com_oxido_emulador_Nativo_cerrar(
    _env: JNIEnv,
    _clase: JClass,
) {
    if let Some(j) = JUEGO.lock().unwrap().take() {
        j.guardar_sram();
        drop(j);
    }
    if let Ok(mut b) = juego::BOTONES.lock() {
        b[0] = [false; 16];
    }
}
