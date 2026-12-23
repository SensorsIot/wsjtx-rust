//! Compiles the shim over Hamlib's headers and puts Hamlib's DLLs beside the executables.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

const DLLS: [&str; 4] = [
    "libhamlib-4.dll",
    "libusb-1.0.dll",
    "libgcc_s_seh-1.dll",
    "libwinpthread-1.dll",
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let vendor = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?).join("vendor");
    let hamlib = vendor.join("hamlib-w64-4.7.2");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/caps_shim.c");
    println!("cargo:rerun-if-changed=vendor");

    cc::Build::new()
        .file("src/caps_shim.c")
        .include(vendor.join("stub"))
        .include(hamlib.join("include"))
        .compile("wsjt_rust_caps_shim");

    // OUT_DIR is <profile>/build/<crate>/out: the programs stand in <profile>, the tests in deps
    // and the examples in examples.
    let out = PathBuf::from(env::var("OUT_DIR")?);
    let profile = out
        .ancestors()
        .nth(3)
        .ok_or("OUT_DIR has no profile folder")?;
    for folder in [
        profile.to_path_buf(),
        profile.join("deps"),
        profile.join("examples"),
    ] {
        fs::create_dir_all(&folder)?;
        for dll in DLLS {
            put(&hamlib.join("bin").join(dll), &folder.join(dll))?;
        }
    }
    Ok(())
}

/// Copies the file unless it is there already: Windows refuses to overwrite a DLL in use.
fn put(from: &Path, to: &Path) -> io::Result<()> {
    let bytes = fs::read(from)?;
    if fs::read(to).is_ok_and(|there| there == bytes) {
        return Ok(());
    }
    fs::write(to, bytes)
}
