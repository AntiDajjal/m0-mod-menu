//! Developer-only UI snapshot renderer (`cargo run --example preview -- --snapshot-all <dir>`).
//! Not built by default or shipped to end users.

use std::path::PathBuf;

use m0_mod_menu::config::{Language, ThemeId};
use m0_mod_menu::menu::SubmenuId;

fn main() {
    let raw_args: Vec<String> = std::env::args().collect();
    let mut lang = Language::English;
    let mut args = Vec::with_capacity(raw_args.len());
    let mut i = 0usize;
    while i < raw_args.len() {
        if raw_args[i] == "--lang" && i + 1 < raw_args.len() {
            lang = Language::from_name(&raw_args[i + 1]);
            i += 2;
            continue;
        }
        args.push(raw_args[i].clone());
        i += 1;
    }
    if args.len() >= 3 && args[1] == "--snapshot" {
        let out = PathBuf::from(&args[2]);
        m0_mod_menu::render_snapshot_png_lang(&out, SubmenuId::Main, ThemeId::M0Neon, lang)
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
            ("m0_04_hud_themes.png", SubmenuId::HudThemes, ThemeId::M0Neon),
            ("m0_05_dlss5_engine.png", SubmenuId::Dlss5Engine, ThemeId::M0Neon),
            ("m0_06_trainer_home.png", SubmenuId::TrainerHome, ThemeId::M0Neon),
            ("m0_07_protag_swap.png", SubmenuId::TrainerProtagSwap, ThemeId::ViceMagenta),
        ];
        for (name, sub, theme) in shots {
            let out = dir.join(name);
            m0_mod_menu::render_snapshot_png_lang(&out, sub, theme, lang).expect("render shot");
            println!("Wrote {}", out.display());
        }
        m0_mod_menu::render_dlss5_tab_snapshot_png(
            &dir.join("m0_05a_dlss5_neural.png"),
            0,
            5,
            ThemeId::M0Neon,
        )
        .expect("render dlss5 neural tab");
        m0_mod_menu::render_dlss5_tab_snapshot_png(
            &dir.join("m0_05b_dlss5_boost_fg.png"),
            1,
            4,
            ThemeId::M0Neon,
        )
        .expect("render dlss5 boost_fg tab");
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
            m0_mod_menu::render_weapon_armory_snapshot_png(&out, wep, theme)
                .expect("render wep armory shot");
            println!("Wrote {}", out.display());
        }
        let anml_shots = [
            ("m0_13_animal_bengal_tiger.png", "bengal tiger", ThemeId::M0Neon),
            ("m0_14_animal_black_panther.png", "black panther", ThemeId::ViceMagenta),
        ];
        for (name, anml, theme) in anml_shots {
            let out = dir.join(name);
            m0_mod_menu::render_animal_snapshot_png(&out, anml, theme)
                .expect("render animal shot");
            println!("Wrote {}", out.display());
        }
        return;
    }

    #[cfg(windows)]
    m0_mod_menu::gpu::run_preview_window();
}
