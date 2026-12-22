// Nube con Google Drive via rclone: cada quien inicia sesion con su
// propia cuenta (OAuth en el navegador, lo hace rclone; Oxido nunca ve
// la contrasena ni guarda tokens de Google). El remoto se llama
// "oxido" y se crea con scope drive.file: solo puede tocar los
// archivos que la propia app sube, no todo el Drive del usuario.
//
// Subir/bajar es explicito (menu U en el carrusel) y usa `rclone copy`:
// nunca borra nada en ningun lado. Se sincronizan guardados, notas,
// retos, favoritos, recientes y opciones de nucleo. No juegos ni
// portadas (pesan y cada quien pone los suyos).
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

pub const REMOTO: &str = "oxido";
const CARPETA_NUBE: &str = "Oxido";

#[derive(Clone, PartialEq)]
pub enum EstadoNube {
    SinRclone,
    SinCuenta,
    Listo,
}

pub fn ruta_rclone() -> Option<PathBuf> {
    if let Ok(ruta) = std::env::var("OXIDO_RCLONE") {
        let ruta = PathBuf::from(ruta);
        if ruta.exists() {
            return Some(ruta);
        }
    }
    // Junto a la app (instalador portable) o en ~/.local/bin
    // (instalacion sin sudo), y por ultimo el PATH del sistema.
    let mut candidatas: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidatas.push(dir.join("rclone"));
            candidatas.push(dir.join("rclone.exe"));
        }
    }
    candidatas.push(crate::rutas::en_base("rclone"));
    if let Ok(home) = std::env::var("HOME") {
        candidatas.push(PathBuf::from(home).join(".local/bin/rclone"));
    }
    for candidata in candidatas {
        if candidata.is_file() {
            return Some(candidata);
        }
    }
    // PATH: preguntarle al sistema ejecutandolo.
    let ok = Command::new("rclone")
        .arg("version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|e| e.success())
        .unwrap_or(false);
    if ok {
        Some(PathBuf::from("rclone"))
    } else {
        None
    }
}

pub fn remotos() -> Vec<String> {
    let Some(rclone) = ruta_rclone() else { return Vec::new() };
    let salida = Command::new(rclone).arg("listremotes").output();
    match salida {
        Ok(s) if s.status.success() => parsear_remotos(&String::from_utf8_lossy(&s.stdout)),
        _ => Vec::new(),
    }
}

