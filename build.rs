// Compila rcheevos (externo/rcheevos, MIT) para RetroAchievements.
// Es una libreria externa como los nucleos libretro: el codigo propio
// de Oxido sigue siendo Rust.
fn main() {
    let base = "externo/rcheevos/src";
    let archivos = [
        "rapi/rc_api_common.c",
        "rapi/rc_api_editor.c",
        "rapi/rc_api_info.c",
        "rapi/rc_api_runtime.c",
        "rapi/rc_api_user.c",
        "rc_client.c",
        "rc_compat.c",
        "rc_libretro.c",
        "rc_util.c",
        "rc_version.c",
        "rcheevos/alloc.c",
        "rcheevos/condition.c",
        "rcheevos/condset.c",
        "rcheevos/consoleinfo.c",
        "rcheevos/format.c",
        "rcheevos/lboard.c",
        "rcheevos/memref.c",
        "rcheevos/operand.c",
        "rcheevos/rc_validate.c",
        "rcheevos/richpresence.c",
        "rcheevos/runtime.c",
        "rcheevos/runtime_progress.c",
        "rcheevos/trigger.c",
        "rcheevos/value.c",
        "rhash/aes.c",
        "rhash/cdreader.c",
        "rhash/hash.c",
        "rhash/hash_disc.c",
        "rhash/hash_encrypted.c",
        "rhash/hash_rom.c",
        "rhash/hash_zip.c",
        "rhash/md5.c",
    ];
    let mut build = cc::Build::new();
    build
        .define("RC_DISABLE_LUA", None)
        .define("RC_CLIENT_SUPPORTS_HASH", None)
        .define("RC_STATIC", None)
        .include("externo/rcheevos/include")
        .include("externo")
        .warnings(false);
    for archivo in archivos {
        build.file(format!("{base}/{archivo}"));
    }
    build.compile("rcheevos");
    println!("cargo:rerun-if-changed=externo/rcheevos");
}
