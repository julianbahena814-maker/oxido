// Salida de sonido portable con cpal: usa el dispositivo por defecto de
// cada maquina (Linux, Windows o Mac), se adapta a su frecuencia, formato
// y canales, y remuestrea linealmente desde la frecuencia del nucleo.
// Si no hay dispositivo de audio, el juego corre en silencio, sin crashear.

#[cfg(not(target_os = "android"))]
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::sync::Mutex;

// Latencia buscada: prebuffer de 50 ms para arrancar, recorte a 100 ms
// cuando el buffer pasa de 150 ms (velocidad x2/x3 produce de mas).
const PREBUFFER_MS: u32 = 50;
const OBJETIVO_MS: u32 = 100;
const MAXIMO_MS: u32 = 150;

// Remuestreador lineal con fase continua entre lotes: convierte las
// muestras estereo del nucleo a la frecuencia del dispositivo.
struct Remuestreador {
    paso: f64, // frames de entrada que avanza cada frame de salida
    fase: f64,
    anterior: (f32, f32),
    tiene_anterior: bool,
}

impl Remuestreador {
    fn nuevo(frecuencia_nucleo: u32, frecuencia_dispositivo: u32) -> Self {
        Remuestreador {
            paso: frecuencia_nucleo as f64 / frecuencia_dispositivo as f64,
            fase: 0.0,
            anterior: (0.0, 0.0),
            tiene_anterior: false,
        }
    }

    fn empujar(&mut self, l: f32, r: f32, salida: &mut VecDeque<(f32, f32)>) {
        if !self.tiene_anterior {
            self.anterior = (l, r);
            self.tiene_anterior = true;
            return;
        }
        while self.fase < 1.0 {
            let f = self.fase as f32;
            salida.push_back((
                self.anterior.0 + (l - self.anterior.0) * f,
                self.anterior.1 + (r - self.anterior.1) * f,
            ));
            self.fase += self.paso;
        }
        self.fase -= 1.0;
        self.anterior = (l, r);
    }
}

// Estado compartido: el nucleo empuja muestras desde el hilo principal
// (durante retro_run) y el callback de cpal las consume en su hilo.
struct Estado {
    buffer: VecDeque<(f32, f32)>,
    remuestreador: Remuestreador,
    frecuencia_dispositivo: u32,
    prebuffer: usize,
    objetivo: usize,
    maximo: usize,
    arrancado: bool,
}

impl Estado {
    fn nuevo(frecuencia_nucleo: u32, frecuencia_dispositivo: u32) -> Self {
        let frames = |ms: u32| (frecuencia_dispositivo * ms / 1000) as usize;
        Estado {
            buffer: VecDeque::with_capacity(frames(MAXIMO_MS)),
            remuestreador: Remuestreador::nuevo(frecuencia_nucleo, frecuencia_dispositivo),
            frecuencia_dispositivo,
            prebuffer: frames(PREBUFFER_MS),
            objetivo: frames(OBJETIVO_MS),
            maximo: frames(MAXIMO_MS),
            arrancado: false,
        }
    }

    fn empujar(&mut self, l: i16, r: i16) {
        let l = l as f32 / 32768.0;
        let r = r as f32 / 32768.0;
        self.remuestreador.empujar(l, r, &mut self.buffer);
    }

    // Si el buffer crece de mas (x2/x3), se descarta lo mas viejo para
    // que la latencia no se dispare.
    fn recortar(&mut self) {
        if self.buffer.len() > self.maximo {
            let sobran = self.buffer.len() - self.objetivo;
            self.buffer.drain(..sobran);
        }
    }
}

static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);

// Volumen de salida 0..=100, lo ajusta la interfaz con -/+ y M.
// Vive fuera del Estado para que sobreviva entre juegos.
static VOLUMEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(100);

pub fn poner_volumen(porcentaje: u32) {
    VOLUMEN.store(porcentaje.min(100), std::sync::atomic::Ordering::Relaxed);
}

pub fn volumen() -> u32 {
    VOLUMEN.load(std::sync::atomic::Ordering::Relaxed)
}

// Nunca panicar en un callback: si el mutex quedo envenenado, se sigue.
fn bloquear() -> std::sync::MutexGuard<'static, Option<Estado>> {
    ESTADO.lock().unwrap_or_else(|e| e.into_inner())
}

