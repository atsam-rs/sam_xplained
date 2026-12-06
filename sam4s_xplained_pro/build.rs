use std::{env, fs, path::PathBuf};

fn main() {
    if env::var_os("CARGO_FEATURE_RT").is_none() {
        return;
    }

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let layout = if env::var_os("CARGO_FEATURE_RAM").is_some() {
        "ram.x"
    } else {
        "flash.x"
    };
    fs::copy(layout, out_dir.join("memory.x")).unwrap();
    println!("cargo:rustc-link-search={}", out_dir.display());
    println!("cargo:rerun-if-changed={layout}");
}
