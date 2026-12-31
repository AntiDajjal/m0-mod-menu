//! Internationalization (`i18n`) support for `M0 Mod Menu`.
//!
//! Defaults to `Language::English` with zero heap allocation (`Cow::Borrowed`).
//! Switching to `Language::Turkish` (`Türkçe`) or `Language::Chinese` (`简体中文`) translates
//! all Boost & Trainer menus, descriptions, showroom cards, status badges, telemetry HUD labels,
//! and dynamic readouts live without restarting the game.

use std::borrow::Cow;

use crate::config::Language;
use crate::i18n_zh;
use crate::menu::{ApplyMode, SubmenuId};

/// Language-aware uppercase conversion (properly maps Turkish `i` -> `İ` and `ı` -> `I`).
pub fn uppercase(lang: Language, text: &str) -> String {
    if lang != Language::Turkish {
        return text.to_ascii_uppercase();
    }
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        match ch {
            'i' => out.push('İ'),
            'ı' => out.push('I'),
            'ç' => out.push('Ç'),
            'ğ' => out.push('Ğ'),
            'ö' => out.push('Ö'),
            'ş' => out.push('Ş'),
            'ü' => out.push('Ü'),
            _ => {
                for up in ch.to_uppercase() {
                    out.push(up);
                }
            }
        }
    }
    out
}

pub fn submenu_title(sub: SubmenuId, lang: Language) -> &'static str {
    match lang {
        Language::English => return sub.title(),
        Language::Chinese => return i18n_zh::submenu_title(sub),
        Language::Turkish => {}
    }
    match sub {
        SubmenuId::Main => "M0 MOD MENÜ",
        SubmenuId::Presets => "HAZIR AYARLAR",
        SubmenuId::Dlss5Engine => "DLSS 5 MOTORU",
        SubmenuId::LiveGovernor => "CPU YÖNETİCİSİ",
        SubmenuId::EngineSpeedups => "MOTOR & NVME",
        SubmenuId::VramManager => "VRAM & RT",
        SubmenuId::VisualsQol => "GÖRSEL & GİRİŞ",
        SubmenuId::HudThemes => "HUD & TEMALAR",
        SubmenuId::Diagnostics => "TANILAMA",
        SubmenuId::TrainerHome => "M0 TRAINER",
        SubmenuId::TrainerPresets => "TRAINER PROFİLLERİ",
        SubmenuId::TrainerPlayer => "OYUNCU & GÜÇLER",
        SubmenuId::TrainerProfile => "SUÇ PROFİLİ & İLİŞKİ",
        SubmenuId::TrainerProtagSwap => "KARAKTER DEĞİŞİM",
        SubmenuId::TrainerProtagRoster => "HİKAYE KADROSU (312+)",
        SubmenuId::TrainerCustomChars => "ÖZEL KARAKTERLER",
        SubmenuId::TrainerAnimals => "HAYVAN MODU",
        SubmenuId::TrainerMoney => "PARA & NAKİT",
        SubmenuId::TrainerVehicles => "ARAÇ OLUŞTURUCU",
        SubmenuId::TrainerVehicleCustoms => "ARAÇ MODİFİYE",
        SubmenuId::TrainerVehicleCustomize => "BU ARACI ÖZELLEŞTİR",
        SubmenuId::TrainerVehicleCustomizeMore => "DİĞER PARÇALAR",
        SubmenuId::TrainerRegisteredVehicles => "KAYITLI ARAÇLARIM",
        SubmenuId::TrainerWeapons => "SİLAH & EĞLENCE",
        SubmenuId::TrainerWeaponArmory => "SİLAH SEÇİCİ",
        SubmenuId::TrainerWeaponLoadouts => "SİLAH SETLERİ",
        SubmenuId::TrainerTeleport => "IŞINLANMA ATLASI",
        SubmenuId::TrainerWorld => "DÜNYA & HAVA",
        SubmenuId::TrainerPeds => "EKİP & KAOS",
        SubmenuId::TrainerGoofyHub => "KAOS & EĞLENCE",
        SubmenuId::TrainerChaosRoulette => "KAOS RULETİ",
        SubmenuId::TrainerFloridaMan => "FLORİDA ADAMI",
        SubmenuId::TrainerCursedRides => "LANETLİ ARAÇLAR",
        SubmenuId::TrainerBlackMarket => "KARABORSA",
        SubmenuId::TrainerFlashmobArsenal => "DANS & SİLAHLAR",
        SubmenuId::TrainerDisasters => "FELAKETLER",
        SubmenuId::TrainerWardrobeHub => "GARDIROP & VÜCUT",
        SubmenuId::TrainerClothingTops => "ÜST & DIŞ GİYİM",
        SubmenuId::TrainerClothingBottoms => "ALT & İÇ GİYİM",
        SubmenuId::TrainerClothingHeadwear => "ŞAPKA & YÜZ",
        SubmenuId::TrainerClothingFootwear => "AYAKKABI & ÇANTA",
        SubmenuId::TrainerClothingBrowser => "TÜM KIYAFETLER",
        SubmenuId::TrainerOutfitsManager => "KOMBİNLER & KAYIT",
        SubmenuId::TrainerGroomingStudio => "SAÇ & SAKAL",
        SubmenuId::TrainerBodyStudio => "VÜCUT ŞEKİLLENDİR",
        SubmenuId::TrainerTattooStudio => "DÖVME STÜDYOSU",
        SubmenuId::TrainerEquippedParts => "UYUM & PARÇALAR",
        SubmenuId::TrainerStatus => "TRAINER MOTORU",
        SubmenuId::PictureStudio | SubmenuId::TrainerPicture => "GÖRÜNTÜ & GÖRSEL",
    }
}

pub fn submenu_breadcrumb(sub: SubmenuId, lang: Language) -> &'static str {
    match lang {
        Language::English => return sub.breadcrumb(),
        Language::Chinese => return i18n_zh::submenu_breadcrumb(sub),
        Language::Turkish => {}
    }
    match sub {
        SubmenuId::Main => "M0 BOOST ANA MENÜ  •  [TAB] TRAINER",
        SubmenuId::Presets => "OTO-AYAR, HAZIR PROFİLLER & SLOTLAR",
        SubmenuId::Dlss5Engine => "DLSS 5 SİNİR AĞI MOTORU",
        SubmenuId::LiveGovernor => "İŞLEMCİ & İŞ PARÇACIĞI YÖNETİCİSİ",
        SubmenuId::EngineSpeedups => "MOTOR & DIRECTSTORAGE",
        SubmenuId::VramManager => "VRAM & IŞIN İZLEME (RT)",
        SubmenuId::VisualsQol => "GÖRSELLER & KONTROLLER",
        SubmenuId::HudThemes => "HUD, TEMALAR & DİL",
        SubmenuId::Diagnostics => "DONANIM & CANLI TANILAMA",
        SubmenuId::TrainerHome => "M0 TRAINER ANA MENÜ  •  [TAB] BOOST",
        SubmenuId::TrainerPresets => "TRAINER AYARLARINI KAYDET, YÜKLE & OTO-UYGULA",
        SubmenuId::TrainerPlayer => "OYUNCU & SÜPER GÜÇLER",
        SubmenuId::TrainerProfile => "SUÇ PROFİLİ (MİZAÇ) & İLİŞKİ DURUMU",
        SubmenuId::TrainerProtagSwap => "ANA KARAKTER DEĞİŞİMİ  •  ALPHA 2.0",
        SubmenuId::TrainerProtagRoster => "312+ HİKAYE KARAKTERİ  •  ALPHA 2.0",
        SubmenuId::TrainerCustomChars => "ÖZEL KARAKTER PAKETLERİ & KOMBİNLER",
        SubmenuId::TrainerAnimals => "HAYVANA DÖNÜŞ, EVCİL & BİNME",
        SubmenuId::TrainerMoney => "HİKAYE MODU PARASI",
        SubmenuId::TrainerVehicles => "CANLI ARAÇ OLUŞTURUCU",
        SubmenuId::TrainerVehicleCustoms => "ARAÇ MODİFİYE & AYARLAR",
        SubmenuId::TrainerVehicleCustomize => "BU ARACIN GERÇEK BOYA & PARÇALARI",
        SubmenuId::TrainerVehicleCustomizeMore => "BU ARACIN DİĞER TÜM PARÇALARI",
        SubmenuId::TrainerRegisteredVehicles => "KİŞİSEL ARABALAR, TEKNELER & UÇAKLAR",
        SubmenuId::TrainerWeapons => "CEPHANELİK & EĞLENCE SİLAHLARI",
        SubmenuId::TrainerWeaponArmory => "HERHANGİ BİR SİLAHI SEÇ & KUŞAN",
        SubmenuId::TrainerWeaponLoadouts => "HAZIR SETLER & KENDİ SETLERİN",
        SubmenuId::TrainerTeleport => "IŞINLANMA & DÜNYA ATLASI",
        SubmenuId::TrainerWorld => "SAAT, HAVA DURUMU & FİZİK",
        SubmenuId::TrainerPeds => "KORUMALAR, NPC'LER & KAOS",
        SubmenuId::TrainerGoofyHub => "M0 KAOS & EĞLENCE MERKEZİ",
        SubmenuId::TrainerChaosRoulette => "M0 KAOS RULETİ & META",
        SubmenuId::TrainerFloridaMan => "FLORİDA ADAMI & VÜCUT ŞOVU",
        SubmenuId::TrainerCursedRides => "LANETLİ ARAÇLAR & TRAFİK KAOSU",
        SubmenuId::TrainerBlackMarket => "KARABORSA & HALÜSİNASYON MODLARI",
        SubmenuId::TrainerFlashmobArsenal => "SOKAK DANSLARI & ŞAKA SİLAHLARI",
        SubmenuId::TrainerDisasters => "RAINBOMIZER & SOKAK FELAKETLERİ",
        SubmenuId::TrainerWardrobeHub => "KATEGORİLİ KIYAFET, CANLI ÖNİZLEME & VÜCUT",
        SubmenuId::TrainerClothingTops => "TİŞÖRT, GÖMLEK, CEKET, KAPÜŞONLU & ELBİSE",
        SubmenuId::TrainerClothingBottoms => "PANTOLON, ŞORT, ETEK, SÜTYEN & MAYO",
        SubmenuId::TrainerClothingHeadwear => "ŞAPKA, BERE, GÖZLÜK & MASKELER",
        SubmenuId::TrainerClothingFootwear => "SPOR AYAKKABI, BOT, ÇANTA, SAAT & ELDİVEN",
        SubmenuId::TrainerClothingBrowser => "9.987 KIYAFET & AKSESUAR (TÜM KATALOG)",
        SubmenuId::TrainerOutfitsManager => "AYRIŞTIRILMIŞ TAM KOMBİNLER & KAYITLAR",
        SubmenuId::TrainerGroomingStudio => "SAÇ MODELLERİ, RENKLER & SAKAL",
        SubmenuId::TrainerBodyStudio => "VÜCUT TİPLERİ, FİZİK & 27 EKSEN",
        SubmenuId::TrainerTattooStudio => "ALAN & ALT BÖLGEYE GÖRE 1.458 DÖVME",
        SubmenuId::TrainerEquippedParts => "KIYAFET UYUMU, HIZLI TEMİZLEME & PARÇALAR",
        SubmenuId::TrainerStatus => "HOOK & MOTOR DURUMU",
        SubmenuId::PictureStudio | SubmenuId::TrainerPicture => {
            "BULANIKLIK GİDERME, KESKİNLEŞTİRME & RENK STÜDYOSU"
        }
    }
}

pub fn apply_mode_badge(mode: ApplyMode, lang: Language) -> &'static str {
    match lang {
        Language::English => return mode.badge(),
        Language::Chinese => return i18n_zh::apply_mode_badge(mode),
        Language::Turkish => {}
    }
    match mode {
        ApplyMode::LiveInstant => "CANLI",
        ApplyMode::PreDeviceAuto => "AÇILIŞTA OTO",
        ApplyMode::SyncSettings => "SONRAKİ AÇILIŞ",
        ApplyMode::Action => "İŞLEM",
        ApplyMode::Info => "DURUM",
    }
}

pub fn toggle_label(on: bool, lang: Language) -> &'static str {
    match lang {
        Language::English => {
            if on {
                "ON"
            } else {
                "OFF"
            }
        }
        Language::Turkish => {
            if on {
                "AÇIK"
            } else {
                "KAPALI"
            }
        }
        Language::Chinese => {
            if on {
                "开启"
            } else {
                "关闭"
            }
        }
    }
}

pub fn back_label(lang: Language) -> &'static str {
    match lang {
        Language::English => "‹ BACK",
        Language::Turkish => "‹ GERİ",
        Language::Chinese => "‹ 返回",
    }
}

pub fn tab_boost_label(lang: Language) -> &'static str {
    match lang {
        Language::Chinese => "加速",
        Language::English | Language::Turkish => "BOOST",
    }
}

pub fn tab_trainer_label(active_cheats: usize, lang: Language) -> String {
    match lang {
        Language::Chinese => {
            if active_cheats > 0 {
                format!("修改器·{active_cheats}")
            } else {
                "修改器".to_owned()
            }
        }
        Language::English | Language::Turkish => {
            if active_cheats > 0 {
                format!("TRAINER·{active_cheats}")
            } else {
                "TRAINER".to_owned()
            }
        }
    }
}

pub fn footer_hint(
    lang: Language,
    is_trainer: bool,
    open_k: &str,
    tr_k: &str,
    wp_k: &str,
    has_waypoint: bool,
) -> String {
    match lang {
        Language::English => {
            if is_trainer {
                if has_waypoint {
                    format!(
                        "[{tr_k}] Trainer   •   [Tab] Boost   •   [{wp_k}] Waypoint   •   RClick: Back"
                    )
                } else {
                    format!("[{tr_k}] Trainer   •   [Tab] Boost   •   RClick: Back")
                }
            } else {
                format!(
                    "[{open_k}] Boost   •   [{tr_k}] Trainer   •   [Tab] Switch   •   RClick: Back"
                )
            }
        }
        Language::Turkish => {
            if is_trainer {
                if has_waypoint {
                    format!(
                        "[{tr_k}] Trainer  •  [Tab] Boost  •  [{wp_k}] İşaret  •  Sağ Tık: Geri"
                    )
                } else {
                    format!("[{tr_k}] Trainer   •   [Tab] Boost   •   Sağ Tık: Geri")
                }
            } else {
                format!(
                    "[{open_k}] Boost   •   [{tr_k}] Trainer   •   [Tab] Geçiş   •   Sağ Tık: Geri"
                )
            }
        }
        Language::Chinese => {
            if is_trainer {
                if has_waypoint {
                    format!(
                        "[{tr_k}] 修改器  •  [Tab] 加速  •  [{wp_k}] 传送  •  右键: 返回"
                    )
                } else {
                    format!("[{tr_k}] 修改器   •   [Tab] 加速   •   右键: 返回")
                }
            } else {
                format!(
                    "[{open_k}] 加速   •   [{tr_k}] 修改器   •   [Tab] 切换   •   右键: 返回"
                )
            }
        }
    }
}

pub fn tr<'a>(lang: Language, text: &'a str) -> Cow<'a, str> {
    if lang == Language::English || text.is_empty() {
        return Cow::Borrowed(text);
    }
    match lang {
        Language::English => Cow::Borrowed(text),
        Language::Turkish => {
            if let Some(exact) = tr_exact_turkish(text) {
                return Cow::Borrowed(exact);
            }
            if let Some(dynamic) = tr_dynamic_turkish(text) {
                return Cow::Owned(dynamic);
            }
            Cow::Borrowed(text)
        }
        Language::Chinese => {
            if let Some(exact) = i18n_zh::tr_exact(text) {
                return Cow::Borrowed(exact);
            }
            if let Some(dynamic) = i18n_zh::tr_dynamic(text) {
                return Cow::Owned(dynamic);
            }
            Cow::Borrowed(text)
        }
    }
}

