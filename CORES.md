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
consola cual se uso: Game Boy boytacean -> gambatte, NES rustynes ->
mesen. Los demas no tienen respaldo.
La extension depende del sistema: .so en Linux, .dll en Windows,
.dylib en macOS. En otra maquina hay que poner los nucleos de ese
sistema en cores/; si no hay ninguno, la app avisa y no crashea.
