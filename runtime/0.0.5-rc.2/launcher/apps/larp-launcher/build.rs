fn main() {
    // Nothing in the parked supervisor may eagerly import the GUI graphics stack.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg=delayimp.lib");
        for name in ["dxgi", "d3d12", "xinput1_4"] {
            println!("cargo:rustc-link-arg=/DELAYLOAD:{name}.dll");
        }
    }
}