fn tr_exact_turkish(s: &str) -> Option<&'static str> {
    Some(match s {
        // ---- Dividers (Boost & Trainer) ----
        "ACTIVE SWITCHES" => "AKTİF ANAHTARLAR",
        "APPLY CHANGES" => "DEĞİŞİKLİKLERİ UYGULA",
        "BOOST & FRAME GEN" => "PERFORMANS & KARE ÜRETİMİ",
        "CAPTURE & PACING" => "YAKALAMA & KARE ZAMANLAMA",
        "CONTROLS & MODS" => "KONTROLLER & MODLAR",
        "CUSTOM SLOTS (1-5)" => "ÖZEL SLOTLAR (1-5)",
        "DIRECTSTORAGE NVME" => "DIRECTSTORAGE NVME",
        "DISPLAY & FRAME GEN" => "EKRAN & KARE ÜRETİMİ",
        "MAX RT — SERIES X & S (2K & 4K)" => "MAKS RT — SERIES X & S (2K & 4K)",
        "MEMORY & RAY TRACING" => "BELLEK & IŞIN İZLEME",
        "MORE PRESETS" => "DİĞER PROFİLLER",
        "NAVIGATION & HOTKEYS" => "GEZİNME & KISAYOL TUŞLARI",
        "PROCESS & PACING" => "SÜREÇ & KARE ZAMANLAMA",
        "QUICK ACTIONS" => "HIZLI İŞLEMLER",
        "QUICK PRESETS" => "HIZLI PROFİLLER",
        "RELIGHTING (LIVE)" => "YENİDEN IŞIKLANDIRMA (CANLI)",
        "SHADERS & CPU PIPELINE" => "GÖLGELENDİRİCİ & İŞLEMCİ HATTI",
        "TUNED THREADS" => "AYARLANMIŞ İŞ PARÇACIKLARI",
        "UPDATES & MAINTENANCE" => "GÜNCELLEME & BAKIM",
        "WARNINGS" => "UYARILAR",
        "ADD STORY CASH" => "HİKAYE PARASI EKLE",
        "COMBAT MODS" => "ÇATIŞMA MODLARI",
        "JASON" => "JASON",
        "LIVE VEHICLE MODS" => "CANLI ARAÇ MODLARI",
        "LUCIA" => "LUCIA",
        "MAINTENANCE" => "BAKIM",
        "MOVEMENT & POWERS" => "HAREKET & SÜPER GÜÇLER",
        "NO MATCHES IN CLASS" => "BU SINIFTA EŞLEŞME YOK",
        "PAINT, DOORS & SECURITY" => "BOYA, KAPILAR & GÜVENLİK",
        "PHYSICS & POPULATION" => "FİZİK & YOĞUNLUK",
        "REMOVE / RESET" => "ÇIKAR / SIFIRLA",
        "SCENE & ENGINE" => "SAHNE & MOTOR",
        "SURVIVAL & COMFORT" => "HAYATTA KALMA & KONFOR",
        "WEATHER & ATMOSPHERE" => "HAVA DURUMU & ATMOSFER",
        "WORLD CHAOS" => "DÜNYA KAOSU",

        // ---- Status & UI chrome ----
        "RESTART NEEDED" => "YENİDEN BAŞLATMA GEREKLİ",
        "RVAS MISSING" => "RVA EKSİK",
        "HOOK: RVAS MISSING" => "HOOK: RVA EKSİK",
        "GAME RESOURCE  •  TTDB_UI SHOWROOM" => "OYUN KAYNAĞI  •  TTDB_UI VİTRİN",
        "GAME RESOURCE  •  TTDB_UI ARMORY" => "OYUN KAYNAĞI  •  TTDB_UI CEPHANELİK",
        "GAME RESOURCE  •  TTDB_UI WILDLIFE" => "OYUN KAYNAĞI  •  TTDB_UI YABAN HAYATI",
        "LOADING FROM TTDB_UI.TTPF..." => "TTDB_UI.TTPF ÜZERİNDEN YÜKLENİYOR...",
        "NO 2D ARMORY CARD IN TTDB_UI" => "TTDB_UI İÇİNDE 2D SİLAH KARTI YOK",
        "NO 2D WILDLIFE CARD IN TTDB_UI" => "TTDB_UI İÇİNDE 2D HAYVAN KARTI YOK",
        "NO 2D CARD  •  USE 3D WORLD GHOST PREVIEW" => "2D KART YOK  •  3D HAYALET ÖNİZLEMEYİ KULLAN",
        "OPTIMAL" => "OPTİMAL",
        "OPTIMAL — SMOOTH" => "OPTİMAL — AKICI",
        "VRAM SPILLOVER" => "VRAM TAŞMASI",
        "VRAM HEADROOM TIGHT" => "VRAM SINIRDA",
        "SHADER / CPU SPIKES" => "SHADER / CPU TAKILMA",
        "RAM PAGING TO SSD" => "RAM SSD'YE TAŞIYOR",
        "BELOW 15 FPS CLIFF" => "15 FPS ALTI DÜŞÜŞ",
        "REFLEX 2 < 70 FPS" => "REFLEX 2 < 70 FPS",
        "ON" => "AÇIK",
        "OFF" => "KAPALI",
        "READY" => "HAZIR",
        "IDLE" => "BOŞTA",
        "LIVE" => "CANLI",
        "WAIT" => "BEKLE",
        "MISSING" => "EKSİK",
        "ATTACHED" => "BAĞLI",
        "STANDBY" => "BEKLEMEDE",
        "APPLYING" => "UYGULANIYOR",
        "CONFLICT" => "ÇAKIŞMA",
        "ACTIVE" => "AKTİF",
        "SCANNING" => "TARANIYOR",
        "IN-WORLD" => "DÜNYADA",
        "FIX" => "DÜZELT",
        "RELOAD" => "YENİLE",
        "BUILT-IN" => "DAHİLİ",
        "ANIMAL" => "HAYVAN",
        "MORPH" => "DÖNÜŞÜM",
        "ADD-ON REQUIRED" => "EKLENTİ GEREKLİ",
        "READY (OFF)" => "HAZIR (KAPALI)",
        "ACTIVE (NVOFA)" => "AKTİF (NVOFA)",
        "F10 Off (NS FG Ready)" => "F10 Kapalı (NS FG Hazır)",
        "MERGED LIVE" => "DAHİLİ CANLI",
        "MERGED WAIT" => "DAHİLİ BEKLEMEDE",
        "Pending launch" => "Başlatma bekleniyor",
        "ON (Default)" => "AÇIK (Varsayılan)",
        "OFF (0)" => "KAPALI (0)",
        "ALL 5 ON" => "TÜM 5 AÇIK",
        "OFF (Fast)" => "KAPALI (Hızlı)",
        "ACTIVE (SLOW!)" => "AKTİF (YAVAŞ!)",
        "ON (Resident)" => "AÇIK (Kalıcı)",
        "OFF (Opted Out)" => "KAPALI",
        "OFF (LEAKS!)" => "KAPALI (SIZINTI!)",
        "Default (Off)" => "Varsayılan (Kapalı)",
        "Probing..." => "Taranıyor...",
        "Lucia (herself)" => "Lucia (kendisi)",
        "Jason (himself)" => "Jason (kendisi)",
        "Trainer standby — load into GTA VI world to execute live" => "Trainer beklemede — canlı çalıştırmak için GTA VI dünyasına gir",
        // ---- Status Rows (Presets, DLSS 5, Diagnostics, Trainer) ----
        "Detected PC" => "Algılanan PC",
        "Auto-detected via DXGI, CPUID & Display API" => "DXGI, CPUID ve Ekran API ile otomatik algılandı",
        "Active Profile" => "Aktif Profil",
        "Switches to CUSTOM when you tweak any knob" => "Herhangi bir ayarı değiştirdiğinde ÖZEL moda geçer",
        "Engine Status" => "Motor Durumu",
        "DLSS 5 Neural runtime detected & ready" => "DLSS 5 Sinir Ağı çalışma zamanı hazır",
        "Optional external add-on not installed (HLSL Clarity active)" => "İsteğe bağlı eklenti kurulu değil (HLSL Netlik aktif)",
        "Click 'DOWNLOAD DLSS 5' in M0-Mod-Menu-Larp.exe to auto-download & install into Larp\\M0ModMenu\\neural\\ (built-in Neural Clarity works without it)." => "Otomatik indirmek için M0-Mod-Menu-Larp.exe içinden 'DOWNLOAD DLSS 5'e tıkla (dahili Neural Clarity onsuz da çalışır).",
        "Frame Gen Sync" => "Kare Üretimi Eşitleme",
        "Conflict: turn Larp F10 Frame Gen OFF" => "Çakışma: Larp F10 Kare Üretimi'ni KAPAT",
        "Clean — no double Frame Gen stacking" => "Temiz — çift Kare Üretimi çakışması yok",
        "Use either DLSS 5 3x FG (with F10 FG Off) or Larp F10 FG (with NR Only)." => "Ya DLSS 5 3x FG (F10 FG Kapalı) ya da Larp F10 FG (Sadece NR) kullan.",
        "GitHub Update" => "GitHub Güncellemesi",
        "Auto-checks AntiDajjal/m0-mod-menu releases" => "AntiDajjal/m0-mod-menu sürümlerini otomatik kontrol eder",
        "Contacting api.github.com/repos/AntiDajjal/m0-mod-menu..." => "api.github.com/repos/AntiDajjal/m0-mod-menu ile iletişim kuruluyor...",
        "Auto-update check disabled in HUD & Themes (click Check Now below)." => "Otomatik güncelleme kontrolü kapalı (aşağıdan Şimdi Kontrol Et'e tıkla).",
        "Detected Hardware" => "Algılanan Donanım",
        "Auto-detected GPU, CPU, RAM & Display" => "Otomatik algılanan GPU, CPU, RAM ve Ekran",
        "Auto-Tune Profile" => "Oto-Ayar Profili",
        "Vendor-safe tuning (NVIDIA / AMD / Intel)" => "Üretici güvenli ayar (NVIDIA / AMD / Intel)",
        "Bottleneck Advisor" => "Darboğaz Danışmanı",
        "Real-time GPU, VRAM, and RAM check" => "Gerçek zamanlı GPU, VRAM ve RAM kontrolü",
        "NVIDIA Shader Heap" => "NVIDIA Shader Heap",
        "2048 MiB prevents Device Removed (0x887A0005)" => "2048 MiB, Device Removed (0x887A0005) çökmesini önler",
        "NVIDIA shader heap profile is healthy." => "NVIDIA shader heap profili sağlıklı.",
        "Still at 512 MiB — click Fix NVIDIA Shader Heap below." => "Hala 512 MiB — aşağıdan NVIDIA Shader Heap Düzelt'e tıkla.",
        "M0 Proxy Hook" => "M0 Proxy Hook",
        "Update-proof Larp\\bin\\dxgi.dll hook" => "Güncellemeye dayanıklı Larp\\bin\\dxgi.dll kancası",
        "OS Thread Governor" => "OS İş Parçacığı Yöneticisi",
        "Live thread priority tuning status" => "Canlı iş parçacığı öncelik durumu",
        "Warning" => "Uyarı",
        "Use Apply & Restart Larp to resolve" => "Çözmek için Uygula & Larp'ı Yeniden Başlat kullan",
        "Active and optimal." => "Aktif ve optimal.",
        "Enable in menu, then Apply & Restart Larp." => "Menüden aç, ardından Uygula & Larp'ı Yeniden Başlat'a tıkla.",
        "Active Console Tier" => "Aktif Konsol Modu",
        "Live Frame Generation" => "Canlı Kare Üretimi",
        "Engine Fast-Paths" => "Motor Hızlı Yolları",
        "D3D12 Debug Layer" => "D3D12 Hata Ayıklama Katmanı",
        "RAM Leak View Cap" => "RAM Sızıntı Görünüm Sınırı",
        "v1.2.0 Lookup Caches" => "v1.2.0 Arama Önbellekleri",
        "v1.2.4 Engine Caches" => "v1.2.4 Motor Önbellekleri",
        "WDDM Residency Priority" => "WDDM Bellek Yerleşim Önceliği",
        "Built-In Swap Engine" => "Dahili Değişim Motoru",
        "Alpha 1.4 hooks merged directly into M0 Mod Menu" => "Alpha 1.4 kancaları doğrudan M0 Mod Menu içine eklendi",
        "Ped Pool Standby" => "Ped Havuzu Beklemede",
        "Auto-scans live ped models once loaded into world" => "Dünyaya girince canlı ped modellerini otomatik tarar",
        "Use Clone Self as Bodyguard above or Refresh Catalog in-world." => "Yukarıdan Kendini Koruma Klonla'yı veya dünyada Kataloğu Yenile'yi kullan.",
        "Animal Database Empty" => "Hayvan Veritabanı Boş",
        "Engine Hook" => "Motor Hook",
        "5-byte CALL rel32 main-thread tick dispatcher" => "5 bayt CALL rel32 ana iş parçacığı döngü dağıtıcısı",
        "RVA Database" => "RVA Veritabanı",
        "Loaded from Larp\\M0ModMenu\\trainer\\rvas.json" => "Larp\\M0ModMenu\\trainer\\rvas.json dosyasından yüklendi",
        "Schema v37 verified Xbox 1.0.2.1 title offsets." => "Şema v37 doğrulanmış Xbox 1.0.2.1 ofsetleri.",
        "Title Base / Ticks" => "Oyun Tabanı / Döngü",
        "Mapped game_scarlett_master.exe image base" => "Eşlenmiş game_scarlett_master.exe bellek tabanı",
        "Auto-attaches smoothly once Larp loads GTA VI." => "Larp GTA VI'yı yüklediğinde otomatik bağlanır.",
        "Player Coords / HP" => "Oyuncu Konumu / Can",
        "Live world telemetry updated every 250ms" => "Her 250ms güncellenen canlı dünya telemetrisi",
        "Live Catalogs" => "Canlı Kataloglar",
        "Vehicles / Weapons / Peds / World Atlas Locations" => "Araçlar / Silahlar / Pedler / Dünya Atlası Konumları",
        "Vehicles, weapons & peds auto-populate from RAM in-world." => "Araçlar, silahlar ve pedler dünyada RAM'den otomatik dolar.",
        "Built into [F4] Trainer — no standalone DLL or F5 clash" => "[F4] Trainer'a gömülü — ayrı DLL veya F5 çakışması yok",
        "Insert=Boost | F4=Trainer+Swap | F6=Waypoint | F7-F10=Larp." => "Insert=Boost | F4=Trainer+Değişim | F6=İşaret | F7-F10=Larp.",
        "Larp Boost Governor & Engine Injector armed — waiting for frames" => "M0 Yönetici & Motor Enjektörü hazır — kare bekleniyor",
        "Frame pacing, VRAM, and RAM are within healthy bounds." => "Kare zamanlaması, VRAM ve RAM sağlıklı sınırlarda.",
        "$100M CAP" => "$100M LİMİT",
        "Reset stutter & hitch counters" => "Takılma ve donma sayaçları sıfırlandı",
        "Checking GitHub (AntiDajjal/m0-mod-menu) for updates..." => "GitHub (AntiDajjal/m0-mod-menu) güncellemeleri denetleniyor...",
        "AUTO-TUNED" => "OTO-AYARLI",
        "CUSTOM" => "ÖZEL",
        "STOCK A/B" => "VARSAYILAN A/B",
        "LOW VRAM" => "DÜŞÜK VRAM",
        "MAX 4K RT" => "MAKS 4K RT",
        "MAX FPS (S)" => "MAKS FPS (S)",
        "SERIES X BAL" => "SERIES X DENGELİ",
        "CUSTOM #1" => "ÖZEL #1",
        "CUSTOM #2" => "ÖZEL #2",
        "CUSTOM #3" => "ÖZEL #3",
        "CUSTOM #4" => "ÖZEL #4",
        "CUSTOM #5" => "ÖZEL #5",

        // ---- Trainer Segregated Sub-Tabs & Section Dividers ----
        "All" => "Tümü",
        "Ride & Gun" => "Araç & Silah",
        "World" => "Dünya",
        "Vitals & Law" => "Can & Polis",
        "Superpowers" => "Süper Güç",
        "Survival" => "Hayatta Kalma",
        "Camera & Scale" => "Kamera & Boy",
        "Catalog" => "Katalog",
        "Spawn Setup" => "Oluşturma",
        "Garage & Clean" => "Garaj & Temiz",
        "Garage & Tune" => "Garaj & Ayar",
        "Power & Air" => "Güç & Uçuş",
        "Paint & Neon" => "Boya & Neon",
        "Doors & Locks" => "Kapı & Kilit",
        "Armory & Ammo" => "Silah & Mermi",
        "Combat Mods" => "Savaş Modları",
        "Special & Fun" => "Özel & Eğlence",
        "Quick & FreeCam" => "Hızlı & Kamera",
        "World Atlas" => "Dünya Atlası",
        "Bookmarks" => "Yer İmleri",
        "Map & Time" => "Harita & Saat",
        "Weather & Sky" => "Hava & Gökyüzü",
        "Physics" => "Fizik",
        "Population" => "Trafik & NPC",
        "Bodyguards" => "Korumalar",
        "Ped Spawner" => "NPC Oluştur",
        "World Chaos" => "Dünya Kaosu",
        "Studios" => "Stüdyolar",
        "Fitting & Rules" => "Uyum & Kurallar",
        "Quick Actions" => "Hızlı İşlem",
        "Fursuit Mod" => "Fursuit Modu",
        "VEHICLES & ARSENAL" => "ARAÇLAR & CEPHANELİK",
        "WORLD, MAP & VISUALS" => "DÜNYA, HARİTA & GÖRSEL",
        "CHAOS, PRESETS & SYSTEM" => "KAOS, PROFİL & SİSTEM",
        "RELATED" => "İLGİLİ MENÜLER",
        "STEALTH" => "GİZLİLİK",
        "APPEARANCE" => "GÖRÜNÜM",
        "SPAWN PAINT & TUNING" => "OLUŞTURMA BOYA & AYAR",
        "SPAWNED CLEANUP" => "OLUŞTURULAN ARAÇ TEMİZLİĞİ",
        "PROTECTION & BOOST" => "KORUMA & GÜÇ",
        "FLIGHT & HANDLING" => "UÇUŞ & SÜRÜŞ",
        "QUICK PAINT & NEON" => "HIZLI BOYA & NEON",
        "AMMO & CONDITION" => "MERMİ & DURUM",
        "QUICK FUN GUN PICKS" => "HIZLI EĞLENCE SİLAHLARI",
        "MORE CHAOS" => "DAHA FAZLA KAOS",
        "MAP VISIBILITY" => "HARİTA GÖRÜNÜRLÜĞÜ",
        "No Saved Bookmarks" => "Kayıtlı Yer İmi Yok",

        // ---- Main Boost Menu Labels & Descriptions ----
        "Auto-Tune & Presets" => "Oto-Ayar & Hazır Profiller",
        "Auto-tunes for your PC + Max RT Series X/S 2K & 4K + 5 slots" => "PC'ne göre otomatik ayar + Maks RT 2K/4K + 5 slot",
        "DLSS 5 Neural Engine" => "DLSS 5 Sinir Ağı Motoru",
        "Built-in DLSS 5 NR + 3x FG (Shift+Insert)" => "Dahili DLSS 5 NR + 3x FG (Shift+Insert)",
        "Headless 10-bit DDA capture, NVOFA motion, and 60 FPS pacer." => "10-bit DDA yakalama, NVOFA hareket tahmini ve 60 FPS zamanlayıcı.",
        "CPU & Thread Governor" => "İşlemci & İş Parçacığı Yöneticisi",
        "Live thread priority, EcoQoS, 1ms timer, FPS cap" => "Canlı öncelik, EcoQoS, 1ms zamanlayıcı ve FPS sınırı",
        "Tunes Larp audio, frame pacer, DirectStorage, and compiler threads live." => "Larp ses, kare zamanlayıcı, DirectStorage ve derleyici iş parçacıklarını canlı ayarlar.",
        "Larp Engine & Storage" => "Larp Motoru & Depolama",
        "Shader hitches, Hot Drawn PSOs, v1.2.0 caches" => "Shader takılmaları, sıcak PSO'lar ve önbellekler",
        "Shader hitches, Hot Drawn PSOs, v1.2.4 caches" => "Shader takılmaları, sıcak PSO'lar ve v1.2.4 önbellekleri",
        "Controls pipeline wait cap, drawn PSO residency, lookup caches, and NVMe." => "Pipeline bekleme sınırı, PSO kalıcılığı, doku önbelleği ve NVMe ayarları.",
        "VRAM & Ray Tracing" => "VRAM & Işın İzleme (RT)",
        "Live VRAM monitor, mip cap, and sparse RT pool" => "Canlı VRAM izleme, mip sınırı ve seyrek RT havuzu",
        "Balances GPU streaming, alias pools, kept mips, and DXR triangle memory." => "GPU akış bütçesi, alias havuzları, mip belleği ve DXR üçgen havuzunu dengeler.",
        "Visuals & Controls" => "Görseller & Kontroller",
        "Clarity shader, DLSS M, Shadow Fix, HDR & Input" => "Netlik shader'ı, DLSS M, Gölge Düzeltme, HDR ve Giriş",
        "Adjusts Neural Clarity, shadow/TAA fixes, mouse camera, and flight." => "Neural Clarity, gölge/TAA düzeltmeleri, fare kamerası ve uçuş kontrolünü ayarlar.",
        "HUD & Themes" => "HUD, Temalar & Dil",
        "FPS HUD, frametime graph, themes, and hotkeys" => "FPS göstergesi, kare grafiği, temalar, dil ve kısayollar",
        "Customize overlay corner, glass theme, info card, and mouse navigation." => "HUD konumu, cam tema, dil, bilgi kartı ve fare kontrolünü özelleştir.",
        "Diagnostics" => "Tanılama & Bakım",
        "Live bottleneck check, NVIDIA heap, and switches" => "Canlı darboğaz kontrolü, NVIDIA heap ve anahtarlar",
        "Inspect active v1.2.0 switches, thread priorities, and zip logs." => "Aktif motor anahtarlarını, öncelikleri incele ve temiz günlük paketi oluştur.",
        "Inspect active v1.2.4 switches, thread priorities, and zip logs." => "Aktif v1.2.4 anahtarlarını, öncelikleri incele ve temiz günlük paketi oluştur.",
        "Built-in Trainer, Vehicle Showroom & Protagonist Swap" => "Dahili Trainer, Araç Vitrini ve Ana Karakter Değişimi",
        "All-in-one trainer with live 2D vehicle renders & crash-shielded swap." => "Canlı 2D araç vitrini ve çökme korumalı karakter değişimli hepsi bir arada trainer.",
        "Apply & Restart Larp" => "Uygula & Larp'ı Yeniden Başlat",
        "Saves options.ini / F10 settings and relaunches" => "options.ini / F10 ayarlarını kaydedip yeniden başlatır",
        "Writes safe backups and cleanly restarts Series X or Series S." => "Güvenli yedek alır ve Series X veya Series S modunu temizce yeniden başlatır.",
        "Writes configs and restarts Larp cleanly" => "Ayarları yazar ve Larp'ı temiz şekilde yeniden başlatır",
        "Applies all engine, VRAM, and picture changes immediately." => "Tüm motor, VRAM ve görüntü değişikliklerini hemen uygular.",

        // ---- Presets & Slots ----
        "Auto-Optimize PC + F10 Settings" => "PC + F10 Ayarlarını Oto-Optimize Et",
        "Re-Detect & Auto-Tune (Keep F10)" => "Yeniden Algıla & Oto-Ayarla (F10 Koru)",
        "Re-Detect & Auto-Tune My PC" => "PC'mi Yeniden Algıla & Oto-Ayarla",
        "Calibrates VRAM, CPU threads, RAM & GPU vendor automatically" => "VRAM, işlemci, RAM ve ekran kartını otomatik kalibre eder",
        "Smart Auto-Tuned" => "Akıllı Oto-Ayar",
        "Hardware-calibrated defaults — keeps current F10 picture" => "Donanıma göre kalibre edilmiş varsayılanlar — F10 görüntüsünü korur",
        "Max FPS (Series S 1440p)" => "Maks FPS (Series S 1440p)",
        "Highest base FPS — ideal for 6-8 core CPUs & 8-12 GB GPUs" => "En yüksek temel FPS — 6-8 çekirdek CPU ve 8-12 GB GPU için ideal",
        "Series X Balanced (1440p)" => "Series X Dengeli (1440p)",
        "Full Series X RT world at 1440p Quality" => "1440p Kalite'de tam Series X RT dünyası",
        "Max RT — Series X (2K / 1440p)" => "Maks RT — Series X (2K / 1440p)",
        "Full Series X RT at 2K (1440p) + sparse RT pool + city-safe" => "2K'da tam Series X RT + seyrek RT havuzu + şehir koruması",
        "Max RT — Series S (2K / 1440p)" => "Maks RT — Series S (2K / 1440p)",
        "High-FPS Series S Max RT at 2K (1440p) + city-safe tuning" => "2K'da yüksek FPS Series S Maks RT + şehir ayarı",
        "Max RT — Series X (4K / 2160p)" => "Maks RT — Series X (4K / 2160p)",
        "Flagship Series X Max RT at 4K (2160p) + sparse RT pool" => "4K'da amiral gemisi Series X Maks RT + seyrek RT havuzu",
        "Max RT — Series S (4K / 2160p)" => "Maks RT — Series S (4K / 2160p)",
        "Crisp 4K (2160p) Series S Max RT with lighter base GPU load" => "Daha hafif GPU yüküyle keskin 4K Series S Maks RT",
        "Max Visuals (4K + High FG)" => "Maks Görsel (4K + Yüksek FG)",
        "Series X 4K output for 16-24 GB+ GPUs (clean stock culling)" => "16-24 GB+ GPU'lar için Series X 4K çıkış",
        "Low-VRAM Safe (6-12 GB)" => "Düşük VRAM Güvenli (6-12 GB)",
        "Prevents PCIe spillover on 6-12 GB cards" => "6-12 GB ekran kartlarında PCIe bellek taşmasını önler",
        "Series S 1080p, 2500 MB stream budget, shared alias pools & 512 MiB mips." => "Series S 1080p, 2500 MB akış bütçesi, paylaşımlı havuz ve 512 MiB mip.",
        "DLSS 5 Neural (No F10 FG)" => "DLSS 5 Neural (F10 FG Kapalı)",
        "NVIDIA-only DLSS 5 NeuralScreen (disables F10 FG & tweaks)" => "Yalnızca NVIDIA DLSS 5 NeuralScreen (F10 FG ve ek ayarlar kapalı)",
        "Enables DLSS 5 Neural at 2K Series X with F10 Frame Gen, Reflex 2, and extra post-processing off." => "2K Series X üzerinde F10 Frame Gen, Reflex 2 ve ek efektler kapalıyken DLSS 5 Neural açar.",
        "Stock Clean (A/B Compare)" => "Temiz Varsayılan (A/B Karşılaştır)",
        "Stock Clean (0 M0 Gfx / A/B)" => "Stok Temiz (0 M0 Gfx / A/B)",
        "STOCK (0 M0 GFX)" => "STOK (0 M0 GFX)",
        "Restores stock priorities and disables M0 Engine switches" => "Varsayılan önceliklere döner ve M0 Motor anahtarlarını kapatır",
        "Zero M0 graphics tweaks — keeps [F4] Trainer & [Insert] Menu" => "0 M0 grafik müdahalesi — [F4] Trainer ve [Insert] Menü aktif kalır",
        "Clean baseline for comparing performance before and after tuning." => "Ayar öncesi ve sonrası performans karşılaştırması için temiz taban.",
        "Restores stock priorities and disables all M0 graphics/env/INI overrides." => "Varsayılan önceliklere döner ve tüm M0 grafik/env/INI geçersiz kılmalarını kapatır.",
        "F10 Picture Sync" => "F10 Görüntü Eşitleme",
        "Optional F10 settings.ini sync on Apply" => "Uygularken isteğe bağlı F10 settings.ini eşitlemesi",
        "Leave on Keep Current F10 to manage picture settings yourself in F10." => "Görüntüyü F10'dan kendin yönetmek için Mevcut F10'u Koru'da bırak.",
        "Load Slot #1 (Unleashed)" => "Slot #1 Yükle (Serbest)",
        "Restores saved slot_1.ini" => "Kayıtlı slot_1.ini ayarlarını geri yükler",
        "Save -> Slot #1" => "Kaydet -> Slot #1",
        "Saves current settings to slot_1.ini" => "Mevcut ayarları slot_1.ini dosyasına kaydeder",
        "Load Slot #2 (Locked Pace)" => "Slot #2 Yükle (Sabit Tempo)",
        "Restores saved slot_2.ini" => "Kayıtlı slot_2.ini ayarlarını geri yükler",
        "Save -> Slot #2" => "Kaydet -> Slot #2",
        "Saves current settings to slot_2.ini" => "Mevcut ayarları slot_2.ini dosyasına kaydeder",
        "Load Slot #3 (Series S)" => "Slot #3 Yükle (Series S)",
        "Restores saved slot_3.ini" => "Kayıtlı slot_3.ini ayarlarını geri yükler",
        "Save -> Slot #3" => "Kaydet -> Slot #3",
        "Saves current settings to slot_3.ini" => "Mevcut ayarları slot_3.ini dosyasına kaydeder",
        "Load Slot #4 (Max RT - X)" => "Slot #4 Yükle (Maks RT - X)",
        "Restores Series X Max RT slot_4.ini" => "Series X Maks RT slot_4.ini ayarlarını yükler",
        "Save -> Slot #4" => "Kaydet -> Slot #4",
        "Saves current settings to slot_4.ini" => "Mevcut ayarları slot_4.ini dosyasına kaydeder",
        "Load Slot #5 (Max RT - S)" => "Slot #5 Yükle (Maks RT - S)",
        "Restores Series S Max RT slot_5.ini" => "Series S Maks RT slot_5.ini ayarlarını yükler",
        "Save -> Slot #5" => "Kaydet -> Slot #5",
        "Saves current settings to slot_5.ini" => "Mevcut ayarları slot_5.ini dosyasına kaydeder",
        "Sync Only (Next Launch)" => "Sadece Eşitle (Sonraki Açılış)",
        "Writes options.ini without restarting now" => "Şimdi yeniden başlatmadan options.ini dosyasını yazar",
        "Changes take effect the next time you start Larp." => "Değişiklikler Larp'ı bir sonraki açışında devreye girer.",

        // ---- DLSS 5 Neural Engine ----
        "Toggle live anytime with Shift+Menu hotkey" => "Shift+Menü tuşuyla istediğin an açıp kapat",
        "Requires optional NeuralScreen add-on (built-in Neural Clarity works free!)" => "İsteğe bağlı NeuralScreen eklentisi gerekir (dahili Neural Clarity ücretsiz çalışır!)",
        "Classic Smooth (3x FG)" => "Klasik Akıcı (3x FG)",
        "DDA 10-bit + 60 Cap + Faithful + Full 3x FG" => "DDA 10-bit + 60 Sınır + Sadık + Tam 3x FG",
        "Matches smooth NeuralScreen tuning. Turn Larp F10 Frame Gen OFF." => "Akıcı NeuralScreen ayarına uyar. Larp F10 Kare Üretimi'ni KAPAT.",
        "Natural + 3x FG" => "Doğal + 3x FG",
        "Stronger Natural look + DDA 10-bit + Full 3x FG" => "Daha güçlü Doğal görünüm + DDA 10-bit + Tam 3x FG",
        "Full 100% Natural relighting with 65% Boost. Turn F10 Frame Gen OFF." => "%65 Boost ile %100 Doğal ışıklandırma. F10 Kare Üretimi'ni KAPAT.",
        "NR Only (Keep F10 FG)" => "Sadece NR (F10 FG Kalsın)",
        "Pairs cleanly with Larp v1.1.12 F10 2x-6x MFG" => "Larp F10 2x-6x MFG ile sorunsuz çalışır",
        "DDA 10-bit + Faithful relighting with Built-In DLSS 5 FG off." => "Dahili DLSS 5 FG kapalıyken DDA 10-bit + Sadık ışıklandırma.",
        "Cinema HDR (75% + 3x)" => "Sinema HDR (%75 + 3x)",
        "Richer lighting + 75% Boost + Auto HDR10" => "Daha zengin ışık + %75 Boost + Otomatik HDR10",
        "Cinematic relighting with Full Quality 3x DLSS-G." => "Tam Kalite 3x DLSS-G ile sinematik ışıklandırma.",
        "Capture Backend" => "Yakalama Altyapısı",
        "DDA 10-bit is smoothest; use WGC only for OBS" => "DDA 10-bit en akıcısıdır; WGC'yi sadece OBS için kullan",
        "DDA captures 10-bit FP16 synced to DWM. WGC allows OBS overlay capture." => "DDA 10-bit FP16 yakalar. WGC, OBS ile katman kaydına izin verir.",
        "Input Frame Cap" => "Giriş Kare Sınırı",
        "Recommended: 60 FPS for steady DLSS-G pacing" => "Önerilen: Dengeli DLSS-G temposu için 60 FPS",
        "Monotonic frame pacer prevents GPU starvation and catch-up bursts." => "Monotonik kare zamanlayıcı GPU tıkanmasını ve ani sıçramaları önler.",
        "Look Profile" => "Görünüm Profili",
        "Faithful (subtle), Natural, Cinematic, Overdrive" => "Sadık (hafif), Doğal, Sinematik, Aşırı",
        "Sets calibrated Style, Intensity, Tone, Structure, and Skin live." => "Stil, Yoğunluk, Ton, Doku ve Cilt ayarlarını canlı uygular.",
        "Look Style" => "Görünüm Stili",
        "Changes neural relighting model live in 0ms" => "Sinir ağı ışık modelini 0ms'de canlı değiştirir",
        "Switch between Sharp, Natural, and Cinematic neural models." => "Keskin, Doğal ve Sinematik modeller arasında geçiş yapar.",
        "Intensity" => "Yoğunluk",
        "Overall DLSS 5 neural blend (70% = clean)" => "Genel DLSS 5 karışım oranı (%70 = temiz)",
        "Lower for subtle realism, raise to 100% for maximum relighting." => "Doğallık için düşür, maksimum ışık etkisi için %100'e çıkar.",
        "Local Tone" => "Yerel Ton",
        "Shadow and highlight depth (0.25-0.50 ideal)" => "Gölge ve parlaklık derinliği (0.25-0.50 ideal)",
        "Lower keeps nights punchy; higher lifts shadows dramatically." => "Düşük değer geceleri canlı tutar; yüksek değer gölgeleri açar.",
        "Local Structure" => "Yerel Doku",
        "Material and micro-surface detail (0.75-1.00)" => "Materyal ve mikro yüzey detayı (0.75-1.00)",
        "Sharpens roads, walls, foliage, and reflections via neural pass." => "Yollar, duvarlar, bitki örtüsü ve yansımaları keskinleştirir.",
        "Skin Structure" => "Cilt Dokusu",
        "Portrait and cutscene skin texture detail" => "Portre ve ara sahnelerde cilt detay seviyesi",
        "Off leaves faces natural; 1.00+ sharpens close-up skin detail." => "Kapalı yüzleri doğal bırakır; 1.00+ yakın çekimleri keskinleştirir.",
        "Work Scale" => "Çalışma Ölçeği",
        "65% Boost = 2x faster NR with full 1440p sharpness" => "%65 Boost = tam keskinlikle 2 kat hızlı NR",
        "Adds the neural delta onto your native frame so UI stays 1:1 sharp." => "Sinir farkını yerel kareye ekler, arayüz 1:1 keskin kalır.",
        "NR Interval" => "NR Aralığı",
        "NR Passes" => "NR Geçiş Sayısı",
        "1x Fast" => "1x Hızlı",
        "2x Cascade" => "2x Kaskad",
        "3x Deep" => "3x Derin",
        "Transfer Strength" => "Aktarım Gücü",
        "Colour Strength" => "Renk Gücü",
        "Skin Protection" => "Cilt Koruması",
        "PreSR Spatial Comp" => "PreSR Uzamsal Sıkıştırma",
        "Above 100% extrapolates lighting punch (Overdrive)" => "%100 üzeri aydınlatma etkisini güçlendirir (Overdrive)",
        "Splits color saturation from light transfer (OptiScaler PreSR)" => "Renk doygunluğunu ışık aktarımından ayırır (OptiScaler PreSR)",
        "Protects Lucia/Jason skin while boosting street/foliage detail" => "Sokak/bitki detayı artarken Lucia/Jason cildini korur",
        "Foveated peripheral NR compression (saves PreSR VRAM on launch)" => "Çevresel foveated NR sıkıştırma (başlatmada PreSR VRAM tasarrufu)",
        "1x (12GB Safe)" => "1x (12GB Güvenli)",
        "Low VRAM (16 GB Safe)" => "Düşük VRAM (16 GB Güvenli)",
        "Cascade Balanced" => "Kaskad Dengeli",
        "Cascade Balanced (2x Pass)" => "Kaskad Dengeli (2x Geçiş)",
        "NR Model Preset" => "NR Model Ön Ayarı",
        "Phase Profiler (NS_PHASE)" => "Aşama Profilleyici (NS_PHASE)",
        "Lens Exposure" => "Lens Pozlama",
        "Lens Contrast" => "Lens Kontrast",
        "Lens Saturation" => "Lens Doygunluk",
        "Lens Warmth" => "Lens Sıcaklık",
        "Lens Tint" => "Lens Renk Tonu",
        "Stabilizer Strength" => "Dengeleyici Gücü",
        "GPU Capture Wait (DDA)" => "GPU Yakalama Bekleme (DDA)",
        "FG HUD Protection" => "FG HUD Koruması",
        "RCAS paused while DLSS 5 active" => "DLSS 5 etkinken RCAS duraklatıldı",
        "Paused (DLSS 5)" => "Duraklatıldı (DLSS 5)",
        "Cinema HDR (Auto + 2x)" => "Sinema HDR (Otomatik + 2x)",
        "55% Boost + 2x Interval + 1x Pass + NS_STAB Off + FG Off" => "%55 Boost + 2x Aralık + 1x Geçiş + NS_STAB Kapalı + FG Kapalı",
        "DDA 10-bit + Your Scale + Faithful + 2x FG (turn F10 FG OFF)" => "DDA 10-bit + Ölçeğin + Sadık + 2x FG (F10 FG KAPAT)",
        "DDA 10-bit + Your Scale + Every-Frame NR + Faithful + 2x FG" => "DDA 10-bit + Ölçeğin + Her Kare NR + Sadık + 2x FG",
        "Stronger Natural look + Your Scale + 2x FG (turn F10 FG OFF)" => "Daha güçlü Doğal görünüm + Ölçeğin + 2x FG (F10 FG KAPAT)",
        "Stronger Natural look + DDA 10-bit + Your Scale + 2x FG" => "Daha güçlü Doğal görünüm + DDA 10-bit + Ölçeğin + 2x FG",
        "Richer lighting + Your Scale + Auto HDR10 (turn F10 FG OFF)" => "Daha zengin ışık + Ölçeğin + Oto HDR10 (F10 FG KAPAT)",
        "Richer lighting + Your Scale + Auto HDR10" => "Daha zengin ışık + Ölçeğin + Otomatik HDR10",
        "55-60% Boost = crisp 1:1 text + ~40% lower NR VRAM" => "%55-60 Boost = net 1:1 metin + ~%40 daha az NR VRAM",
        "Single NR pass — lowest VRAM & fastest frame pacing" => "Tek NR geçişi — en düşük VRAM ve en akıcı kare zamanlaması",
        "Stronger dual-pass NR cascade (~2x NR VRAM/GPU cost)" => "Güçlü çift geçişli NR kaskadı (~2x NR VRAM/GPU maliyeti)",
        "Auto-locked to 1x on <= 12 GB VRAM GPUs" => "<= 12 GB VRAM GPU'larda otomatik 1x kilitli",
        "Every Frame is cleanest; 2nd Frame boosts FPS" => "Her Kare en temizidir; 2. Kare FPS'i artırır",
        "Carries neural edits via NVOFA motion between full evaluations." => "Tam kareler arasında NVOFA hareket verisiyle geçiş yapar.",
        "Temporal Stabilizer" => "Zamansal Dengeleyici",
        "Recommended ON — cuts shimmer by ~45%" => "AÇIK önerilir — titremeyi ~%45 azaltır",
        "Stabilizes neural deltas without delaying native pixels." => "Yerel pikselleri geciktirmeden titremeyi dengeler.",
        "Split Comparison" => "Bölünmüş Karşılaştırma",
        "Live Before / After divider on screen" => "Ekranda canlı Öncesi / Sonrası ayırıcı",
        "Left shows raw Larp; right shows DLSS 5 Neural Rendering." => "Sol ham Larp'ı, sağ DLSS 5 Sinir Görüntülemeyi gösterir.",
        "DLSS 5 Frame Gen" => "DLSS 5 Kare Üretimi",
        "Post-NR DLSS-G 2x-6x (turn F10 FG OFF)" => "NR sonrası DLSS-G 2x-6x (F10 FG KAPALI olsun)",
        "Post-NR DLSS-G 2x-6x (turn F10 FG OFF before enabling)" => "NR sonrası DLSS-G 2x-6x (açmadan önce F10 FG'yi KAPAT)",
        "Post-NR DLSS-G 2x-6x ready — Larp Frame Gen is OFF" => "NR sonrası DLSS-G 2x-6x hazır — Larp Kare Üretimi KAPALI",
        "Requires RTX 40/50 hardware — set Off on RTX 30/20 (use F10 FSR FG)" => "RTX 40/50 donanımı gerekir — RTX 30/20'de Kapalı bırak (F10 FSR FG kullan)",
        "RTX 40/50 only — clean OFF on RTX 30/20 (pair NR with F10 FSR FG)" => "Sadece RTX 40/50 — RTX 30/20'de KAPALI bırak (NR + F10 FSR FG kullan)",
        "Requires RTX 40/50 hardware — keep NS FG Off on RTX 30/20" => "RTX 40/50 donanımı gerekir — RTX 30/20'de NS FG'yi Kapalı tut",
        "Clean — DLSS 5 NR paired with Larp F10 Frame Gen" => "Temiz — DLSS 5 NR, Larp F10 Kare Üretimi ile eşleşti",
        "RTX 30/20: Set NS FG Off" => "RTX 30/20: NS FG'yi Kapat",
        "NR Ready (Use F10 FSR FG)" => "NR Hazır (F10 FSR FG Kullan)",
        "DLSS-G requires RTX 40/50 Optical Flow hardware. Keep Off on RTX 30/20 (DLSS 5 NR still works with 55-65% Work Scale!)." => "DLSS-G için RTX 40/50 Optical Flow donanımı gerekir. RTX 30/20'de Kapalı tut (DLSS 5 NR %55-65 Çalışma Ölçeği ile çalışır!).",
        "RTX 30/20 supports DLSS 5 Neural Rendering (set Work Scale 55-65% Boost) — keep NS DLSS-G Off and use Larp F10 FSR FG if needed." => "RTX 30/20 DLSS 5 Sinir Görüntüleme destekler (%55-65 Çalışma Ölçeği ayarla) — NS DLSS-G Kapalı kalsın, gerekirse F10 FSR FG kullan.",
        "Generates frames after DLSS 5 NR on a dedicated present queue." => "DLSS 5 sonrasında ayrı sunum kuyruğunda ek kareler üretir.",
        "FG Lite (Preset C)" => "FG Hafif (Profil C)",
        "Recommended OFF for Full Quality DLSS-G" => "Tam Kalite DLSS-G için KAPALI önerilir",
        "OFF gives cleaner motion; ON uses lighter Preset C blending." => "KAPALI daha temiz hareket verir; AÇIK daha hafif karıştırır.",
        "HDR10 Mode" => "HDR10 Modu",
        "Auto matches Larp SDR or HDR10 swapchain" => "Larp SDR veya HDR10 çıkışına otomatik uyar",
        "Keep Auto to match Larp's live SDR/HDR10 swapchain" => "Larp'ın canlı SDR/HDR10 çıkışına uyması için Oto bırak",
        "Controls DLSS 5 worker color space only (enable Native HDR10 in Visuals & Controls to engage monitor HDR)." => "Yalnızca DLSS 5 renk uzayını kontrol eder (monitör HDR için Görseller & Kontroller'den Yerel HDR10'u aç).",
        "Automatically switches between SDR and 10-bit PQ HDR10." => "SDR ve 10-bit PQ HDR10 arasında otomatik geçiş yapar.",
        "Auto-Pause Clarity" => "Clarity'yi Otomatik Duraklat",
        "Recommended ON — avoids double post-processing" => "AÇIK önerilir — çift işlemeyi önler",
        "Pauses HLSL Clarity while DLSS 5 runs and restores it when off." => "DLSS 5 açıkken HLSL Clarity'yi duraklatır, kapanınca geri açar.",

        // ---- CPU & Thread Governor ----
        "Live OS Governor" => "Canlı İşletim Sistemi Yöneticisi",
        "Master switch — cleanly reverts all threads on OFF" => "Ana anahtar — kapanınca tüm iş parçacıklarını eski haline döndürür",
        "Tunes Larp thread priorities in background at 0.00ms Present cost." => "Arka planda 0.00ms maliyetle Larp iş parçacığı önceliklerini ayarlar.",
        "Audio Guard (XMA +2)" => "Ses Koruması (XMA +2)",
        "Stops voice/radio crackle + locks audio heap" => "Ses/radyo cızırtısını durdurur ve ses belleğini kilitler",
        "Pins XMA audio thread to Highest (+2) and enables audio RAM lock." => "XMA ses iş parçacığını En Yüksek (+2) önceliğe sabitler.",
        "DSP Reverb Bypass (v1.2.6)" => "DSP Yankı Atla (v1.2.6)",
        "Sets LARP_DSP_REVERB=0 to cut CPU audio stutter" => "CPU ses takılmasını azaltmak için LARP_DSP_REVERB=0 ayarlar",
        "Bypasses CPU convolution reverb (LarpCity v1.2.6-rc.2+). Slightly drier sound; off by default." => "CPU yankı filtresini atlar (LarpCity v1.2.6-rc.2+). Ses hafif daha kuru olur; varsayılan kapalıdır.",
        "Audio DSP Reverb Bypass" => "Ses DSP Yankı Atla",
        "Render Thread Priority" => "Çizim İş Parçacığı Önceliği",
        "Recommended: +1 for smoother frame pacing" => "Önerilen: Daha akıcı kare zamanlaması için +1",
        "Boosts frame pacer, relay, texture, and main game threads live." => "Kare zamanlayıcı, doku ve ana oyun iş parçacıklarını canlı hızlandırır.",
        "DirectStorage Priority" => "DirectStorage Önceliği",
        "0 or +1 reduces texture pop-in while driving" => "0 veya +1 sürüş sırasında geç doku yüklenmesini azaltır",
        "Adjusts NVMe decompression thread priority independently." => "NVMe açma iş parçacığı önceliğini bağımsız olarak ayarlar.",
        "Shader Compiler Prio" => "Shader Derleyici Önceliği",
        "Lowest (-2) for driving; Warmup (+1) for builds" => "Sürüş için En Düşük (-2); ilk derleme için Isınma (+1)",
        "Controls background shader compiler thread priority live." => "Arka plan shader derleyici önceliğini canlı kontrol eder.",
        "Process Priority" => "Süreç Önceliği",
        "Above Normal keeps background apps off game cores" => "Normal Üstü arka plan uygulamalarını oyun çekirdeklerinden uzak tutar",
        "Sets larp.exe Windows CPU priority class safely." => "larp.exe Windows CPU öncelik sınıfını güvenle ayarlar.",
        "Disable Win11 EcoQoS" => "Win11 EcoQoS'u Kapat",
        "Stops Windows 11 down-clocking game threads" => "Windows 11'in oyun çekirdeklerini yavaşlatmasını durdurur",
        "Opts larp.exe out of power throttling and coarse timer demotion." => "larp.exe'yi güç kısıtlaması ve kaba zamanlayıcıdan çıkarır.",
        "1ms System Timer" => "1ms Sistem Zamanlayıcısı",
        "Sharper Frame Gen pacing (1ms vs 15.6ms sleeps)" => "Daha keskin Kare Üretimi zamanlaması (1ms vs 15.6ms)",
        "Enables 1ms Windows timer resolution for tighter frame delivery." => "Daha tutarlı kare teslimatı için 1ms Windows zamanlayıcısını açar.",
        "Keep Display Awake" => "Ekranı Uyanık Tut",
        "Prevents monitor sleep during controller play" => "Kontrolcüyle oynarken monitörün kapanmasını önler",
        "Keeps Windows display and system awake while Larp is open." => "Larp açıkken ekranın ve sistemin uykuya geçmesini engeller.",
        "Base FPS Limiter" => "Temel FPS Sınırlayıcı",
        "Auto-scales with F10 Frame Gen (2x-6x)" => "F10 Kare Üretimi (2x-6x) ile otomatik ölçeklenir",
        "Locks flat base frametimes using hybrid sleep + micro-spin." => "Hibrit bekleme ile düzgün temel kare süresi sabitler.",
        "RAM Floor Guard" => "RAM Taban Koruması",
        "12 GB stops Windows paging game assets on 32 GB RAM" => "12 GB, 32 GB RAM'de oyun verilerinin SSD'ye taşınmasını önler",
        "Holds a safe working-set floor to prevent sudden disk paging hitches." => "Ani disk takılmalarını önlemek için güvenli RAM tabanı tutar.",

        // ---- Larp Engine & Storage ----
        "Switch Injector" => "Anahtar Enjektörü",
        "Applies safe Larp defaults automatically on start" => "Başlangıçta güvenli Larp varsayılanlarını otomatik uygular",
        "Keeps engine switches active even when launching outside scripts." => "Harici başlatmalarda bile motor anahtarlarını aktif tutar.",
        "Pipeline Wait Cap" => "Pipeline Bekleme Sınırı",
        "Recommended: 8 ms — stops shader hitches driving" => "Önerilen: 8 ms — sürerken shader takılmalarını durdurur",
        "Caps per-frame blocking on late graphics pipelines." => "Geciken grafik pipeline'larının kare başına beklemesini sınırlar.",
        "Hot Drawn PSOs" => "Sıcak Çizilen PSO'lar",
        "Recommended ON — zero repeat shader hitches" => "AÇIK önerilir — tekrar eden shader takılmasını sıfırlar",
        "Keeps drawn pipelines resident in RAM with 4 GB headroom OOM guard." => "Çizilen pipeline'ları 4 GB RAM korumasıyla bellekte tutar.",
        "Keep World-Load PSOs" => "Dünya Yükleme PSO'larını Tut",
        "v1.2.4 opt-in — eliminates 1.6s world-entry hitch" => "v1.2.4 isteğe bağlı — 1.6 sn dünya giriş takılmasını giderir",
        "Keeps up to 256 world-load pipelines resident (4 GB commit-headroom guard)." => "4 GB bellek korumasıyla 256'ya kadar dünya yükleme PSO'sunu bellekte tutar.",
        "Texture Lookup Cache" => "Doku Arama Önbelleği",
        "v1.2.0 opt-in — cuts texture lock contention" => "v1.2.0 isteğe bağlı — doku kilit çakışmasını azaltır",
        "Per-thread 16K texture cache (~1 MB/thread). Safe to A/B test on Windows." => "İş parçacığı başına 16K doku önbelleği (~1 MB). Güvenle test edilebilir.",
        "Shadow Copy Memo" => "Gölge Kopya Önbelleği",
        "v1.2.0 opt-in — caches shadow buffer lookups" => "v1.2.0 isteğe bağlı — gölge arabellek aramalarını önbellekler",
        "64-slot per-list weak memo for repeated draws. Safe to A/B test." => "Tekrarlanan çizimler için 64 yuvalı önbellek. Güvenle test edilebilir.",
        "Descriptor Lock Stripes" => "Tanımlayıcı Kilit Şeritleri",
        "v1.2.4 — reduces descriptor-heap lock contention" => "v1.2.4 — tanımlayıcı yığını kilit çakışmasını azaltır",
        "Scales descriptor slot locks from 64 to 1,024 or 16,384 (takes effect on restart)." => "Tanımlayıcı yuva kilitlerini 64'ten 1.024 veya 16.384'e ölçekler (yeniden başlatmada uygulanır).",
        "Preload Workers" => "Önyükleme İşçileri",
        "Auto scales smartly by CPU and RAM" => "İşlemci ve RAM'e göre akıllıca ölçeklenir",
        "Full cores on menu warmup, lighter count in-world." => "Menü ısınmasında tam çekirdek, oyun içinde daha hafif yük.",
        "Menu Compile Priority" => "Menü Derleme Önceliği",
        "Normal speeds up first-launch shader builds" => "Normal ilk açılış shader derlemesini hızlandırır",
        "Drops automatically to Below Normal once you enter the world." => "Dünyaya girdiğinde otomatik olarak Normal Altına düşer.",
        "Subrender Workers" => "Alt Çizim İşçileri",
        "Expands console recording threads up to 8" => "Konsol kayıt iş parçacıklarını 8'e kadar genişletir",
        "Compare Auto (8) vs 6 on 6-core CPUs for best 1% lows." => "En iyi %1 düşük FPS için 6 çekirdek CPU'da 8 ile 6'yı karşılaştır.",
        "CPU Core Placement" => "CPU Çekirdek Yerleşimi",
        "Fast Cores pins one L3 CCD; Free uses Windows" => "Hızlı Çekirdekler tek L3 CCD'ye sabitler; Serbest Windows'a bırakır",
        "Updated in v1.1.12 for optimal single-CCD Ryzen placement." => "Tek CCD Ryzen yerleşimi için optimize edilmiştir.",
        "Fast = best CCD/P-cores; First CCD = Ryzen 9; Free = OS" => "Hızlı = en iyi CCD/P; İlk CCD = Ryzen 9; Serbest = İS",
        "Updated in LarpCity v1.2.4 with First CCD mode for symmetric multi-CCD Ryzen." => "LarpCity v1.2.4'te simetrik çoklu CCD Ryzen için İlk CCD modu eklendi.",
        "Staging Buffer" => "Hazırlık Arabelleği",
        "64-256 MiB ideal on 32 GB RAM + NVMe SSD" => "32 GB RAM + NVMe SSD'de 64-256 MiB idealdir",
        "Speeds up world streaming bursts while driving fast." => "Hızlı sürerken dünya akışı patlamalarını hızlandırır.",
        "DirectStorage Workers" => "DirectStorage İşçileri",
        "4-6 workers reduces CPU contention on 6-core rigs" => "4-6 işçi 6 çekirdekli sistemlerde CPU çakışmasını azaltır",
        "Controls parallel DirectStorage asset decompression threads." => "Paralel DirectStorage veri açma iş parçacıklarını kontrol eder.",
        "Disk Cache Cap" => "Disk Önbellek Sınırı",
        "Prevents decoded cache from filling your SSD" => "Açılmış önbelleğin SSD'ni doldurmasını önler",
        "Caps Larp\\cache\\dstorage size (64-128 GB ideal)." => "Larp\\cache\\dstorage boyutunu sınırlar (64-128 GB ideal).",

        // ---- VRAM & RT ----
        "Auto-Scale by GPU" => "GPU'ya Göre Oto-Ölçekle",
        "Picks optimal VRAM pools for your card" => "Ekran kartın için en uygun VRAM havuzlarını seçer",
        "Stream Budget" => "Akış Bütçesi (Stream)",
        "Full on 16 GB; 2500-3000 MB on 8-12 GB cards" => "16 GB'ta Tam; 6-12 GB kartlarda 2500-3000 MB",
        "Limits streamed texture memory via --stream-budget." => "--stream-budget ile akan doku belleğini sınırlar.",
        "Card Budget" => "Kart Bütçesi",
        "Leave Auto unless sharing GPU with heavy apps" => "Ağır uygulamalarla GPU paylaşmıyorsan Otomatik bırak",
        "Overrides total VRAM reported to Larp." => "Larp'a bildirilen toplam VRAM değerini geçersiz kılar.",
        "Alias Pool Mode" => "Alias Havuz Modu",
        "Dedicated on 16 GB+; Shared on 8-12 GB" => "16 GB+'ta Adanmış; 8-12 GB'ta Paylaşımlı",
        "Dedicated avoids alias copy stalls on large VRAM cards." => "Adanmış mod yüksek VRAM'li kartlarda kopyalama takılmasını önler.",
        "Kept Texture Mips" => "Tutulan Doku Mip'leri",
        "Auto on 16 GB; 512 MiB relieves 8-12 GB pressure" => "16 GB'ta Oto; 512 MiB 8-12 GB VRAM baskısını azaltır",
        "Caps cached texture mip-level store (v1.1.9+)." => "Önbelleğe alınan doku mip deposunu sınırlar.",
        "RT Positions Pool" => "RT Konum Havuzu",
        "1536-2048 MiB sparse pool prevents RT overflow" => "1536-2048 MiB seyrek havuz RT taşmasını önler",
        "1024 MiB conservative pool avoids AMD sparse RT faults" => "1024 MiB güvenli havuz AMD seyrek RT hatalarını önler",
        "AMD RDNA safe cap prevents 15-min VRAM eviction crashes" => "AMD RDNA güvenli sınırı 15 dk VRAM çökmesini önler",
        "Commits physical VRAM only for active ray-traced triangles." => "Yalnızca aktif ışın izlenen üçgenler için fiziksel VRAM ayırır.",
        "AMD Crash Shield (1-Queue + RT)" => "AMD Çökme Kalkanı (1-Kuyruk + RT)",
        "Enable if RX 6000/7000/9000 crashes after 10-20 min" => "RX 6000/7000/9000 10-20 dk sonra çöküyorsa AÇ",
        "AMD RDNA stability mode (keep OFF on NVIDIA/Intel)" => "AMD RDNA kararlılık modu (NVIDIA/Intel'de KAPALI tut)",
        "Sets LARP_ONE_QUEUE=1 + LARP_RT_WHOLE=1 to stop RDNA 3 async-compute & sparse RT page faults." => "RDNA 3 asenkron kuyruk ve seyrek RT sayfa hatalarını durdurmak için LARP_ONE_QUEUE=1 + LARP_RT_WHOLE=1 ayarlar.",
        "Early Orphan Release" => "Erken Bellek Serbest Bırakma",
        "Experimental RAM trimmer (keep OFF normally)" => "Deneysel RAM kırpıcı (normalde KAPALI tut)",
        "Frees idle host copies after 8 frames when needed." => "Gerektiğinde boşta kalan kopyaları 8 kare sonra temizler.",

        // ---- Visuals & Controls ----
        "Neural Clarity" => "Neural Clarity (Netlik)",
        "Live DX12 clarity + RT reflections (auto-pauses in DLSS 5)" => "Canlı DX12 netlik + RT yansımaları (DLSS 5'te otomatik durur)",
        "Zero-halo sharpening and contrast across SDR and HDR10." => "SDR ve HDR10'da halelenmesiz keskinlik ve kontrast.",
        "DLSS Model Preset" => "DLSS Model Profili",
        "Preset M (DLSS 4.5) = sharpest motion & foliage" => "Profil M (DLSS 4.5) = en keskin hareket ve bitki örtüsü",
        "M/K = DLSS 4.5/4 Transformer • F/E = fast CNN (RTX 20/30)" => "M/K = DLSS 4.5/4 Dönüştürücü • F/E = hızlı CNN (RTX 20/30)",
        "Selects the NVIDIA NGX Super Resolution transformer preset." => "NVIDIA NGX Super Resolution dönüştürücü profilini seçer.",
        "Selects the NVIDIA NGX Super Resolution preset (F is sharp & lightweight on RTX 20/30)." => "NVIDIA NGX Super Resolution profilini seçer (F, RTX 20/30'da keskin ve hafiftir).",
        "NVIDIA Shadow Fix" => "NVIDIA Gölge Düzeltmesi",
        "Auto uses Blackwell -Od sidecar on 616-620 drivers" => "Otomatik 616-620 sürücülerde Blackwell -Od yan dosyasını kullanır",
        "Eliminates blocky shadows without RTX 50 ptxas OOM (v1.1.12)." => "Bloklu gölgeleri RTX 50 bellek hatası olmadan giderir.",
        "Keep Game TAA" => "Oyun TAA'sını Koru",
        "Recommended OFF — prevents double blur with DLSS" => "KAPALI önerilir — DLSS ile çift bulanıklığı önler",
        "Larp v1.1.10+ automatically disables game TAA when DLSS/FSR runs." => "Larp, DLSS/FSR çalışırken oyun TAA'sını otomatik kapatır.",
        "NVIDIA Reflex Mode" => "NVIDIA Reflex Modu",
        "Reflex 1 (Low Latency)" => "Reflex 1 (Düşük Gecikme)",
        "Reflex 2 (Frame Warp)" => "Reflex 2 (Frame Warp)",
        "READY (Latewarp + Host)" => "HAZIR (Latewarp + Host)",
        "READY (NGX Latewarp)" => "HAZIR (NGX Latewarp)",
        "DLLs Staged (Host Pending)" => "DLL'ler Hazır (Host Bekleniyor)",
        "Frame Warp Anti-Smear" => "Frame Warp Bulanıklık Önleme",
        "Frame Warp Draw Ahead" => "Frame Warp Önden Çizim",
        "Allow Frame Gen w/ Warp" => "Warp ile FG İzni (vodka-fw)",
        "TrueKeys Mouse Sync" => "TrueKeys Fare Senkronu",
        "Reflex 1 Ready (No Latewarp)" => "Reflex 1 Hazır (Latewarp Yok)",
        "Streamline Missing" => "Streamline Eksik",
        "Reflex 1 + PCL (Reflex 2 Frame Warp requires RTX)" => "Reflex 1 + PCL (Reflex 2 Frame Warp için RTX gerekir)",
        "Reflex 2 Latewarp READY (FG, MFG Unlocker & V-Sync auto-disabled)" => "Reflex 2 Latewarp HAZIR (FG, MFG Unlocker ve V-Sync otomatik kapatıldı)",
        "Latewarp DLLs staged (waiting for Larp/VODKA host Latewarp build)" => "Latewarp DLL'leri hazır (Larp/VODKA host Latewarp desteği bekleniyor)",
        "Stage sl.latewarp.dll + nvngx_latewarp.dll via Setup/VODKA Booster" => "Setup/VODKA Booster ile sl.latewarp.dll + nvngx_latewarp.dll kurun",
        "Sets LARP_REFLEX2=1 + LARP_FG_BACKEND=streamline for Larp & VODKA; auto-disables FG, MFG Unlocker & V-Sync." => "Larp ve VODKA için LARP_REFLEX2=1 + LARP_FG_BACKEND=streamline ayarlar; FG, MFG Unlocker ve V-Sync'i otomatik kapatır.",
        "Reflex CPU Sleep" => "Reflex CPU Uykusu",
        "ON = lowest input lag; OFF = skip pre-tick sleep (#4642)" => "AÇIK = en düşük gecikme; KAPALI = ön beklemeyi atla (#4642)",
        "Keeps Streamline latency markers active either way (OFF sets LARP_REFLEX_SLEEP=0)." => "Her iki durumda da Streamline gecikme işaretçilerini aktif tutar (KAPALI: LARP_REFLEX_SLEEP=0).",
        "Display Mode" => "Görüntü Modu",
        "Borderless is best for overlays and Alt-Tab" => "Çerçevesiz mod arayüz ve Alt-Tab için en iyisidir",
        "Alt+Enter also toggles fullscreen live in Larp." => "Alt+Enter ile Larp'ta canlı tam ekrana geçebilirsin.",
        "Borderless Flip" => "Çerçevesiz Sunum (Flip)",
        "Auto works great; Composed fixes 300Hz DSC blackouts" => "Oto harika çalışır; Birleşik 300Hz DSC kararmasını çözer",
        "Selects Auto, DWM Composed, or Exact VRR direct flip." => "Otomatik, DWM Birleşik veya Tam VRR doğrudan sunumu seçer.",
        "Disable Borderless Tearing" => "Çerçevesiz Yırtılmayı Kapat",
        "v1.2.4 — fixes borderless tear bands (leave OFF for VRR)" => "v1.2.4 — çerçevesiz yırtılma şeridini çözer (VRR için KAPALI tut)",
        "Sets LARP_NO_TEARING=1 to disable ALLOW_TEARING on borderless flip." => "Çerçevesiz sunumda ALLOW_TEARING'i kapatmak için LARP_NO_TEARING=1 ayarlar.",
        "Native HDR10" => "Yerel HDR10",
        "Enable only when Windows HDR is active" => "Yalnızca Windows HDR açıkken etkinleştir",
        "Outputs 10-bit PQ HDR10 with matching Boost overlay." => "Uyumlu Boost katmanıyla 10-bit PQ HDR10 çıkışı verir.",
        "Live SwapChain: HDR10 ACTIVE (10-bit PQ Rec.2020)" => "Canlı SwapChain: HDR10 AKTİF (10-bit PQ Rec.2020)",
        "Monitor does not advertise Windows HDR support" => "Monitör Windows HDR desteği bildirmiyor",
        "Win11 ACM active — Restart Larp (or disable ACM in Color Mgmt)" => "Win11 ACM aktif — Larp'ı yeniden başlat (veya Renk Yönetimi'nden ACM'yi kapat)",
        "Windows HDR ON — Click Apply & Restart Larp to engage HDR10!" => "Windows HDR AÇIK — HDR10 için Uygula & Yeniden Başlat'a tıkla!",
        "Auto-enables Windows HDR on Restart & restores SDR on exit" => "Yeniden başlatmada Windows HDR'ı otomatik açar, çıkışta SDR'a döner",
        "Auto-enables Windows HDR at boot (bypasses Win+Alt+B revert!)" => "Açılışta Windows HDR'ı otomatik açar (Win+Alt+B geri dönme hatasını aşar!)",
        "Auto-engages Win11 Display HDR (SET_HDR_STATE) before Larp boots + injects LARP_HDR=1; restores SDR on exit." => "Larp açılmadan önce Win11 Ekran HDR'ını (SET_HDR_STATE) otomatik açar + LARP_HDR=1 ekler; çıkışta SDR'a döner.",
        "Ultrawide Stretch" => "Geniş Ekran (Ultrawide) Uzat",
        "Keep OFF on 16:9 monitors" => "16:9 monitörlerde KAPALI tut",
        "Removes pillarbars on ultrawide displays." => "Ultrawide ekranlarda yan siyah şeritleri kaldırır.",
        "HUD-Free Frame Gen" => "HUD'suz Kare Üretimi",
        "Recommended ON — keeps UI & minimap sharp" => "AÇIK önerilir — arayüzü ve haritayı keskin tutar",
        "Excludes HUD elements from Larp F10 Frame Generation." => "HUD öğelerini Larp F10 Kare Üretimi dışında bırakır.",
        "Smooth FG Make Pacing" => "Akıcı FG Zamanlaması",
        "Recommended ON — cuts Frame Gen judder" => "AÇIK önerilir — Kare Üretimi titremesini azaltır",
        "Paces generated frames from GPU completion instead of title Present." => "Üretilen kareleri GPU tamamlanmasına göre zamanlar.",
        "Even Frame Pacing (v1.2.4)" => "Eşit Kare Zamanlama (v1.2.4)",
        "Prevents catch-up judder after late frames under FG" => "FG altında geç karelerden sonraki sıçrama titremesini önler",
        "Sets LARP_EVEN_PACING=1 so frames stay at least one interval apart." => "Karelerin en az bir aralıkla başlaması için LARP_EVEN_PACING=1 ayarlar.",
        "AMD Anti-Lag 2" => "AMD Anti-Lag 2",
        "v1.2.4-amd — driver low-latency pacing (off during FG)" => "v1.2.4-amd — sürücü düşük gecikme zamanlaması (FG'de kapalı)",
        "AMD Radeon driver only (ignored on NVIDIA/Intel)" => "Sadece AMD Radeon sürücüsü (NVIDIA/Intel'de yoksayılır)",
        "Sets LARP_ANTILAG2=1 on AMD Radeon GPUs to pace ticks right before input." => "AMD Radeon GPU'larda giriş öncesi kare zamanlamak için LARP_ANTILAG2=1 ayarlar.",
        "AMD FSR FG Version" => "AMD FSR FG Sürümü",
        "Pin 3.1 to fix RX 9000 4.x FSR Frame Gen issues" => "RX 9000 4.x FSR Kare Üretimi sorunları için 3.1'e sabitle",
        "AMD Radeon FSR FG only (ignored on NVIDIA/Intel)" => "Sadece AMD Radeon FSR FG (NVIDIA/Intel'de yoksayılır)",
        "Sets LARP_FSR_FG_VERSION & fsr_fg_version in options.ini (v1.2.4-amd)." => "options.ini ve LARP_FSR_FG_VERSION değerini ayarlar (v1.2.4-amd).",
        "Button Prompts" => "Tuş Simgeleri",
        "Auto detects DualSense; choose Keys for PC" => "Oto DualSense'i algılar; PC için PC Tuşları seç",
        "Controls on-screen controller or keyboard icons." => "Ekrandaki kontrolcü veya klavye simgelerini kontrol eder.",
        "Mouse Camera" => "Fare Kamerası",
        "Auto uses raw 1:1 Direct mouse camera" => "Oto ham 1:1 Doğrudan fare kamerası kullanır",
        "Switch to Classic Stick only if you want console smoothing." => "Yalnızca konsol yumuşatması istiyorsan Klasik Analog'a geç.",
        "Keyboard Driving" => "Klavye ile Sürüş",
        "W/S gas & brake, Shift/Ctrl lean, LMB/RMB" => "W/S gaz-fren, Shift/Ctrl eğilme, Sol/Sağ Tık",
        "Also toggleable live inside Larp F10 Controls." => "Larp F10 Kontroller içinden de canlı değiştirilebilir.",
        "Mouse Aircraft Flight" => "Fare ile Uçak Kontrolü",
        "v1.2.0 — mouse steers pitch & roll in aircraft" => "v1.2.0 — uçakta fare ile yunuslama ve yatış kontrolü",
        "Uses mouse for flight pitch/roll in pilot seat when flight keys are bound." => "Pilot koltuğunda fare ile uçuş yönlendirmesi sağlar.",
        "DualSense Triggers" => "DualSense Tetikleri",
        "Native PS5 adaptive trigger resistance" => "Yerel PS5 uyarlanabilir tetik direnci",
        "Supports DualSense over USB and Bluetooth." => "USB ve Bluetooth üzerinden DualSense destekler.",
        "External Trainer Share" => "Harici Trainer Paylaşımı",
        "Optional shared input page for external tools" => "Harici araçlar için isteğe bağlı paylaşımlı giriş sayfası",
        "Not required for our built-in [F4] GTA VI Trainer." => "Dahili [F4] GTA VI Trainer için gerekli değildir.",
        "F9 Perf Panel Boot" => "Açılışta F9 Performans Paneli",
        "Opens Larp F9 stats automatically on launch" => "Oyun açıldığında Larp F9 istatistiklerini otomatik açar",
        "Keep OFF to toggle F9 manually when needed." => "Gerektiğinde F9'a elle basmak için KAPALI tut.",

        // ---- HUD, Themes & Language ----
        "Language / Dil" => "Dil / Language",
        "Language / Dil / 语言" => "Dil / Language / 语言",
        "Switch UI language live (English / Türkçe)" => "Arayüz dilini canlı değiştir (English / Türkçe / 简体中文)",
        "Switch UI language live (English / Türkçe / 简体中文)" => "Arayüz dilini canlı değiştir (English / Türkçe / 简体中文)",
        "Saved to M0Config.ini — also works in F4-Only & Standalone mode." => "M0Config.ini dosyasına kaydedilir — Sadece F4 ve Bağımsız modda da çalışır.",
        "Saved to M0Config.ini and preserved across presets and auto-tune." => "M0Config.ini dosyasına kaydedilir; hazır ayarlarda korunur.",
        "Telemetry HUD" => "Telemetri HUD",
        "Toggle live anytime with Ctrl+Insert" => "Ctrl+Insert ile istediğin an aç/kapat",
        "Shows FPS, 1% low, VRAM/RAM bars, and active DLSS 5 readout." => "FPS, %1 düşük, VRAM/RAM çubukları ve DLSS 5 durumunu gösterir.",
        "Frametime Graph" => "Kare Süresi Grafiği",
        "72-frame live trace to spot micro-stutters" => "Mikro takılmaları görmek için 72 karelik canlı iz",
        "Displays live frame pacing bars inside the HUD." => "HUD içinde canlı kare zamanlama çubuklarını gösterir.",
        "HUD Corner" => "HUD Köşesi",
        "Keep clear of minimap or F9 panel" => "Mini harita veya F9 panelinden uzak tut",
        "Moves HUD between all four corners live." => "HUD'u dört köşe arasında canlı taşır.",
        "Menu Theme" => "Menü Teması",
        "Menu UI Scale" => "Menü Arayüz Ölçeği",
        "Auto (4K Fit)" => "Otomatik (4K Uyumlu)",
        "50% (1:1 4K)" => "%50 (1:1 4K)",
        "65% Compact" => "%65 Kompakt",
        "75% Sleek" => "%75 Zarif",
        "85% Medium" => "%85 Orta",
        "100% Default" => "%100 Varsayılan",
        "115% Large" => "%115 Büyük",
        "Auto compacts on 4K & preserves aspect on ultrawide" => "4K'da otomatik küçültür ve geniş ekranda oranı korur",
        "Resize menu & HUD live (50% 1:1 4K to 115%) with exact mouse clicks and corner-pinned HUD." => "Menüyü ve HUD'ı canlı ölçekler (%50-%115); fare tıklamaları ve köşe hizalaması tam kalır.",
        "5 signature high-contrast glass themes" => "5 yüksek kontrastlı özel cam tema",
        "M0 Neon, Cyan Cyber, Vice Magenta, Midnight Violet, Emerald Stealth." => "M0 Neon, Cyan Cyber, Vice Magenta, Midnight Violet, Emerald Stealth.",
        "Side Info Card" => "Yan Bilgi Kartı",
        "Shows short description for highlighted option" => "Seçili seçenek için kısa açıklama ve vitrin gösterir",
        "Turn OFF for an ultra-minimal single-column menu." => "Tek sütunlu sade menü için KAPAT.",
        "Menu Hotkey" => "Menü Kısayolu",
        "Default: Insert (also configurable in M0 Setup EXE)" => "Varsayılan: Insert (M0 Setup EXE'den de değişebilir)",
        "Opens M0 Boost menu. Gamepad LB + D-Pad Right always works too." => "M0 Boost menüsünü açar. Gamepad LB + Sağ Ok her zaman çalışır.",
        "Trainer Hotkey" => "Trainer Kısayolu",
        "Default: F4 (opens Built-In GTA VI Trainer directly)" => "Varsayılan: F4 (Dahili GTA VI Trainer'ı doğrudan açar)",
        "Also configurable in M0-Mod-Menu-Larp.exe before launching." => "Başlatmadan önce M0-Mod-Menu-Larp.exe'den de ayarlanabilir.",
        "Waypoint TP Hotkey" => "İşaret Işınlanma Tuşu",
        "Default: F6 (instant teleport to map waypoint, or Off)" => "Varsayılan: F6 (harita işaretine anında ışınlan veya Kapalı)",
        "Works anytime in-world even with the menu closed." => "Menü kapalıyken bile dünyada istediğin an çalışır.",
        "Auto-Check GitHub Updates" => "GitHub Güncellemelerini Oto-Kontrol Et",
        "Checks AntiDajjal/m0-mod-menu on launch (non-blocking)" => "Açılışta AntiDajjal/m0-mod-menu sürümünü kontrol eder",
        "Quietly checks for newer releases on GitHub; safe when offline." => "GitHub'daki yeni sürümleri sessizce kontrol eder; çevrimdışı güvenlidir.",
        "Auto-Install M0 Updates" => "M0 Güncellemelerini Otomatik Kur",
        "Auto-downloads & SHA-256 verifies new M0 releases" => "Yeni M0 sürümlerini otomatik indirir ve SHA-256 doğrular",
        "Live-swaps dxgi.dll + trainer DB in background (activates next launch)." => "Arka planda dxgi.dll + trainer DB'yi güvenle değiştirir (sonraki açılışta aktif).",
        "Quick Chords" => "Hızlı Tuş Kombinasyonları",
        "Ctrl=HUD | Alt=Preset | Shift=DLSS 5" => "Ctrl=HUD | Alt=Profil | Shift=DLSS 5",
        "Combine with your Menu Hotkey for 1-press toggles." => "Tek tuşla geçiş için Menü Kısayolu ile birlikte bas.",
        "Mouse Navigation" => "Fare ile Gezinme",
        "Hover, Left/Right click, Wheel — zero camera spin" => "Üzerine gel, Sol/Sağ tık, Tekerlek — kamera dönmez",
        "Click Back pill or arrow halves to adjust values fast." => "Geri düğmesine veya değer oklarına tıklayarak hızlıca ayarla.",
        "Reset Stutter Stats" => "Takılma İstatistiklerini Sıfırla",
        "Clears >50ms stutter and hitch counters" => ">50ms takılma ve gecikme sayaçlarını temizler",
        "Useful before a fresh driving test." => "Yeni bir sürüş testi öncesinde faydalıdır.",
        "Download & Install M0 Update" => "M0 Güncellemesini İndir ve Kur",
        "1-click SHA-256 verified auto-update (dxgi.dll + trainer DB)" => "Tek tıkla SHA-256 doğrulamalı otomatik güncelleme (dxgi.dll + trainer DB)",
        "Downloads latest release in background and live-swaps cleanly without losing settings." => "En son sürümü arka planda indirir ve ayarları koruyarak temizce günceller.",
        "Cleanly restarts Larp into the newly installed M0 version" => "Yeni kurulan M0 sürümüyle Larp'ı temizce yeniden başlatır",
        "dxgi.dll + trainer DB are already swapped & SHA-256 verified." => "dxgi.dll + trainer DB zaten güncellendi ve SHA-256 doğrulandı.",
        "Check GitHub for Updates Now" => "GitHub Güncellemelerini Şimdi Kontrol Et",
        "Queries AntiDajjal/m0-mod-menu/releases/latest" => "AntiDajjal/m0-mod-menu/releases/latest sürümünü sorgular",
        "Runs non-blocking HTTPS check via Windows WinHTTP." => "Windows WinHTTP üzerinden oyunu dondurmadan kontrol eder.",
        "Open GitHub Releases Page" => "GitHub Sürümler Sayfasını Aç",
        "Opens M0 Mod Menu downloads in your browser" => "Tarayıcıda M0 Mod Menu indirme sayfasını açar",
        "Download the latest M0-Mod-Menu-Larp.exe with 1 click." => "En son M0-Mod-Menu-Larp.exe dosyasını tek tıkla indir.",
        "Fix NVIDIA Shader Heap" => "NVIDIA Shader Heap Düzelt",
        "Sets 2048 MiB heap via Admin prompt" => "Yönetici izniyle 2048 MiB shader heap ayarlar",
        "Runs Larp\\fix-nvidia-heap.cmd once to stop 0x887A0005 crashes." => "0x887A0005 çökmelerini durdurmak için fix-nvidia-heap.cmd'yi bir kez çalıştırır.",
        "Zip Sanitized Logs" => "Temiz Günlükleri Paketle (Zip)",
        "Creates clean log archive for bug reports" => "Hata bildirimleri için temiz günlük arşivi oluşturur",
        "Runs larp.exe zip-logs with your Windows username stripped." => "Windows kullanıcı adını gizleyerek larp.exe zip-logs çalıştırır.",

        // ---- Trainer Home & Categories ----
        "Player & Powers" => "Oyuncu & Süper Güçler",
        "God Mode, Wanted, Super Run/Jump, No-Clip, Telekinesis" => "Ölümsüzlük, Aranma, Süper Koşu/Zıplama, Uçma, Telekinezi",
        "Invincibility, movement powers, survival flags, and camera comfort." => "Ölümsüzlük, hareket güçleri, hayatta kalma ve kamera ayarları.",
        "Protagonist Swap" => "Ana Karakter Değişimi",
        "Play as 312+ story characters, Vicki Base Skin, Lucia/Jason swap & more" => "312+ hikaye karakteri, Vicki Base Skin, Lucia/Jason değişimi ve dahası",
        "Alpha 2.0 swap engine w/ 312+ story cast, Base Skin composer & glitch shield." => "312+ hikaye kadrosu, Base Skin birleştirici ve hata korumalı Alpha 2.0 motoru.",
        "Browse Story Roster (Lucia)" => "Hikaye Kadrosuna Göz At (Lucia)",
        "Browse Story Roster (Jason)" => "Hikaye Kadrosuna Göz At (Jason)",
        "Target Lead" => "Hedef Ana Karakter",
        "Roster Group" => "Kadro Grubu",
        "Main Cast (Tested)" => "Ana Kadro (Test Edildi)",
        "Recent Picks" => "Son Seçimler",
        "Same-Rig Safe Cast" => "Aynı İskelet Güvenli Kadro",
        "Other Story NPCs" => "Diğer Hikaye NPC'leri",
        "Cross-Gender (Exp.)" => "Karşı Cinsiyet (Deneysel)",
        "All 312+ Characters" => "Tüm 312+ Karakterler",
        "No Recent Picks Yet" => "Henüz Son Seçim Yok",
        "Base Skin" => "Temel Görünüm",
        "CHASE & LIONESS FURSUIT MOD" => "CHASE & LIONESS KOSTÜM MODU",
        "Chase & Lioness Mod (Females + NPCs)" => "Chase & Lioness Modu (Kadın Oyuncu + NPC)",
        "Chase & Lioness Fursuit Mod (City)" => "Chase & Lioness Kostüm Modu (Şehir)",
        "Fursuit Style" => "Kostüm Stili",
        "Fursuit Target Scope" => "Kostüm Hedef Kapsamı",
        "Swap Player to Chase / Lioness Now" => "Oyuncuyu Şimdi Chase / Lioness Yap",
        "Swap All Nearby Females Now (Burst)" => "Yakındaki Tüm Kadınları Şimdi Değiştir",
        "Chase & Lioness Mix (50/50)" => "Chase & Lioness Karışık (50/50)",
        "Chase Only (Fox Fursuit)" => "Sadece Chase (Tilki Kostümü)",
        "Lioness Only (Apex Fursuit)" => "Sadece Lioness (Dişi Aslan)",
        "All Females (Lucia + Female NPCs)" => "Tüm Kadınlar (Lucia + Kadın NPC'ler)",
        "Female NPCs Only (City Women)" => "Sadece Kadın NPC'ler (Şehir)",
        "Everyone (All Peds + Player)" => "Herkes (Tüm NPC'ler + Oyuncu)",
        "Player Only" => "Sadece Oyuncu",
        "Play As Animals" => "Hayvan Olarak Oyna",
        "Transform into Panthers, Alligators, Sharks, Dogs, Eagles & more" => "Panter, Timsah, Köpekbalığı, Köpek, Kartal ve dahasına dönüş",
        "Play as any GTA VI animal with Jump [Space], Bite [F], Pet Companion & Riding." => "Zıplama [Space], Isırma [F], Evcil Yoldaş ve Binme ile tüm GTA VI hayvanları.",
        "Money & Cash" => "Para & Nakit",
        "Pocket, BuckMe/ATM, Safe Stash + BuckMe-safe $100M cap" => "Cep, BuckMe/ATM, Kasa Zulası + güvenli $100M limiti",
        "Add, subtract, or zero Story Mode cash safely without breaking saves." => "Kayıt dosyasını bozmadan Hikaye Modu parası ekle, çıkar veya sıfırla.",
        "Vehicle Spawner" => "Araç Oluşturucu",
        "Spawn any GTA VI vehicle by class directly in front of you" => "İstediğin GTA VI aracını sınıfına göre anında önünde oluştur",
        "Auto-scans live game vehicle pool with class filters and auto-warp." => "Canlı araç havuzunu sınıf filtresi ve otomatik binme ile tarar.",
        "Vehicle Customs" => "Araç Modifiye & Ayarlar",
        "Register Current Vehicle as Mine" => "Mevcut Aracı Benimki Olarak Kaydet",
        "Deliver My Registered Ride" => "Kayıtlı Aracımı Getir",
        "Deliver Active Registered Ride" => "Aktif Kayıtlı Aracı Getir",
        "Warp Into My Registered Ride" => "Kayıtlı Aracıma Işınlan",
        "Warp Into Active Registered Ride" => "Aktif Kayıtlı Araca Işınlan",
        "My Registered Vehicles" => "Kayıtlı Araçlarım",
        "Unregister Active Vehicle" => "Aktif Aracı Kayıttan Çıkar",
        "No Registered Vehicles Yet" => "Henüz Kayıtlı Araç Yok",
        "MARK AS MINE" => "BENİMKİ YAP",
        "IN THIS RIDE" => "BU ARAÇTASIN",
        "ACTIVE • LIVE" => "AKTİF • CANLI",
        "ACTIVE • STORED" => "AKTİF • GARAJDA",
        "STORED" => "GARAJDA",
        "Repair, Max Upgrade, God Mode, Nitro, Fly, Paint & Neon" => "Tamir, Maks Yükseltme, Ölümsüzlük, Nitro, Uçma, Boya & Neon",
        "Tune, paint, repair, and supercharge your current ride live." => "Mevcut aracını canlı tamir et, boya, modifiye et ve güçlendir.",
        "Weapons & Fun Guns" => "Silahlar & Eğlence Silahları",
        "Give All, Infinite Ammo, Explosive Rounds & 21 Fun Guns" => "Tüm Silahlar, Sınırsız Mermi, Patlayıcı Mermi & 21 Eğlence Silahı",
        "Full weapon arsenal, damage multiplier, and crosshair Fun Guns." => "Tam silah cephaneliği, hasar çarpanı ve özel efektli silahlar.",
        "Teleport & FreeCam" => "Işınlanma & Serbest Kamera",
        "Waypoint TP [F6], FreeCam, Reveal Map & World Atlas" => "İşarete Işınlan [F6], Serbest Kamera, Haritayı Aç & Dünya Atlası",
        "Instant map waypoint warp, custom bookmarks, and verified landmarks." => "Harita işaretine anında ışınlanma, yer imleri ve doğrulanmış mekanlar.",
        "World, Time & Weather" => "Dünya, Saat & Hava Durumu",
        "Clock, Weather, Sky Tint, Wind, Gravity, Flood & Chaos" => "Saat, Hava, Gökyüzü, Rüzgar, Yerçekimi, Sel & Kaos",
        "Control atmosphere, time-scale, sea level, traffic, and world state." => "Atmosfer, oyun hızı, deniz seviyesi, trafik ve dünya durumunu yönet.",
        "Bodyguards & NPCs" => "Korumalar & NPC'ler",
        "Armed Bodyguards, Ped Spawner, Shockwave & Zombies" => "Silahlı Korumalar, Ped Oluşturucu, Şok Dalgası & Zombiler",
        "Spawn loyal armed guards, crowd chaos, or any live ped model." => "Sadık silahlı korumalar, kalabalık kaosu veya istediğin pedi çağır.",
        "Engine & Hook Status" => "Motor & Hook Durumu",
        "RVA schema, main-thread tick health & hot-reload" => "RVA şeması, ana iş parçacığı sağlığı ve canlı yenileme",

        // ---- Trainer Quick Actions & Player ----
        "Teleport to Waypoint [F6]" => "Harita İşaretine Işınlan [F6]",
        "Safely ground-snaps you to your active map marker" => "Seni haritadaki aktif işaretine güvenle zemine indirir",
        "Press [F6] anytime in-world — works even while the menu is closed." => "Menü kapalıyken bile oyunda istediğin an [F6] tuşuna bas.",
        "Instant ground-safe warp to your map marker" => "Harita işaretine zemine güvenli anında ışınlanma",
        "Press [F6] anytime even with the overlay closed." => "Arayüz kapalıyken bile istediğin an [F6]'ya bas.",
        "Heal Player & Repair Vehicle" => "Oyuncuyu İyileştir & Aracı Tamir Et",
        "Full health, stamina cores, armor & spotless vehicle" => "Tam can, dayanıklılık, zırh ve tertemiz araç",
        "Instantly restores player and washes/repairs your current vehicle." => "Oyuncuyu anında iyileştirir ve aracını tamir edip yıkar.",
        "Clear Wanted Level" => "Aranma Seviyesini Temizle",
        "Drops active police stars and wipes pursuit heat" => "Aktif polis yıldızlarını ve takibi sıfırlar",
        "Zero impact on world interaction prompts when stars are already 0." => "Yıldızlar zaten 0 ise dünya etkileşim tuşlarına dokunmaz.",
        "Reset All Mods" => "Tüm Modları Sıfırla",
        "Resets EVERY mod: swaps, Arthur/fursuits, body morphs, loops, chaos, world & dances" => "TÜM modları sıfırlar: karakter değişimi, vücut morphları, döngüler, kaos, dünya ve danslar",
        "1-click full restore to stock GTA VI: disables all loops, reverts Protagonist/Custom/Animal swaps, restores vanilla outfit & zeroes all 27 body morphs + height." => "Tek tıkla orijinal GTA VI'ya döner: tüm döngüleri kapatır, karakter/hayvan değişimlerini geri alır, orijinal kıyafeti ve 27 vücut morphunu sıfırlar.",
        "Reset All Cheats to Vanilla" => "Tüm Hileleri Varsayılana Sıfırla",
        "Cleanly disables every active loop & restores defaults" => "Aktif tüm döngüleri kapatıp varsayılanlara döner",
        "Safe 1-click return to stock gameplay physics, weather, and flags." => "Tek tıkla orijinal fizik, hava durumu ve oyun ayarlarına döner.",
        "Turns off every loop and restores stock physics" => "Tüm döngüleri kapatır ve orijinal fiziği geri yükler",
        "Cleanly resets player, vehicle, weapon, and world overrides." => "Oyuncu, araç, silah ve dünya değişikliklerini temizce sıfırlar.",
        "God Mode (Invincible)" => "Ölümsüzlük (God Mode)",
        "Full damage immunity + auto health floor" => "Tam hasar bağışıklığı + otomatik can koruması",
        "Keeps you alive through explosions, falls, and police shootouts." => "Patlamalar, düşüşler ve polis çatışmalarında hayatta kalırsın.",
        "Replenish Health & Cores" => "Canı & Çekirdekleri Doldur",
        "Instant full HP, armor, stamina & clean blood/dirt" => "Anında tam can, zırh, dayanıklılık ve kan/kir temizliği",
        "Tops off all player cores and removes visible battle grime." => "Tüm oyuncu barlarını doldurur ve üzerindeki kirleri temizler.",
        "Never Wanted" => "Asla Aranma",
        "Prevents police stars from ever triggering" => "Polis yıldızlarının hiç tetiklenmemesini sağlar",
        "Silently suppresses wanted heat without breaking shop prompts." => "Dükkan etkileşimlerini bozmadan aranmayı sessizce engeller.",
        "Wanted Level" => "Aranma Seviyesi",
        "Set live police response from 0 to 6 stars" => "Canlı polis tepkisini 0 ile 6 yıldız arasında ayarla",
        "Step Left/Right or click to immediately set wanted stars." => "Yıldızları anında ayarlamak için Sol/Sağ ok veya tıkla.",
        "Wipe All Crime & Heat" => "Tüm Suç & Takibi Sil",
        "Clears active stars, witnesses & regional heat" => "Aktif yıldızları, tanıkları ve bölgesel aranmayı temizler",
        "Resets law enforcement tracking immediately." => "Polis takibini anında sıfırlar.",
        "Super Run" => "Süper Koşu",
        "High-speed sprint multiplier on foot" => "Yaya olarak yüksek hızlı koşu çarpanı",
        "Sprint across Leonida effortlessly while holding Shift / A." => "Shift / A basılı tutarak Leonida'yı hızla aş.",
        "Super Jump" => "Süper Zıplama",
        "Launch onto rooftops in a single leap" => "Tek zıplayışta çatıların üstüne çık",
        "Pair with God Mode or No Ragdoll for smooth landings." => "Yumuşak iniş için Ölümsüzlük veya Düşmeme ile kullan.",
        "Super Swim" => "Süper Yüzme",
        "Fast turbo swimming through bays & canals" => "Koy ve kanallarda turbo hızlı yüzme",
        "Boosts underwater and surface swim velocity." => "Su altı ve yüzey yüzme hızını artırır.",
        "No-Clip Flight" => "No-Clip (Duvarlardan Uçma)",
        "Fly freely through walls with WASD + Shift/Ctrl" => "WASD + Shift/Ctrl ile duvarların içinden özgürce uç",
        "Uses live camera direction; toggle OFF to drop smoothly onto ground." => "Kamera yönünü izler; kapatınca yumuşakça yere inersin.",
        "Super Punch" => "Süper Yumruk",
        "Sends enemies & cars flying on melee impact" => "Yumrukla düşmanları ve araçları havaya uçurur",
        "High-impulse knockback applied cleanly to struck targets." => "Vurulan hedeflere yüksek itme kuvveti uygular.",
        "Telekinesis (Aim + Wheel)" => "Telekinezi (Nişan + Tekerlek)",
        "Grab aimed objects/cars and push/pull with Mouse Wheel" => "Nişan aldığın araç/nesneyi yakala, fare tekeriyle itip çek",
        "Mouse wheel adjusts hold distance smoothly while menu is closed." => "Menü kapalıyken fare tekeri tutma mesafesini yumuşakça ayarlar.",
        "Hulk Ground Slam" => "Hulk Yer Sarsıntısı",
        "Shockwave slam launching nearby vehicles & NPCs" => "Yakındaki araçları ve NPC'leri fırlatan şok dalgası",
        "Triggers an immediate radial kinetic blast around the player." => "Oyuncunun etrafında anında dairesel kinetik patlama oluşturur.",
        "Infinite Stamina" => "Sınırsız Dayanıklılık",
        "Sprint and swim forever without fatigue" => "Yorulmadan sonsuza dek koş ve yüz",
        "Continuously refills stamina bar on the main game tick." => "Dayanıklılık çubuğunu her karede sürekli doldurur.",
        "Never Drown" => "Asla Boğulma",
        "Unlimited underwater oxygen capacity" => "Su altında sınırsız oksijen kapasitesi",
        "Explore sunken wrecks and deep bays without losing breath." => "Nefes kaybetmeden batıkları ve derin koyları keşfet.",
        "No Ragdoll" => "Düşmeme (No Ragdoll)",
        "Stay standing through crashes & knockdowns" => "Çarpışma ve darbelerde ayakta kal",
        "Prevents stumbling or flying off ledges during chaos." => "Kaos sırasında tökezlemeyi veya savrulmayı önler.",
        "Unflinchable (No Hit React)" => "Sarsılmaz (Darbe Tepkisi Yok)",
        "Zero stagger from bullets, melee, or blasts" => "Mermi, yumruk veya patlamalarda hiç sendelemez",
        "Sets verified ped config flags so animations never interrupt." => "Animasyonların kesilmemesi için doğrulanmış ped bayraklarını ayarlar.",
        "Seatbelt & Bike Grip" => "Emniyet Kemeri & Motor Tutuşu",
        "Never eject through windshields or off bikes" => "Ön camdan fırlamaz ve motordan düşmezsin",
        "Keeps you locked safely inside vehicles during high-speed impacts." => "Yüksek hızlı çarpışmalarda aracın içinde güvende tutar.",
        "Invisible Player" => "Görünmez Oyuncu",
        "Makes your character model invisible" => "Karakter modelini tamamen görünmez yapar",
        "Useful for clean world screenshots and stealth mischief." => "Temiz ekran görüntüleri ve gizli gezinme için idealdir.",
        "Ignored by Police & NPCs" => "Polis & NPC'ler Görmezden Gelsin",
        "Hostiles and cops completely ignore your presence" => "Düşmanlar ve polisler varlığını tamamen görmezden gelir",
        "Walk through restricted bases and gang turf undisturbed." => "Yasak bölgelerde ve çete alanlarında rahatça dolaş.",
        "Player Scale" => "Oyuncu Boyutu",
        "Resize character height live (0.50x to 2.00x)" => "Karakter boyunu canlı değiştir (0.50x - 2.00x)",
        "Set back to 1.00x anytime to restore normal proportions." => "Normal boyuta dönmek için istediğin an 1.00x yap.",
        "Disable Veh Cam Auto-Center" => "Araç Kamerası Oto-Ortalamayı Kapat",
        "Stops driving camera from snapping behind your car" => "Sürüş kamerasının otomatik arkaya dönmesini durdurur",
        "Native engine toggle — leaves on-foot camera untouched." => "Yerel motor ayarı — yaya kamerasına dokunmaz.",
        "Disable Cinematic Slow-Mo" => "Sinematik Ağır Çekimi Kapat",
        "Keeps full real-time speed during kills & stunts" => "Öldürme ve akrobasi anlarında tam gerçek zamanlı hızı korur",
        "Prevents sudden slowdown cameras during action sequences." => "Aksiyon sahnelerinde ani yavaşlama kameralarını önler.",
        "Max All Player Stats" => "Tüm Oyuncu İstatistiklerini Makslat",
        "Maxes Driving, Shooting, Stamina, Strength & Flying" => "Sürüş, Nişan, Dayanıklılık, Güç ve Uçuşu makslar",
        "Instantly unlocks peak proficiency across character skills." => "Tüm karakter yeteneklerini anında en üst seviyeye çıkarır.",

        // ---- Money & Cash ----
        "Unlock $100M Cash Cap" => "$100M Para Limitini Aç",
        "Reversible BuckMe-safe cap unlock up to $100M/account ($300M total)" => "BuckMe güvenli, geri alınabilir $100M/hesap para limiti",
        "Turn OFF anytime to restore original Story Mode cash ceilings." => "Orijinal Hikaye Modu para sınırına dönmek için istediğin an KAPAT.",
        "Target Account" => "Hedef Hesap",
        "Choose Pocket, Wallet/ATM, or Safe/Stash" => "Cep, Cüzdan/ATM veya Kasa/Zula seç",
        "All Add / Remove / Zero buttons below credit this account." => "Aşağıdaki tüm Ekle / Çıkar / Sıfırla düğmeleri bu hesabı etkiler.",
        "Add +$10,000" => "+$10.000 Ekle",
        "Credits +$10,000 to selected account" => "Seçili hesaba +$10.000 ekler",
        "Add +$100,000" => "+$100.000 Ekle",
        "Credits +$100,000 to selected account" => "Seçili hesaba +$100.000 ekler",
        "Add +$1,000,000" => "+$1.000.000 Ekle",
        "Credits +$1,000,000 to selected account" => "Seçili hesaba +$1.000.000 ekler",
        "Add +$10,000,000" => "+$10.000.000 Ekle",
        "Credits +$10M (enable Unlock $100M Cap if capped)" => "+$10M ekler (sınıra takılırsa $100M Limitini Aç'ı etkinleştir)",
        "Add +$100,000,000" => "+$100.000.000 Ekle",
        "Credits +$100M (enable Unlock $100M Cap first)" => "+$100M ekler (önce $100M Limitini Aç'ı etkinleştir)",
        "Remove -$100,000" => "-$100.000 Çıkar",
        "Safely deducts $100k (clamped at $0)" => "Güvenle $100 bin düşer ($0 altına inmez)",
        "Remove -$1,000,000" => "-$1.000.000 Çıkar",
        "Safely deducts $1M (clamped at $0)" => "Güvenle $1M düşer ($0 altına inmez)",
        "Set Account to $0" => "Hesabı $0 Yap",
        "Resets selected cash account to $0" => "Seçili nakit hesabını $0'a sıfırlar",
        "Refresh Live Balances" => "Canlı Bakiyeleri Yenile",
        "Forces HUD wallet & bank balance sync" => "HUD cüzdan ve banka bakiyesini zorla eşitler",
        "Refreshes in-game Story Mode currency readouts." => "Oyun içi Hikaye Modu para göstergelerini yeniler.",

        // ---- Vehicles & Customs ----
        "Warp Into Spawned" => "Oluşunca İçine Bin",
        "Seats you directly in the driver seat on spawn" => "Araç oluştuğu anda seni sürücü koltuğuna oturtur",
        "Turn OFF to spawn the vehicle parked right in front of you." => "Aracın hemen önünde park halinde doğması için KAPAT.",
        "Keep Previous Vehicle" => "Önceki Aracı Koru",
        "Keeps your old spawned car in the world" => "Eski oluşturduğun aracı dünyada bırakır",
        "Turn OFF to automatically replace the previous spawned car." => "Önceki aracı otomatik silip yenisiyle değiştirmek için KAPAT.",
        "Spawn With Alarm Disabled" => "Alarmsız Oluştur (Alarm Kapalı)",
        "Strips factory Alarm, Immobilizer & Tracker on spawned cars" => "Oluşturulan araçlardaki fabrika Alarm, İmmobilizer ve Takipçiyi kaldırır",
        "Prevents supercars & luxury cars from triggering their car alarm on spawn or entry." => "Süper ve lüks araçların doğduğunda veya binildiğinde alarm çalmasını engeller.",
        "3D World Ghost Preview" => "3D Hayalet Önizleme",
        "Floats a live spinning 3D vehicle ahead of camera" => "Kameranın önünde dönen canlı 3D araç gösterir",
        "Optional companion to the live 2D showroom photo on the right card." => "Sağ karttaki canlı 2D vitrin fotoğrafına isteğe bağlı eşlik eder.",
        "Vehicle Class" => "Araç Sınıfı",
        "Filter live GTA VI vehicle pool by class" => "Canlı GTA VI araç havuzunu sınıfa göre filtrele",
        "Select to spawn — live showroom photo loaded from ttdb_ui.ttpf" => "Oluşturmak için seç — vitrin görseli ttdb_ui.ttpf'den yüklendi",
        "Refresh Live Catalog" => "Canlı Kataloğu Yenile",
        "Re-scans vehicle, weapon, and ped pools from game RAM" => "Araç, silah ve ped havuzlarını oyun RAM'inden yeniden tarar",
        "Populates every streamable GTA VI vehicle automatically." => "Yüklenebilir tüm GTA VI araçlarını otomatik listeler.",
        "Showroom render loaded directly from data\\ttdb\\ui\\ttdb_ui.ttpf" => "Vitrin görseli doğrudan data\\ttdb\\ui\\ttdb_ui.ttpf dosyasından yüklendi",
        "Repair & Wash Vehicle" => "Aracı Tamir Et & Yıka",
        "Fixes engine, bodywork, glass & dirt instantly" => "Motor, gövde, cam ve kiri anında onarır",
        "Restores your current vehicle to showroom condition." => "Mevcut aracını galeri kondisyonuna getirir.",
        "Max Performance Upgrade" => "Maksimum Performans Yükseltmesi",
        "Installs top engine, turbo, brakes, armor & LSC mods" => "En üst motor, turbo, fren, zırh ve modifiye parçalarını takar",
        "Applies full performance upgrades to your active vehicle." => "Aktif aracına tam performans yükseltmesi uygular.",
        "Flip Upright" => "Aracı Düzelt (Tekerlere Koy)",
        "Sets rolled or stuck vehicles cleanly back on wheels" => "Ters dönen veya sıkışan aracı tekerleklerine oturtur",
        "Zero damage recovery from bad landings." => "Kötü inişlerden hasarsız kurtarır.",
        "Warp Into Nearest Vehicle" => "En Yakın Araca Işınlan",
        "Instant driver-seat hijack of closest nearby car" => "En yakın aracın sürücü koltuğuna anında geçer",
        "Searches nearby traffic or parked cars automatically." => "Yakındaki trafik veya park halindeki araçları otomatik bulur.",
        "Warp Into Last Spawned" => "Son Oluşturulan Araca Dön",
        "Teleports directly back into your last spawned ride" => "Son çağırdığın aracın içine anında ışınlar",
        "Great after walking away or dying during chaos." => "Uzaklaştıktan veya öldükten sonra hızlıca dönmek için harikadır.",
        "Delete Current Vehicle" => "Mevcut Aracı Sil",
        "Cleanly removes the vehicle you are inside" => "İçinde bulunduğun aracı temizce siler",
        "Clears unwanted cars from tight spots." => "Dar alanlardaki istenmeyen araçları temizler.",
        "Vehicle God Mode" => "Ölümsüz Araç",
        "Indestructible hull, engine, tires & windows" => "Kırılmaz gövde, motor, lastik ve camlar",
        "Survive RPG blasts, head-on collisions, and police rams." => "RPG patlamalarına, sert çarpışmalara ve polis darbelerine dayanır.",
        "Auto-Repair" => "Otomatik Tamir",
        "Continuously repairs scratches & dents on the fly" => "Çizik ve göçükleri sürerken sürekli onarır",
        "Keeps bodywork crisp while driving aggressively." => "Agresif sürüşte bile gövdeyi pırıl pırıl tutar.",
        "Auto-Clean" => "Otomatik Temizleme",
        "Zero mud, dust, or road grime buildup" => "Çamur, toz veya yol kiri birikmez",
        "Keeps paint glossy in swamps and dirt roads." => "Bataklık ve toprak yollarda boyayı parlak tutar.",
        "Horn Boost (Nitro)" => "Korna Nitrosu",
        "Press Horn (E / L3) for instant rocket acceleration" => "Anında roket hızlanması için Kornaya (E / L3) bas",
        "Works on cars, bikes, trucks, and boats." => "Araba, motor, kamyon ve teknelerde çalışır.",
        "Power Multiplier" => "Motor Gücü Çarpanı",
        "Boosts engine torque & top speed (1.0x to 10.0x)" => "Motor torkunu ve azami hızı artırır (1.0x - 10.0x)",
        "Applies smoothly on every tick while > 1.0x." => "1.0x üzerindeyken her karede akıcı uygulanır.",
        "Flying Car" => "Uçan Araba",
        "Take off and steer any vehicle through the sky" => "Herhangi bir aracı havalandırıp gökyüzünde sür",
        "Use standard driving + pitch controls to soar over Vice City." => "Vice City üzerinde süzülmek için normal sürüş + eğim tuşlarını kullan.",
        "No Flight Height Limit" => "Uçuş Yükseklik Limitini Kaldır",
        "Removes max altitude ceiling & stall limit for planes and helicopters" => "Uçak ve helikopterler için maksimum irtifa ve stall sınırını kaldırır",
        "Fly planes and choppers cleanly past 700m / 2,450m with zero ceiling push or alarm." => "Uçak ve helikopterlerle 700m / 2.450m üstünde tavan baskısı veya alarm olmadan uç.",
        "Drive on Water" => "Su Üstünde Sür",
        "Skim across oceans & rivers with zero sinking" => "Batmadan okyanus ve nehirlerin üstünde kay",
        "Turns any car or bike into a high-speed hydroplane." => "Her araba veya motoru hızlı bir deniz aracına çevirir.",
        "Car Jump" => "Araba Zıplatma",
        "Tap Jump / Handbrake to bunny-hop over traffic" => "Trafiğin üstünden atlamak için Zıpla / El Frenine bas",
        "Hop barriers, police roadblocks, and oncoming trucks." => "Bariyerlerin, polis barikatlarının ve kamyonların üstünden atla.",
        "Super Brake" => "Süper Fren",
        "Stops on a dime from 200+ MPH" => "300+ km/s hızdan anında zınk diye durur",
        "Instant deceleration when hitting brakes." => "Frene bastığın anda sıfır mesafede duruş.",
        "Sticky Tires (Super Grip)" => "Yapışkan Lastikler (Süper Tutuş)",
        "Maximum cornering traction on wet or off-road surfaces" => "Islak veya arazide maksimum viraj tutuşu",
        "Eliminates spinouts during sharp high-speed turns." => "Yüksek hızlı keskin virajlarda savrulmayı ortadan kaldırır.",
        "Ramp Plow" => "Rampa Küreyici",
        "Launches oncoming cars cleanly over your roof" => "Karşıdan gelen araçları tavanının üstünden fırlatır",
        "Blast through downtown gridlock without slowing down." => "Şehir trafiğinde hiç yavaşlamadan yararak geç.",
        "Infinite Fuel" => "Sınırsız Yakıt",
        "Gas tank stays permanently at 100%" => "Yakıt deposu kalıcı olarak %100 kalır",
        "Never stall out on long highway chases." => "Uzun otoyol kovalamacalarında hiç yakıtsız kalma.",
        "Rainbow Paint" => "Gökkuşağı Boya",
        "Smooth animated RGB paint cycle" => "Akıcı animasyonlu RGB boya döngüsü",
        "Continuously shifts your vehicle's live body color." => "Aracının gövde rengini canlı olarak sürekli değiştirir.",
        "Rainbow Neon" => "Gökkuşağı Neon",
        "Animated RGB neon underglow cycle" => "Animasyonlu RGB alt neon döngüsü",
        "Best seen cruising Ocean Beach at night." => "Gece Ocean Beach'te gezerken efsane görünür.",
        "Primary Paint" => "Birincil Boya",
        "Apply custom primary RGB finish live" => "Özel birincil RGB boyayı canlı uygula",
        "Click or press Left/Right to repaint instantly." => "Anında boyamak için tıkla veya Sol/Sağ oka bas.",
        "Secondary Paint" => "İkincil Boya",
        "Apply custom secondary trim RGB live" => "Özel ikincil detay RGB boyasını canlı uygula",
        "Matches accent stripes, roofs, and calipers." => "Şeritler, tavan ve fren kaliperlerini renklendirir.",
        "Neon Underglow" => "Alt Neon Işığı",
        "Enables neon kit and applies chosen RGB glow" => "Neon kitini açar ve seçili RGB ışığı uygular",
        "Instant underbody lighting for night drives." => "Gece sürüşleri için anında araç altı ışıklandırma.",
        "Toggle Engine On / Off" => "Motoru Aç / Kapat",
        "Starts or kills engine immediately" => "Motoru anında çalıştırır veya durdurur",
        "Useful for stealth parking or quick restarts." => "Sessiz park veya hızlı yeniden başlatma için yararlıdır.",
        "Open All Doors" => "Tüm Kapıları Aç",
        "Pops doors, hood & trunk for inspection/photos" => "İnceleme ve fotoğraf için kapı, kaput ve bagajı açar",
        "Works on all cars, SUVs, and trucks." => "Tüm araba, SUV ve kamyonetlerde çalışır.",
        "Close All Doors" => "Tüm Kapıları Kapat",
        "Shuts every door, hood & trunk cleanly" => "Tüm kapı, kaput ve bagajı temizce kapatır",
        "Instant tidy-up before driving off." => "Sürüşe başlamadan önce anında toplar.",
        "Randomize License Plate" => "Rastgele Plaka Üret",
        "Generates a fresh randomized Leonida plate" => "Yeni rastgele bir Leonida plakası oluşturur",
        "Updates physical rear plate text live." => "Arka plaka yazısını canlı olarak günceller.",
        "Bypass Immobilizer & Tracker" => "İmmobilizer & Takip Cihazını Atla",
        "Disables keyless clone-key lock & GPS tracker" => "Anahtarsız kilit ve GPS takip cihazını devre dışı bırakır",
        "Steal and keep high-end security vehicles cleanly." => "Yüksek güvenlikli lüks araçları sorunsuzca çalıp sakla.",

        // ---- Weapons & Fun Guns ----
        "Give All Weapons" => "Tüm Silahları Ver",
        "Grants complete firearm & melee loadout with full ammo" => "Tam cephaneli tüm ateşli ve yakın dövüş silahlarını verir",
        "Uses native inventory award flow cleanly." => "Oyunun yerel envanter sistemini temizce kullanır.",
        "Refill All Ammo" => "Tüm Mermileri Doldur",
        "Tops off every owned weapon & active magazine" => "Sahip olduğun tüm silahları ve şarjörü doldurur",
        "Instant reload across all ammo pools." => "Tüm mermi havuzlarını anında fuller.",
        "Remove All Weapons" => "Tüm Silahları Sil",
        "Clears your current weapon inventory" => "Mevcut silah envanterini tamamen temizler",
        "Useful for clean roleplay resets." => "Temiz rol yapma başlangıçları için kullanışlıdır.",
        "Infinite Ammo" => "Sınırsız Mermi",
        "Reserve ammo never runs out" => "Yedek mermin asla bitmez",
        "Fire continuously without visiting gun shops." => "Silahçıya uğramadan kesintisiz ateş et.",
        "No Reload (Bottomless Clip)" => "Şarjör Değiştirmeme",
        "Never stop firing to swap magazines" => "Şarjör değiştirmek için hiç durmadan ateş et",
        "Keeps active clip topped up automatically." => "Aktif şarjörü otomatik olarak dolu tutar.",
        "One-Hit Kill" => "Tek Vuruşta Öldür",
        "Instant takedown on any target hit" => "İsabet alan her hedefi tek seferde indirir",
        "Applies lethal multiplier to bullets and melee." => "Mermilere ve yakın dövüşe ölümcül çarpan uygular.",
        "Damage Multiplier" => "Hasar Çarpanı",
        "Scale bullet damage from 1x up to 10x" => "Mermi hasarını 1x'ten 10x'e kadar ölçekle",
        "Fine-tuned alternative to One-Hit Kill." => "Tek Vuruşta Öldür yerine ince ayarlı alternatif.",
        "Explosive Ammo" => "Patlayıcı Mermi",
        "Every shot detonates on impact" => "Her atış isabet ettiği yerde patlar",
        "Turns pistols and SMGs into rapid-fire launchers." => "Tabanca ve hafif makineli silahları roketatara çevirir.",
        "Fire Ammo" => "Yakıcı Mermi",
        "Incendiary rounds ignite targets & vehicles" => "Yakıcı mermiler hedefleri ve araçları tutuşturur",
        "Sparks flames wherever your bullets land." => "Mermilerinin düştüğü her yerde alev çıkarır.",
        "Explosive Melee" => "Patlayıcı Yumruk",
        "Punches trigger explosive blasts on contact" => "Yumrukların temas anında patlama tetikler",
        "Best paired with God Mode!" => "Ölümsüzlük ile birlikte kullanılması önerilir!",
        "Never Degrade Weapons" => "Silahlar Asla Yıpranmasın",
        "Zero dirt, soot, rust, or jam wear" => "Kir, is, pas veya tutukluk yıpranması olmaz",
        "Keeps every firearm in pristine factory condition." => "Tüm silahları fabrika çıkışı tertemiz durumda tutar.",
        "Fun Gun Mode" => "Eğlence Silahı Modu",
        "21 crosshair bullet effects (Teleport, Magnet, Airstrike...)" => "21 özel mermi efekti (Işınlanma, Mıknatıs, Hava Saldırısı...)",
        "Select any mode other than Off and shoot at any surface or target!" => "Kapalı dışında bir mod seç ve istediğin yüzeye veya hedefe ateş et!",
        "Weapon Category" => "Silah Kategorisi",
        "Filter live GTA VI weapons by type" => "Canlı GTA VI silahlarını türüne göre filtrele",
        "Equips weapon with full ammo — live photo loaded from ttdb_ui.ttpf" => "Silahı tam mermiyle kuşanır — canlı görsel ttdb_ui.ttpf'den yüklendi",
        "Live game-resource weapon render from ttdb_ui.ttpf" => "ttdb_ui.ttpf'den canlı oyun içi silah görseli",

        // ---- Teleport & World ----
        "Auto-TP on Waypoint" => "İşaret Koyunca Oto-Işınlan",
        "Automatically warps the moment you place a map pin" => "Haritada işaret koyduğun anda otomatik ışınlar",
        "Zero extra keypresses — open map, click anywhere, arrive." => "Ek tuş yok — haritayı aç, tıkla, anında oradasın.",
        "FreeCam / No-Clip" => "Serbest Kamera / Uçma",
        "Roam anywhere freely with WASD + Mouse look" => "WASD + Fare ile her yerde özgürce dolaş",
        "Explore interiors, rooftops, and off-map areas." => "İç mekanları, çatıları ve harita dışı bölgeleri keşfet.",
        "Reveal Full Map (No Fog)" => "Tüm Haritayı Aç (Sis Yok)",
        "Unlocks full Leonida pause map fog-of-war" => "Leonida haritasındaki tüm sisleri kaldırır",
        "Turn OFF to restore vanilla exploration fog." => "Orijinal keşif sisine dönmek için KAPAT.",
        "Skyfall Drop" => "Gökyüzünden Serbest Düşüş",
        "Launches you high into the sky for freefall" => "Serbest düşüş için seni gökyüzüne fırlatır",
        "Pair with God Mode for cinematic rooftop landings." => "Sinematik çatı inişleri için Ölümsüzlük ile kullan.",
        "Save Current Spot" => "Mevcut Konumu Kaydet",
        "Bookmarks your current XYZ to Favourites.ini" => "Mevcut XYZ koordinatını Favourites.ini dosyasına kaydeder",
        "Saved spots appear immediately below for 1-click return." => "Kayıtlı noktalar tek tıkla dönüş için hemen aşağıda görünür.",
        "1-click warp to your saved coordinate" => "Kayıtlı koordinatına tek tıkla ışınlan",
        "Region Filter" => "Bölge Filtresi",
        "Filter verified GTA VI landmarks by region" => "Doğrulanmış GTA VI mekanlarını bölgeye göre filtrele",
        "Verified GTA VI World Atlas landmark" => "Doğrulanmış GTA VI Dünya Atlası mekanı",
        "Clock Hour" => "Günün Saati",
        "Scrub time of day live (00:00 to 23:00)" => "Günün saatini canlı kaydır (00:00 - 23:00)",
        "Instant sunlight & shadow lighting preview." => "Anında güneş ışığı ve gölge önizlemesi.",
        "Freeze Clock" => "Saati Dondur",
        "Locks current time of day permanently" => "Mevcut gün saatini kalıcı olarak sabitler",
        "Great for permanent golden hour or neon midnight." => "Kalıcı gün batımı veya neon gece yarısı için harikadır.",
        "Set Sunrise (06:30)" => "Gün Doğumu (06:30)",
        "Warm morning Vice Beach lighting" => "Sıcak sabah Vice Beach ışığı",
        "Sets world clock to 06:30 immediately." => "Dünya saatini hemen 06:30 yapar.",
        "Set High Noon (12:00)" => "Öğle Güneşi (12:00)",
        "Bright midday sun for clear visibility" => "Net görüş için parlak öğle güneşi",
        "Sets world clock to 12:00 immediately." => "Dünya saatini hemen 12:00 yapar.",
        "Set Golden Hour (18:30)" => "Altın Saat / Gün Batımı (18:30)",
        "Deep sunset reflections for RT & DLSS 5" => "RT ve DLSS 5 için derin gün batımı yansımaları",
        "Sets world clock to 18:30 immediately." => "Dünya saatini hemen 18:30 yapar.",
        "Set Midnight (00:00)" => "Gece Yarısı (00:00)",
        "Neon night glow across Ocean Beach" => "Ocean Beach boyunca neon gece parıltısı",
        "Sets world clock to 00:00 immediately." => "Dünya saatini hemen 00:00 yapar.",
        "Cycle Next Weather" => "Sonraki Hava Durumuna Geç",
        "Steps cleanly to the next weather state" => "Temizce bir sonraki hava durumuna geçer",
        "Smooth transition through sun, clouds, rain, and storms." => "Güneş, bulut, yağmur ve fırtınalar arasında yumuşak geçiş.",
        "Force Weather" => "Hava Durumunu Zorla",
        "Pick any live GTA VI weather type directly" => "İstediğin GTA VI hava durumunu doğrudan seç",
        "Applies immediately with optional Weather Lock below." => "Anında uygulanır; alttaki Havayı Kilitle ile sabitlenebilir.",
        "Lock Weather" => "Hava Durumunu Kilitle",
        "Prevents dynamic weather drift" => "Dinamik hava değişimini engeller",
        "Keeps your chosen weather active indefinitely." => "Seçtiğin hava durumunu süresiz aktif tutar.",
        "Sky Atmosphere Tint" => "Gökyüzü Atmosfer Tonu",
        "Reversible live CTimeCycle sky tint (9 moods)" => "Geri alınabilir canlı gökyüzü tonu (9 atmosfer)",
        "Select Vanilla anytime to restore stock sky lighting." => "Orijinal gökyüzü için istediğin an Varsayılan'ı seç.",
        "Wind Speed" => "Rüzgar Hızı",
        "Live wind physics from Calm to Hurricane (40 m/s)" => "Sakin'den Kasırga'ya (40 m/s) canlı rüzgar fiziği",
        "Sways palm trees, rain sheets, and airborne debris." => "Palmiyeleri, yağmur perdelerini ve havadaki parçaları savurur.",
        "Game Speed (TimeScale)" => "Oyun Hızı (Zaman Ölçeği)",
        "Slow-mo action (0.25x) up to 2.00x turbo" => "Ağır çekimden (0.25x) 2.00x turbo hıza kadar",
        "Controls global simulation clock speed." => "Genel simülasyon zaman hızını kontrol eder.",
        "World Gravity" => "Dünya Yerçekimi",
        "Normal, Moon, Low, Zero-G, or Heavy gravity" => "Normal, Ay, Düşük, Sıfır-G veya Ağır yerçekimi",
        "Affects vehicles, ragdolls, jumps, and explosions." => "Araçları, ragdoll'ları, zıplamaları ve patlamaları etkiler.",
        "Sea Level Flood" => "Deniz Seviyesi / Sel",
        "Raise Leonida water height up to +80m" => "Leonida su seviyesini +80m'ye kadar yükselt",
        "Select Normal to drain the map back to vanilla sea level." => "Suyu orijinal deniz seviyesine indirmek için Normal'i seç.",
        "Disable Traffic" => "Trafiği Kapat",
        "Empties roads for clean high-speed runs & FPS tests" => "Yüksek hızlı sürüş ve FPS testi için yolları boşaltır",
        "Stops ambient traffic spawns around the player." => "Oyuncunun etrafında trafik oluşumunu durdurur.",
        "Disable NPCs" => "Yayaları (NPC) Kapat",
        "Clears pedestrian crowds for quiet exploration" => "Sakin keşif için yaya kalabalığını temizler",
        "Stops ambient street pedestrians from spawning." => "Sokaktaki yayaların oluşmasını durdurur.",
        "Freeze World" => "Dünyayı Dondur",
        "Freezes nearby vehicles & NPCs in place" => "Yakındaki araçları ve NPC'leri olduğu yerde dondurur",
        "Ideal for cinematic action shots." => "Sinematik aksiyon çekimleri için idealdir.",
        "Ped Riot Mode" => "İsyan Modu (Ped Riot)",
        "Turns nearby street crowds into chaotic brawls" => "Yakındaki kalabalığı kaotik sokak kavgasına çevirir",
        "Classic GTA mayhem toggle." => "Klasik GTA kaos anahtarı.",
        "Zombie Apocalypse" => "Zombi Kıyameti",
        "Hostile zombie waves hunt you down across town" => "Saldırgan zombi dalgaları şehir boyunca seni avlar",
        "Turn OFF anytime to end the outbreak." => "Salgını bitirmek için istediğin an KAPAT.",
        "Rainbomizer Traffic" => "Gökkuşağı Trafiği (Rainbomizer)",
        "Randomizes street vehicle models & wild RGB paints" => "Sokak araçlarını ve çılgın RGB boyaları rastgele karıştırır",
        "Spawns unexpected cars, boats, and rare rides on every block." => "Her köşede sürpriz arabalar, tekneler ve nadir araçlar doğurur.",
        "Clear Nearby Area" => "Yakın Alanı Temizle",
        "Removes nearby vehicles & peds within 120m" => "120m içindeki yakındaki araç ve yayaları siler",
        "Instant clean street around your character." => "Karakterinin etrafını anında tertemiz yapar.",

        // ---- Bodyguards, Peds, Protagonist Swap, Animals & Engine Status ----
        "Clone Self as Bodyguard" => "Kendini Koruma Olarak Klonla",
        "Spawns an invincible armed bodyguard that rides with you" => "Seninle araca binen ölümsüz silahlı koruma oluşturur",
        "Defends you from cops and hostile NPCs automatically." => "Seni polislere ve düşman NPC'lere karşı otomatik korur.",
        "Bodyguards: Follow Me" => "Korumalar: Beni Takip Et",
        "Calls all spawned bodyguards to your side" => "Oluşturulan tüm korumaları yanına çağırır",
        "Regroups squad members quickly." => "Ekip üyelerini hızlıca toplar.",
        "Bodyguards: Attack Threats" => "Korumalar: Tehditlere Saldır",
        "Orders squad to engage nearest hostiles" => "Ekibe en yakın düşmanlara saldırma emri verir",
        "Bodyguards open fire on active threats." => "Korumalar aktif tehditlere ateş açar.",
        "Clear All Bodyguards" => "Tüm Korumaları Dağıt",
        "Dismisses all spawned guards cleanly" => "Oluşturulan tüm korumaları temizce siler",
        "Frees ped pool slots immediately." => "Ped havuzu yuvalarını anında boşaltır.",
        "Force Push Shockwave" => "İtme Şok Dalgası",
        "Blasts everything within 35m outward" => "35m içindeki her şeyi dışa doğru fırlatır",
        "Massive kinetic wave around the player." => "Oyuncunun etrafında devasa kinetik dalga.",
        "Explode Nearby Vehicles" => "Yakındaki Araçları Patlat",
        "Detonates all nearby cars (except yours!)" => "Seninki hariç yakındaki tüm araçları patlatır!",
        "Instant Hollywood chain reaction within 60m." => "60m içinde anında zincirleme patlama.",
        "Launch Nearby Peds" => "Yakındaki Yayaları Fırlat",
        "Sends nearby NPCs skyward within 45m" => "45m içindeki NPC'leri gökyüzüne fırlatır",
        "Instant crowd launch." => "Anında kalabalık fırlatma.",
        "Meteor Shower" => "Meteor Yağmuru",
        "Rains explosive meteors around your position" => "Konumunun etrafına patlayıcı meteorlar yağdırır",
        "Enable God Mode before unleashing the sky!" => "Gökyüzünü boşaltmadan önce Ölümsüzlük aç!",
        "Spawn Zombie Horde (10)" => "Zombi Sürüsü Çağır (10)",
        "Drops 10 hostile zombies right around your location" => "Hemen etrafına 10 saldırgan zombi bırakır",
        "Use Clear Zombie Horde below to despawn them." => "Temizlemek için alttaki Zombi Sürüsünü Temizle'yi kullan.",
        "Clear Zombie Horde" => "Zombi Sürüsünü Temizle",
        "Removes spawned zombie waves immediately" => "Oluşturulan zombi dalgalarını anında siler",
        "Restores peace on the street." => "Sokakta huzuru geri getirir.",
        "Spawn Role" => "Oluşturma Rolü",
        "Choose Bodyguard, Neutral, or Hostile Attacker" => "Koruma, Tarafsız veya Saldırgan seç",
        "Applied when spawning any ped from the catalog below." => "Aşağıdaki katalogdan herhangi bir ped çağırırken uygulanır.",
        "Ped Filter" => "Ped Filtresi",
        "Ped Page" => "Ped Sayfası",
        "Vehicle Page" => "Araç Sayfası",
        "Weapon Page" => "Silah Sayfası",
        "Atlas Page" => "Harita Sayfası",
        "Filter live GTA VI ped pool by category" => "Canlı GTA VI ped havuzunu kategoriye göre filtrele",
        "Spawns ped ahead of you with chosen role" => "Seçili rolle hemen önünde ped oluşturur",
        "Protagonist Swap Mod" => "Ana Karakter Değişim Modu",
        "Master switch — OFF restores both leads to vanilla immediately" => "Ana anahtar — KAPALI her iki karakteri anında orijinale döndürür",
        "Merged alpha 1.4 engine w/ 450ms rapid-swap crash guard & zero F5 conflict." => "450ms hızlı değişim çökme korumalı ve F5 çakışmasız alpha 1.4 motoru.",
        "Lucia Plays As" => "Lucia Olarak Oyna",
        "Lucia, Vicki, Mandy, Bae-Luxe, or Roxy (debounced 450ms)" => "Lucia, Vicki, Mandy, Bae-Luxe veya Roxy (450ms korumalı)",
        "Scroll freely — waits 450ms after your last click before streaming look files." => "Rahatça gez — görünüm dosyalarını yüklemeden önce son tıkından sonra 450ms bekler.",
        "Cycles that character's built-in story outfits (0..N)" => "O karakterin dahili hikaye kıyafetleri arasında gezer (0..N)",
        "Picking an outfit turns Lucia's Wardrobe OFF so the game keeps this look." => "Kıyafet seçmek Lucia'nın Gardırobunu kapatır, böylece oyun bu görünümü korur.",
        "Lucia's Wardrobe" => "Lucia'nın Gardırobu",
        "ON = in-game wardrobe/shops apply; OFF = keep outfit above" => "AÇIK = oyun içi gardırop/mağaza uygulanır; KAPALI = üstteki kıyafet kalır",
        "Save & load once after swapping character before using in-game wardrobe/armor." => "Oyun içi gardırop/zırh kullanmadan önce karakter değiştirip bir kez kaydet ve yükle.",
        "Jason Plays As" => "Jason Olarak Oyna",
        "Jason, Cal, Boobie Ike, Dre'Quan, Raul, or Brian Heder" => "Jason, Cal, Boobie Ike, Dre'Quan, Raul veya Brian Heder",
        "Includes alpha 1.4 return-to-self body guard & deduplicated look streaming." => "Alpha 1.4 kendine dönüş koruması ve tekrar önleyici görünüm akışı içerir.",
        "Picking an outfit turns Jason's Wardrobe OFF so the game keeps this look." => "Kıyafet seçmek Jason'ın Gardırobunu kapatır, böylece oyun bu görünümü korur.",
        "Jason's Wardrobe" => "Jason'ın Gardırobu",
        "Swap Places (No Doubles)" => "Yer Değiştir (Çift Karakter Yok)",
        "NPC you play as appears as Lucia/Jason in story scenes" => "Oynadığın NPC, hikaye sahnelerinde Lucia/Jason olarak görünür",
        "Prevents duplicate characters in cutscenes; activates next time scene loads." => "Ara sahnelerde ikiz karakter oluşmasını önler; sonraki sahnede aktif olur.",
        "Save Swap Across Launches" => "Karakter Değişimini Kaydet",
        "OFF (Recommended): Character Swap is session-only — boots vanilla next launch" => "KAPALI (Önerilen): Değişim yalnızca bu oturum için geçerlidir — sonraki açılışta orijinal başlar",
        "Keep OFF so trying a character never auto-saves or auto-swaps Lucia/Jason on your next game launch." => "Bir karakteri denediğinizde sonraki açılışta otomatik uygulanmaması için KAPALI bırakın.",
        "Keep Masks & Headgear in Cutscenes" => "Ara Sahnelerde Maske & Başlığı Koru",
        "Stops cutscenes & cars from stripping masks, hats, helmets & fursuit heads" => "Ara sahnelerin ve araçların maske, şapka, kask ve kostüm başlıklarını çıkarmasını engeller",
        "Chase/Apex/Gorilla/Swamp fursuits are auto-protected! Turn ON to keep ANY mask, hat, helmet, bandana, or headgear on Lucia/Jason & swapped characters during cutscenes." => "Chase/Apex/Gorilla/Swamp kostümleri otomatik korunur! Tüm karakterlerde ara sahnelerde maske, şapka, kask ve başlıkları korumak için AÇIK yapın.",
        "Reset Both to Default" => "İkisini de Varsayılana Sıfırla",
        "Repair Lucia/Jason Face & Body (Fix Save)" => "Lucia/Jason Yüz & Vücut Onar (Kayıt Düzelt)",
        "Fixes faceless Lucia/Jason (floating eyes/mouth) — save game once after clicking!" => "Yüzsüz Lucia/Jason (uçan göz/ağız) hatasını düzeltir — tıkladıktan sonra oyunu bir kez kaydet!",
        "Forces full native player_story000 head, face, skin & outfit rebuild. Save your game once afterward to permanently un-corrupt the save file." => "Orijinal player_story000 kafa, yüz, ten ve kıyafeti sıfırdan yeniden kurar. Kayıt dosyasını kalıcı düzeltmek için oyunu bir kez kaydedin.",
        "Sets Lucia & Jason back to themselves cleanly" => "Lucia ve Jason'ı temizce kendi modellerine döndürür",
        "Saves defaults to Larp\\M0ModMenu\\trainer\\protagonist-swap.ini." => "Varsayılanları Larp\\M0ModMenu\\trainer\\protagonist-swap.ini'ye kaydeder.",
        "Restore Human (Jason / Lucia)" => "İnsana Dön (Jason / Lucia)",
        "Currently morphed as an animal — click to turn back human!" => "Şu an hayvan formundasın — insana dönmek için tıkla!",
        "Instantly restores your original human protagonist skin" => "Orijinal insan ana karakterini anında geri yükler",
        "Clears animal morph and returns cleanly to Jason or Lucia." => "Hayvan dönüşümünü temizleyip Jason veya Lucia'ya döner.",
        "Click Action Mode" => "Tıklama İşlem Modu",
        "Choose whether selecting an animal transforms YOU or spawns a loyal pet" => "Hayvan seçince SENİN mi dönüşeceğini yoksa evcil mi çağrılacağını seç",
        "Play As (Morph) turns you into the animal; Summon Pet spawns an invincible companion." => "Hayvana Dönüş seni hayvana çevirir; Evcil Çağır ölümsüz yoldaş doğurur.",
        "Smooth Animal Controls" => "Akıcı Hayvan Kontrolleri",
        "Camera-aligned turning, predator sprint [Shift/A], flight & 3D swimming" => "Kameraya hizalı dönüş, hızlı koşu [Shift/A], uçuş ve 3B yüzme",
        "Fixes sluggish AI animal turning, refills stamina & prevents curb ragdolls." => "Hantal AI hayvan dönüşünü düzeltir, dayanıklılığı doldurur ve tökezlemeyi önler.",
        "Animal Jump [Space / X]" => "Hayvan Zıplaması [Space / X]",
        "Smooth physics leap while playing as land animals (or hold to fly as birds)" => "Kara hayvanlarında akıcı fizik zıplaması (kuşlarda uçmak için basılı tut)",
        "Press Spacebar or Gamepad X/Square to leap — Shift/A sprints without jumping!" => "Zıplamak için Space veya Gamepad X/Kare tuşuna bas — Shift/A sadece koşar!",
        "Bite / Pounce & Roar [F / LMB]" => "Isır / Atıl & Kükre [F / Sol Tık]",
        "Predator pounce, maul damage & species roar on F, LMB, R, RT, or B" => "F, Sol Tık, R, RT veya B ile yırtıcı atılım, hasar ve tür sesi",
        "Works with or without a nearby target and won't cancel while sprinting forward!" => "Yakında hedef olsa da olmasa da çalışır ve ileri koşarken iptal olmaz!",
        "Weapon Selector (Armory)" => "Silah Seçici (Cephanelik)",
        "Browse by category & instantly equip any weapon with live 2D preview" => "Kategoriye göre göz at ve canlı 2D önizleme ile anında silah kuşan",
        "Ride Nearest Animal / Ped" => "En Yakın Hayvana / Pede Bin",
        "Mounts the closest animal or ped within 18m (WASD + Shift to steer)" => "18m içindeki en yakın hayvana veya pede biner (WASD + Shift ile yönlendir)",
        "Click again anytime to dismount cleanly." => "İnmek için istediğin an tekrar tıkla.",
        "Randomize Fur / Coat Variation" => "Kürk / Renk Varyasyonunu Değiştir",
        "Cycles coat color, pattern, or texture variant on your current animal" => "Mevcut hayvanındaki kürk rengi, desen veya doku çeşidini değiştirir",
        "Works on both animals and human peds live." => "Hem hayvanlarda hem insan pedlerinde canlı çalışır.",
        "Species Category" => "Tür Kategorisi",
        "Filter GTA VI animals by species group (Predators, Dogs, Birds, Sharks...)" => "GTA VI hayvanlarını türe göre filtrele (Yırtıcılar, Köpekler, Kuşlar, Köpekbalıkları...)",
        "Reload rvas.json & names.json" => "rvas.json & names.json Yeniden Yükle",
        "Hot-reloads RVAs, names, and re-scans live pools" => "RVA'ları ve isimleri canlı yeniler, havuzları tekrar tarar",
        "No game restart required after updating trainer data files." => "Veri dosyalarını güncelledikten sonra oyunu yeniden başlatmak gerekmez.",
        "Fix World Interaction Prompts" => "Dünya Etkileşim Tuşlarını Düzelt",
        "Recovers stuck door/shop/car prompts instantly" => "Takılan kapı/dükkan/araç etkileşim tuşlarını anında kurtarır",
        "Safe 1-click prompt recovery if a mission script hangs." => "Görev betiği takılırsa tek tıkla güvenli kurtarma.",

        // ---- Common Value Strings & Choices ----
        "Off" => "Kapalı",
        "Auto" => "Otomatik",
        "Auto (8)" => "Otomatik (8)",
        "Auto (Direct)" => "Oto (Doğrudan)",
        "Auto (Smart)" => "Oto (Akıllı)",
        "Auto (DXGI)" => "Otomatik (DXGI)",
        "Full (Auto)" => "Tam (Oto)",
        "Default (512M)" => "Varsayılan (512M)",
        "Uncapped" => "Sınırsız",
        "Every Frame" => "Her Kare",
        "Every 2nd" => "Her 2. Kare",
        "Every 3rd" => "Her 3. Kare",
        "100% Native" => "%100 Yerel",
        "Normal" => "Normal",
        "Above Normal" => "Normal Üstü",
        "High" => "Yüksek",
        "Lowest (-2)" => "En Düşük (-2)",
        "Below (-1)" => "Düşük (-1)",
        "Below (Smooth PC)" => "Düşük (Akıcı PC)",
        "Warmup (+1)" => "Isınma (+1)",
        "Normal (+3% Warmup)" => "Normal (+%3 Isınma)",
        "Dedicated" => "Adanmış",
        "Shared" => "Paylaşımlı",
        "Borderless" => "Çerçevesiz",
        "Fullscreen" => "Tam Ekran",
        "Windowed" => "Pencereli",
        "Composed (DSC)" => "Birleşik (DSC)",
        "Exact (VRR)" => "Tam (VRR)",
        "PC Keys" => "PC Tuşları",
        "Classic Stick" => "Klasik Analog",
        "Force Direct" => "Doğrudan Zorla",
        "Force HDR10" => "HDR10 Zorla",
        "Force SDR" => "SDR Zorla",
        "Fast Cores" => "Hızlı Çekirdekler",
        "OS Scheduler" => "İS Zamanlayıcı",
        "Console Masks" => "Konsol Maskeleri",
        "First CCD" => "İlk CCD",
        "Default (64)" => "Varsayılan (64)",
        "1024 Locks" => "1024 Kilit",
        "16384 Locks" => "16384 Kilit",
        "Auto (Newest)" => "Oto (En Yeni)",
        "4.0.2 (SDK 2.4)" => "4.0.2 (SDK 2.4)",
        "3.1.6 (Compat)" => "3.1.6 (Uyumlu)",
        "3.1 (RX 9000 Fix)" => "3.1 (RX 9000 Düzeltme)",
        "Auto (GPU)" => "Oto (GPU)",
        "AMD FSR (4.1 / 3.1)" => "AMD FSR (4.1 / 3.1)",
        "Off (Title TAA2)" => "Kapalı (Oyun TAA2)",
        "AMD FSR FG" => "AMD FSR FG",
        "Larp MVFG (Any GPU)" => "Larp MVFG (Her GPU)",
        "DittoSR FG" => "DittoSR FG",
        "AMD DLSS 5 & FSR 4.1 Hub" => "AMD DLSS 5 & FSR 4.1 Merkezi",
        "AMD DLSS 5 Backend" => "AMD DLSS 5 Motoru",
        "AMD FSR Runtime" => "AMD FSR Çalışma Zamanı",
        "AMD FSR & Neural" => "AMD FSR & Sinir Ağı",
        "Radeon Compatibility" => "Radeon Uyumluluğu",
        "Built-In Neural Clarity" => "Dahili Netlik Gölgelendiricisi",
        "Upscaler Backend" => "Ölçekleyici Motoru",
        "Frame Gen Backend" => "Kare Üretim Motoru",
        "FSR Auto-Exposure" => "FSR Oto Pozlama",
        "AMD UMA Small Copies" => "AMD UMA Küçük Kopyalar",
        "Apply AMD NR-Safe F10 Profile" => "AMD NR-Güvenli F10 Profili Uygula",
        "Dual Proxy Conflict" => "Çift Proxy Çakışması",
        "Tune AMDNR / OptiScaler INI" => "AMDNR / OptiScaler INI Ayarla",
        "Tune AMDNR 0.3.5.8 INI [Found]" => "AMDNR 0.3.5.8 INI Ayarla [Bulundu]",
        "Open AMDNR 0.3.5.8.30 (Mochi 0.1.1 + XeFG 6x)" => {
            "AMDNR 0.3.5.8.30 Aç (Mochi 0.1.1 + XeFG 6x)"
        }
        // Picture & Visual Settings Studio (v1.7.6)
        "PICTURE & VISUALS" => "GÖRÜNTÜ & GÖRSEL",
        "NO BLUR, SHARPENING, DE-HAZE & COLOR STUDIO" => "BULANIKLIK GİDERME, KESKİNLEŞTİRME & RENK STÜDYOSU",
        "Picture & Visual Settings" => "Görüntü & Görsel Ayarları",
        "Picture Preset" => "Görüntü Profili",
        "Off (Vanilla)" => "Kapalı (Orijinal)",
        "No Blur + Sharp" => "Bulanıksız + Keskin",
        "Vivid Leonida" => "Canlı Leonida",
        "Cinema HDR" => "Sinema HDR",
        "Night Clarity" => "Gece Netliği",
        "Photoreal Overcast" => "Fotogerçekçi Kapalı",
        "Auto (Day/Night)" => "Otomatik (Gündüz/Gece)",
        "Auto (Day Cinema)" => "Otomatik (Gündüz Sinema)",
        "Auto • Day Cinema" => "Otomatik • Gündüz Sinema",
        "Auto • Night Clarity" => "Otomatik • Gece Netliği",
        "Auto • Dusk Blend" => "Otomatik • Akşam Geçişi",
        "Auto • Dawn Blend" => "Otomatik • Şafak Geçişi",
        "1-Click Auto Day/Night (Cinema <-> Night)" => "Tek Tık Otomatik Gündüz/Gece (Sinema <-> Gece)",
        "1-Click No Blur + Sharp Look" => "Tek Tıkla Bulanıksız + Keskin",
        "1-Click Photoreal Overcast (Real-Life)" => "Tek Tık Fotogerçekçi Kapalı (Gerçekçi)",
        "Before / After Split Compare" => "Önce / Sonra Bölünmüş Kıyasla",
        "NO BLUR & SHARPENING" => "BULANIKLIK GİDERME & KESKİNLEŞTİRME",
        "Camera Anti-Blur (No Motion Blur)" => "Kamera Anti-Bulanıklık (Hareket Bulanıklığı Yok)",
        "Motion Anti-Blur Strength" => "Hareket Anti-Bulanıklık Gücü",
        "Sharpening (Luma RCAS)" => "Keskinleştirme (Luma RCAS)",
        "De-Blur & Micro-Clarity" => "Bulanıklık Giderme & Mikro Netlik",
        "De-Haze (Clear Milky Fog)" => "Sis Giderme (Mat Pus Temizle)",
        "COLOR, TONE & VIGNETTE" => "RENK, TON & VİNYET",
        "Brightness / Exposure" => "Parlaklık / Pozlama",
        "Contrast" => "Kontrast",
        "Gamma" => "Gama",
        "Vibrance (Skin-Safe)" => "Canlılık (Cilt Korumalı)",
        "Saturation" => "Doygunluk",
        "Color Temperature" => "Renk Sıcaklığı",
        "Shadow Lift / Black Depth" => "Gölge Aydınlatma / Siyah Derinlik",
        "Vignette / Anti-Vignette" => "Vinyet / Anti-Vinyet",
        "IN-GAME VISION FX & RESET" => "OYUN İÇİ GÖRÜŞ EFEKTLERİ & SIFIRLA",
        "Reset Picture Settings (Vanilla)" => "Görüntü Ayarlarını Sıfırla (Orijinal)",
        "Open AMDLSS5 Releases (RX 9000/7000)" => "AMDLSS5 Sürümlerini Aç (RX 9000/7000)",
        "Open NeuralHub Releases (RX 9000/7000/6000)" => "NeuralHub Sürümlerini Aç (RX 9000/7000/6000)",
        "Open AMD FidelityFX SDK v2.4.0" => "AMD FidelityFX SDK v2.4.0 Sayfasını Aç",
        "AMD NR-Safe (AMDNR / AMDLSS5 / NeuralHub)" => {
            "AMD NR-Güvenli (AMDNR / AMDLSS5 / NeuralHub)"
        }
        "AMD NR-Safe (For AMDLSS5 / NeuralHub)" => "AMD NR-Güvenli (AMDLSS5 / NeuralHub)",
        "Pure FSR 4.1.2 Quality + 2x FSR FG" => "Saf FSR 4.1.2 Kalite + 2x FSR FG",
        "OFFICIAL AMD DLSS 5 & FSR DOWNLOADS" => "RESMİ AMD DLSS 5 & FSR İNDİRMELERİ",
        "Apply Pending Worker Reload" => "Bekleyen Motor Yeniden Yüklemesini Uygula",
        "Commits batched Interval / HDR / Capture changes in 1 reload" => {
            "Bekleyen Aralık / HDR / Yakalama değişikliklerini tek seferde uygular"
        }
        "NOT INSTALLED" => "YÜKLÜ DEĞİL",
        "AMDNR 0.3.5.8" => "AMDNR 0.3.5.8 HAZIR",
        "AMDNR 0.3.5.8 Detected" => "AMDNR 0.3.5.8 Algılandı",
        "AMDLSS5 READY" => "AMDLSS5 HAZIR",
        "NEURALHUB READY" => "NEURALHUB HAZIR",
        "F10 Off (Apex / NR FG Ready)" => "F10 Kapalı (Apex / NR FG Hazır)",
        "F10 FG Off" => "F10 FG Kapalı",
        "Keep Current F10" => "Mevcut F10'u Koru",
        "Faithful" => "Sadık",
        "Natural" => "Doğal",
        "Cinematic" => "Sinematik",
        "Overdrive" => "Aşırı (Overdrive)",
        "Sharp" => "Keskin",
        "Crisp" => "Net (Crisp)",
        "Ultra Detail" => "Ultra Detay",
        "RT Realism" => "RT Gerçekçilik",
        "Bottom-Left" => "Sol Alt",
        "Top-Right" => "Sağ Üst",
        "Bottom-Right" => "Sağ Alt",
        "Top-Left" => "Sol Üst",
        "Pocket Cash" => "Cüzdan Nakit",
        "Wallet / ATM" => "Banka / ATM",
        "Safe / Stash" => "Kasa / Zula",
        "Bodyguard" => "Koruma",
        "Neutral" => "Tarafsız",
        "Attacker" => "Saldırgan",
        "All Peds" => "Tüm Pedler",
        "NPCs" => "NPC'ler",
        "Animals" => "Hayvanlar",
        "Players" => "Oyuncular",
        "All Animals" => "Tüm Hayvanlar",
        "Predators & Reptiles" => "Yırtıcılar & Sürüngenler",
        "Dogs & Cats" => "Köpekler & Kediler",
        "Wildlife & Farm" => "Yaban & Çiftlik",
        "Birds & Flying" => "Kuşlar & Uçanlar",
        "Sharks & Aquatic" => "Köpekbalıkları & Deniz",
        "Play As (Morph)" => "Hayvana Dönüş",
        "Summon Invincible Pet" => "Ölümsüz Evcil Çağır",
        "1.00x (Normal)" => "1.00x (Normal)",
        "0.25x (Ultra Slow)" => "0.25x (Çok Yavaş)",
        "0.50x (Slow-Mo)" => "0.50x (Ağır Çekim)",
        "0.75x (Cinematic)" => "0.75x (Sinematik)",
        "1.25x (Brisk)" => "1.25x (Hızlıca)",
        "1.50x (Fast)" => "1.50x (Hızlı)",
        "2.00x (Turbo)" => "2.00x (Turbo)",
        "Normal (1.00)" => "Normal (1.00)",
        "Moon (0.16)" => "Ay (0.16)",
        "Low (0.40)" => "Düşük (0.40)",
        "Zero-G (0.00)" => "Sıfır-G (0.00)",
        "Heavy (2.00)" => "Ağır (2.00)",
        "Vanilla" => "Varsayılan",
        "Calm (0 m/s)" => "Sakin (0 m/s)",
        "Breeze (8 m/s)" => "Esinti (8 m/s)",
        "Gale (20 m/s)" => "Fırtına (20 m/s)",
        "Hurricane (40 m/s)" => "Kasırga (40 m/s)",
        "Flood +5m" => "Sel +5m",
        "Flood +15m" => "Sel +15m",
        "Flood +35m" => "Sel +35m",
        "Atlantis +80m" => "Atlantis +80m",
        "Low (25%)" => "Düşük (%25)",
        "Medium (50%)" => "Orta (%50)",
        "High (75%)" => "Yüksek (%75)",
        "Max (100%)" => "Maks (%100)",
        "2 Workers" => "2 İşçi",
        "4 Workers" => "4 İşçi",
        "7 Workers" => "7 İşçi",
        "5 (Stock)" => "5 (Varsayılan)",
        "6 (6C Fit)" => "6 (6 Çekirdek)",
        "8 (Max)" => "8 (Maks)",
        "Window WGC" => "Pencere WGC",
        // Goofy & Shady Mods (v1.6.0)
        "Goofy & Shady Mods" => "Kaos & Eğlence Modları",
        "M0 Chaos Engine" => "M0 Kaos Motoru",
        "INSTANT CHAOS" => "ANLIK KAOS",
        "6 GOOFY & SHADY PILLARS" => "6 KAOS & EĞLENCE KATEGORİSİ",
        "Roll 1 Random Chaos Effect Now! [Ctrl+F4]" => "Şimdi 1 Rastgele Kaos Efekti Çevir! [Ctrl+F4]",
        "Roll 1 Random Effect Now! [Ctrl+F4]" => "Şimdi 1 Rastgele Efekt Çevir! [Ctrl+F4]",
        "Drop a Humpback Whale From The Sky!" => "Gökten Kambur Balina Düşür!",
        "Sober Up & Reset All Goofy Mods [Ctrl+F5]" => "Ayıl & Tüm Kaos Modlarını Sıfırla [Ctrl+F5]",
        "Auto-Sober on Wasted / Cutscene" => "Ölüm / Ara Sahnede Otomatik Ayıl",
        "1. Chaos Roulette (Timed Mod)" => "1. Kaos Ruleti (Zamanlı Mod)",
        "2. Florida Man & Body Freak-Show" => "2. Florida Adamı & Vücut Şovu",
        "3. Cursed Rides & Car Mayhem" => "3. Lanetli Araçlar & Trafik Kaosu",
        "4. Shady Black Market & Trips" => "4. Karaborsa & Halüsinasyonlar",
        "5. Dance Flashmobs & Joke Arsenal" => "5. Sokak Dansları & Şaka Silahları",
        "6. Rainbomizer & Street Disasters" => "6. Rainbomizer & Sokak Felaketleri",
        "CHAOS ROULETTE" => "KAOS RULETİ",
        "Waiting for next roll..." => "Sonraki kaos efekti bekleniyor...",
        "Chaos Roulette Status" => "Kaos Ruleti Durumu",
        "Chaos Roulette Profile" => "Kaos Ruleti Profili",
        "M0 Chaos News Banner" => "M0 Kaos Haber Bandı",
        "META-EFFECTS" => "META EFEKTLER",
        "Combo Time! (3 Rapid Effects)" => "Kombo Zamanı! (3 Hızlı Efekt)",
        "Refill All Active Timers" => "Tüm Aktif Sayaçları Doldur",
        "Clear Active Chaos Effects" => "Aktif Kaos Efektlerini Temizle",
        "Stop Chaos & Restore Vanilla [Ctrl+F5]" => "Kaosu Durdur & Varsayılana Dön [Ctrl+F5]",
        "15s Insane (4 Slots)" => "15sn Çılgın (4 Slot)",
        "25s Classic (2 Slots)" => "25sn Klasik (2 Slot)",
        "30s Classic (3 Slots)" => "30sn Klasik (3 Slot)",
        "40s Chill (1 Slot)" => "40sn Rahat (1 Slot)",
        "FLORIDA MAN & CRYPTIDS" => "FLORİDA ADAMI & YARATIKLAR",
        "Character Action Mode" => "Karakter İşlem Modu",
        "Spawn Ahead" => "Önüne Çağır",
        "IDENTITY THEFT & SHENANIGANS" => "KİMLİK HIRSIZLIĞI & ŞAMATA",
        "Steal Nearest NPC's Skin" => "En Yakın NPC'nin Görünümünü Çal",
        "Steal Nearest NPC's Outfit" => "En Yakın NPC'nin Kıyafetini Çal",
        "Randomize My Skin & Outfit" => "Görünüm & Kıyafeti Rastgele Yap",
        "Handcuff Nearest NPC" => "En Yakın NPC'yi Kelepçele",
        "Uncuff Nearest NPC" => "En Yakın NPC'nin Kelepçesini Çöz",
        "Carry / Piggyback Nearest NPC" => "En Yakın NPC'yi Sırtla / Taşı",
        "Streaker Mode (Strip Self)" => "Çıplak Koşu Modu (Soyun)",
        "Strip Nearby NPCs" => "Yakındaki NPC'leri Soy",
        "Nudist City (World NPCs)" => "Çıplaklar Şehri (Tüm NPC'ler)",
        "Restore Default Outfit" => "Varsayılan Kıyafete Dön",
        "Reset Goofy Character & All Goofy Mods [Ctrl+F5]" => "Karakteri & Tüm Kaos Modlarını Sıfırla [Ctrl+F5]",
        "BODY FREAK-SHOW & VOICE" => "VÜCUT ŞOVU & SES",
        "Body Freak Preset" => "Vücut Şekli Hazır Ayarı",
        "Walk Style" => "Yürüyüş Tarzı",
        "Vocalizer (Press Enter)" => "Ses Çıkar (Enter'a Bas)",
        "Street Trash-Talk Chaos" => "Sokak Laf Atma Kaosu",
        "1-CLICK CURSED RIDE PRESETS" => "TEK TIKLANAN LANETLİ ARAÇLAR",
        "UNTAPPED CAR MAYHEM TOGGLES" => "ARAÇ KAOS MODLARI",
        "Vehicle Rockets / Guns" => "Araç Roketleri / Silahları",
        "Tow Magnet (Drag Cars)" => "Çekici Mıknatıs (Araç Sürükle)",
        "Slam Stance Lowrider" => "Alçaltılmış Lowrider Duruşu",
        "Ghost Rider Flaming Wheels" => "Hayalet Sürücü Alevli Tekerler",
        "Invisible Mermaid-Man Car" => "Görünmez Araç",
        "Zero-Friction Ice Drift" => "Sıfır Sürtünme Buz Drifti",
        "Meme License Plate" => "Eğlenceli Plaka",
        "SPOONER CONTRAPTIONS" => "SPOONER DÜZENEKLERİ",
        "Spooner Quick-Attach Preset" => "Spooner Hızlı Bağlama",
        "Spawn Random Prop at Crosshair" => "Nişangaha Rastgele Nesne Düşür",
        "Detach All Spooner Objects" => "Tüm Spooner Nesnelerini Ayır",
        "COMPOSABLE TRIPS (ARBITRATED)" => "BİRLEŞEBİLİR TRİP MODLARI",
        "Acid / Shrooms Trip" => "Asit / Mantar Tribi",
        "Purple Drank (Lean) Mode" => "Purple Drank (Ağır Çekim)",
        "Bath Salts / Anabolics Overdrive" => "Aşırı Güç / Anabolik Mod",
        "Drunk Mode" => "Sarhoş Modu",
        "Super-Hot Time (Move = Time)" => "Super-Hot Zamanı (Hareket=Zaman)",
        "Night Vision Goggles FX" => "Gece Görüşü Efekti",
        "Thermal Vision FX" => "Termal Görüş Efekti",
        "1-Click Sober Up [Ctrl+F5]" => "Tek Tık Ayıl [Ctrl+F5]",
        "SHADY STASH PACKS (REAL GTA VI ITEMS)" => "KARABORSA PAKETLERİ (GERÇEK EŞYALAR)",
        "Give Street Stash Pack" => "Sokak Zulası Paketi Ver",
        "Give Heist & Burglar Kit" => "Soygun & Hırsız Seti Ver",
        "Give Booze & Munchies Pack" => "İçki & Atıştırmalık Paketi Ver",
        "Functional Loot Bag" => "Sırt / Ganimet Çantası",
        "STREET FLASHMOBS (UP TO 28 NPCS)" => "SOKAK DANSLARI (28 NPC'YE KADAR)",
        "Twerk-Pocalypse Flashmob" => "Twerk Kıyameti Dansı",
        "Strip Club Pole Dance Mob" => "Direk Dansı Flashmob",
        "Vice Techno Rave Mob" => "Vice Tekno Parti Dansı",
        "Cringe Awkward Dance Mob" => "Garip / Utanç Dansı",
        "Drunk Street Dance Mob" => "Sarhoş Sokak Dansı",
        "Fitness Cult (Pushups)" => "Şınav Tarikatı (Fitness)",
        "Sidewalk Yoga Cult" => "Kaldırım Yoga Tarikatı",
        "Mass Surrender (Hands Up)" => "Toplu Teslimiyet (Eller Yukarı)",
        "Mass Sleep Face Down" => "Toplu Yüzüstü Uyku",
        "Stop All Animations" => "Tüm Animasyonları Durdur",
        "JOKE ARSENAL & SUPERPOWERS" => "ŞAKA SİLAHLARI & SÜPER GÜÇLER",
        "Equip Florida Man Joke Pack" => "Florida Adamı Şaka Silah Paketi",
        "Give Manure Spray (Poop Sprayer)" => "Gübre Spreyi Ver",
        "Arm Nearby NPCs (Joke / Chaos)" => "Yakındaki NPC'lere Şaka Silahı Ver",
        "Disarm Everyone Nearby" => "Yakındaki Herkesi Silahsızlandır",
        "Breathe Fire" => "Ağızdan Ateş Püskürt",
        "Flaming Hands PTFX" => "Alevli Eller Efekti",
        "Forcefield Ragdoll Bubble" => "Kuvvet Alanı İtme Kalkanı",
        "Black Hole Vortex" => "Kara Delik Girdabı",
        "Orbital Laser Strike at Crosshair" => "Nişangaha Yörünge Lazeri",
        "Tranquilizer Ragdoll Rounds" => "Bayıltıcı Ragdoll Mermileri",
        "Launch Firework Show!" => "Havai Fişek Gösterisi Başlat!",
        "FULL RAINBOMIZER SUITE" => "TAM RAINBOMIZER PAKETİ",
        "Rainbomizer Street Peds (+ Animals)" => "Rainbomizer Sokak NPC'leri (+ Hayvan)",
        "Rainbomizer NPC Outfits" => "Rainbomizer NPC Kıyafetleri",
        "Rainbomizer Disco Sky" => "Rainbomizer Disko Gökyüzü",
        "Rainbomizer Traffic + Wild Colors" => "Rainbomizer Trafik + Çılgın Renkler",
        "Swap Street Now!" => "Sokağı Şimdi Karıştır!",
        "INSTANT COMEDY DISASTERS" => "ANLIK KOMEDİ FELAKETLERİ",
        "Drop Humpback Whales From Sky" => "Gökten Kambur Balina Yağdır",
        "Sky-Drop Obey Wheelchairs!" => "Gökten Tekerlekli Sandalye Yağdır!",
        "Florida Swamp Gator Invasion" => "Florida Bataklık Timsah İstilası",
        "Strip Club Street Party!" => "Sokak Dans & Havai Fişek Partisi!",
        "Spawn Gang War Shootout Squad" => "Çete Savaşı Çatışması Başlat",
        "Spawn Armed Escort Convoy" => "Silahlı Eskort Konvoyu Çağır",
        "Wave Survival Arena" => "Dalga Hayatta Kalma Arenası",
        "WORLD PHYSICS CHAOS" => "DÜNYA FİZİK KAOSU",
        "Anti-Grav Floating Traffic" => "Yerçekimsiz Uçan Trafik",
        "Mayhem Pinball Traffic" => "Langırt Çılgın Trafik",
        "Jump Around!" => "Herkes Zıplasın!",
        "6-Star Instant Chaos Lock" => "6 Yıldız Anında Kaos Kilidi",
        // Wardrobe & Body Studio (v1.6.1)
        "Wardrobe & Body Studio" => "Gardırop & Vücut Stüdyosu",
        "Active Character & Studio" => "Aktif Karakter & Stüdyo",
        "Styling Target" => "Hedef Karakter",
        "Player" => "Oyuncu",
        "Nearest NPC" => "En Yakın NPC",
        "Gender Catalog Filter" => "Cinsiyet Katalog Filtresi",
        "Gender Filter" => "Cinsiyet Filtresi",
        "Auto (Active Ped)" => "Otomatik (Aktif Ped)",
        "Male + Unisex" => "Erkek + Uniseks",
        "Female + Unisex" => "Kadın + Uniseks",
        "Male Only" => "Sadece Erkek",
        "Female Only" => "Sadece Kadın",
        "Unisex Only" => "Sadece Uniseks",
        "All Genders" => "Tüm Cinsiyetler",
        "Multi-Accessory Stack Mode" => "Çoklu Aksesuar İstif Modu",
        "6 STUDIO CATEGORIES" => "6 STÜDYO KATEGORİSİ",
        "1. Clothing & Accessories" => "1. Kıyafet & Aksesuarlar",
        "2. Full Outfits & Saved Looks" => "2. Tam Kombinler & Kayıtlar",
        "3. Hair, Beard & Grooming" => "3. Saç, Sakal & Bakım",
        "Hair & Barber Salon (Live Preview)" => "Saç & Berber Salonu (Canlı Önizleme)",
        "Live 3D Salon Preview (Hover)" => "Canlı 3B Salon Önizleme (Üzerine Gel)",
        "Salon Target" => "Salon Hedefi",
        "All Hairstyles & Cuts (Cross-Rig)" => "Tüm Saç Modelleri & Kesimler (Çapraz İskelet)",
        "Remove Hairstyle (Bald)" => "Saçı Kaldır (Kel)",
        "4. Body Modification & Sculptor" => "4. Vücut Şekillendirme",
        "5. Tattoo Studio" => "5. Dövme Stüdyosu",
        "6. Equipped Parts & Variations" => "6. Giyili Parçalar & Varyantlar",
        "QUICK WARDROBE ACTIONS" => "HIZLI GARDIROP İŞLEMLERİ",
        "Randomize Full Wardrobe" => "Tüm Gardırobu Rastgele Yap",
        "Cycle Outfit Color / Texture Variants" => "Kıyafet Renk / Doku Değiştir",
        "Strip to Underwear" => "İç Çamaşırına Soyun",
        "Clothing Slot Filter" => "Kıyafet Bölümü Filtresi",
        "Stack With Existing Clothes" => "Mevcut Kıyafetlerin Üstüne Ekle",
        "Catalog Page" => "Katalog Sayfası",
        "Cycle Color / Texture of Last Equipped Item" => "Son Giyilen Parçanın Rengini Değiştir",
        "CLICK / ENTER TO EQUIP" => "GİYMEK İÇİN TIKLA / ENTER",
        "SAVED OUTFIT & BODY PRESETS" => "KAYITLI KOMBİN & VÜCUT AYARLARI",
        "Save Current Outfit & Body Preset" => "Mevcut Kombin & Vücudu Kaydet",
        "FULL GTA VI OUTFITS (STORY & NPC)" => "TAM GTA VI KOMBİNLERİ",
        "Outfits Page" => "Kombin Sayfası",
        "Grooming Category" => "Bakım Kategorisi",
        "Salon Page" => "Salon Sayfası",
        "CLICK / ENTER TO APPLY STYLE" => "UYGULAMAK İÇİN TIKLA / ENTER",
        "GLOBAL PHYSIQUE & PRESETS" => "GENEL FİZİK & HAZIR ŞEKİLLER",
        "Sculpt Target" => "Şekillendirme Hedefi",
        "Lock Physique Across Outfits & Cutscenes" => "Kıyafet Değişiminde Fiziği Kilitle",
        "Official Body Shape Preset (16)" => "Resmi Vücut Şekli (16)",
        "Body Fat" => "Vücut Yağı",
        "Body Muscle" => "Kas Kütlesi",
        "Muscle Definition / Tone" => "Kas Belirginliği",
        "Character Height (cm)" => "Karakter Boyu (cm)",
        "Character Overall Scale" => "Genel Karakter Ölçeği",
        "Gym & Fitness Stats Profile" => "Spor & Fitness Profili",
        "Reset All Body Morphs & Height" => "Tüm Vücut & Boy Ayarlarını Sıfırla",
        "27-AXIS GRANULAR BODY SCULPTOR" => "27 EKSENLİ DETAYLI VÜCUT ŞEKİLLENDİRİCİ",
        "Body Region Filter" => "Vücut Bölgesi Filtresi",
        "Tattoo Body Zone" => "Dövme Vücut Bölgesi",
        "Tattoo Page" => "Dövme Sayfası",
        "Remove Tattoos in Selected Zone" => "Seçili Bölgedeki Dövmeleri Sil",
        "Remove All Tattoos" => "Tüm Dövmeleri Sil",
        "CLICK / ENTER TO APPLY TATTOO" => "DÖVME UYGULAMAK İÇİN TIKLA / ENTER",
        "Inspect Target" => "İnceleme Hedefi",
        "Scan Equipped Parts Now" => "Giyili Parçaları Şimdi Tara",
        "Cycle All Outfit Variations" => "Tüm Kıyafet Varyantlarını Değiştir",
        "WORN PARTS (ENTER=VARIANT • LEFT=REMOVE)" => "GİYİLİ PARÇALAR (ENTER=VARYANT • SOL=SİL)",
        // Wardrobe v1.6.2 Segregated Departments, Smart Fit & Live 3D Hover Preview
        "Active Rig & Fitting Room" => "Aktif İskelet & Deneme Kabini",
        "Rig / Gender Segregation" => "İskelet / Cinsiyet Ayrımı",
        "Strict Active Rig (Auto)" => "Katı Aktif Karakter (Oto)",
        "Female + Unisex (Lucia)" => "Kadın + Uniseks (Lucia)",
        "Male + Unisex (Jason)" => "Erkek + Uniseks (Jason)",
        "Unisex / Shared Only" => "Sadece Uniseks / Ortak",
        "All Rigs (May Clip)" => "Tüm İskeletler (Taşma Olabilir)",
        "Live 3D Hover Try-On Preview" => "Canlı 3D Üzerinde Deneme Önizlemesi",
        "Live 3D Salon Hover Preview" => "Canlı 3D Salon Önizlemesi",
        "Live 3D Ink Hover Preview" => "Canlı 3D Dövme Önizlemesi",
        "Smart Auto-Fit & Anti-Clip Engine" => "Akıllı Oto-Uyum & Taşma Önleme",
        "Layer Open Jackets Over Shirts" => "Ceketleri Tişört Üstüne Katmanla",
        "SEGREGATED CLOTHING DEPARTMENTS" => "AYRIŞTIRILMIŞ KIYAFET BÖLÜMLERİ",
        "1. Tops & Outerwear" => "1. Üst & Dış Giyim",
        "2. Bottoms & Underwear" => "2. Alt & İç Giyim",
        "3. Headwear, Eyewear & Masks" => "3. Şapka, Gözlük & Maskeler",
        "4. Footwear & Accessories" => "4. Ayakkabı & Aksesuarlar",
        "5. All Clothing Catalog (Unified)" => "5. Tüm Kıyafet Kataloğu",
        "OUTFITS, SALON, BODY & FIT STUDIO" => "KOMBİN, SALON, VÜCUT & UYUM STÜDYOSU",
        "6. Full Outfits & Saved Looks" => "6. Tam Kombinler & Kayıtlar",
        "7. Hair, Beard & Grooming" => "7. Saç, Sakal & Bakım",
        "8. Tattoo Studio (By Area & Zone)" => "8. Dövme Stüdyosu (Alan & Bölge)",
        "9. Body Modification & Sculptor" => "9. Vücut Şekillendirme",
        "10. Fit Adjustments & Worn Parts" => "10. Uyum Ayarları & Giyili Parçalar",
        "Rebind Clothing Fit & Morphs Now" => "Kıyafet Uyumunu & Vücudu Şimdi Yenile",
        "Category / Slot" => "Kategori / Bölüm",
        "Style Sub-Filter" => "Stil Alt Filtresi",
        "Outfit Collection" => "Kombin Koleksiyonu",
        "SEGREGATED FULL GTA VI OUTFITS" => "AYRIŞTIRILMIŞ TAM GTA VI KOMBİNLERİ",
        "Major Body Area" => "Ana Vücut Alanı",
        "Exact Tattoo Sub-Zone" => "Dövme Alt Bölgesi",
        "WEARABLE FIT & ADJUSTMENT CONTROLS" => "KIYAFET UYUM & DÜZENLEME KONTROLLERİ",
        "Inspect / Adjust Target" => "İnceleme / Uyum Hedefi",
        "Quick-Clear Slot Selector" => "Hızlı Temizleme Bölümü Seç",
        "Rescan Live Worn Parts" => "Giyili Parçaları Yeniden Tara",
        "WORN PARTS (ENTER/→=COLOR • ←=REMOVE)" => "GİYİLİ PARÇALAR (ENTER/→=RENK • ←=SİL)",
        "Remove Top / Shirt" => "Üstü / Gömleği Çıkar",
        "Remove Jacket / Hoodie" => "Ceketi / Kapüşonluyu Çıkar",
        "Remove Bottoms (Pants/Shorts/Skirt)" => "Alt Giyimi Çıkar (Pantolon/Şort/Etek)",
        "Remove Bra / Upper Underwear" => "Sütyeni / Üst İç Çamaşırını Çıkar",
        "Remove Hat / Headwear" => "Şapkayı / Bereyi Çıkar",
        "Remove Shades / Mask" => "Gözlüğü Çıkar",
        "Remove Footwear (Shoes & Boots)" => "Ayakkabıları / Botları Çıkar",
        "Remove Bags & Backpacks" => "Çantaları Çıkar",
        "Remove Facial Hair (Clean Shave)" => "Sakalı Temizle (Sinekkaydı)",
        "HOVER = LIVE 3D PREVIEW • ENTER = KEEP • ←/→ = COLOR" => "ÜSTÜNE GEL = 3D ÖNİZLE • ENTER = TUT • ←/→ = RENK",
        "HOVER = LIVE 3D SALON PREVIEW • ENTER = KEEP" => "ÜSTÜNE GEL = 3D SALON ÖNİZLEME • ENTER = TUT",
        "HOVER = LIVE 3D PREVIEW • ENTER = APPLY TATTOO" => "ÜSTÜNE GEL = 3D ÖNİZLE • ENTER = DÖVME UYGULA",
        "ENTER / CLICK = EQUIP • ←/→ = COLOR" => "ENTER / TIKLA = GİY • ←/→ = RENK",
        "ENTER / CLICK = APPLY • ←/→ = SHADE" => "ENTER / TIKLA = UYGULA • ←/→ = TON",
        "ENTER / CLICK = APPLY TATTOO" => "ENTER / TIKLA = DÖVME UYGULA",
        "Auto-Equip on Hover (3D Preview)" => "Üstüne Gelince Otomatik Dene (3D Önizleme)",
        "LIVE 3D PREVIEW ACTIVE ON PED" => "CANLI 3D ÖNİZLEME KARAKTERDE AKTİF",
        "LIVE 3D TRY-ON READY (HOVER)" => "CANLI 3D DENEME HAZIR (ÜSTÜNE GEL)",
        "LIVE 3D TRY-ON OFF (ENTER TO EQUIP)" => "CANLI 3D DENEME KAPALI (ENTER İLE GİY)",
        "HOVER = 3D TRY-ON  •  ENTER = KEEP  •  ←/→ = VARIANT" => "ÜSTÜNE GEL = 3D DENE  •  ENTER = TUT  •  ←/→ = RENK",
        "HOVER = 3D TRY-ON  •  ENTER = APPLY OUTFIT" => "ÜSTÜNE GEL = 3D DENE  •  ENTER = KOMBİNİ GİY",
        "HOVER = 3D TRY-ON  •  ENTER = APPLY INK" => "ÜSTÜNE GEL = 3D DENE  •  ENTER = DÖVME UYGULA",
        "ENTER / CLICK = EQUIP  •  ←/→ = VARIANT" => "ENTER / TIKLA = GİY  •  ←/→ = RENK",
        "ENTER / CLICK = EQUIP OUTFIT" => "ENTER / TIKLA = KOMBİNİ GİY",
        "ENTER / CLICK = APPLY INK" => "ENTER / TIKLA = DÖVME UYGULA",
        "ENTER/→ = NEXT VARIANT  •  ← = REMOVE SLOT" => "ENTER/→ = SONRAKİ RENK  •  ← = PARÇAYI ÇIKAR",
        "← = REMOVE TATTOO SLOT" => "← = DÖVMEYİ SİL",
        // v3.1.0 Weapon Loadouts, Silencers, Nitrous, Quick Shortcuts & Max Performance
        "Weapon Loadouts" => "Silah Setleri",
        "KITS" => "SETLER",
        "One press swaps what you carry for a full set of 6 weapons" => "Tek tuşla 6 silahlık tam seti kuşanır",
        "8 ready-made kits (one silenced) + 3 loadouts you build yourself." => "8 hazır set (biri susturuculu) + 3 özel set.",
        "READY-MADE KITS" => "HAZIR SETLER",
        "MY LOADOUTS" => "BENİM SETLERİM",
        "EDIT MY LOADOUT" => "SETİMİ DÜZENLE",
        "Editing" => "Düzenlenen",
        "Empty" => "Boş",
        "Empty This Loadout" => "Bu Seti Boşalt",
        "Sets all 6 places of the loadout you're editing to Empty" => "Düzenlenen setin 6 yuvasını da Boş yapar",
        "Equip My Loadout 1" => "Özel Set 1'i Kuşan",
        "Equip My Loadout 2" => "Özel Set 2'yi Kuşan",
        "Equip My Loadout 3" => "Özel Set 3'ü Kuşan",
        "Removes what you carry, then gives these 6 weapons + full ammo" => "Üzerindekileri siler ve bu 6 silahı tam mermiyle verir",
        "Removes what you carry, then gives this loadout + full ammo" => "Üzerindekileri siler ve bu seti tam mermiyle verir",
        "Left / Right picks which of your 3 loadouts the rows below change" => "Sol / Sağ ile aşağıdaki satırların düzenleyeceği seti seç",
        "Left / Right to pick a weapon (only ones that fit this place)" => "Sol / Sağ ile bu yuvaya uyan silahı seç",
        "Every change saves right away to MyLoadouts.ini." => "Her değişiklik anında MyLoadouts.ini dosyasına kaydedilir.",
        "You carry 2 long guns, 2 handguns, 1 melee and 1 throwable." => "2 uzun namlulu, 2 tabanca, 1 yakın dövüş ve 1 fırlatmalı taşırsın.",
        "SILENCERS" => "SUSTURUCULAR",
        "Silencers On" => "Susturucuları Tak",
        "Silencers Off" => "Susturucuları Çıkar",
        "Keep Silencers On" => "Susturucuları Açık Tut",
        "Fits each gun you carry with its own silencer (guns that take one)" => "Taşıdığın uyumlu her silaha kendi susturucusunu takar",
        "Takes the silencers off the guns you carry" => "Taşıdığın silahlardan susturucuları çıkarır",
        "On: re-fits silencers every 2 seconds" => "Açık: her 2 saniyede bir susturucuları yeniden takar",
        "For when a silencer drops off after switching or picking up guns." => "Silah değiştirince veya yerden alınca düşen susturucular için.",
        "Fill Nitrous" => "Nitroyu Doldur",
        "Infinite Nitrous" => "Sınırsız Nitro",
        "Gives the car you're in nitrous if it has none, then fills it" => "Aracında nitro yoksa takar, ardından tamamen doldurur",
        "On: tops up nitrous every second while you drive" => "Açık: sürerken her saniye nitroyu doldurur",
        "Any car you get into gets nitrous too." => "Bindiğin her araç nitro alır.",
        "Max Performance: Race Grip" => "Maks Performans: Yarış Tutuşu",
        "Max Performance: Random Neon" => "Maks Performans: Rastgele Neon",
        "On: Max Performance also sets 1.35x grip" => "Açık: Maks Performans ayrıca 1.35x yol tutuşu ayarlar",
        "Off: the car keeps its own grip. Takes effect on the next Max Performance press." => "Kapalı: araç kendi tutuşunu korur. Sonraki Maks Performans basışında geçerli olur.",
        "On: Max Performance also turns on neon in a random colour" => "Açık: Maks Performans ayrıca rastgele renkte neon açar",
        "Off: no neon change." => "Kapalı: neon değişmez.",
        "Best engine, brakes, transmission & turbo, nitrous, repair (+ grip & neon if on below)" => "En iyi motor, fren, şanzıman, turbo, nitro ve tamir (+ aşağıdakiler açıksa tutuş & neon)",
        "Quick Shortcuts" => "Hızlı Kısayollar",
        "One press runs one action, no menu needed" => "Menü açmadan tek tuşla işlem çalıştırır",
        "Change them in M0ModMenu\\trainer\\QuickShortcuts.ini (works within 2 s, even in game)." => "M0ModMenu\\trainer\\QuickShortcuts.ini içinden değiştir (oyunda 2 sn içinde aktif olur).",
        // Round 10: Infinite Focus & Iron Man (Swapped)
        "Play Custom Character Packs (Arthur Morgan + Furverts Fursuits + Iron Man + characters\\ packs!)" => "Özel Karakter Paketleri (Arthur Morgan + Furverts Kostümleri + Iron Man + characters\\ paketleri!)",
        "Special ability & focus bar stay locked at 100%" => "Özel yetenek ve odak çubuğu %100'de sabit kalır",
        "Refills focus cores & bar every 4 ticks with zero health, armor, or RPG stat side effects." => "Can, zırh veya RPG istatistiklerine dokunmadan her 4 tickte odak çekirdeklerini doldurur.",
        "Infinite Focus" => "Sınırsız Odak",
        "IRON MAN" => "IRON MAN",
        "Iron Man Mode (Flight + Repulsors)" => "Iron Man Modu (Uçuş + İtici Işın)",
        "Impact shield + F11 / LB+RB flight + MMB / R3 repulsor blast" => "Çarpışma kalkanı + F11 / LB+RB uçuş + Orta Tık / R3 itici ışın",
        "100% original pure-Rust M0 suit mode inspired by armored flight concepts." => "Zırhlı uçuş konseptlerinden esinlenen %100 özgün saf-Rust M0 zırh modu.",
        "Suit Up: Iron Man (Red & Gold)" => "Zırhı Giy: Iron Man (Kırmızı & Altın)",
        "Equips Mark Red & Gold suit (or Rescue Suit on Lucia) + enables Iron Man Mode" => "Mark Kırmızı & Altın zırhı (Lucia'da Rescue Zırhı) giyer ve Iron Man Modunu açar",
        "Suit Up: Iron Man (Stealth Tact)" => "Zırhı Giy: Iron Man (Gizli Taktik)",
        "Equips Stealth Tactical suit (or Rescue Suit on Lucia) + enables Iron Man Mode" => "Gizli Taktik zırhı (Lucia'da Rescue Zırhı) giyer ve Iron Man Modunu açar",
        "Verified GTA VI 1.0.2.1 wardrobe items with cutscene mask protection ON." => "Ara sahne maske koruması AÇIK olan doğrulanmış GTA VI 1.0.2.1 gardırop öğeleri.",
        "Iron Man Flight (F11 / LB+RB)" => "Iron Man Uçuşu (F11 / LB+RB)",
        "Hover in mid-air; WASD/Stick move, Space/X up, Ctrl/B down, Shift/RT/L3 boost" => "Havada asılı kal; WASD/Çubuk hareket, Space/X yukarı, Ctrl/B aşağı, Shift/RT/L3 hızlanma",
        "Plain F11 avoids larp/VISE/M0's reserved Ctrl+F11 & F8 keys." => "Yalın F11, larp/VISE/M0'ın ayrılmış Ctrl+F11 ve F8 tuşlarıyla çakışmaz.",
        "Fire Repulsor Blast" => "İtici Işın Ateşle",
        "Fires a camera-aimed repulsor blast with radial knockback" => "Kamera yönünde dairesel geri itmeli itici ışın ateşler",
        "While flying you can also tap Middle Mouse or R3 to fire." => "Uçarken ateşlemek için Orta Tık veya R3'e de basabilirsiniz.",
        "VIronMan.asi (VISE Plugin)" => "VIronMan.asi (VISE Eklentisi)",
        "DETECTED" => "ALGILANDI",
        "NOT FOUND" => "BULUNAMADI",
        "Optional closed-source plugin by ApolloVulpez (not bundled by M0)" => "ApolloVulpez tarafından yapılan isteğe bağlı eklenti (M0 içinde gelmez)",
        "Info only: github.com/ApolloVulpez/VIronMan — M0's built-in mode is 100% original Rust." => "Yalnız bilgi: github.com/ApolloVulpez/VIronMan — M0 dahili modu %100 özgün Rust'tır.",
        // Round 11: Leila-inspired Mod Compatibility Scanner
        "Installed Mods Health" => "Kurulu Mod Sağlığı",
        "Read-only conflict & dependency scan across mods/ and plugins/" => "mods/ ve plugins/ üzerinde salt okunur çakışma ve bağımlılık taraması",
        _ => return None,
    })
}