fn parsear_remotos(texto: &str) -> Vec<String> {
    texto
        .lines()
        .map(|l| l.trim().trim_end_matches(':').to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

pub fn estado() -> EstadoNube {
    if ruta_rclone().is_none() {
        EstadoNube::SinRclone
    } else if remotos().iter().any(|r| r == REMOTO) {
        EstadoNube::Listo
    } else {
        EstadoNube::SinCuenta
    }
}

// Abre una terminal con el login de rclone: crea el remoto "oxido" de
// Drive y rclone abre el navegador para que cada quien entre con su
// cuenta. Oxido no ve la contrasena.
pub fn abrir_login() -> Result<String, String> {
    let rclone = ruta_rclone().ok_or("NO ESTA RCLONE")?;
    let comando = format!(
        "{} config create {} drive scope=drive.file; echo; echo LISTO: CIERRA ESTA VENTANA Y VUELVE A OXIDO; read _",
        rclone.display(),
        REMOTO
    );
    // Terminales conocidas en Linux; en Windows, cmd.
    let terminales: &[(&str, &[&str])] = &[
        ("foot", &["sh", "-c"]),
        ("alacritty", &["-e", "sh", "-c"]),
        ("kitty", &["sh", "-c"]),
        ("wezterm", &["start", "--", "sh", "-c"]),
        ("gnome-terminal", &["--", "sh", "-c"]),
        ("konsole", &["-e", "sh", "-c"]),
        ("xterm", &["-e", "sh", "-c"]),
    ];
    for (terminal, args) in terminales {
        if Command::new(terminal)
            .args(*args)
            .arg(&comando)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
        {
            return Ok(format!("TERMINAL ABIERTA: ENTRA CON TU CUENTA DE GOOGLE"));
        }
    }
    #[cfg(target_os = "windows")]
    {
        if Command::new("cmd")
            .args(["/C", "start", "cmd", "/K", &comando])
            .spawn()
            .is_ok()
        {
            return Ok("VENTANA ABIERTA: ENTRA CON TU CUENTA DE GOOGLE".into());
        }
    }
    Err(format!("ABRE UNA TERMINAL Y CORRE: {comando}"))
}

// Que se sincroniza: (origen local, destino en la nube).
fn piezas() -> Vec<(PathBuf, String, bool)> {
    // (ruta local, nombre en nube, es carpeta)
    vec![
        (crate::rutas::en_datos("guardados"), "guardados".into(), true),
        (crate::rutas::en_datos("notas"), "notas".into(), true),
        (crate::rutas::en_datos("retos"), "retos".into(), true),
        (crate::rutas::en_datos("favoritos.txt"), "favoritos.txt".into(), false),
        (crate::rutas::en_datos("recientes.txt"), "recientes.txt".into(), false),
        (crate::rutas::en_datos("opciones_nucleo.txt"), "opciones_nucleo.txt".into(), false),
    ]
}

fn sincronizar(subir: bool, estado: &Arc<Mutex<String>>) -> Result<String, String> {
    let rclone = ruta_rclone().ok_or("NO ESTA RCLONE")?;
    if !remotos().iter().any(|r| r == REMOTO) {
        return Err("SIN CUENTA: PRIMERO INICIA SESION".into());
    }
    let mut hechas = 0;
    let mut errores: Vec<String> = Vec::new();
    for (local, nombre, es_carpeta) in piezas() {
        if subir && !local.exists() {
            continue;
        }
        if let Ok(mut e) = estado.lock() {
            *e = format!("{} {}...", if subir { "SUBIENDO" } else { "BAJANDO" }, nombre.to_uppercase());
        }
        let nube = format!("{REMOTO}:{CARPETA_NUBE}/{nombre}");
        let (origen, destino) = if subir {
            (local.to_string_lossy().into_owned(), nube)
        } else {
            (nube, local.to_string_lossy().into_owned())
        };
        // copy nunca borra en el destino; copyto para archivos sueltos.
        let verbo = if es_carpeta { "copy" } else { "copyto" };
        let salida = Command::new(&rclone)
            .args([verbo, &origen, &destino, "--create-empty-src-dirs"])
            .output();
        match salida {
            Ok(s) if s.status.success() => hechas += 1,
            Ok(s) => {
                let detalle = String::from_utf8_lossy(&s.stderr);
                // Al bajar, que aun no exista en la nube no es error.
                let detalle = detalle.to_lowercase();
                if !subir && (detalle.contains("not found") || detalle.contains("no such")) {
                    continue;
                }
                errores.push(nombre);
            }
            Err(_) => errores.push(nombre),
        }
    }
    if errores.is_empty() {
        Ok(format!(
            "{}: {} PARTE(S) {}",
            if subir { "SUBIDO A TU DRIVE" } else { "BAJADO DE TU DRIVE" },
            hechas,
            if subir { "EN LA NUBE" } else { "EN ESTA COMPU" }
        ))
    } else {
        Err(format!("FALLO EN: {}", errores.join(", ").to_uppercase()))
    }
}

// En segundo plano para no congelar el carrusel; el estado se pinta en
// el menu U. No duplica si ya hay una sincronizacion en curso.
pub fn sincronizar_en_fondo(subir: bool, estado: Arc<Mutex<String>>) {
    {
        let mut e = match estado.lock() {
            Ok(e) => e,
            Err(_) => return,
        };
        if e.starts_with("SUBIENDO") || e.starts_with("BAJANDO") {
            *e = "YA HAY UNA SINCRONIZACION EN CURSO".into();
            return;
        }
        *e = if subir { "SUBIENDO...".into() } else { "BAJANDO...".into() };
    }
    std::thread::spawn(move || {
        let resultado = sincronizar(subir, &estado);
        if let Ok(mut e) = estado.lock() {
            *e = resultado.unwrap_or_else(|err| err);
        }
    });
}

pub fn sincronizar_bloqueante(subir: bool) -> Result<String, String> {
    let estado = Arc::new(Mutex::new(String::new()));
    sincronizar(subir, &estado)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn remotos_se_parsean() {
        assert_eq!(parsear_remotos("oxido:\notro:\n"), vec!["oxido", "otro"]);
        assert!(parsear_remotos("").is_empty());
    }
}

// Nombre y correo de la cuenta conectada, para que se vea con quien
// se inicio sesion. Se le pregunta a la API de Drive (about) con el
// token que rclone ya guardo; el token nunca se muestra ni se guarda
// en ningun log, solo viaja en la cabecera de la peticion a Google.
pub fn cuenta() -> Option<(String, String)> {
    let rclone = ruta_rclone()?;
    if !remotos().iter().any(|r| r == REMOTO) {
        return None;
    }
    // rclone refresca el token si ya vencio; sin esto la peticion
    // podria salir con un token viejo y Google la rechazaria.
    let _ = Command::new(&rclone)
        .args(["about", &format!("{REMOTO}:")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let token = token_guardado(&rclone)?;
    let mut hijo = Command::new("curl")
        .args([
            "-s",
            "--max-time",
            "15",
            "-K",
            "-",
            "https://www.googleapis.com/drive/v3/about?fields=user(displayName,emailAddress)",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    if let Some(mut entrada) = hijo.stdin.take() {
        // Por stdin, no en los argumentos: que no se vea en procesos.
        let _ = writeln!(entrada, "header = \"Authorization: Bearer {token}\"");
    }
    let salida = hijo.wait_with_output().ok()?;
    if !salida.status.success() {
        return None;
    }
    parsear_cuenta(&String::from_utf8_lossy(&salida.stdout))
}

// Lee el access_token del remoto en el archivo de config de rclone.
fn token_guardado(rclone: &PathBuf) -> Option<String> {
    let mut rutas: Vec<PathBuf> = Vec::new();
    if let Ok(salida) = Command::new(rclone).args(["config", "file"]).output() {
        if salida.status.success() {
            let texto = String::from_utf8_lossy(&salida.stdout);
            if let Some(linea) = texto.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).last() {
                rutas.push(PathBuf::from(linea));
            }
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        rutas.push(PathBuf::from(home).join(".config/rclone/rclone.conf"));
    }
    for ruta in rutas {
        if let Ok(texto) = std::fs::read_to_string(&ruta) {
            if let Some(token) = extraer_token(&texto, REMOTO) {
                return Some(token);
            }
        }
    }
    None
}

fn extraer_token(config: &str, remoto: &str) -> Option<String> {
    let mut en_seccion = false;
    for linea in config.lines() {
        let linea = linea.trim();
        if linea.starts_with('[') && linea.ends_with(']') {
            en_seccion = &linea[1..linea.len() - 1] == remoto;
            continue;
        }
        if en_seccion {
            if let Some((clave, valor)) = linea.split_once('=') {
                if clave.trim() == "token" {
                    return valor_json(valor.trim(), "access_token");
                }
            }
        }
    }
    None
}

fn parsear_cuenta(json: &str) -> Option<(String, String)> {
    let nombre = valor_json(json, "displayName")?;
    let correo = valor_json(json, "emailAddress").unwrap_or_default();
    if nombre.trim().is_empty() && correo.trim().is_empty() {
        None
    } else {
        Some((nombre, correo))
    }
}

// Saca el valor de "clave":"valor" de un JSON sencillo, con escapes.
fn valor_json(json: &str, clave: &str) -> Option<String> {
    let patron = format!("\"{clave}\"");
    let pos = json.find(&patron)? + patron.len();
    let resto = json[pos..].trim_start();
    let resto = resto.strip_prefix(':')?.trim_start();
    let resto = resto.strip_prefix('"')?;
    let mut valor = String::new();
    let mut caracteres = resto.chars();
    while let Some(c) = caracteres.next() {
        match c {
            '"' => return Some(valor),
            '\\' => match caracteres.next()? {
                'n' => valor.push('\n'),
                't' => valor.push('\t'),
                'r' => valor.push('\r'),
                'u' => {
                    let hex: String = caracteres.by_ref().take(4).collect();
                    let codigo = u32::from_str_radix(&hex, 16).ok()?;
                    valor.push(char::from_u32(codigo).unwrap_or('?'));
                }
                otro => valor.push(otro),
            },
            otro => valor.push(otro),
        }
    }
    None
}

#[cfg(test)]
mod pruebas_cuenta {
    use super::*;

    #[test]
    fn cuenta_se_parsea() {
        let json = r#"{"user":{"displayName":"Jose Julian","emailAddress":"a@b.com"}}"#;
        assert_eq!(
            parsear_cuenta(json),
            Some(("Jose Julian".to_string(), "a@b.com".to_string()))
        );
        assert_eq!(parsear_cuenta("{}"), None);
    }

    #[test]
    fn token_se_extrae_solo_de_su_remoto() {
        let config = "[otro]\ntoken = {\"access_token\":\"malo\"}\n[oxido]\ntype = drive\ntoken = {\"access_token\":\"bueno\",\"expiry\":\"x\"}\n";
        assert_eq!(extraer_token(config, "oxido"), Some("bueno".to_string()));
        assert_eq!(extraer_token(config, "noesta"), None);
    }
}
