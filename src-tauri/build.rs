fn main() {
    println!("cargo:rerun-if-changed=game-entry.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let rustc = std::env::var_os("RUSTC").expect("Cargo provides the Rust compiler");
        let target = std::env::var_os("TARGET").expect("Cargo provides the target");
        let output = std::process::Command::new(rustc)
            .args(["--edition", "2021", "--target"])
            .arg(target)
            .args(["-C", "opt-level=s", "-C", "strip=symbols", "game-entry.rs", "-o", "Grand Theft Auto.exe"])
            .status()
            .expect("compile the Windows game entry point");
        assert!(output.success(), "could not compile the Windows game entry point");
    }
    tauri_build::build()
}
