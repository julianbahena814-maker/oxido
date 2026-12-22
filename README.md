# Óxido

Emulador todo en uno escrito en Rust: una sola ventana, pantalla completa,
25 consolas clásicas con carrusel vintage, temas, portadas y guardado
como los emuladores de antes, pero rápido y sin menús eternos.

Óxido es un *frontend*: carga núcleos libretro existentes, no reescribe
cada consola. El código propio es Rust; los núcleos son proyectos
externos con sus propias licencias.

## Estado del proyecto: fase incompleta (beta)

Óxido está en **fase incompleta, tipo beta**: ya se puede usar, pero
todavía puede tener fallos, cosas a medio pulir y cambios de una
versión a otra. No se promete estabilidad total.

Se agradecen mucho los comentarios para mejorar y la gente que lo
pruebe: si lo descargas y algo falla, se ve raro o no funciona en tu
computadora, repórtalo en los *issues* del repo contando qué pasó,
en qué sistema (Linux o Windows) y con qué consola/juego. Las ideas
para mejorar también son bienvenidas.

## Capturas

Selector de juegos con caratula:

![Juegos con caratula](docs/capturas/juegos-caratula.png)

Juegos en carrusel:

![Juegos en carrusel](docs/capturas/juegos-carrusel.png)

El carrusel de consolas en sus 11 temas (`Ctrl+T` para cambiar):

| Pastel | Oscuro |
|---|---|
| <img src="docs/capturas/tema-vintage.png" width="420" alt="Tema Pastel"> | <img src="docs/capturas/tema-oscuro.png" width="420" alt="Tema Oscuro"> |
| **Game Boy Verde** | **Neón Rosa** |
| <img src="docs/capturas/tema-gameboy.png" width="420" alt="Tema Game Boy Verde"> | <img src="docs/capturas/tema-vaporwave.png" width="420" alt="Tema Neón Rosa"> |
| **Claro** | **Windows XP** |
| <img src="docs/capturas/tema-claro.png" width="420" alt="Tema Claro"> | <img src="docs/capturas/tema-xp.png" width="420" alt="Tema Windows XP"> |
| **Cristal** | **Negro Emo** |
| <img src="docs/capturas/tema-cristal.png" width="420" alt="Tema Cristal"> | <img src="docs/capturas/tema-darkfantasy.png" width="420" alt="Tema Negro Emo"> |
| **Óxido** | **Planeta Clásico** |
| <img src="docs/capturas/tema-ultra.png" width="420" alt="Tema Óxido"> | <img src="docs/capturas/tema-gpu-original.png" width="420" alt="Tema Planeta Clásico"> |
| **Planeta** | |
| <img src="docs/capturas/tema-gpu.png" width="420" alt="Tema Planeta"> | |

## Consolas (25)

Game Boy, Game Boy Advance, Nintendo Entertainment System,
Super Nintendo Entertainment System, Sega Genesis, Nintendo 64,
PlayStation, PlayStation Portable, Nintendo DS, Nintendo GameCube,
Nintendo Wii, Sega Dreamcast, Sega Saturn, Arcade (MAME), NEC PC Engine,
Nintendo 3DS, Atari 2600, Sega Game Gear, SNK Neo Geo, Bandai WonderSwan, PlayStation 2, Microsoft Xbox, Nintendo Wii U, PlayStation Vita y Atari Jaguar.

## Características

- Carrusel con arte pixel de cada consola y 11 temas (el
  predeterminado en instalación limpia es **GAME BOY VERDE**)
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
  instrucciones en pantalla (`I`, con la sección multijugador:
  mandos detectados J1-J4), español/inglés (`0`).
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
`cores/` y se instalan solos desde Descargas (D), fila NÚCLEOS.
Los juegos van en `juegos/<consola>/`. Las herramientas en
Rust de `src/bin/` buscan portadas, títulos, datos y trucos.

## Instalar (paquete)

Linux: descomprime `Oxido-linux-x64.tar.gz`, entra a la carpeta
`Oxido` y corre `./instalar.sh` (instala en `~/.local/share/oxido`
sin sudo y crea el acceso en el menú de aplicaciones), o corre
`./oxido` directo desde la carpeta. Windows: descomprime
`Oxido-windows-x64.zip` y corre `instalar.ps1`, o `oxido.exe`
directo. El paquete trae solo el emulador: sin juegos, sin
guardados y sin núcleos; al abrir, Descargas (D) → NÚCLEOS los baja e
instala solos en `cores/` (ver `CORES.md`). Tus juegos van en
`juegos/<consola>/`.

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

- Temas **PLANETA CLASICO** (planeta 2D) y **PLANETA**: compute shader WGSL con wgpu (Vulkan/DX12/Metal), nebulosa procedural, planeta 3D por raymarching con reflexion, particulas y postproceso; sin GPU usa fondo procedural de CPU.
- **Trucos (C en juego)**: menu para activar/desactivar cada truco uno por uno; la eleccion se guarda por juego y se reaplica sola al abrirlo.

## Opciones por núcleo, nube y logros

- **Opciones del núcleo** (`O` dentro del juego): las opciones propias
  de cada núcleo libretro (resolución interna, región, paleta, etc.)
  con flechas + izquierda/derecha. Se guardan por núcleo en
  `opciones_nucleo.txt`; algunas aplican al reabrir el juego.
- **Nube Google Drive** (`U` en el carrusel): con
  [rclone](https://rclone.org) (gratis), cada quien inicia sesión con
  su propia cuenta de Google (OAuth en el navegador; Óxido nunca ve la
  contraseña). Subir/bajar es explícito y nunca borra nada: guardados,
  notas, retos, favoritos, recientes y opciones de núcleo, en la
  carpeta `Oxido` de tu Drive. El remoto `oxido` se crea con scope
  `drive.file`, así que solo puede tocar los archivos que la propia
  app sube. El panel muestra con qué cuenta se inició sesión
  (nombre y correo) para confirmar que es la tuya.
- **Contador anónimo** (automático, se apaga en `U`): al abrir, la
  app manda una sola petición en su vida que suma 1 a un contador
  gratuito, sin nombre, correo ni identificador y sin preguntar.
  Activarlo requiere la cuenta gratuita del dueño en CounterAPI;
  ver `CONTADOR.md`.
- **Orden de consolas**: el orden original es por fama (PS2, DS,
  Game Boy, PS1, Wii... Jaguar al final), con las consolas sin juegos
  después de las que sí tienen. En el menú `O` se reordena a gusto y
  `R` restablece el orden por fama.
- **Logros RetroAchievements** (`T` dentro del juego): con
  [rcheevos](https://github.com/RetroAchievements/rcheevos) 12.5
  (externo, MIT; ver `externo/rcheevos/LICENSE`). Cada quien entra con
  su cuenta de RetroAchievements; la contraseña nunca se guarda, solo
  el token en `logros.txt`. El juego se identifica por su hash y los
  logros se evalúan leyendo la memoria del núcleo. Modo **softcore**
  siempre, porque Óxido tiene trucos, rebobinar y estados. RA no
  tiene logros para PS Vita ni Neo Geo AES.
