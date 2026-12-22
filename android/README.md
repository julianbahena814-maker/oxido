# Oxido para Android

Primera version movil: APK instalable con carrusel tactil de las 25
consolas, lista de juegos por consola y controles en pantalla
(cruceta, A/B/X/Y, L/R, SELECT/START) con sonido.

El motor es el mismo Rust de escritorio: android/rust/src/juego.rs,
rutas.rs y juego/sonido.rs son symlinks a src/, expuestos por JNI
a una interfaz Java minima (sin Gradle). En Android el sonido va
por buffer a 48 kHz hacia AudioTrack y el render de hardware queda
apagado (nucleos por software); el resto del motor no cambia.

Nucleos: 10 ligeros van dentro del APK (Game Boy, GBA, NES, SNES,
Genesis, Atari 2600, PC Engine, WonderSwan, DS y PS1) y los demas
se bajan solos del buildbot de libretro al abrir esa consola.
Sin ROMs ni BIOS en el APK.

Juegos: boton "+ Agregar juegos" en cada consola (copia las ROMs a
Android/data/com.oxido.emulador/files/juegos/<consola>), o copiar
por USB a esa carpeta, o a Documentos/Oxido/juegos/<consola>.

## Compilar

Requiere SDK/NDK en ~/android-sdk y target aarch64-linux-android:

    sdkmanager "platform-tools" "platforms;android-35" "build-tools;35.0.0" "ndk;27.2.12479018"
    rustup target add aarch64-linux-android
    ./android/build-apk.sh   # deja ~/Descargas/Oxido-android.apk

Firma debug: para probar en el telefono, no para Play Store.
