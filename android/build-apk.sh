#!/usr/bin/env bash
# Arma Oxido-android.apk sin Gradle: cargo (Rust arm64) + javac + d8
# + aapt2 + zipalign + apksigner (firma debug). Requiere el SDK/NDK
# en ~/android-sdk (ver README.md).
set -euo pipefail
cd "$(dirname "$0")"
SDK="${ANDROID_HOME:-$HOME/android-sdk}"
NDK="$(ls -d "$SDK"/ndk/* | sort -V | tail -1)"
BT="$(ls -d "$SDK"/build-tools/* | sort -V | tail -1)"
PLAT="$(ls -d "$SDK"/platforms/android-* | sort -V | tail -1)"
CLANG="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang"
SALIDA="${1:-$HOME/Descargas/Oxido-android.apk}"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "== Assets (arte + nucleos ligeros) =="
mkdir -p app/src/main/assets/cores app/src/main/assets/arte app/src/main/res/drawable
for c in ps2 nds gameboy psx wii gba psp 3ds nes snes atari2600 n64 genesis xbox gamecube vita wiiu gamegear dreamcast saturn pce neogeo wonderswan jaguar; do
    [ -f "app/src/main/assets/arte/$c.png" ] || cp "../arte/$c.png" "app/src/main/assets/arte/$c.png"
done
[ -f app/src/main/assets/arte/arcade.png ] || cp ../arte/mame.png app/src/main/assets/arte/arcade.png
[ -f app/src/main/res/drawable/icono.png ] || cp ../arte/icono.png app/src/main/res/drawable/icono.png
for c in gambatte mgba rustynes genesis_plus_gx snes9x stella2014 mednafen_pce mednafen_wswan melonds mednafen_psx; do
    if [ ! -f "app/src/main/assets/cores/${c}_libretro_android.so" ]; then
        curl -sL -o "/tmp/${c}.zip" "https://buildbot.libretro.com/nightly/android/latest/arm64-v8a/${c}_libretro_android.so.zip"
        unzip -qo "/tmp/${c}.zip" -d app/src/main/assets/cores
    fi
done

echo "== Rust arm64 ="
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CLANG"
export CC_aarch64_linux_android="$CLANG"
"$HOME/.cargo/bin/cargo" build --release --manifest-path rust/Cargo.toml \
    --target aarch64-linux-android
SO="rust/target/aarch64-linux-android/release/liboxido_android.so"

echo "== Java =="
mkdir -p "$TMP/clases" "$TMP/dex"
javac --release 17 -cp "$PLAT/android.jar" -d "$TMP/clases" \
    app/src/main/java/com/oxido/emulador/*.java
"$BT/d8" --lib "$PLAT/android.jar" --output "$TMP/dex" \
    $(find "$TMP/clases" -name '*.class')

echo "== APK =="
mkdir -p "$TMP/res"
"$BT/aapt2" compile --dir app/src/main/res -o "$TMP/res.zip"
"$BT/aapt2" link -o "$TMP/base.apk" -I "$PLAT/android.jar" \
    --manifest app/src/main/AndroidManifest.xml \
    -A app/src/main/assets "$TMP/res.zip" \
    --min-sdk-version 26 --target-sdk-version 35 \
    --version-code 1 --version-name 0.1.0
mkdir -p "$TMP/lib/arm64-v8a"
cp "$SO" "$TMP/lib/arm64-v8a/"
cp "$TMP/dex/classes.dex" "$TMP/"
(cd "$TMP" && zip -q base.apk classes.dex lib/arm64-v8a/liboxido_android.so)
"$BT/zipalign" -f 4 "$TMP/base.apk" "$TMP/alineado.apk"
if [ ! -f debug.keystore ]; then
    keytool -genkeypair -keystore debug.keystore -storepass android \
        -keypass android -alias oxido -keyalg RSA -keysize 2048 \
        -validity 10000 -dname "CN=Oxido Debug" >/dev/null 2>&1
fi
mkdir -p "$(dirname "$SALIDA")"
"$BT/apksigner" sign --ks debug.keystore --ks-pass pass:android \
    --key-pass pass:android --out "$SALIDA" "$TMP/alineado.apk"
"$BT/apksigner" verify "$SALIDA"
ls -lh "$SALIDA"
echo "APK listo: $SALIDA"
