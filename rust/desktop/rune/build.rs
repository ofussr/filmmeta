#[path = "src/icon_resource.rs"]
#[allow(dead_code)]
mod icon_resource;
fn main() {
    println!("cargo:rerun-if-changed=assets/filmmeta-windows.ico");
    println!("cargo:rerun-if-changed=src/icon_resource.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        assert_eq!(std::env::var("CARGO_CFG_TARGET_ENV").as_deref(), Ok("msvc"),
            "FilmMeta Windows release builds require the MSVC target");
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("filmmeta.res");
        let ico = std::fs::read("assets/filmmeta-windows.ico").expect("Windows-compatible FilmMeta ICO");
        std::fs::write(&out, icon_resource::compile(&ico).expect("valid ICO")).expect("write RES");
        println!("cargo:rustc-link-arg-bin=filmmeta-rune={}",out.display());
    }
}
