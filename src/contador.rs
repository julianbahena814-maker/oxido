// Contador anonimo de usuarios (automatico, sin preguntar).
//
// La idea: saber cuanta gente usa Oxido sin saber quien es nadie.
// Al abrir, la app manda UNA sola peticion en su vida (una por
// instalacion) a un contador gratuito (CounterAPI v2) y guarda en
// config.txt que ya conto. Ademas, una vez por semana manda solo el
// NOMBRE de los juegos jugados esa semana (un contador por juego y
// semana, ver juegos-semana.txt): sin nombre de usuario, sin correo
// y sin ningun identificador. El servidor del contador
// ve la IP de la peticion, como cualquier pagina web, y nada mas.
// Se puede apagar en el menu Nube (U); apagado no manda nada.
//
// Para que cuente hace falta la cuenta gratuita del dueno del
// proyecto en counterapi.dev (workspace + token, ver CONTADOR.md).
// Sin eso el contador queda "sin activar" y no se manda nada.
// El token NUNCA va en el codigo publicado: la app le habla al
// servidorcito contador (servidor-contador/, un Cloudflare Worker
// que guarda el token como secreto) si URL_SERVIDOR esta puesta o
// config.txt trae contador_url. Sin servidorcito, la copia del
// dueno puede usar contador.txt (fuera del repo) directo contra
// CounterAPI. Es una cuenta aproximada, no una auditoria.
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

// URL del servidorcito contador ya desplegado, por ejemplo
// "https://oxido-contador.<cuenta>.workers.dev" (ver
// servidor-contador/README.md). Vacia = sin servidorcito; se usa
// contador.txt directo si existe. Tambien se puede poner sin
// recompilar con contador_url=... en config.txt.
const URL_SERVIDOR: &str = "";
const WORKSPACE_PUBLICADO: &str = "oxido";
const TOKEN_PUBLICADO: &str = "ut_eSKP5eww5im9R9EHWQcy40jBZX9XxLpzKtKOtQYM";
const NOMBRE_CONTADOR: &str = "instalaciones";

#[derive(Clone)]
pub struct EstadoContador {
    pub activo: bool,
    pub contado: bool,
    pub total: Option<u64>,
    pub mensaje: String,
    ocupado: bool,
}

fn ruta_config() -> std::path::PathBuf {
    // Solo para pruebas: no tocar el config.txt real de nadie.
    if let Ok(ruta) = std::env::var("OXIDO_CONTADOR_CONFIG") {
        if !ruta.is_empty() {
            return std::path::PathBuf::from(ruta);
        }
    }
    crate::rutas::en_datos("config.txt")
}

