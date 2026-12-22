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
    static final int FONDO = 0xFF14100C, TARJETA = 0xFF241C14, TEXTO = 0xFFF2E3C6, ACENTO = 0xFFE8A33D;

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

    // ---------- Carrusel de consolas ----------
    void mostrarCarrusel() {
        detenerJuego();
        pantallaCompleta();
        LinearLayout raiz = new LinearLayout(this);
        raiz.setOrientation(LinearLayout.VERTICAL);
        raiz.setBackgroundColor(FONDO);
        TextView titulo = new TextView(this);
        titulo.setText("ÓXIDO");
        titulo.setTextColor(ACENTO);
        titulo.setTextSize(34);
        titulo.setGravity(Gravity.CENTER);
        titulo.setPadding(0, dp(14), 0, dp(2));
        raiz.addView(titulo);
        TextView sub = new TextView(this);
        sub.setText("25 consolas · toca una para ver tus juegos");
        sub.setTextColor(TEXTO);
        sub.setGravity(Gravity.CENTER);
        raiz.addView(sub);

        HorizontalScrollView scroll = new HorizontalScrollView(this);
        LinearLayout fila = new LinearLayout(this);
        fila.setOrientation(LinearLayout.HORIZONTAL);
        fila.setPadding(dp(16), dp(18), dp(16), dp(18));
        for (String[] c : CONSOLAS) {
            LinearLayout tarjeta = new LinearLayout(this);
            tarjeta.setOrientation(LinearLayout.VERTICAL);
            tarjeta.setBackgroundColor(TARJETA);
            tarjeta.setPadding(dp(12), dp(12), dp(12), dp(12));
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(dp(190), dp(250));
            lp.setMargins(dp(8), 0, dp(8), 0);
            tarjeta.setLayoutParams(lp);
            ImageView arte = new ImageView(this);
            arte.setLayoutParams(new LinearLayout.LayoutParams(dp(166), dp(166)));
            try (InputStream in = getAssets().open("arte/" + c[1] + ".png")) {
                arte.setImageBitmap(BitmapFactory.decodeStream(in));
            } catch (Exception ignored) {}
            tarjeta.addView(arte);
            TextView nombre = new TextView(this);
            nombre.setText(c[0]);
            nombre.setTextColor(TEXTO);
            nombre.setTextSize(17);
            nombre.setGravity(Gravity.CENTER);
            nombre.setPadding(0, dp(10), 0, 0);
            tarjeta.addView(nombre);
            TextView cuantos = new TextView(this);
            int n = listarJuegos(c[1]).size();
            cuantos.setText(n == 0 ? "sin juegos todavía" : n + " juego(s)");
            cuantos.setTextColor(ACENTO);
            cuantos.setGravity(Gravity.CENTER);
            tarjeta.addView(cuantos);
            tarjeta.setOnClickListener(v -> mostrarJuegos(c));
            fila.addView(tarjeta);
        }
        scroll.addView(fila);
        raiz.addView(scroll, new LinearLayout.LayoutParams(-1, -1));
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
        LinearLayout raiz = new LinearLayout(this);
        raiz.setOrientation(LinearLayout.VERTICAL);
        raiz.setBackgroundColor(FONDO);
        LinearLayout barra = new LinearLayout(this);
        barra.setOrientation(LinearLayout.HORIZONTAL);
        barra.setPadding(dp(10), dp(10), dp(10), dp(10));
        Button atras = boton("← Consolas");
        atras.setOnClickListener(v -> mostrarCarrusel());
        barra.addView(atras);
        TextView titulo = new TextView(this);
        titulo.setText("  " + consola[0]);
        titulo.setTextColor(ACENTO);
        titulo.setTextSize(24);
        barra.addView(titulo);
        View espacio = new View(this);
        barra.addView(espacio, new LinearLayout.LayoutParams(0, 1, 1));
        Button agregar = boton("+ Agregar juegos");
        agregar.setOnClickListener(v -> {
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            i.setType("*/*");
            i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            startActivityForResult(i, PEDIR_JUEGOS);
        });
        barra.addView(agregar);
        raiz.addView(barra);

        List<File> juegos = listarJuegos(consola[1]);
        if (juegos.isEmpty()) {
            TextView vacio = new TextView(this);
            vacio.setText("No hay juegos de " + consola[0] + " todavía.\n\n"
                + "Pica «+ Agregar juegos» y elige tus ROMs, o cópialas por USB a:\n"
                + base.getAbsolutePath() + "/juegos/" + consola[1]);
            vacio.setTextColor(TEXTO);
            vacio.setTextSize(17);
            vacio.setPadding(dp(24), dp(24), dp(24), dp(24));
            raiz.addView(vacio);
        } else {
            ListView lista = new ListView(this);
            List<String> nombres = new ArrayList<>();
            for (File f : juegos) nombres.add(f.getName().replaceFirst("\\.[^.]+$", ""));
            ArrayAdapter<String> adaptador = new ArrayAdapter<String>(
                    this, android.R.layout.simple_list_item_1, nombres) {
                @Override public View getView(int pos, View v, android.view.ViewGroup padre) {
                    TextView t = (TextView) super.getView(pos, v, padre);
                    t.setTextColor(TEXTO);
                    t.setTextSize(19);
                    t.setPadding(dp(20), dp(14), dp(20), dp(14));
                    return t;
                }
            };
            lista.setAdapter(adaptador);
            lista.setOnItemClickListener((p, v, pos, id) -> lanzar(consola, juegos.get(pos)));
            raiz.addView(lista, new LinearLayout.LayoutParams(-1, -1));
        }
        setContentView(raiz);
    }

    Button boton(String texto) {
        Button b = new Button(this);
        b.setText(texto);
        b.setTextColor(FONDO);
        b.setBackgroundColor(ACENTO);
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

        void definirZonas() {
            zonas.clear(); bits.clear(); etiquetas.clear();
            float w = getWidth(), h = getHeight(), u = Math.min(w, h) / 9f;
            // Cruceta abajo a la izquierda
            float cx = u * 1.7f, cy = h - u * 1.7f;
            zona(cx - u * .55f, cy - u * 1.65f, cx + u * .55f, cy - u * .55f, 1 << 4, "▲");
            zona(cx - u * .55f, cy + u * .55f, cx + u * .55f, cy + u * 1.65f, 1 << 5, "▼");
            zona(cx - u * 1.65f, cy - u * .55f, cx - u * .55f, cy + u * .55f, 1 << 6, "◀");
            zona(cx + u * .55f, cy - u * .55f, cx + u * 1.65f, cy + u * .55f, 1 << 7, "▶");
            // Botones abajo a la derecha: A der, B abajo, X arriba, Y izq
            float bx = w - u * 1.7f, by = h - u * 1.7f;
            zona(bx + u * .65f, by - u * .6f, bx + u * 1.85f, by + u * .6f, 1 << 8, "A");
            zona(bx - u * .6f, by + u * .65f, bx + u * .6f, by + u * 1.85f, 1 << 0, "B");
            zona(bx - u * .6f, by - u * 1.85f, bx + u * .6f, by - u * .65f, 1 << 9, "X");
            zona(bx - u * 1.85f, by - u * .6f, bx - u * .65f, by + u * .6f, 1 << 1, "Y");
            // L / R arriba
            zona(u * .3f, u * .25f, u * 2.1f, u * 1.05f, 1 << 10, "L");
            zona(w - u * 2.1f, u * .25f, w - u * .3f, u * 1.05f, 1 << 11, "R");
            // SELECT / START abajo al centro
            zona(w / 2 - u * 1.7f, h - u * .85f, w / 2 - u * .25f, h - u * .2f, 1 << 2, "SELECT");
            zona(w / 2 + u * .25f, h - u * .85f, w / 2 + u * 1.7f, h - u * .2f, 1 << 3, "START");
            zonaMenu = new RectF(w / 2 - u * .8f, u * .25f, w / 2 + u * .8f, u * 1.05f);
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
            lienzo.drawColor(Color.BLACK);
            if (bitmap != null) {
                float escala = Math.min((float) getWidth() / bitmap.getWidth(),
                                        (float) getHeight() / bitmap.getHeight());
                float dw = bitmap.getWidth() * escala, dh = bitmap.getHeight() * escala;
                RectF destino = new RectF((getWidth() - dw) / 2, (getHeight() - dh) / 2,
                                          (getWidth() + dw) / 2, (getHeight() + dh) / 2);
                lienzo.drawBitmap(bitmap, null, destino, pintura);
            }
            int mascara = mascaraActual();
            Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
            p.setTextAlign(Paint.Align.CENTER);
            for (int i = 0; i < zonas.size(); i++) {
                boolean activo = (mascara & bits.get(i)) != 0;
                p.setColor(activo ? 0xCC_E8A33D : 0x55_F2E3C6);
                p.setStyle(Paint.Style.FILL);
                RectF z = zonas.get(i);
                lienzo.drawRoundRect(z, z.height() / 2, z.height() / 2, p);
                p.setColor(activo ? Color.BLACK : TEXTO);
                p.setTextSize(Math.min(z.height() * .5f, dp(22)));
                lienzo.drawText(etiquetas.get(i), z.centerX(),
                                z.centerY() + p.getTextSize() * .35f, p);
            }
            if (zonaMenu != null) {
                p.setColor(0x55_F2E3C6);
                p.setStyle(Paint.Style.FILL);
                lienzo.drawRoundRect(zonaMenu, zonaMenu.height() / 2, zonaMenu.height() / 2, p);
                p.setColor(TEXTO);
                p.setTextSize(dp(18));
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
