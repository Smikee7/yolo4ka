use std::{env, path::PathBuf};

fn main() {
    let manifest = "assets/elochka.manifest";
    println!("cargo:rerun-if-changed={manifest}");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let path =
            PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Cargo manifest directory"))
                .join(manifest);
        println!("cargo:rustc-link-arg-bin=elochka=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bin=elochka=/MANIFESTINPUT:{}",
            path.display()
        );
    }
}
