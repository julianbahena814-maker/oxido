package com.oxido.emulador;

// Puente JNI al motor Rust (src/juego.rs de escritorio, tal cual).
public class Nativo {
    static { System.loadLibrary("oxido_android"); }

    // null si cargo bien; si no, el error en texto.
    public static native String cargar(String nucleo, String juego, String base);
    public static native void correrFrame(int[] buf, int[] dims);
    public static native void botones(int mascara);
    public static native short[] audio(int maximo);
    public static native double fps();
    public static native void cerrar();
}
