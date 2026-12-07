//! Standalone desktop preview & headless PNG showcase renderer for `M0 Mod Menu`.
//!
//! Usage:
//!   `m0-preview.exe`                          -> opens interactive Win32 preview window (live hardware auto-detect!)
//!   `m0-preview.exe --snapshot <out.png>`     -> renders Main Menu + HUD PNG proof
//!   `m0-preview.exe --snapshot-all <out_dir>` -> renders full M0 Mod Menu UI & Vehicle Showroom showcase PNGs

use std::path::PathBuf;

use m0_mod_menu::config::ThemeId;
use m0_mod_menu::menu::SubmenuId;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 3 && args[1] == "--snapshot" {
        let out = PathBuf::from(&args[2]);
        m0_mod_menu::render_snapshot_png(&out, SubmenuId::Main, ThemeId::M0Neon)
            .expect("render snapshot PNG");
        println!("Wrote snapshot: {}", out.display());
        return;
    }
    if args.len() >= 3 && args[1] == "--snapshot-all" {
        let dir = PathBuf::from(&args[2]);
        let shots = [
            ("m0_01_main_neon.png", SubmenuId::Main, ThemeId::M0Neon),
            ("m0_02_presets_autotune.png", SubmenuId::Presets, ThemeId::M0Neon),
            ("m0_03_diagnostics_hw.png", SubmenuId::Diagnostics, ThemeId::CyanCyber),
            ("m0_04_governor_vice.png", SubmenuId::LiveGovernor, ThemeId::ViceMagenta),
            ("m0_05_engine_emerald.png", SubmenuId::EngineSpeedups, ThemeId::EmeraldStealth),
            ("m0_06_trainer_home.png", SubmenuId::TrainerHome, ThemeId::M0Neon),
            ("m0_07_protag_swap.png", SubmenuId::TrainerProtagSwap, ThemeId::ViceMagenta),
            ("m0_08_trainer_teleport.png", SubmenuId::TrainerTeleport, ThemeId::MidnightViolet),
        ];
        for (name, sub, theme) in shots {
            let out = dir.join(name);
            m0_mod_menu::render_snapshot_png(&out, sub, theme).expect("render shot");
            println!("Wrote {}", out.display());
        }
        let veh_shots = [
            ("m0_09_veh_showroom_bcpack.png", "carbonizzare", ThemeId::M0Neon),
            ("m0_10_veh_showroom_zlib.png", "dominator", ThemeId::CyanCyber),
        ];
        for (name, veh, theme) in veh_shots {
            let out = dir.join(name);
            m0_mod_menu::render_vehicle_snapshot_png(&out, veh, theme).expect("render veh shot");
            println!("Wrote {}", out.display());
        }
        return;
    }

    #[cfg(windows)]
    m0_mod_menu::gpu::run_preview_window();
}
