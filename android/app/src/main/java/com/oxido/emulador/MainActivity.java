package com.oxido.emulador;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.content.res.Configuration;
import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioTrack;
import android.net.Uri;
import android.os.Bundle;
import android.os.Environment;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.HorizontalScrollView;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

// Oxido Android v1: carrusel tactil de las 25 consolas, lista de
// juegos por consola y juego con controles en pantalla. El motor es
// el mismo Rust de escritorio via JNI (Nativo).
public class MainActivity extends Activity {
    // nombre, carpeta, nucleos en orden de preferencia
    static final String[][] CONSOLAS = {
        {"PlayStation 2", "ps2", "play"},
        {"Nintendo DS", "nds", "melonds"},
        {"Game Boy", "gameboy", "gambatte", "boytacean"},
        {"PlayStation", "psx", "mednafen_psx"},
        {"Nintendo Wii", "wii", "dolphin"},
        {"Game Boy Advance", "gba", "mgba"},
        {"PlayStation Portable", "psp", "ppsspp"},
        {"Nintendo 3DS", "3ds", "citra"},
        {"NES", "nes", "rustynes", "mesen", "fceumm"},
        {"Super Nintendo", "snes", "snes9x", "bsnes"},
        {"Atari 2600", "atari2600", "stella2014"},
        {"Nintendo 64", "n64", "parallel_n64", "mupen64plus_next"},
        {"Sega Genesis", "genesis", "genesis_plus_gx"},
        {"Arcade", "arcade", "fbneo", "mame"},
        {"Microsoft Xbox", "xbox", "xemu"},
        {"GameCube", "gamecube", "dolphin"},
        {"PlayStation Vita", "vita", "vita3k"},
        {"Wii U", "wiiu", "cemu"},
        {"Game Gear", "gamegear", "genesis_plus_gx"},
        {"Dreamcast", "dreamcast", "flycast"},
        {"Sega Saturn", "saturn", "yabause"},
        {"PC Engine", "pce", "mednafen_pce"},
        {"Neo Geo", "neogeo", "fbneo", "mame"},
        {"WonderSwan", "wonderswan", "mednafen_wswan"},
        {"Atari Jaguar", "jaguar", "virtualjaguar", "mame"},
    };
    // Tema Planeta: espacio azul/morado con anillo dorado, como escritorio.
    static final int FONDO = 0xFF0B1026, FONDO2 = 0xFF241243, TARJETA = 0xFF1E2547,
        TARJETA2 = 0xFF33205E, TEXTO = 0xFFF5EFE0, SUAVE = 0xFFB9BEDD,
        ACENTO = 0xFFE8A33D, ACENTO2 = 0xFFF2C14E, OSCURO = 0xFF1A1206;

