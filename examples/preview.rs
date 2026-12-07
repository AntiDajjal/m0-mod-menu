//! Developer-only UI snapshot renderer (`cargo run --example preview -- --snapshot-all <dir>`).
//! Not built by default or shipped to end users.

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
            ("m0_05_dlss5_engine.png", SubmenuId::Dlss5Engine, ThemeId::M0Neon),
            ("m0_06_trainer_home.png", SubmenuId::TrainerHome, ThemeId::M0Neon),
            ("m0_07_protag_swap.png", SubmenuId::TrainerProtagSwap, ThemeId::ViceMagenta),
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
        let wep_shots = [
            ("m0_11_wep_armory_rifle.png", "kozlov", ThemeId::M0Neon),
            ("m0_12_wep_armory_pistol.png", "klose", ThemeId::ViceMagenta),
        ];
        for (name, wep, theme) in wep_shots {
            let out = dir.join(name);
            m0_mod_menu::render_weapon_snapshot_png(&out, wep, theme).expect("render wep shot");
            println!("Wrote {}", out.display());
        }
        return;
    }

    #[cfg(windows)]
    m0_mod_menu::gpu::run_preview_window();
}
