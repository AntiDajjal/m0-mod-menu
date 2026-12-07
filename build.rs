//! Embeds the M0 Mod Menu multi-resolution `.ico` & Windows version info into `m0-preview.exe`.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/m0_app.rc");
    println!("cargo:rerun-if-changed=assets/m0_icon.ico");
    println!("cargo:rerun-if-changed=assets/m0_badge_52.bin");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os != "windows" || target_env != "msvc" {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let rc_path = manifest_dir.join("assets").join("m0_app.rc");
    if !rc_path.is_file() {
        return;
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let res_path = out_dir.join("m0_app.res");

    let rc_exe = find_rc_exe().unwrap_or_else(|| PathBuf::from("rc.exe"));
    let status = Command::new(&rc_exe)
        .arg("/nologo")
        .arg(format!("/fo{}", res_path.display()))
        .arg(&rc_path)
        .status();

    if let Ok(st) = status
        && st.success()
        && res_path.is_file()
    {
        // Only link resource object into the `m0-preview` binary (never polluting cdylib consumers).
        println!("cargo:rustc-link-arg-bin=m0-preview={}", res_path.display());
    } else {
        println!(
            "cargo:warning=rc.exe unavailable — skipping Windows .ico embedding for m0-preview.exe"
        );
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(path_var) = env::var("PATH") {
        for dir in env::split_paths(&path_var) {
            let cand = dir.join("rc.exe");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    let kits_root = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(rd) = std::fs::read_dir(&kits_root) {
        let mut versions: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.is_file())
            .collect();
        versions.sort();
        if let Some(latest) = versions.pop() {
            return Some(latest);
        }
    }
    None
}
