// Recolecta los titulos de los juegos sin extension y los guarda
// en titulos/<consola>.txt, uno por linea.
// Uso: cargo run --release --bin titulos
fn main() {
    std::fs::create_dir_all("titulos").ok();
    let consolas = ["gameboy", "gba", "nes", "snes", "genesis", "n64", "psx", "psp"];
    for consola in consolas {
        let ruta = format!("juegos/{consola}");
        let Ok(entradas) = std::fs::read_dir(&ruta) else { continue };
        let mut titulos: Vec<String> = entradas
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| !n.starts_with('.'))
            .map(|n| n.rsplit_once('.').map(|(s, _)| s.to_string()).unwrap_or(n))
            .collect();
        titulos.sort();
        let destino = format!("titulos/{consola}.txt");
        std::fs::write(&destino, titulos.join("\n")).ok();
        println!("{consola}: {} titulos -> {destino}", titulos.len());
    }
}
