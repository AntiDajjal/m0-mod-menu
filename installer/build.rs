//! Packs `dxgi.dll`, `rvas.json`, and `names.json` with high-ratio zlib compression directly into
//! `M0-Mod-Menu-Setup.exe` and embeds the multi-resolution `M0` Windows icon + DPI manifest.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn compress_file(src: &Path, dst: &Path) -> usize {
    let raw = std::fs::read(src)
        .unwrap_or_else(|e| panic!("failed to read payload {}: {e}", src.display()));
    let mut buf = vec![0u8; raw.len() + raw.len() / 16 + 4096];
    let (comp, rc) = zlib_rs::compress_slice(&mut buf, &raw, zlib_rs::DeflateConfig::new(9));
    assert_eq!(
        rc,
        zlib_rs::ReturnCode::Ok,
        "zlib compression failed for {}",
        src.display()
    );
    std::fs::write(dst, comp)
        .unwrap_or_else(|e| panic!("failed to write compressed payload {}: {e}", dst.display()));
    raw.len()
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let ws_root = manifest_dir.parent().unwrap();
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".into());

    println!("cargo:rerun-if-changed=m0_setup.rc");
    println!("cargo:rerun-if-changed=m0_setup.manifest");
    println!("cargo:rerun-if-changed=../assets/m0_icon.ico");
    println!("cargo:rerun-if-changed=../assets/m0_badge_52.bin");
    println!("cargo:rerun-if-changed=../assets/trainer/rvas.json");
    println!("cargo:rerun-if-changed=../assets/trainer/names.json");

    // Pick matching dxgi.dll (release preferred for release setup; falls back cleanly to debug)
    let preferred = ws_root.join("target").join(&profile).join("dxgi.dll");
    let fallback = ws_root
        .join("target")
        .join(if profile == "release" {
            "debug"
        } else {
            "release"
        })
        .join("dxgi.dll");

    let dxgi_src = if preferred.is_file() {
        preferred
    } else if fallback.is_file() {
        fallback
    } else {
        panic!(
            "dxgi.dll not found in target\\{profile}\\dxgi.dll! Build the proxy first:\n  cargo build --release -p m0-dxgi-proxy"
        );
    };
    println!("cargo:rerun-if-changed={}", dxgi_src.display());

    let rvas_src = ws_root.join("assets").join("trainer").join("rvas.json");
    let names_src = ws_root.join("assets").join("trainer").join("names.json");

    let dxgi_len = compress_file(&dxgi_src, &out_dir.join("payload_dxgi.zlib"));
    let rvas_len = compress_file(&rvas_src, &out_dir.join("payload_rvas.zlib"));
    let names_len = compress_file(&names_src, &out_dir.join("payload_names.zlib"));

    let meta_rs = format!(
        "pub const DXGI_RAW_LEN: usize = {dxgi_len};\n\
         pub const RVAS_RAW_LEN: usize = {rvas_len};\n\
         pub const NAMES_RAW_LEN: usize = {names_len};\n"
    );
    std::fs::write(out_dir.join("payload_meta.rs"), meta_rs).unwrap();

    // Embed Windows multi-resolution icon, DPI manifest, and VERSIONINFO
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os == "windows" && target_env == "msvc" {
        let rc_path = manifest_dir.join("m0_setup.rc");
        let res_path = out_dir.join("m0_setup.res");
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
            println!(
                "cargo:rustc-link-arg-bin=M0-Mod-Menu-Setup={}",
                res_path.display()
            );
        } else {
            println!("cargo:warning=rc.exe unavailable — skipping Windows .ico/manifest embedding");
        }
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
