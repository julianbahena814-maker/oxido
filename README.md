# Óxido

Emulador todo en uno escrito en Rust: una sola ventana, pantalla completa,
25 consolas clásicas con carrusel vintage, temas, portadas y guardado
como los emuladores de antes, pero rápido y sin menús eternos.

Óxido es un *frontend*: carga núcleos libretro existentes, no reescribe
cada consola. El código propio es Rust; los núcleos son proyectos
externos con sus propias licencias.

## Consolas (25)

Game Boy, Game Boy Advance, Nintendo Entertainment System,
Super Nintendo Entertainment System, Sega Genesis, Nintendo 64,
PlayStation, PlayStation Portable, Nintendo DS, Nintendo GameCube,
Nintendo Wii, Sega Dreamcast, Sega Saturn, Arcade (MAME), NEC PC Engine,
Nintendo 3DS, Atari 2600, Sega Game Gear, SNK Neo Geo, Bandai WonderSwan, PlayStation 2, Microsoft Xbox, Nintendo Wii U, PlayStation Vita y Atari Jaguar.

## Características

- Carrusel vintage con arte pixel de cada consola y 11 temas
  (`Ctrl+T` abre el menu de temas, o `T` + flechas para cambiar al
  instante; `T` sola no hace nada).
- Sección **Favoritos** a la izquierda del carrusel, con los juegos
  marcados de cualquier consola (Ctrl+F o Y del mando en el
  selector; se guardan en favoritos.txt).
- Selector de juegos con búsqueda al teclear, portadas de caja,
  año/género/desarrollador/jugadores y orden alfabético, aleatorio,
  famosos o multijugador (`Tab`).
- Guardado interno (SRAM/.srm y RTC) con autoguardado cada 10 s,
  respaldo `.bak` y 10 ranuras de save state por juego (`5` guardar,
  `8` cargar, flechas + `Enter`).
- Velocidad x1/x2/x3 (`1`/`2`/`3`), trucos locales (`C`),
  instrucciones en pantalla (`I`), español/inglés (`0`).
- Juegos en `.zip` se descomprimen en caché como en RetroArch
  (Arcade/MAME recibe el zip tal cual, como pide su núcleo).
- Rebobinar manteniendo `Borrar` (estados en memoria, limitado según
  el tamaño del estado; no disponible en consolas muy pesadas) y
  retomar donde quedaste al abrir (autoguardado al salir y cada 30 s;
  `4` reinicia de cero).
- Notas/guías propias por juego (`N`, se guardan en `notas/`),
  OCR de la pantalla con traducción EN->ES (`L`, motor ocrs en Rust;
  los modelos se descargan una sola vez a `ocr/`, solo letras
  latinas), accesibilidad (`G`: cámara lenta, filtros para
  daltonismo/alto contraste, remapeo total del mando).
- Retos entre amigos (`J`): todos arrancan del mismo estado y
  compiten por tiempo, marcas locales en `retos/`.
- Online beta (`P`): hospedar o unirse por IP en red local,
  sincronizando controles por TCP (mismo juego, núcleo y versión;
  sin rollback, se puede desincronizar si la red se atrasa).
- Completamente offline y local tras la descarga inicial de núcleos
  (y de los modelos OCR la primera vez que se usa `L`).

## Controles (teclado)

| Tecla | Botón |
|---|---|
| Flechas | Cruceta |
| `X` o `Espacio` | A |
| `Z` | B |
| `A` | Y |
| `S` | X |
| `Q` / `W` | L / R |
| `E` / `R` | L2 / R2 |
| `Enter` | Start |
| `Shift` izquierdo | Select |
| `Esc` | Salir del juego / cerrar |

## Compilar

Requiere Rust estable (rustup):

```bash
cargo build --release
./target/release/mi-emulador
```

Los núcleos libretro (`.so` en Linux, `.dll` en Windows) van en
`cores/` y los juegos en `juegos/<consola>/`. Las herramientas en
Rust de `src/bin/` buscan portadas, títulos, datos y trucos.

## Legal

Óxido **no incluye** juegos, ROMs, BIOS, firmware ni claves. Cada
quien usa sus propias copias y archivos. Algunos núcleos necesitan
archivos del sistema del usuario (por ejemplo Xbox en `system/xemu/`);
sin ellos, esa consola avisa y vuelve al selector.

## Créditos

- Arte de consolas: Libretro Dot-art, CC BY 4.0 (ver `arte/CREDITOS.md`).
- Icono y arte pixel alternativo: Pecas.
- Núcleos: sus respectivos proyectos libretro (ver `CORES.md`).

## Licencia

GPL-3.0-or-later para el código de Óxido (ver `LICENSE`). Los núcleos
externos conservan la licencia de cada proyecto.

- Temas **GPU ORIGINAL** (el primer GPU, planeta 2D) y **GPU SHADERS**: compute shader WGSL con wgpu (Vulkan/DX12/Metal), nebulosa procedural, planeta 3D por raymarching con reflexion, particulas y postproceso; sin GPU usa fondo procedural de CPU.
- **Trucos (C en juego)**: menu para activar/desactivar cada truco uno por uno; la eleccion se guarda por juego y se reaplica sola al abrirlo.
