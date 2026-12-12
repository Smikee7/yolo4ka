use std::{env, path::PathBuf};

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest = "assets/elochka.manifest";
    let icon = "assets/elochka.ico";
    println!("cargo:rerun-if-changed={manifest}");
    println!("cargo:rerun-if-changed={icon}");
    println!("cargo:rerun-if-changed=assets/support.rc");

    let mut resources = winresource::WindowsResource::new();
    resources
        .set_icon(icon)
        .append_rc_content(include_str!("assets/support.rc"))
        .set("ProductName", "Ёлочка")
        .set("FileDescription", "Ёлочка");

    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // Keep LINK's manifest merge; a second RT_MANIFEST in the .res would conflict.
        let path =
            PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Cargo manifest directory"))
                .join(manifest);
        println!("cargo:rustc-link-arg-bin=elochka=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bin=elochka=/MANIFESTINPUT:{}",
            path.display()
        );
    } else {
        resources.set_manifest_file(manifest);
    }

    resources
        .compile_for("elochka")
        .expect("compile the Windows icon and version resources");
}
