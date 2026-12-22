# Nucleos del emulador

## En Rust (preferidos)
- boytacean_libretro.so - Game Boy / Color / Advance (Rust)
- rustynes_libretro.so - NES (Rust)

## En C/C++ (respaldo, los mas probados)
- gambatte_libretro.so - Game Boy / Color
- mgba_libretro.so - Game Boy Advance
- mesen_libretro.so - NES
- bsnes_libretro.so - Super Nintendo
- genesis_plus_gx_libretro.so - Sega Genesis
- mupen64plus_next_libretro.so - Nintendo 64
- mednafen_psx_libretro.so - PlayStation 1
- ppsspp_libretro.so - PSP

Sin ROMs ni BIOS incluidos. Licencias GPL de cada nucleo.

## Cadena de respaldo y extension por sistema
Si el nucleo preferido no carga, se prueba el respaldo y se avisa por
consola cual se uso: Game Boy gambatte -> boytacean, NES rustynes ->
mesen. Game Boy va Gambatte primero porque Boytacean muestra glitch grafico en Pokemon; Boytacean queda de respaldo.
La extension depende del sistema: .so en Linux, .dll en Windows,
.dylib en macOS. Los nucleos se instalan solos desde el menu
Descargas (D), fila NUCLEOS, y solos al abrir la app si faltan
(con aviso en pantalla; se apaga en Nube (U) o con
nucleos_auto=no en config.txt): se bajan del buildbot oficial de
libretro a cores/, saltando los ya presentes. Tambien se pueden poner a mano en
cores/; si no hay ninguno, la app avisa y no crashea.

## Consolas pesadas / experimentales (nucleos reales)
- mednafen_wswan_libretro.so - WonderSwan (Beetle WonderSwan)
- xemu_libretro.so - Xbox (xemu, experimental; pide archivos del usuario en system/xemu/)
- cemu_libretro.so - Wii U (Cemu, experimental; keys.txt del usuario en system/Cemu/ solo para discos cifrados)
- vita3k_libretro.so - PS Vita (Vita3K, experimental; firmware del usuario en system/vita3k/)
- parallel_n64_libretro.so - Nintendo 64 (ParaLLEl N64)
- fbneo_libretro.so - Neo Geo / Arcade (FinalBurn Neo)
- virtualjaguar_libretro.so - Atari Jaguar (Virtual Jaguar)
- melonds_libretro.so - Nintendo DS, dolphin_libretro.so - GameCube/Wii,
  flycast_libretro.so - Dreamcast, yabause_libretro.so - Sega Saturn,
  mame_libretro.so - Arcade, mednafen_pce_libretro.so - PC Engine,
  citra_libretro.so - Nintendo 3DS, stella2014_libretro.so - Atari 2600,
  genesis_plus_gx_libretro.so - Genesis/Game Gear, play_libretro.so - PS2

## Temas
Apartado de temas con la tecla T en el carrusel: vintage pastel
(predeterminado), oscuro nocturno, Game Boy verde, vaporwave y claro
minimalista. La eleccion se guarda en config.txt (clave tema).