// Callback de una muestra (algunos nucleos lo usan en vez del lote).
pub fn empujar(l: i16, r: i16) {
    let mut guardia = bloquear();
    if let Some(estado) = guardia.as_mut() {
        estado.empujar(l, r);
        estado.recortar();
    }
}

// Callback de lote: frames estereo i16 entrelazados (L, R, L, R...).
pub fn empujar_lote(datos: &[i16]) {
    let mut guardia = bloquear();
    if let Some(estado) = guardia.as_mut() {
        for par in datos.chunks_exact(2) {
            estado.empujar(par[0], par[1]);
        }
        estado.recortar();
    }
}

// Algunos nucleos cambian su frecuencia ya cargado el juego
// (RETRO_ENVIRONMENT_SET_SYSTEM_AV_INFO).
pub fn cambiar_frecuencia_nucleo(frecuencia_nucleo: u32) {
    let mut guardia = bloquear();
    if let Some(estado) = guardia.as_mut() {
        estado.remuestreador.paso =
            frecuencia_nucleo as f64 / estado.frecuencia_dispositivo as f64;
    }
}

// Llena la salida de cpal desde el buffer. Sin datos: silencio.
#[cfg(not(target_os = "android"))]
fn llenar<T: cpal::Sample + cpal::FromSample<f32>>(salida: &mut [T], canales: usize) {
    let mut guardia = bloquear();
    let Some(estado) = guardia.as_mut() else {
        for muestra in salida.iter_mut() {
            *muestra = T::from_sample(0.0);
        }
        return;
    };
    if !estado.arrancado {
        if estado.buffer.len() >= estado.prebuffer {
            estado.arrancado = true;
        } else {
            for muestra in salida.iter_mut() {
                *muestra = T::from_sample(0.0);
            }
            return;
        }
    }
    let ganancia = volumen() as f32 / 100.0;
    for frame in salida.chunks_mut(canales) {
        let (l, r) = estado.buffer.pop_front().unwrap_or((0.0, 0.0));
        let (l, r) = (l * ganancia, r * ganancia);
        if canales == 1 {
            frame[0] = T::from_sample((l + r) * 0.5);
        } else {
            frame[0] = T::from_sample(l);
            if frame.len() > 1 {
                frame[1] = T::from_sample(r);
            }
            for muestra in frame.iter_mut().skip(2) {
                *muestra = T::from_sample(0.0);
            }
        }
    }
}

#[cfg(not(target_os = "android"))]
fn al_error(error: cpal::StreamError) {
    eprintln!("Error de sonido: {error}");
}

// Dueno del stream de cpal: vive lo que vive el juego cargado.
pub struct Sonido {
    #[cfg(not(target_os = "android"))]
    _stream: Option<cpal::Stream>,
}

impl Sonido {
    // Abre el dispositivo por defecto. Si algo falla, avisa y el juego
    // corre en silencio. Al crear uno nuevo el buffer arranca limpio.
    pub fn nuevo(frecuencia_nucleo: u32) -> Sonido {
        // Android: sin cpal; el buffer remuestrea a 48 kHz y la
        // interfaz Java lo drena con tomar_i16 hacia AudioTrack.
        #[cfg(target_os = "android")]
        {
            *bloquear() = Some(Estado::nuevo(frecuencia_nucleo, 48000));
            return Sonido {};
        }
        #[cfg(not(target_os = "android"))]
        match abrir_stream(frecuencia_nucleo) {
            Ok(stream) => Sonido { _stream: Some(stream) },
            Err(e) => {
                println!("Sonido no disponible ({e}); el juego corre en silencio");
                *bloquear() = None;
                Sonido { _stream: None }
            }
        }
    }
}

impl Drop for Sonido {
    fn drop(&mut self) {
        *bloquear() = None;
    }
}