fn tr_dynamic_turkish(s: &str) -> Option<String> {
    if let Some(rest) = s.strip_prefix("M0 GTA VI Trainer [") {
        return Some(format!("M0 GTA VI Trainer [{rest}"));
    }
    if let Some(rest) = s.strip_prefix("Target: ") {
        let acct = rest.trim_end_matches('.');
        let tr_acct = tr_exact_turkish(acct).unwrap_or(acct);
        return Some(format!("Hedef: {tr_acct}."));
    }
    if let Some(rest) = s.strip_prefix("Status: ") {
        let st = rest.replace("Empty", "Boş").replace("Saved", "Kayıtlı");
        return Some(format!("Durum: {st}"));
    }
    if let Some(rest) = s.strip_prefix("Current slot status: ") {
        let st = rest.replace("Empty", "Boş").replace("Saved", "Kayıtlı");
        return Some(format!("Mevcut slot durumu: {st}"));
    }
    if let Some(rest) = s.strip_prefix("Asset ID: ") {
        return Some(format!(
            "Varlık ID: {}",
            rest.replace("Spawns in-world.", "Dünyada oluşturulur.")
        ));
    }
    if let Some(rest) = s.strip_prefix("Category: ") {
        return Some(format!("Kategori: {rest}"));
    }
    if let Some(rest) = s.strip_prefix("Armory Weapon  •  Hash: ") {
        return Some(format!("Cephanelik Silahı  •  Hash: {rest}"));
    }
    if let Some(rest) = s.strip_prefix("Active: ") {
        return Some(format!(
            "Aktif: {}",
            rest.replace("AUTO-TUNED", "OTO-AYARLI")
                .replace("CUSTOM", "ÖZEL")
                .replace("STOCK A/B", "VARSAYILAN A/B")
                .replace("Detected:", "Algılanan:")
        ));
    }
    if let Some(rest) = s.strip_prefix("F10 Sync: ") {
        let name = rest.trim_end_matches('.');
        let tr_name = tr_exact_turkish(name).unwrap_or(name);
        return Some(format!("F10 Eşitleme: {tr_name}."));
    }
    if let Some(who) = s.strip_suffix("'s Outfit") {
        return Some(format!("{who} Kıyafeti"));
    }
    if s.starts_with("M0 Mod Menu v") || s.starts_with("M0 v") {
        return Some(
            s.replace("Auto-Tuned:", "Oto-Ayarlı:")
                .replace("] Menu", "] Menü")
                .replace("] Waypoint", "] İşaret"),
        );
    }
    if let Some(rest) = s.strip_prefix("Vendor: ") {
        return Some(format!(
            "Üretici: {}",
            rest.replace("Max Native FG:", "Maks Yerel FG:")
                .replace("Console Rec:", "Konsol Önerisi:")
        ));
    }
    if let Some(rest) = s.strip_prefix("ANIMAL CATALOG (") {
        return Some(format!("HAYVAN KATALOĞU ({rest}"));
    }
    if let Some(rest) = s.strip_prefix("PED SPAWNER (") {
        return Some(format!("PED OLUŞTURUCU ({rest}"));
    }
    if s.ends_with(" tuned") {
        return Some(
            s.replace("Normal |", "Normal |")
                .replace("High |", "Yüksek |")
                .replace("Above Normal |", "Normal Üstü |")
                .replace(" tuned", " ayarlı"),
        );
    }
    if s.starts_with("Audio ") && s.contains(" | Render ") {
        return Some(
            s.replace("Audio ", "Ses ")
                .replace(" | Shaders ", " | Shader ")
                .replace("1ms: ON", "1ms: AÇIK")
                .replace("1ms: OFF", "1ms: KAPALI"),
        );
    }
    if let Some(rest) = s.strip_prefix("Showing ") {
        if rest.contains("live vehicles") {
            return Some(format!(
                "Gösterilen: {}",
                rest.replace(" of ", " / ")
                    .replace("live vehicles", "canlı araç")
                    .replace("showroom photos ready", "vitrin fotoğrafı hazır")
            ));
        }
        if rest.contains("live weapons") {
            return Some(format!(
                "Gösterilen: {}",
                rest.replace(" of ", " / ")
                    .replace("live weapons", "canlı silah")
                    .replace("armory photos ready", "cephanelik fotoğrafı hazır")
            ));
        }
        if rest.contains("live ped models") {
            return Some(format!(
                "Gösterilen: {}",
                rest.replace(" of ", " / ")
                    .replace("live ped models", "canlı ped modeli")
            ));
        }
        if rest.contains("GTA VI animals") {
            return Some(format!(
                "Gösterilen: {}",
                rest.replace(" of ", " / ")
                    .replace("GTA VI animals from names.json & live pool", "GTA VI hayvanı (names.json & canlı havuz)")
            ));
        }
    }
    if let Some(rest) = s.strip_suffix(" ON") {
        return Some(format!("{rest} AÇIK"));
    }
    if let Some(rest) = s.strip_suffix(" ACTIVE") {
        return Some(format!("{rest} AKTİF"));
    }
    if let Some(rest) = s.strip_suffix("% Split") {
        return Some(format!("%{rest} Bölünmüş"));
    }
    if let Some(rest) = s.strip_suffix("% Boost") {
        return Some(format!("%{rest} Boost"));
    }
    if let Some(rest) = s.strip_suffix(" Workers") {
        return Some(format!("{rest} İşçi"));
    }
    if let Some(rest) = s.strip_prefix("LIVE • ") {
        return Some(format!("CANLI • {rest}"));
    }
    if let Some(rest) = s.strip_prefix("READY • ") {
        return Some(format!("HAZIR • {rest}"));
    }
    if let Some(rest) = s.strip_prefix("HOOK: ATTACHED (") {
        return Some(format!("HOOK: BAĞLI ({rest}"));
    }
    if let Some(rest) = s.strip_prefix("HOOK: STANDBY (") {
        return Some(format!("HOOK: BEKLEMEDE ({rest}"));
    }
    if let Some(rest) = s.strip_prefix("Auto-tunes for ") {
        return Some(format!(
            "Şunun için otomatik ayarlar: {}",
            rest.replace("while keeping your UI & controls.", "(arayüz ve kontrollerin korunur).")
        ));
    }
    if let Some(rest) = s.strip_prefix("Tuned for ") {
        return Some(format!(
            "Şunun için ayarlandı: {}",
            rest.replace("DS workers.", "DS işçisi.")
        ));
    }
    if let Some(rest) = s.strip_prefix("Auto: stream=") {
        return Some(format!("Otomatik: akış={rest}"));
    }
    if s.contains("total verified spots loaded from names.json") {
        return Some(s.replace(
            "total verified spots loaded from names.json.",
            "doğrulanmış mekan names.json'dan yüklendi.",
        ));
    }
    if s.contains("— Protagonist Swap built-in.") {
        return Some(s.replace(
            "— Protagonist Swap built-in.",
            "— Ana Karakter Değişimi dahili.",
        ));
    }
    if let Some(rest) = s.strip_prefix("Lucia Outfit") {
        return Some(format!("Lucia Kıyafet{rest}"));
    }
    if let Some(rest) = s.strip_prefix("Jason Outfit") {
        return Some(format!("Jason Kıyafet{rest}"));
    }
    if let Some(rest) = s.strip_prefix("Saved ") {
        return Some(format!("Kaydedildi: {rest}"));
    }
    if let Some(rest) = s.strip_prefix("Loaded ") {
        return Some(format!("Yüklendi: {rest}"));
    }
    if let Some(rest) = s.strip_prefix("Applied ") {
        return Some(format!("Uygulandı: {rest}"));
    }
    if let Some(rest) = s.strip_prefix("Spawned ") {
        return Some(format!("Oluşturuldu: {rest}"));
    }
    if let Some(rest) = s.strip_prefix("Teleported to ") {
        return Some(format!("Işınlanıldı: {rest}"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_returns_borrowed_unchanged() {
        let orig = "Auto-Tune & Presets";
        let res = tr(Language::English, orig);
        assert!(matches!(res, Cow::Borrowed(_)));
        assert_eq!(res.as_ref(), orig);
    }

    #[test]
    fn turkish_translates_core_menus_and_dynamic_strings() {
        assert_eq!(submenu_title(SubmenuId::Main, Language::Turkish), "M0 MOD MENÜ");
        assert_eq!(submenu_title(SubmenuId::TrainerVehicles, Language::Turkish), "ARAÇ OLUŞTURUCU");
        assert_eq!(toggle_label(true, Language::Turkish), "AÇIK");
        assert_eq!(toggle_label(false, Language::Turkish), "KAPALI");
        assert_eq!(tr(Language::Turkish, "God Mode (Invincible)"), "Ölümsüzlük (God Mode)");
        assert_eq!(
            tr(Language::Turkish, "Asset ID: 0x1234  •  Spawns in-world."),
            "Varlık ID: 0x1234  •  Dünyada oluşturulur."
        );
        assert_eq!(uppercase(Language::Turkish, "Hızlı İşlemler"), "HIZLI İŞLEMLER");
        assert_eq!(tr(Language::Turkish, "NVIDIA Reflex Mode"), "NVIDIA Reflex Modu");
        assert_eq!(tr(Language::Turkish, "Reflex 1 (Low Latency)"), "Reflex 1 (Düşük Gecikme)");
        assert_eq!(submenu_title(SubmenuId::TrainerWeaponLoadouts, Language::Turkish), "SİLAH SETLERİ");
        assert_eq!(tr(Language::Turkish, "Fill Nitrous"), "Nitroyu Doldur");
        assert_eq!(tr(Language::Turkish, "Silencers On"), "Susturucuları Tak");
        assert_eq!(tr(Language::Turkish, "Quick Shortcuts"), "Hızlı Kısayollar");
    }

    #[test]
    fn chinese_translates_all_menus_toggles_badges_and_dynamic_strings() {
        assert_eq!(submenu_title(SubmenuId::Main, Language::Chinese), "M0 模组菜单");
        assert_eq!(submenu_title(SubmenuId::TrainerHome, Language::Chinese), "M0 修改器");
        assert_eq!(submenu_title(SubmenuId::TrainerVehicles, Language::Chinese), "刷车生成器");
        assert_eq!(submenu_title(SubmenuId::TrainerProfile, Language::Chinese), "犯罪档案与关系");
        assert_eq!(toggle_label(true, Language::Chinese), "开启");
        assert_eq!(toggle_label(false, Language::Chinese), "关闭");
        assert_eq!(back_label(Language::Chinese), "‹ 返回");
        assert_eq!(tab_boost_label(Language::Chinese), "加速");
        assert_eq!(tab_trainer_label(3, Language::Chinese), "修改器·3");
        assert_eq!(
            apply_mode_badge(ApplyMode::LiveInstant, Language::Chinese),
            "实时生效"
        );
        assert_eq!(
            tr(Language::Chinese, "God Mode (Invincible)"),
            "无敌模式 (完全免伤)"
        );
        assert_eq!(
            tr(Language::Chinese, "Spawn With Alarm Disabled"),
            "刷车时禁用防盗警报"
        );
        assert_eq!(
            tr(Language::Chinese, "Reveal Full Map (No Fog)"),
            "解锁全图去迷雾"
        );
        assert_eq!(
            tr(Language::Chinese, "Criminal Profile & Relationship"),
            "犯罪档案与关系羁绊"
        );
        assert_eq!(
            tr(Language::Chinese, "Asset ID: 0x1234  •  Spawns in-world."),
            "资产 ID：0x1234  •  将在游戏世界内生成。"
        );
        assert_eq!(
            tr(Language::Chinese, "Load Preset Slot #1"),
            "读取预设槽位 #1"
        );
        assert_eq!(
            tr(Language::Chinese, "4 ACTIVE"),
            "4 项生效"
        );
        assert!(
            footer_hint(Language::Chinese, true, "Insert", "F4", "F6", true).contains("修改器")
        );
        assert_eq!(tr(Language::Chinese, "NVIDIA Reflex Mode"), "NVIDIA Reflex 模式");
        assert_eq!(tr(Language::Chinese, "REFLEX 2 < 70 FPS"), "Reflex 2 低于 70 FPS");
        assert_eq!(submenu_title(SubmenuId::TrainerWeaponLoadouts, Language::Chinese), "武器套装");
        assert_eq!(tr(Language::Chinese, "Fill Nitrous"), "加满氮气加速");
        assert_eq!(tr(Language::Chinese, "Silencers On"), "安装消音器");
        assert_eq!(tr(Language::Chinese, "Quick Shortcuts"), "快捷热键");
    }
}
