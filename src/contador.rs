// Contador anonimo de usuarios (automatico, sin preguntar).
//
// La idea: saber cuanta gente usa Oxido sin saber quien es nadie.
// Al abrir, la app manda UNA sola peticion en su vida (una por
// instalacion) a un contador gratuito (CounterAPI v2) y guarda en
// config.txt que ya conto. No se manda nombre, correo, juegos ni
// ningun identificador: solo el incremento. El servidor del contador
// ve la IP de la peticion, como cualquier pagina web, y nada mas.
// Se puede apagar en el menu Nube (U); apagado no manda nada.
//
// Para que cuente hace falta la cuenta gratuita del dueno del
// proyecto en counterapi.dev (workspace + token, ver CONTADOR.md).
// Sin eso el contador queda "sin activar" y no se manda nada.
// El token va en contador.txt (fuera del repo) para la copia del
// dueno; antes de publicar hay que incrustarlo abajo o enviar el
// archivo con el instalador. Ojo: quien tenga el token puede inflar
// el numero, asi que es una cuenta aproximada, no una auditoria.
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

// Rellenar antes de publicar (ver CONTADOR.md). Vacios = sin contador.
const WORKSPACE_PUBLICADO: &str = "";
const TOKEN_PUBLICADO: &str = "";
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

pub fn configurado() -> bool {
    credenciales().is_some()
}

fn base() -> String {
    // Solo para pruebas contra un servidor local.
    std::env::var("OXIDO_CONTADOR_BASE")
        .ok()
        .filter(|b| !b.is_empty())
        .unwrap_or_else(|| "https://api.counterapi.dev/v2".to_string())
}

// Peticion con curl; el token va por stdin (-K -), nunca en los
// argumentos del proceso, para que no se vea en la lista de procesos.
fn pedir(url: &str, token: &str) -> Result<String, String> {
    let mut hijo = Command::new("curl")
        .args(["-s", "--max-time", "15", "-K", "-", url])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("sin curl: {e}"))?;
    if let Some(mut entrada) = hijo.stdin.take() {
        let _ = writeln!(entrada, "header = \"Authorization: Bearer {token}\"");
    }
    let salida = hijo.wait_with_output().map_err(|e| e.to_string())?;
    if !salida.status.success() {
        return Err("sin conexion con el contador".into());
    }
    Ok(String::from_utf8_lossy(&salida.stdout).into_owned())
}

// El total viene como up_count (v2), count o value segun el endpoint.
fn parsear_total(json: &str) -> Option<u64> {
    for clave in ["\"up_count\"", "\"count\"", "\"value\""] {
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
    let (workspace, token) = credenciales().ok_or("contador sin activar")?;
    let url = if subir {
        format!("{}/{}/{}/up", base(), workspace, NOMBRE_CONTADOR)
    } else {
        format!("{}/{}/{}", base(), workspace, NOMBRE_CONTADOR)
    };
    let json = pedir(&url, &token)?;
    parsear_total(&json).ok_or_else(|| {
        if json.contains("Workspace not found") {
            "workspace del contador no existe".to_string()
        } else {
            "respuesta rara del contador".to_string()
        }
    })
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
        assert_eq!(parsear_total(r#"{"code":"404","message":"Workspace not found"}"#), None);
        assert_eq!(parsear_total(""), None);
    }
}
