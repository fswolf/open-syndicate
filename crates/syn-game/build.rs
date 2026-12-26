//! Windows builds: the icon (icon/open-syndicate.ico) into open-syndicate.exe,
//! for Explorer and the taskbar.

use std::{env, fs, path::PathBuf};

fn main() {
    let ico = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("../../icon/open-syndicate.ico");
    println!("cargo:rerun-if-changed={}", ico.display());
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let rc = PathBuf::from(env::var("OUT_DIR").unwrap()).join("open-syndicate.rc");
    let ico = ico.canonicalize().unwrap_or(ico).display().to_string();
    // (Without the \\?\ Windows puts before such a path.)
    let ico = ico.trim_start_matches(r"\\?\").replace('\\', "/");
    fs::write(&rc, format!("1 ICON \"{ico}\"\n")).unwrap();
    if let Err(e) = embed_resource::compile(&rc, embed_resource::NONE).manifest_optional() {
        println!("cargo:warning=open-syndicate.exe gets no icon: {e}");
    }
}
