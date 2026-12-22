# Carpeta system

Aqui pone el usuario sus propios archivos de consola. La app no incluye
ningun BIOS, firmware ni keys, y no los descarga.

- Xbox (xemu): en system/xemu/ van la boot ROM MCPX, la BIOS/flash ROM
  y la imagen de disco duro de tu propia Xbox. Sin eso el juego no carga
  y la app vuelve al selector con error.
- Wii U (Cemu): en system/Cemu/ va keys.txt solo para imagenes de disco
  cifradas (.wud/.wux). El homebrew .wuhb/.rpx no lo necesita.
- PS Vita (Vita3K): en system/vita3k/ van los paquetes de firmware
  .PUP oficiales de PlayStation. Sin firmware el juego carga pero no
  da imagen.
- WonderSwan (Beetle WonderSwan): no necesita archivos.