    File base;           // .../Android/data/com.oxido.emulador/files
    File dirCores;       // memoria interna: dlopen no funciona desde sdcard
    String[] consolaActual;
    VistaJuego vistaJuego;
    volatile boolean jugando = false;
    Thread hiloJuego, hiloAudio;
    AudioTrack pista;
    static final int PEDIR_JUEGOS = 7;

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        File ext = getExternalFilesDir(null);
        base = ext != null ? ext : getFilesDir();
        dirCores = new File(getFilesDir(), "cores");
        dirCores.mkdirs();
        for (String d : new String[]{"system", "guardados", "cache/zip"}) {
            new File(base, d).mkdirs();
        }
        for (String[] c : CONSOLAS) new File(base, "juegos/" + c[1]).mkdirs();
        extraerNucleosIncluidos();
        mostrarCarrusel();
    }

    // Los nucleos ligeros vienen en el APK (assets/cores) para jugar
    // de inmediato; el resto se baja solo al abrir esa consola.
    void extraerNucleosIncluidos() {
        new Thread(() -> {
            try {
                String[] lista = getAssets().list("cores");
                if (lista == null) return;
                for (String nombre : lista) {
                    File destino = new File(dirCores, nombre);
                    if (destino.exists() && destino.length() > 0) continue;
                    try (InputStream in = getAssets().open("cores/" + nombre);
                         OutputStream out = new FileOutputStream(destino)) {
                        byte[] buf = new byte[65536];
                        int n;
                        while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
                    }
                }
            } catch (Exception ignored) {}
        }).start();
    }

    int dp(float v) { return (int) (v * getResources().getDisplayMetrics().density); }

    void pantallaCompleta() {
        getWindow().getDecorView().setSystemUiVisibility(
            View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
            | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
    }


    // ---------- Estilo Planeta ----------
    GradientDrawable degradado(int[] colores, float radioDp) {
        GradientDrawable g = new GradientDrawable(
            GradientDrawable.Orientation.TL_BR, colores);
        g.setCornerRadius(dp(radioDp));
        return g;
    }

    GradientDrawable fondoTarjeta() {
        GradientDrawable g = degradado(new int[]{TARJETA, TARJETA2}, 22);
        g.setStroke(dp(2), 0x66E8A33D);
        return g;
    }

    boolean esVertical() {
        return getResources().getConfiguration().orientation
            == Configuration.ORIENTATION_PORTRAIT;
    }

    LinearLayout raizBase() {
        LinearLayout raiz = new LinearLayout(this);
        raiz.setOrientation(LinearLayout.VERTICAL);
        raiz.setBackground(degradado(new int[]{FONDO, FONDO2, 0xFF090B18}, 0));
        return raiz;
    }

    TextView texto(String s, float sp, int color, boolean negrita) {
        TextView t = new TextView(this);
        t.setText(s);
        t.setTextSize(sp);
        t.setTextColor(color);
        if (negrita) t.setTypeface(Typeface.DEFAULT_BOLD);
        return t;
    }

    Bitmap arteDe(String slug) {
        try (InputStream in = getAssets().open("arte/" + slug + ".png")) {
            return BitmapFactory.decodeStream(in);
        } catch (Exception e) {
            return null;
        }
    }

    LinearLayout encabezado() {
        LinearLayout fila = new LinearLayout(this);
        fila.setOrientation(LinearLayout.HORIZONTAL);
        fila.setGravity(Gravity.CENTER);
        fila.setPadding(0, dp(16), 0, dp(2));
        ImageView icono = new ImageView(this);
        icono.setLayoutParams(new LinearLayout.LayoutParams(dp(46), dp(46)));
        Bitmap bmp = arteDe("icono");
        if (bmp != null) icono.setImageBitmap(bmp);
        fila.addView(icono);
        TextView titulo = texto("  ÓXIDO", 34, ACENTO2, true);
        titulo.setLetterSpacing(0.18f);
        fila.addView(titulo);
        return fila;
    }

    LinearLayout tarjetaConsola(String[] c) {
        LinearLayout tarjeta = new LinearLayout(this);
        tarjeta.setOrientation(LinearLayout.VERTICAL);
        tarjeta.setGravity(Gravity.CENTER_HORIZONTAL);
        tarjeta.setBackground(fondoTarjeta());
        tarjeta.setElevation(dp(6));
        tarjeta.setPadding(dp(14), dp(14), dp(14), dp(12));
        ImageView arte = new ImageView(this);
        arte.setScaleType(ImageView.ScaleType.FIT_CENTER);
        Bitmap bmp = arteDe(c[1]);
        if (bmp != null) arte.setImageBitmap(bmp);
        tarjeta.addView(arte, new LinearLayout.LayoutParams(-1, 0, 1));
        TextView nombre = texto(c[0], 17, TEXTO, true);
        nombre.setGravity(Gravity.CENTER);
        nombre.setMaxLines(2);
        nombre.setPadding(0, dp(10), 0, 0);
        tarjeta.addView(nombre);
        int n = listarJuegos(c[1]).size();
        TextView cuantos = texto(n == 0 ? "sin juegos todavía" : n + " juego(s)",
                                 14, ACENTO, false);
        cuantos.setGravity(Gravity.CENTER);
        tarjeta.addView(cuantos);
        tarjeta.setOnClickListener(v -> mostrarJuegos(c));
        return tarjeta;
    }

    // ---------- Carrusel de consolas ----------
    void mostrarCarrusel() {
        detenerJuego();
        consolaActual = null;
        vistaJuego = null;
        pantallaCompleta();
        LinearLayout raiz = raizBase();
        raiz.addView(encabezado());
        TextView sub = texto("25 consolas · toca una para ver tus juegos", 15, SUAVE, false);
        sub.setGravity(Gravity.CENTER);
        sub.setPadding(dp(16), dp(2), dp(16), dp(6));
        raiz.addView(sub);
        if (esVertical()) {
            // Vertical: cuadricula de 2 columnas que baja.
            ScrollView scroll = new ScrollView(this);
            LinearLayout columna = new LinearLayout(this);
            columna.setOrientation(LinearLayout.VERTICAL);
            columna.setPadding(dp(14), dp(10), dp(14), dp(18));
            for (int i = 0; i < CONSOLAS.length; i += 2) {
                LinearLayout fila = new LinearLayout(this);
                fila.setOrientation(LinearLayout.HORIZONTAL);
                for (int j = i; j < Math.min(i + 2, CONSOLAS.length); j++) {
                    LinearLayout tarjeta = tarjetaConsola(CONSOLAS[j]);
                    LinearLayout.LayoutParams lp =
                        new LinearLayout.LayoutParams(0, dp(215), 1);
                    lp.setMargins(dp(6), dp(6), dp(6), dp(6));
                    fila.addView(tarjeta, lp);
                }
                if (i + 1 >= CONSOLAS.length) {
                    fila.addView(new View(this),
                        new LinearLayout.LayoutParams(0, dp(215), 1));
                }
                columna.addView(fila);
            }
            scroll.addView(columna);
            raiz.addView(scroll, new LinearLayout.LayoutParams(-1, -1));
        } else {
            // Horizontal: carrusel que se desliza de lado.
            HorizontalScrollView scroll = new HorizontalScrollView(this);
            LinearLayout fila = new LinearLayout(this);
            fila.setOrientation(LinearLayout.HORIZONTAL);
            fila.setPadding(dp(16), dp(14), dp(16), dp(18));
            for (String[] c : CONSOLAS) {
                LinearLayout tarjeta = tarjetaConsola(c);
                LinearLayout.LayoutParams lp =
                    new LinearLayout.LayoutParams(dp(200), -1);
                lp.setMargins(dp(8), 0, dp(8), 0);
                fila.addView(tarjeta, lp);
            }
            scroll.addView(fila);
            raiz.addView(scroll, new LinearLayout.LayoutParams(-1, -1));
        }
        setContentView(raiz);
    }

    List<File> listarJuegos(String carpeta) {
        Map<String, File> porNombre = new HashMap<>();
        File[] carpetas = {
            new File(base, "juegos/" + carpeta),
            new File(Environment.getExternalStorageDirectory(), "Documents/Oxido/juegos/" + carpeta),
            new File(Environment.getExternalStorageDirectory(), "Documentos/Oxido/juegos/" + carpeta),
        };
        for (File dir : carpetas) {
            File[] archivos = dir.listFiles();
            if (archivos == null) continue;
            for (File f : archivos) {
                if (f.isFile() && !f.getName().startsWith(".")
                        && !porNombre.containsKey(f.getName().toLowerCase())) {
                    porNombre.put(f.getName().toLowerCase(), f);
                }
            }
        }
        List<File> lista = new ArrayList<>(porNombre.values());
        Collections.sort(lista, (a, b) -> a.getName().compareToIgnoreCase(b.getName()));
        return lista;
    }

    // ---------- Lista de juegos ----------
    void mostrarJuegos(String[] consola) {
        detenerJuego();
        vistaJuego = null;
        consolaActual = consola;
        pantallaCompleta();
        LinearLayout raiz = raizBase();
        Button atras = boton("← Consolas");
        atras.setSingleLine(true);
        atras.setOnClickListener(v -> mostrarCarrusel());
        ImageView arte = new ImageView(this);
        arte.setScaleType(ImageView.ScaleType.FIT_CENTER);
        Bitmap bmp = arteDe(consola[1]);
        if (bmp != null) arte.setImageBitmap(bmp);
        LinearLayout.LayoutParams lpArte = new LinearLayout.LayoutParams(dp(44), dp(44));
        TextView titulo = texto(consola[0], 23, TEXTO, true);
        titulo.setSingleLine(true);
        titulo.setEllipsize(android.text.TextUtils.TruncateAt.END);
        Button agregar = boton("+ Agregar juegos");
        agregar.setSingleLine(true);
        agregar.setOnClickListener(v -> {
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            i.setType("*/*");
            i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            startActivityForResult(i, PEDIR_JUEGOS);
        });
        if (esVertical()) {
            // Vertical: dos filas para que nada se corte a la derecha.
            // Fila 1: Consolas y Agregar juegos; fila 2: icono y titulo.
            LinearLayout barra = new LinearLayout(this);
            barra.setOrientation(LinearLayout.VERTICAL);
            barra.setPadding(dp(14), dp(14), dp(14), dp(10));
            LinearLayout filaBotones = new LinearLayout(this);
            filaBotones.setOrientation(LinearLayout.HORIZONTAL);
            filaBotones.setGravity(Gravity.CENTER_VERTICAL);
            filaBotones.addView(atras);
            filaBotones.addView(new View(this),
                                new LinearLayout.LayoutParams(0, 1, 1));
            filaBotones.addView(agregar);
            barra.addView(filaBotones);
            LinearLayout filaTitulo = new LinearLayout(this);
            filaTitulo.setOrientation(LinearLayout.HORIZONTAL);
            filaTitulo.setGravity(Gravity.CENTER_VERTICAL);
            filaTitulo.setPadding(0, dp(10), 0, 0);
            lpArte.setMargins(0, 0, dp(8), 0);
            filaTitulo.addView(arte, lpArte);
            filaTitulo.addView(titulo, new LinearLayout.LayoutParams(0, -2, 1));
            barra.addView(filaTitulo);
            raiz.addView(barra);
        } else {
            // Horizontal: una fila, sobra ancho.
            LinearLayout barra = new LinearLayout(this);
            barra.setOrientation(LinearLayout.HORIZONTAL);
            barra.setGravity(Gravity.CENTER_VERTICAL);
            barra.setPadding(dp(14), dp(14), dp(14), dp(10));
            barra.addView(atras);
            lpArte.setMargins(dp(12), 0, dp(4), 0);
            barra.addView(arte, lpArte);
            barra.addView(titulo, new LinearLayout.LayoutParams(0, -2, 1));
            barra.addView(agregar);
            raiz.addView(barra);
        }

        List<File> juegos = listarJuegos(consola[1]);
        if (juegos.isEmpty()) {
            LinearLayout tarjeta = new LinearLayout(this);
            tarjeta.setOrientation(LinearLayout.VERTICAL);
            tarjeta.setBackground(fondoTarjeta());
            tarjeta.setElevation(dp(6));
            tarjeta.setPadding(dp(24), dp(24), dp(24), dp(24));
            TextView vacio = texto("No hay juegos de " + consola[0] + " todavía.\n\n"
                + "Pica «+ Agregar juegos» y elige tus ROMs, o cópialas por USB a:\n"
                + base.getAbsolutePath() + "/juegos/" + consola[1], 16, TEXTO, false);
            tarjeta.addView(vacio);
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, -2);
            lp.setMargins(dp(18), dp(14), dp(18), dp(18));
            raiz.addView(tarjeta, lp);
        } else {
            ScrollView scroll = new ScrollView(this);
            LinearLayout columna = new LinearLayout(this);
            columna.setOrientation(LinearLayout.VERTICAL);
            columna.setPadding(dp(18), dp(6), dp(18), dp(18));
            for (File juego : juegos) {
                LinearLayout fila = new LinearLayout(this);
                fila.setOrientation(LinearLayout.HORIZONTAL);
                fila.setGravity(Gravity.CENTER_VERTICAL);
                fila.setBackground(fondoTarjeta());
                fila.setElevation(dp(4));
                fila.setPadding(dp(20), dp(16), dp(20), dp(16));
                TextView nombre = texto(
                    juego.getName().replaceFirst("\\.[^.]+$", ""), 18, TEXTO, true);
                fila.addView(nombre, new LinearLayout.LayoutParams(0, -2, 1));
                fila.addView(texto("▶", 20, ACENTO2, true));
                fila.setOnClickListener(v -> lanzar(consola, juego));
                LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, -2);
                lp.setMargins(0, dp(6), 0, dp(6));
                columna.addView(fila, lp);
            }
            scroll.addView(columna);
            raiz.addView(scroll, new LinearLayout.LayoutParams(-1, -1));
        }
        setContentView(raiz);
    }

    Button boton(String texto) {
        Button b = new Button(this);
        b.setText(texto);
        b.setAllCaps(false);
        b.setTypeface(Typeface.DEFAULT_BOLD);
        b.setTextColor(OSCURO);
        b.setBackground(degradado(new int[]{ACENTO2, ACENTO}, 999));
        b.setElevation(dp(4));
        b.setPadding(dp(18), dp(10), dp(18), dp(10));
        return b;
    }

    @Override protected void onActivityResult(int pedido, int resultado, Intent datos) {
        super.onActivityResult(pedido, resultado, datos);
        if (pedido != PEDIR_JUEGOS || resultado != RESULT_OK || datos == null) return;
        List<Uri> uris = new ArrayList<>();
        if (datos.getClipData() != null) {
            for (int i = 0; i < datos.getClipData().getItemCount(); i++) {
                uris.add(datos.getClipData().getItemAt(i).getUri());
            }
        } else if (datos.getData() != null) {
            uris.add(datos.getData());
        }
        new Thread(() -> {
            int copiados = 0;
            for (Uri uri : uris) {
                String nombre = nombreDeUri(uri);
                if (nombre == null) continue;
                File destino = new File(base, "juegos/" + consolaActual[1] + "/" + nombre);
                try (InputStream in = getContentResolver().openInputStream(uri);
                     OutputStream out = new FileOutputStream(destino)) {
                    byte[] buf = new byte[65536];
                    int n;
                    while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
                    copiados++;
                } catch (Exception ignored) {}
            }
            int total = copiados;
            runOnUiThread(() -> {
                Toast.makeText(this, total + " juego(s) agregados", Toast.LENGTH_SHORT).show();
                mostrarJuegos(consolaActual);
            });
        }).start();
    }

    String nombreDeUri(Uri uri) {
        try (android.database.Cursor c = getContentResolver().query(uri, null, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                int i = c.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME);
                if (i >= 0) return c.getString(i);
            }
        } catch (Exception ignored) {}
        String ultimo = uri.getLastPathSegment();
        return ultimo == null ? null : new File(ultimo).getName();
    }

    // ---------- Nucleo: incluido o descarga sola ----------
    File nucleoListo(String[] consola) {
        for (int i = 2; i < consola.length; i++) {
            File f = new File(dirCores, consola[i] + "_libretro_android.so");
            if (f.exists() && f.length() > 0) return f;
        }
        return null;
    }

    void lanzar(String[] consola, File juego) {
        File nucleo = nucleoListo(consola);
        if (nucleo != null) {
            jugar(consola, nucleo, juego);
            return;
        }
        AlertDialog dialogo = new AlertDialog.Builder(this)
            .setTitle("Instalando núcleo")
            .setMessage("Bajando el emulador de " + consola[0] + "…")
            .setCancelable(false).create();
        dialogo.show();
        new Thread(() -> {
            File bajado = null;
            String error = null;
            for (int i = 2; i < consola.length && bajado == null; i++) {
                try { bajado = bajarNucleo(consola[i]); }
                catch (Exception e) { error = e.getMessage(); }
            }
            File listo = bajado;
            String fallo = error;
            runOnUiThread(() -> {
                dialogo.dismiss();
                if (listo != null) jugar(consola, listo, juego);
                else Toast.makeText(this, "No se pudo bajar el núcleo de "
                    + consola[0] + (fallo != null ? ": " + fallo : ""), Toast.LENGTH_LONG).show();
            });
        }).start();
    }

    File bajarNucleo(String nombre) throws Exception {
        String url = "https://buildbot.libretro.com/nightly/android/latest/arm64-v8a/"
            + nombre + "_libretro_android.so.zip";
        HttpURLConnection con = (HttpURLConnection) new URL(url).openConnection();
        con.setConnectTimeout(20000);
        con.setReadTimeout(60000);
        if (con.getResponseCode() != 200) throw new Exception("HTTP " + con.getResponseCode());
        File destino = new File(dirCores, nombre + "_libretro_android.so");
        try (ZipInputStream zip = new ZipInputStream(con.getInputStream())) {
            ZipEntry entrada;
            while ((entrada = zip.getNextEntry()) != null) {
                if (!entrada.getName().endsWith(".so")) continue;
                try (OutputStream out = new FileOutputStream(destino)) {
                    byte[] buf = new byte[65536];
                    int n;
                    while ((n = zip.read(buf)) > 0) out.write(buf, 0, n);
                }
                return destino;
            }
        }
        throw new Exception("el zip no traía núcleo");
    }

    // ---------- Juego ----------
    void jugar(String[] consola, File nucleo, File juego) {
        String error = Nativo.cargar(nucleo.getAbsolutePath(), juego.getAbsolutePath(),
                                     base.getAbsolutePath());
        if (error != null) {
            Toast.makeText(this, "No cargó: " + error, Toast.LENGTH_LONG).show();
            return;
        }
        vistaJuego = new VistaJuego(this);
        setContentView(vistaJuego);
        pantallaCompleta();
        jugando = true;
        hiloJuego = new Thread(this::bucleJuego);
        hiloJuego.start();
        hiloAudio = new Thread(this::bucleAudio);
        hiloAudio.start();
    }

    void bucleJuego() {
        int[] buf = new int[1920 * 1080];
        int[] dims = new int[2];
        long siguiente = System.nanoTime();
        while (jugando) {
            double fps = Nativo.fps();
            long paso = (long) (1_000_000_000.0 / fps);
            Nativo.correrFrame(buf, dims);
            if (dims[0] > 0 && dims[1] > 0 && vistaJuego != null) {
                vistaJuego.ponerFrame(buf, dims[0], dims[1]);
            }
            siguiente += paso;
            long espera = siguiente - System.nanoTime();
            if (espera > 0) {
                try { Thread.sleep(espera / 1_000_000, (int) (espera % 1_000_000)); }
                catch (InterruptedException ignored) {}
            } else {
                siguiente = System.nanoTime();
            }
        }
    }

    void bucleAudio() {
        int min = AudioTrack.getMinBufferSize(48000, AudioFormat.CHANNEL_OUT_STEREO,
                                              AudioFormat.ENCODING_PCM_16BIT);
        pista = new AudioTrack.Builder()
            .setAudioAttributes(new AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_GAME)
                .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
            .setAudioFormat(new AudioFormat.Builder()
                .setSampleRate(48000)
                .setChannelMask(AudioFormat.CHANNEL_OUT_STEREO)
                .setEncoding(AudioFormat.ENCODING_PCM_16BIT).build())
            .setBufferSizeInBytes(Math.max(min, 48000))
            .build();
        pista.play();
        while (jugando) {
            short[] muestras = Nativo.audio(4800);
            if (muestras != null && muestras.length > 0) {
                pista.write(muestras, 0, muestras.length);
            } else {
                try { Thread.sleep(8); } catch (InterruptedException ignored) {}
            }
        }
        pista.stop();
        pista.release();
        pista = null;
    }

    void detenerJuego() {
        if (!jugando) return;
        jugando = false;
        try { if (hiloJuego != null) hiloJuego.join(500); } catch (Exception ignored) {}
        try { if (hiloAudio != null) hiloAudio.join(500); } catch (Exception ignored) {}
        Nativo.cerrar();
    }

    @Override public void onConfigurationChanged(Configuration nueva) {
        super.onConfigurationChanged(nueva);
        pantallaCompleta();
        if (jugando) {
            if (vistaJuego != null) vistaJuego.invalidate();
        } else if (consolaActual != null) {
            mostrarJuegos(consolaActual);
        } else {
            mostrarCarrusel();
        }
    }

    @Override public void onBackPressed() {
        if (jugando && consolaActual != null) {
            mostrarJuegos(consolaActual);
        } else if (consolaActual != null && vistaJuego == null) {
            consolaActual = null;
            mostrarCarrusel();
        } else {
            super.onBackPressed();
        }
    }

    @Override protected void onPause() {
        super.onPause();
        // Al salir de la app el juego se cierra guardando SRAM.
        if (jugando) {
            String[] c = consolaActual;
            detenerJuego();
            vistaJuego = null;
            if (c != null) mostrarJuegos(c);
        }
    }

    // Vista del juego: frame escalado + controles tactiles.
    // Bits RetroPad: B0 Y1 SELECT2 START3 ARRIBA4 ABAJO5 IZQ6 DER7 A8 X9 L10 R11
    class VistaJuego extends View {
        Bitmap bitmap;
        final Paint pintura = new Paint();
        final Map<Integer, Integer> dedos = new HashMap<>(); // pointerId -> mascara
        final List<RectF> zonas = new ArrayList<>();
        final List<Integer> bits = new ArrayList<>();
        final List<String> etiquetas = new ArrayList<>();
        RectF zonaMenu;

        VistaJuego(android.content.Context ctx) {
            super(ctx);
            pintura.setFilterBitmap(false);
        }

        synchronized void ponerFrame(int[] buf, int ancho, int alto) {
            if (bitmap == null || bitmap.getWidth() != ancho || bitmap.getHeight() != alto) {
                bitmap = Bitmap.createBitmap(ancho, alto, Bitmap.Config.ARGB_8888);
            }
            bitmap.setPixels(buf, 0, ancho, 0, 0, ancho, alto);
            postInvalidate();
        }

        boolean vertical() { return getHeight() > getWidth(); }

        // Donde va la imagen del juego: vertical arriba, horizontal completa.
        RectF rectFrame() {
            if (bitmap == null) return new RectF(0, 0, getWidth(), getHeight());
            float ratio = (float) bitmap.getWidth() / bitmap.getHeight();
            if (vertical()) {
                float dw = getWidth();
                float dh = Math.min(dw / ratio, getHeight() * 0.46f);
                dw = dh * ratio;
                return new RectF((getWidth() - dw) / 2, dp(10),
                                 (getWidth() + dw) / 2, dp(10) + dh);
            }
            float escala = Math.min((float) getWidth() / bitmap.getWidth(),
                                    (float) getHeight() / bitmap.getHeight());
            float dw = bitmap.getWidth() * escala, dh = bitmap.getHeight() * escala;
            return new RectF((getWidth() - dw) / 2, (getHeight() - dh) / 2,
                             (getWidth() + dw) / 2, (getHeight() + dh) / 2);
        }

        void definirZonas() {
            zonas.clear(); bits.clear(); etiquetas.clear();
            float w = getWidth(), h = getHeight();
            // Controles grandes y claros en ambas orientaciones.
            float u = vertical() ? Math.min(w / 8.6f, h / 15f)
                                 : Math.min(w, h) / 8.2f;
            float cy = h - u * 2.15f;
            float cx = u * 1.95f, bx = w - u * 1.95f;
            // Cruceta: zonas anchas que se cruzan, diagonales incluidas
            zona(cx - u * 1.05f, cy - u * 1.9f, cx + u * 1.05f, cy - u * .45f, 1 << 4, "▲");
            zona(cx - u * 1.05f, cy + u * .45f, cx + u * 1.05f, cy + u * 1.9f, 1 << 5, "▼");
            zona(cx - u * 1.9f, cy - u * 1.05f, cx - u * .45f, cy + u * 1.05f, 1 << 6, "◀");
            zona(cx + u * .45f, cy - u * 1.05f, cx + u * 1.9f, cy + u * 1.05f, 1 << 7, "▶");
            // Botones: A derecha, B abajo, X arriba, Y izquierda
            zona(bx + u * .55f, cy - u * .68f, bx + u * 1.95f, cy + u * .68f, 1 << 8, "A");
            zona(bx - u * .68f, cy + u * .55f, bx + u * .68f, cy + u * 1.95f, 1 << 0, "B");
            zona(bx - u * .68f, cy - u * 1.95f, bx + u * .68f, cy - u * .55f, 1 << 9, "X");
            zona(bx - u * 1.95f, cy - u * .68f, bx - u * .55f, cy + u * .68f, 1 << 1, "Y");
            // L / R: en vertical sobre los controles, en horizontal arriba
            float ly = vertical() ? h * 0.50f : u * .3f;
            zona(u * .35f, ly, u * 2.3f, ly + u * .95f, 1 << 10, "L");
            zona(w - u * 2.3f, ly, w - u * .35f, ly + u * .95f, 1 << 11, "R");
            // SELECT / START: en vertical van sobre la cruceta y los
            // botones, en el espacio libre, para no encimarse con ellos;
            // en horizontal abajo al centro, donde sobra ancho.
            float sy = vertical() ? cy - u * 2.85f : h - u * .95f;
            zona(w / 2 - u * 1.85f, sy, w / 2 - u * .25f, sy + u * .7f, 1 << 2, "SELECT");
            zona(w / 2 + u * .25f, sy, w / 2 + u * 1.85f, sy + u * .7f, 1 << 3, "START");
            // MENU arriba al centro en horizontal, arriba a la derecha en vertical
            zonaMenu = vertical()
                ? new RectF(w - u * 2.3f, u * .3f, w - u * .35f, u * 1.25f)
                : new RectF(w / 2 - u * .95f, u * .3f, w / 2 + u * .95f, u * 1.25f);
        }

        void zona(float l, float t, float r, float b, int bit, String etiqueta) {
            zonas.add(new RectF(l, t, r, b));
            bits.add(bit);
            etiquetas.add(etiqueta);
        }

        @Override protected void onSizeChanged(int w, int h, int ow, int oh) {
            super.onSizeChanged(w, h, ow, oh);
            definirZonas();
        }

        @Override protected synchronized void onDraw(Canvas lienzo) {
            // Fondo Planeta con degradado
            Paint fondo = new Paint();
            fondo.setShader(new android.graphics.LinearGradient(
                0, 0, getWidth(), getHeight(),
                new int[]{FONDO, FONDO2, 0xFF090B18}, null,
                android.graphics.Shader.TileMode.CLAMP));
            lienzo.drawRect(0, 0, getWidth(), getHeight(), fondo);
            if (bitmap != null) {
                RectF destino = rectFrame();
                Paint marco = new Paint(Paint.ANTI_ALIAS_FLAG);
                marco.setColor(0xAAE8A33D);
                marco.setStyle(Paint.Style.STROKE);
                marco.setStrokeWidth(dp(2));
                lienzo.drawRoundRect(destino, dp(10), dp(10), marco);
                lienzo.drawBitmap(bitmap, null, destino, pintura);
            }
            int mascara = mascaraActual();
            Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
            p.setTextAlign(Paint.Align.CENTER);
            p.setTypeface(Typeface.DEFAULT_BOLD);
            for (int i = 0; i < zonas.size(); i++) {
                boolean activo = (mascara & bits.get(i)) != 0;
                RectF z = zonas.get(i);
                float radio = Math.min(z.width(), z.height()) / 2;
                p.setStyle(Paint.Style.FILL);
                p.setColor(activo ? 0xDDE8A33D : 0x99252E5E);
                lienzo.drawRoundRect(z, radio, radio, p);
                p.setStyle(Paint.Style.STROKE);
                p.setStrokeWidth(dp(2));
                p.setColor(activo ? ACENTO2 : 0xCCE8A33D);
                lienzo.drawRoundRect(z, radio, radio, p);
                p.setStyle(Paint.Style.FILL);
                p.setColor(activo ? OSCURO : TEXTO);
                String etiqueta = etiquetas.get(i);
                p.setTextSize(etiqueta.length() > 1
                    ? Math.min(z.height() * .42f, dp(17))
                    : Math.min(z.height() * .55f, dp(26)));
                lienzo.drawText(etiqueta, z.centerX(),
                                z.centerY() + p.getTextSize() * .35f, p);
            }
            if (zonaMenu != null) {
                float radio = zonaMenu.height() / 2;
                p.setStyle(Paint.Style.FILL);
                p.setColor(0x99252E5E);
                lienzo.drawRoundRect(zonaMenu, radio, radio, p);
                p.setStyle(Paint.Style.STROKE);
                p.setStrokeWidth(dp(2));
                p.setColor(0xCCE8A33D);
                lienzo.drawRoundRect(zonaMenu, radio, radio, p);
                p.setStyle(Paint.Style.FILL);
                p.setColor(TEXTO);
                p.setTextSize(dp(17));
                lienzo.drawText("MENÚ", zonaMenu.centerX(),
                                zonaMenu.centerY() + p.getTextSize() * .35f, p);
            }
        }

        int mascaraActual() {
            int m = 0;
            for (int v : dedos.values()) m |= v;
            return m;
        }

        @Override public boolean onTouchEvent(MotionEvent e) {
            int accion = e.getActionMasked();
            int indice = e.getActionIndex();
            int id = e.getPointerId(indice);
            switch (accion) {
                case MotionEvent.ACTION_DOWN:
                case MotionEvent.ACTION_POINTER_DOWN: {
                    float x = e.getX(indice), y = e.getY(indice);
                    if (zonaMenu != null && zonaMenu.contains(x, y)) {
                        mostrarJuegos(consolaActual);
                        return true;
                    }
                    dedos.put(id, mascaraEn(x, y));
                    break;
                }
                case MotionEvent.ACTION_MOVE:
                    for (int i = 0; i < e.getPointerCount(); i++) {
                        dedos.put(e.getPointerId(i), mascaraEn(e.getX(i), e.getY(i)));
                    }
                    break;
                case MotionEvent.ACTION_UP:
                case MotionEvent.ACTION_POINTER_UP:
                case MotionEvent.ACTION_CANCEL:
                    dedos.remove(id);
                    if (accion == MotionEvent.ACTION_CANCEL) dedos.clear();
                    break;
            }
            Nativo.botones(mascaraActual());
            invalidate();
            return true;
        }

        int mascaraEn(float x, float y) {
            int m = 0;
            for (int i = 0; i < zonas.size(); i++) {
                if (zonas.get(i).contains(x, y)) m |= bits.get(i);
            }
            return m;
        }
    }
}
