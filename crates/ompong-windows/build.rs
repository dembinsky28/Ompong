//! Sematkan ikon + metadata versi Windows (ompong.rc) ke exe.
//! Target GNU: pakai windres mingw bila tersedia. Target lain: lewati
//! dengan peringatan jujur, build tidak gagal hanya karena resource.
use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=ompong.rc");
    println!("cargo:rerun-if-changed=../../assets/brand/ompong.ico");
    let target = env::var("TARGET").unwrap_or_default();
    if !target.contains("windows") {
        return;
    }
    if !target.contains("gnu") {
        println!("cargo:warning=resource ikon/versi hanya disematkan pada target windows-gnu (windres); target {target} melewatinya");
        return;
    }
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let res = out.join("ompong_res.o");
    let windres = env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
    let status = Command::new(&windres)
        .arg("--input-format=rc")
        .arg("--output-format=coff")
        .arg("-I")
        .arg(&manifest)
        .arg(manifest.join("ompong.rc"))
        .arg(&res)
        .status();
    match status {
        Ok(s) if s.success() => {
            println!("cargo:rustc-link-arg-bin=ompong={}", res.display());
        }
        other => {
            println!("cargo:warning=windres ({windres}) gagal: {other:?}; exe dibangun tanpa ikon/metadata tertanam");
        }
    }
}