#[cfg(not(target_os = "android"))]
fn abrir_stream(frecuencia_nucleo: u32) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let dispositivo = host
        .default_output_device()
        .ok_or("sin dispositivo de salida")?;
    let nombre = dispositivo
        .name()
        .unwrap_or_else(|_| "desconocido".to_string());
    let config = dispositivo
        .default_output_config()
        .map_err(|e| e.to_string())?;
    let frecuencia = config.sample_rate().0;
    let canales = config.channels() as usize;
    let formato = config.sample_format();
    if canales == 0 || frecuencia == 0 {
        return Err("configuracion de audio invalida".to_string());
    }
    // El estado se prepara antes de arrancar el stream para que el
    // primer callback ya encuentre buffer.
    *bloquear() = Some(Estado::nuevo(frecuencia_nucleo, frecuencia));
    let config_stream: cpal::StreamConfig = config.into();
    let stream = match formato {
        cpal::SampleFormat::F32 => dispositivo.build_output_stream(
            &config_stream,
            move |salida: &mut [f32], _| llenar(salida, canales),
            al_error,
            None,
        ),
        cpal::SampleFormat::I16 => dispositivo.build_output_stream(
            &config_stream,
            move |salida: &mut [i16], _| llenar(salida, canales),
            al_error,
            None,
        ),
        cpal::SampleFormat::U16 => dispositivo.build_output_stream(
            &config_stream,
            move |salida: &mut [u16], _| llenar(salida, canales),
            al_error,
            None,
        ),
        otro => return Err(format!("formato de audio no soportado: {otro:?}")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    println!(
        "Sonido: {nombre} a {frecuencia} Hz, {canales} canales (nucleo a {frecuencia_nucleo} Hz)"
    );
    Ok(stream)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn remuestrear(
        frecuencia_nucleo: u32,
        frecuencia_dispositivo: u32,
        frames: &[(f32, f32)],
    ) -> Vec<(f32, f32)> {
        let mut r = Remuestreador::nuevo(frecuencia_nucleo, frecuencia_dispositivo);
        let mut salida = VecDeque::new();
        for &(l, d) in frames {
            r.empujar(l, d, &mut salida);
        }
        salida.into_iter().collect()
    }

    #[test]
    fn misma_frecuencia_pasa_igual() {
        let entrada: Vec<(f32, f32)> = (0..100).map(|i| (i as f32, -i as f32)).collect();
        let salida = remuestrear(44100, 44100, &entrada);
        // La primera muestra queda como "anterior": salen 99, identicas.
        assert_eq!(salida.len(), 99);
        assert_eq!(salida[0], entrada[0]);
        assert_eq!(salida[98], entrada[98]);
    }

    #[test]
    fn subir_frecuencia_duplica_muestras() {
        let entrada = vec![(0.5, -0.5); 1000];
        let salida = remuestrear(22050, 44100, &entrada);
        assert!((salida.len() as i32 - 1998).abs() <= 2, "salieron {}", salida.len());
        // Senal constante: la interpolacion no inventa valores.
        assert!(salida.iter().all(|&(l, r)| l == 0.5 && r == -0.5));
    }

    #[test]
    fn bajar_frecuencia_reduce_muestras() {
        let entrada = vec![(0.25, 0.25); 4800];
        let salida = remuestrear(48000, 44100, &entrada);
        let esperado = 4800.0 * 44100.0 / 48000.0;
        assert!((salida.len() as f64 - esperado).abs() <= 2.0, "salieron {}", salida.len());
    }

    #[test]
    fn volumen_con_tope() {
        super::poner_volumen(70);
        assert_eq!(super::volumen(), 70);
        super::poner_volumen(250);
        assert_eq!(super::volumen(), 100);
        super::poner_volumen(0);
        assert_eq!(super::volumen(), 0);
        super::poner_volumen(100);
    }

    #[test]
    fn recorte_acota_el_buffer() {
        let mut estado = Estado::nuevo(44100, 44100);
        for _ in 0..(44100 / 2) {
            estado.empujar(1000, -1000);
        }
        estado.recortar();
        assert_eq!(estado.buffer.len(), estado.objetivo);
    }
}

// Drena hasta N muestras estereo i16 entrelazadas del buffer
// (Android: AudioTrack a 48 kHz). Respeta volumen y prebuffer.
#[allow(dead_code)]
pub fn tomar_i16(maximo: usize) -> Vec<i16> {
    let mut guardia = bloquear();
    let Some(estado) = guardia.as_mut() else { return Vec::new() };
    if !estado.arrancado {
        if estado.buffer.len() >= estado.prebuffer {
            estado.arrancado = true;
        } else {
            return Vec::new();
        }
    }
    let ganancia = volumen() as f32 / 100.0;
    let frames = (maximo / 2).min(estado.buffer.len());
    let mut salida = Vec::with_capacity(frames * 2);
    for _ in 0..frames {
        let (l, r) = estado.buffer.pop_front().unwrap_or((0.0, 0.0));
        salida.push((l * ganancia * 32767.0).clamp(-32768.0, 32767.0) as i16);
        salida.push((r * ganancia * 32767.0).clamp(-32768.0, 32767.0) as i16);
    }
    salida
}
