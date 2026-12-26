//! Linux: in the packaged game SDL lies in `usr/lib`, beside `usr/bin`. Windows (plan 79): the main thread gets Linux's 8 MB of stack, and the
//! program the game's icon.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        println!("cargo:rustc-link-arg-bins=-Wl,-rpath,$ORIGIN/../lib");
        return;
    }
    println!("cargo:rustc-link-arg-bins=-Wl,--stack,8388608");
    let icon = std::path::Path::new("../../../packaging/terraria-rs.ico").canonicalize().expect("packaging/terraria-rs.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let (list, object) = (out.join("icon.rc"), out.join("icon.o"));
    std::fs::write(&list, format!("1 ICON \"{}\"\n", icon.display())).unwrap();
    let ok = std::process::Command::new("x86_64-w64-mingw32-windres").arg(&list).arg(&object).status().expect("windres of mingw-w64");
    assert!(ok.success(), "windres");
    println!("cargo:rustc-link-arg-bins={}", object.display());
}