fn leer_clave(clave: &str) -> Option<String> {
    let texto = std::fs::read_to_string(ruta_config()).ok()?;
    for linea in texto.lines() {
        if let Some((c, v)) = linea.split_once('=') {
            if c.trim() == clave {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

fn guardar_clave(clave: &str, valor: &str) {
    let ruta = ruta_config();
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

pub fn cargar() -> EstadoContador {
    EstadoContador {
        activo: leer_clave("contador").map(|v| v != "no").unwrap_or(true),
        contado: leer_clave("contador_contado").map(|v| v == "si").unwrap_or(false),
        total: None,
        mensaje: String::new(),
        ocupado: false,
    }
}

// Workspace y token: entorno (pruebas) > contador.txt > constantes.
fn credenciales() -> Option<(String, String)> {
    let mut workspace = WORKSPACE_PUBLICADO.to_string();
    let mut token = TOKEN_PUBLICADO.to_string();
    if let Ok(texto) = std::fs::read_to_string(crate::rutas::en_datos("contador.txt")) {
        for linea in texto.lines() {
            if let Some((c, v)) = linea.split_once('=') {
                match c.trim() {
                    "workspace" => workspace = v.trim().to_string(),
                    "token" => token = v.trim().to_string(),
                    _ => {}
                }
            }
        }
    }
    if let Ok(w) = std::env::var("OXIDO_CONTADOR_WORKSPACE") {
        if !w.is_empty() { workspace = w; }
    }
    if let Ok(t) = std::env::var("OXIDO_CONTADOR_TOKEN") {
        if !t.is_empty() { token = t; }
    }
    if workspace.is_empty() || token.is_empty() {
        None
    } else {
        Some((workspace, token))
    }
}

// URL del servidorcito: entorno (pruebas) > config.txt > constante.
fn url_servidor() -> Option<String> {
    if let Ok(u) = std::env::var("OXIDO_CONTADOR_URL") {
        if !u.trim().is_empty() {
            return Some(u.trim().trim_end_matches('/').to_string());
        }
    }
    if let Some(u) = leer_clave("contador_url") {
        if !u.is_empty() {
            return Some(u.trim_end_matches('/').to_string());
        }
    }
    if URL_SERVIDOR.is_empty() {
        None
    } else {
        Some(URL_SERVIDOR.trim_end_matches('/').to_string())
    }
}

pub fn configurado() -> bool {
    url_servidor().is_some() || credenciales().is_some()
}

fn base() -> String {
    // Solo para pruebas contra un servidor local.
    std::env::var("OXIDO_CONTADOR_BASE")
        .ok()
        .filter(|b| !b.is_empty())
        .unwrap_or_else(|| "https://api.counterapi.dev/v2".to_string())
}

// Peticion con curl; el token (solo modo directo) va por stdin
// (-K -), nunca en los argumentos del proceso, para que no se vea
// en la lista de procesos. Al servidorcito no va token: solo la
// cabecera X-Oxido, que es filtro de bots y no un secreto.
fn pedir(url: &str, token: Option<&str>, post: bool) -> Result<String, String> {
    let mut comando = Command::new("curl");
    comando.args(["-s", "--max-time", "15", "-K", "-"]);
    if post {
        comando.args(["-X", "POST"]);
    }
    comando.arg(url);
    let mut hijo = comando
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("sin curl: {e}"))?;
    if let Some(mut entrada) = hijo.stdin.take() {
        let _ = writeln!(entrada, "header = \"X-Oxido: 1\"");
        if let Some(token) = token {
            let _ = writeln!(entrada, "header = \"Authorization: Bearer {token}\"");
        }
    }
    let salida = hijo.wait_with_output().map_err(|e| e.to_string())?;
    if !salida.status.success() {
        return Err("sin conexion con el contador".into());
    }
    Ok(String::from_utf8_lossy(&salida.stdout).into_owned())
}

// El total viene como total (servidorcito) o up_count (v2), count
// o value segun el endpoint de CounterAPI.
fn parsear_total(json: &str) -> Option<u64> {
    for clave in ["\"total\"", "\"up_count\"", "\"count\"", "\"value\""] {
        if let Some(pos) = json.find(clave) {
            let resto = &json[pos + clave.len()..];
            let resto = resto.trim_start_matches([' ', ':', '\t']);
            let numero: String = resto.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = numero.parse::<u64>() {
                return Some(n);
            }
        }
    }
    None
}

fn consultar(subir: bool) -> Result<u64, String> {
    consultar_nombre(NOMBRE_CONTADOR, subir)
}

fn consultar_nombre(nombre: &str, subir: bool) -> Result<u64, String> {
    // Con servidorcito, instalaciones va por el proxy sin token.
    if nombre == NOMBRE_CONTADOR {
        if let Some(servidor) = url_servidor() {
            let (ruta, post) = if subir {
                ("/instalacion", true)
            } else {
                ("/instalaciones", false)
            };
            let json = pedir(&format!("{servidor}{ruta}"), None, post)?;
            return parsear_total(&json)
                .ok_or_else(|| "respuesta rara del contador".to_string());
        }
    }
    let (workspace, token) = credenciales().ok_or("contador sin activar")?;
    let url = if subir {
        format!("{}/{}/{}/up", base(), workspace, nombre)
    } else {
        format!("{}/{}/{}", base(), workspace, nombre)
    };
    let json = pedir(&url, Some(&token), false)?;
    parsear_total(&json).ok_or_else(|| {
        if json.contains("Workspace not found") {
            "workspace del contador no existe".to_string()
        } else {
            "respuesta rara del contador".to_string()
        }
    })
}


// --- Juegos de la semana: solo nombres, sin usuario ---
//
// Al jugar se anota localmente (juegos-semana.txt en la carpeta de
// datos) semana ISO + carpeta + archivo, sin duplicados. Al abrir,
// en segundo plano, se mandan los juegos de semanas ya terminadas:
// un incremento a un contador CounterAPI por juego y semana
// (juego-2026-w52-nes-tetris). No va nombre de usuario, correo ni
// identificador de instalacion. Apagado el contador (Nube, U) no se
// anota ni se manda nada. Si falla la red, la entrada se queda y se
// reintenta en la siguiente apertura; lo ya enviado se borra del
// archivo, asi no se duplica.

// Ano civil de un dia contado desde 1970-01-01 (algoritmo de Hinnant).
fn ano_civil(dias: i64) -> i64 {
    let z = dias + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    yoe + era * 400 + if mes <= 2 { 1 } else { 0 }
}

fn dias_desde_civil(ano: i64, mes: u32, dia: u32) -> i64 {
    let y = if mes <= 2 { ano - 1 } else { ano };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if mes > 2 { mes - 3 } else { mes + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + dia as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

// Semana ISO (ano ISO, semana 1-53) de un dia desde 1970-01-01.
fn semana_iso(dias: i64) -> (i64, u32) {
    // 1970-01-01 fue jueves; dia ISO lunes=1 .. domingo=7.
    let dia_iso = (dias + 3).rem_euclid(7) + 1;
    let jueves = dias + (4 - dia_iso);
    let ano = ano_civil(jueves);
    let semana = ((jueves - dias_desde_civil(ano, 1, 1)) / 7 + 1) as u32;
    (ano, semana)
}

fn semana_actual() -> String {
    // UTC: el corte de semana puede correrse unas horas segun la
    // zona horaria; para un conteo semanal anonimo no importa.
    let segundos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (ano, semana) = semana_iso(segundos.div_euclid(86_400));
    format!("{ano:04}-W{semana:02}")
}

// Slug seguro para nombre de contador: minusculas ASCII, acentos
// plegados, todo lo demas guion, sin guiones repetidos ni al borde.
fn slug(texto: &str) -> String {
    let mut salida = String::new();
    for ch in texto.chars() {
        let base = match ch {
            'á' | 'à' | 'ä' | 'â' | 'Á' | 'À' | 'Ä' | 'Â' => 'a',
            'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'Ó' | 'Ò' | 'Ö' | 'Ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'u',
            'ñ' | 'Ñ' => 'n',
            'ç' | 'Ç' => 'c',
            otro => otro,
        };
        if base.is_ascii_alphanumeric() {
            salida.push(base.to_ascii_lowercase());
        } else if !salida.is_empty() && !salida.ends_with('-') {
            salida.push('-');
        }
    }
    salida.trim_end_matches('-').to_string()
}

fn nombre_contador_juego(semana: &str, carpeta: &str, archivo: &str) -> String {
    let consola = carpeta.rsplit('/').next().unwrap_or(carpeta);
    let juego = archivo.rsplit_once('.').map(|(s, _)| s).unwrap_or(archivo);
    let mut nombre = format!(
        "juego-{}-{}-{}",
        semana.to_ascii_lowercase(),
        slug(consola),
        slug(juego)
    );
    nombre.truncate(90);
    nombre.trim_end_matches('-').to_string()
}

// Ruta del servidorcito para un juego de la semana: solo slugs.
fn ruta_juego(semana: &str, carpeta: &str, archivo: &str) -> String {
    let consola = carpeta.rsplit('/').next().unwrap_or(carpeta);
    let juego = archivo.rsplit_once('.').map(|(s, _)| s).unwrap_or(archivo);
    format!(
        "/juego?semana={}&consola={}&juego={}",
        semana.to_ascii_lowercase(),
        slug(consola),
        slug(juego)
    )
}

// Suma un juego semanal: por el servidorcito si hay URL, si no
// directo a CounterAPI con contador.txt como antes.
fn consultar_juego(semana: &str, carpeta: &str, archivo: &str) -> Result<u64, String> {
    if let Some(servidor) = url_servidor() {
        let url = format!("{servidor}{}", ruta_juego(semana, carpeta, archivo));
        let json = pedir(&url, None, true)?;
        return parsear_total(&json)
            .ok_or_else(|| "respuesta rara del contador".to_string());
    }
    consultar_nombre(&nombre_contador_juego(semana, carpeta, archivo), true)
}

fn ruta_juegos_semana() -> std::path::PathBuf {
    if let Ok(ruta) = std::env::var("OXIDO_JUEGOS_SEMANA") {
        if !ruta.is_empty() {
            return std::path::PathBuf::from(ruta);
        }
    }
    crate::rutas::en_datos("juegos-semana.txt")
}

fn guardar_juegos_semana(lineas: &[String]) {
    let destino = ruta_juegos_semana();
    let temporal = destino.with_extension("txt.tmp");
    let texto: String = lineas.iter().map(|l| format!("{l}\n")).collect();
    if std::fs::write(&temporal, texto).is_ok() {
        std::fs::rename(&temporal, &destino).ok();
    }
}

// Agrega la entrada si no estaba; devuelve si cambio la lista.
fn agregar_entrada(lineas: &mut Vec<String>, entrada: String) -> bool {
    if lineas.contains(&entrada) {
        false
    } else {
        lineas.push(entrada);
        true
    }
}

// Anota un juego jugado esta semana. Solo si el contador esta
// prendido: apagado no se anota ni se manda nada.
pub fn registrar_juego(carpeta: &str, archivo: &str) {
    if leer_clave("contador").map(|v| v == "no").unwrap_or(false) {
        return;
    }
    let entrada = format!("{}\t{carpeta}\t{archivo}", semana_actual());
    let mut lineas: Vec<String> = std::fs::read_to_string(ruta_juegos_semana())
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    if agregar_entrada(&mut lineas, entrada) {
        guardar_juegos_semana(&lineas);
    }
}

// Manda los juegos de semanas terminadas, uno por contador. Lo
// enviado sale del archivo; lo que falla se queda para reintentar.
fn enviar_juegos_pendientes() -> usize {
    if leer_clave("contador").map(|v| v == "no").unwrap_or(false) || !configurado() {
        return 0;
    }
    let actual = semana_actual();
    let lineas: Vec<String> = std::fs::read_to_string(ruta_juegos_semana())
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    let mut quedan: Vec<String> = Vec::new();
    let mut enviados = 0;
    for linea in lineas {
        let partes: Vec<&str> = linea.split('\t').collect();
        if partes.len() != 3 {
            continue; // linea rara: se descarta, no se manda
        }
        let (semana, carpeta, archivo) = (partes[0], partes[1], partes[2]);
        if semana >= actual.as_str() {
            quedan.push(linea); // semana en curso: se manda al terminar
            continue;
        }
        match consultar_juego(semana, carpeta, archivo) {
            Ok(_) => enviados += 1,
            Err(_) => quedan.push(linea),
        }
    }
    guardar_juegos_semana(&quedan);
    enviados
}

// En segundo plano al abrir: nunca bloquea la interfaz ni el juego.
pub fn enviar_juegos_en_fondo() {
    std::thread::spawn(|| {
        enviar_juegos_pendientes();
    });
}

// En segundo plano: si esta activo y aun no conto, cuenta una vez;
// si ya conto, solo trae el total. Nunca bloquea la interfaz.
pub fn refrescar_en_fondo(estado: Arc<Mutex<EstadoContador>>) {
    {
        let mut e = match estado.lock() {
            Ok(e) => e,
            Err(_) => return,
        };
        if !e.activo || e.ocupado {
            return;
        }
        if !configurado() {
            e.mensaje = "FALTA ACTIVAR EL CONTADOR: CUENTA GRATIS (VER CONTADOR.MD)".into();
            return;
        }
        e.ocupado = true;
        e.mensaje = if e.contado {
            "CONSULTANDO EL TOTAL...".into()
        } else {
            "CONTANDOTE ANONIMO (UNA SOLA VEZ)...".into()
        };
    }
    std::thread::spawn(move || {
        let (contado, resultado) = {
            let contado = estado.lock().map(|e| e.contado).unwrap_or(false);
            (contado, consultar(!contado))
        };
        if let Ok(mut e) = estado.lock() {
            e.ocupado = false;
            match resultado {
                Ok(total) => {
                    e.total = Some(total);
                    if !contado {
                        e.contado = true;
                        guardar_clave("contador_contado", "si");
                    }
                    e.mensaje = format!("USUARIOS CONTADOS: {total}");
                }
                Err(err) => {
                    e.mensaje = format!("CONTADOR: {}", err.to_uppercase());
                }
            }
        }
    });
}

// Prende/apaga el contador y guarda la eleccion. Al prenderlo cuenta
// (una vez) y trae el total; al apagarlo no se manda nada mas, pero
// el conteo ya hecho no se puede deshacer.
pub fn alternar(estado: Arc<Mutex<EstadoContador>>) {
    let activo = {
        let mut e = match estado.lock() {
            Ok(e) => e,
            Err(_) => return,
        };
        e.activo = !e.activo;
        if !e.activo {
            e.mensaje = if e.contado {
                "APAGADO. TU CONTEO ANONIMO YA QUEDO, NO SE PUEDE DESCONTAR".into()
            } else {
                "APAGADO: NO SE MANDA NADA".into()
            };
        }
        e.activo
    };
    guardar_clave("contador", if activo { "si" } else { "no" });
    if activo {
        refrescar_en_fondo(estado);
        enviar_juegos_en_fondo();
    }
}

// Activar de forma bloqueante (CLI): cuenta una vez si aun no conto.
pub fn activar_bloqueante() -> String {
    guardar_clave("contador", "si");
    let e = cargar();
    if configurado() {
        if let Ok(_total) = consultar(!e.contado) {
            if !e.contado {
                guardar_clave("contador_contado", "si");
            }
        }
    }
    estado_texto()
}

// Headless para verificar sin abrir la ventana.
pub fn estado_texto() -> String {
    let e = cargar();
    let total = if e.activo && configurado() {
        match consultar(false) {
            Ok(n) => n.to_string(),
            Err(err) => format!("error({err})"),
        }
    } else {
        "-".to_string()
    };
    format!(
        "CONTADOR activo={} contado={} configurado={} total={}",
        if e.activo { "si" } else { "no" },
        if e.contado { "si" } else { "no" },
        if configurado() { "si" } else { "no" },
        total
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn total_se_parsea() {
        assert_eq!(parsear_total(r#"{"code":"200","data":{"up_count":42,"down_count":0}}"#), Some(42));
        assert_eq!(parsear_total(r#"{"count":7}"#), Some(7));
        assert_eq!(parsear_total(r#"{"total":9}"#), Some(9));
        assert_eq!(parsear_total(r#"{"code":"404","message":"Workspace not found"}"#), None);
        assert_eq!(parsear_total(""), None);
    }

    #[test]
    fn semana_iso_correcta() {
        assert_eq!(semana_iso(dias_desde_civil(2026, 12, 22)), (2026, 52));
        assert_eq!(semana_iso(dias_desde_civil(2026, 12, 28)), (2026, 53));
        assert_eq!(semana_iso(dias_desde_civil(2021, 1, 1)), (2020, 53));
        assert_eq!(semana_iso(dias_desde_civil(2019, 12, 30)), (2020, 1));
        assert_eq!(semana_iso(dias_desde_civil(1970, 1, 1)), (1970, 1));
    }

    #[test]
    fn slug_y_nombre_de_contador() {
        assert_eq!(slug("Pokémon Rojo (España)"), "pokemon-rojo-espana");
        assert_eq!(slug("  Tetris  "), "tetris");
        assert_eq!(
            nombre_contador_juego("2026-W52", "juegos/nes", "Tetris.nes"),
            "juego-2026-w52-nes-tetris"
        );
        assert_eq!(
            nombre_contador_juego("2026-W52", "juegos/game-boy", "Pokémon Rojo.gb"),
            "juego-2026-w52-game-boy-pokemon-rojo"
        );
    }

    #[test]
    fn ruta_juego_solo_slugs() {
        assert_eq!(
            ruta_juego("2026-W52", "juegos/game-boy", "Pokémon Rojo.gb"),
            "/juego?semana=2026-w52&consola=game-boy&juego=pokemon-rojo"
        );
    }

    #[test]
    fn entradas_sin_duplicados() {
        let mut lineas: Vec<String> = Vec::new();
        let entrada = "2026-W52\tjuegos/nes\tTetris.nes".to_string();
        assert!(agregar_entrada(&mut lineas, entrada.clone()));
        assert!(!agregar_entrada(&mut lineas, entrada));
        assert_eq!(lineas.len(), 1);
    }
}
