//! Live UI localization (English, Turkish, Simplified Chinese) for `M0-Mod-Menu-Larp.exe`.
//!
//! Switching language in Setup → Settings (or via `--lang tr|zh|en` / `M0Config.ini`)
//! immediately updates every tab, button, card, preset, download dock, activity drawer,
//! and confirmation modal inside the desktop launcher — in sync with the in-game menus.

use m0_mod_menu::config::Language;

use crate::ops::PresetChoice;

/// Translates a static Setup EXE UI label into `lang`.
pub fn tr(lang: Language, en: &'static str) -> &'static str {
    match lang {
        Language::English => en,
        Language::Turkish => tr_turkish(en),
        Language::Chinese => tr_chinese(en),
    }
}

/// Translates any M0 Universal Launcher v3.1 UI label into `lang` (English / Turkish / Simplified Chinese),
/// falling back to the shared `tr(lang, key)` table when already localized there.
pub fn uni_t(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::English => key,
        Language::Turkish => {
            if let Some(hit) = uni_tr_turkish(key) {
                hit
            } else {
                tr_turkish(key)
            }
        }
        Language::Chinese => {
            if let Some(hit) = uni_tr_chinese(key) {
                hit
            } else {
                tr_chinese(key)
            }
        }
    }
}

fn uni_tr_turkish(key: &str) -> Option<&'static str> {
    Some(match key {
        // Left rail & topbar (short, crisp labels tuned for the 68px icon rail)
        "Home" => "Ana",
        "Graphics" => "Grafik",
        "Tuning" => "İnce",
        "Saves" => "Kayıt",
        "Binds" => "Tuşlar",
        "Settings" => "Ayarlar",
        "Unified Mod Platform" => "Birleşik Mod Platformu",
        "All-in-One Mod Platform" => "Hepsi Bir Arada Mod Platformu",
        "Find a setting, env, or DLL..." => "Ayar, env veya DLL ara...",
        "Check OTA" => "OTA Kontrol",
        "Checking..." => "Kontrol...",
        "Update!" => "Güncelle!",
        "Updating..." => "Güncelleniyor...",
        "Offline" => "Çevrimdışı",
        "Profile 1" => "Profil 1",
        "Clear" => "Temizle",
        "Close" => "Kapat",
        "Cancel" => "İptal",
        "Copy Log" => "Günlüğü Kopyala",
        "Copied!" => "Kopyalandı!",
        "Dismiss" => "Kapat",
        // Admin banner
        "🛡 Admin Rights Required:" => "🛡 Yönetici Hakları Gerekli:",
        "🛡 Restart as Admin (UAC)" => "🛡 Yönetici Olarak Yeniden Başlat (UAC)",
        "🛡 Restart as Administrator (UAC)" => "🛡 Yönetici Olarak Yeniden Başlat (UAC)",
        "✓ Running as Administrator" => "✓ Yönetici Olarak Çalışıyor",
        "Standard User — UAC needed for driver profile / Program Files fixes" => {
            "Standart Kullanıcı — Sürücü profili / Program Files düzeltmeleri için UAC gerekir"
        }
        // Home hero & telemetry
        "⚡ Fix & Install All Runtimes" => "⚡ Tümünü Düzelt ve Kur",
        "◈ Fine-Tune Graphics" => "◈ Grafik İnce Ayarı",
        "Fine-Tune Graphics" => "Grafik İnce Ayarı",
        "GPU PIPELINE" => "GPU BORU HATTI",
        "CPU & MEMORY" => "CPU VE BELLEK",
        "DISPLAY" => "EKRAN",
        "DISPLAY & FPS" => "EKRAN VE FPS",
        "BUILD STATUS" => "SÜRÜM DURUMU",
        "SYSTEM READY" => "SİSTEM HAZIR",
        "Est. VRAM" => "Tahmini VRAM",
        "Core Mode" => "Çekirdek Modu",
        "FPS Cap" => "FPS Sınırı",
        "Uncapped" => "Sınırsız",
        "Builds" => "Sürüm",
        "Port(s) Auto-Detected" => "Port Algılandı",
        "Active Build Control" => "Aktif Sürüm Kontrolü",
        "1-CLICK INSTALL" => "1-TIK KUR",
        "● M0 INSTALLED" => "● M0 KURULU",
        "○ READY TO INSTALL" => "○ KURULUMA HAZIR",
        "○ FOLDER NOT SET" => "○ KLASÖR SEÇİLMEDİ",
        "INSTALLED" => "KURULU",
        "INSTALL" => "KUR",
        "READY" => "HAZIR",
        "VERIFIED" => "DOĞRULANDI",
        "Browse Folder" => "Klasör Seç",
        "Safe Launch" => "Güvenli Başlat",
        "Safe Launch Recovery" => "Güvenli Başlatma Kurtarma",
        "Safe Launch Recovery (No FG/RT)" => "Güvenli Başlatma (FG/RT Kapalı)",
        "SAFE RUN" => "GÜVENLİ",
        "RUN FIX" => "DÜZELT",
        "REPAIR INI" => "INI ONAR",
        "OPEN DIR" => "KLASÖRÜ AÇ",
        "PATCH" => "YAMA",
        "PATCHED" => "YAMALANDI",
        "SHIELD ON" => "KALKAN AÇIK",
        "DLSS FG ON" => "DLSS FG AÇIK",
        "CLASH (DISABLE)" => "ÇAKIŞMA (KAPAT)",
        "OFF (M0 F4 SAFE)" => "KAPALI (M0 F4 GÜVENLİ)",
        // Home Presets & Tools
        "Top 5 Performance Presets" => "En İyi 5 Performans Ön Ayarı",
        "Instant one-click graphics presets tuned for your active build & GPU" => {
            "Aktif sürümünüz ve GPU'nuz için tek tıkla grafik ön ayarları"
        }
        "Open Graphics Manager →" => "Grafik Yöneticisini Aç →",
        "↺ Undo Preset" => "↺ Geri Al",
        "↺ Reset to Stock (0 M0 Gfx)" => "↺ Stoka Sıfırla (0 M0 Gfx)",
        "✓ Stock (0 M0 Gfx)" => "✓ Stok (0 M0 Gfx)",
        "✓ Stock Active (0 M0 Gfx)" => "✓ Stok Aktif (0 M0 Gfx)",
        "Stock (0 M0 Gfx)" => "Stok (0 M0 Gfx)",
        "Zero M0 preset/INI/env overrides; F4 stays on" => {
            "0 M0 ön ayar/INI/env; F4 aktif kalır"
        }
        // Round 11: Multi-Port Picker, Upstream Updater & Runtimes/Features Hub
        "↻ Ports" => "↻ Portlar",
        "Check All Repos" => "Tüm Repoları Kontrol Et",
        "↻ Check All Repos" => "↻ Tümünü Kontrol Et",
        "Select GTA VI Port / Build (9)" => "GTA VI Port / Sürüm Seç (9)",
        "↻ Check" => "↻ Kontrol",
        "⬇ Update" => "⬇ Güncelle",
        "⬇ Download" => "⬇ İndir",
        "Download" => "İndir",
        "Downloadable" => "İndirilebilir",
        "Not installed yet — click Download or Browse Folder." => {
            "Henüz kurulu değil — İndir veya Klasör Seç'e tıklayın."
        }
        "Repo ↗" => "Repo ↗",
        "Runtimes & Features Hub" => "Çalışma Zamanları ve Özellikler",
        "Port Tools" => "Port Araçları",
        "Required Runtimes" => "Gerekli Runtimelar",
        "Upscalers & Add-Ons" => "Yükselticiler ve Ekler",
        "No features in this category." => "Bu kategoride özellik yok.",
        "Active build uses upstream tracking — click Check to query latest release." => {
            "Aktif sürüm resmi repo takibinde — son sürüm için Kontrol'e tıklayın."
        }
        "UPDATES!" => "GÜNCELLE!",
        "FOUND" => "BULUNDU",
        "M0 OK" => "M0 TAMAM",
        "MISSING" => "EKSİK",
        "UPD!" => "GÜN!",
        "Max FPS" => "Maks FPS",
        "Performance" => "Performans",
        "Balanced" => "Dengeli",
        "Top-Notch" => "Üst Düzey",
        "Custom" => "Özel",
        "Series S • Low Latency" => "Series S • Düşük Gecikme",
        "High FPS • Crisp Scale" => "Yüksek FPS • Net Ölçek",
        "Auto-Tune • Smart Mix" => "Oto-Ayar • Akıllı Karışım",
        "Ultra RT • Full Visuals" => "Ultra RT • Tam Görsellik",
        "Manual Fine-Tuning" => "Manuel İnce Ayar",
        "Port Runtimes & Tools" => "Port Çalışma Zamanları ve Araçlar",
        "Auto-Repair Larp INI & Launch Script" => "Larp INI ve Başlatma Betiğini Onar",
        "Bogdy NVIDIA Shader Heap Fix (nvprofile)" => "Bogdy NVIDIA Shader Heap Düzeltmesi",
        "Bogdy Streamline 6-DLL Crash Shield" => "Bogdy Streamline 6-DLL Çökme Kalkanı",
        "Patch Bogdy ENV_AMD.ps1" => "Bogdy ENV_AMD.ps1 Yama",
        "Open bogdy-cache Folder" => "bogdy-cache Klasörünü Aç",
        "LMB NVIDIA Shader Heap Fix (nvprofile)" => "LMB NVIDIA Shader Heap Düzeltmesi",
        "Toggle Beer RR Raw" => "Beer RR Raw Aç/Kapat",
        "Cycle LMB FG Multiplier" => "LMB FG Çarpanını Değiştir",
        "Open LMB Cache" => "LMB Önbelleğini Aç",
        "VISE 0.9.8 Trainer (F4/Insert Guard)" => "VISE 0.9.8 Trainer (F4/Insert Koruması)",
        // Trainer-Only card
        "Live Trainer-Only Process Scanner & Injector (F4)" => {
            "Canlı Trainer-Only Süreç Tarayıcı ve Enjektör (F4)"
        }
        "↻ Scan" => "↻ Tara",
        "Inject" => "Enjekte Et",
        "INJECTED" => "ENJEKTE EDİLDİ",
        "Export DLL" => "DLL Dışa Aktar",
        "+ Custom DLL" => "+ Özel DLL",
        "No running GTA VI port detected yet." => "Henüz çalışan bir GTA VI portu algılanmadı.",
        "● Auto-Inject on Game Launch: ON" => "● Oyun Başlatılırken Oto-Enjeksiyon: AÇIK",
        "○ Auto-Inject on Game Launch: OFF" => "○ Oyun Başlatılırken Oto-Enjeksiyon: KAPALI",
        // Graphics & Tuning sub-tabs
        "All Graphics" => "Tüm Grafikler",
        "Image Quality" => "Görüntü Kalitesi",
        "Ray Tracing" => "Işın İzleme (RT)",
        "Frame Gen" => "Kare Üretimi",
        "Display & Picture" => "Ekran ve Görüntü",
        "All Fine-Tuning" => "Tüm İnce Ayarlar",
        "Engine & Booster" => "Motor ve Hızlandırıcı",
        "CPU / Mem / HDR" => "CPU / Bellek / HDR",
        "DLL Proxy & Safety" => "DLL Proxy ve Güvenlik",
        "External Fine-Tuning & Boosters" => "Harici İnce Ayar ve Hızlandırıcılar",
        "Show changed" => "Değişenleri göster",
        "Reset Filters" => "Filtreleri Sıfırla",
        "Reset section to Balanced defaults" => "Bölümü Dengeli varsayılanlara sıfırla",
        "No settings match your current filter." => "Geçerli filtrenizle eşleşen ayar yok.",
        "Smart Hardware Advisor" => "Akıllı Donanım Danışmanı",
        // Keybinds tab
        "Unified Keybinds & Trainer Shortcuts" => "Birleşik Tuş Atamaları ve Trainer Kısayolları",
        "Open M0 Booster & Visual Studio" => "M0 Hızlandırıcı ve Görsel Stüdyoyu Aç",
        "Open GTA VI Trainer (Wardrobe, Protagonist Swap, Showroom)" => {
            "GTA VI Trainer'ı Aç (Gardırop, Karakter Değişimi, Galeri)"
        }
        "Instant Waypoint Teleport" => "Anında İşaret Noktasına Işınlanma",
        "Controller — Open M0 Booster" => "Kontrolcü — M0 Hızlandırıcıyı Aç",
        "Controller — Open GTA VI Trainer" => "Kontrolcü — GTA VI Trainer'ı Aç",
        "Controller — Waypoint Teleport" => "Kontrolcü — İşaret Noktasına Işınlan",
        "Press key..." => "Tuşa basın...",
        "Save Keybinds" => "Tuşları Kaydet",
        "Apply & Save Config" => "Yapılandırmayı Uygula ve Kaydet",
        // Settings tab
        "Launcher Settings, Elevation & Uninstall" => "Başlatıcı Ayarları, Yetki ve Kaldırma",
        "Launcher Preferences & Language" => "Başlatıcı Tercihleri ve Dil",
        "Interface Language" => "Arayüz Dili",
        "Auto-Check GitHub Updates on Startup" => "Başlangıçta GitHub Güncellemelerini Kontrol Et",
        "Auto-Install Verified DLL Updates" => "Doğrulanmış DLL Güncellemelerini Otomatik Kur",
        "Close Launcher Automatically on Play" => "Oyun Başlayınca Başlatıcıyı Otomatik Kapat",
        "Check GitHub OTA" => "GitHub OTA Kontrol Et",
        "✓ Check GitHub OTA" => "✓ GitHub OTA Kontrol Et",
        "Install OTA Update" => "OTA Güncellemesini Kur",
        "Retry GitHub OTA" => "GitHub OTA Yeniden Dene",
        "Checking OTA..." => "OTA Kontrol Ediliyor...",
        "Administrator & Elevation Status" => "Yönetici ve Yetki Durumu",
        "Uninstall & Danger Zone" => "Kaldırma ve Tehlikeli Bölge",
        "Purge M0Config.ini & saved presets on uninstall" => {
            "Kaldırırken M0Config.ini ve kayıtlı ön ayarları sil"
        }
        "Uninstall" => "Kaldır",
        "Nothing to Uninstall" => "Kaldırılacak Bir Şey Yok",
        "Uninstall Complete Launcher EXE" => "Başlatıcı EXE'sini Tamamen Kaldır",
        "Uninstall Complete Launcher EXE?" => "Başlatıcı EXE Tamamen Kaldırılsın mı?",
        "Uninstall Launcher" => "Başlatıcıyı Kaldır",
        "Active Build: Trainer Only (No Installed DLL)" => {
            "Aktif Sürüm: Yalnızca Trainer (Kurulu DLL Yok)"
        }
        // Inspector & Launch Dock
        "LIVE INSPECTOR" => "CANLI DENETÇİ",
        "VRAM Budget" => "VRAM Bütçesi",
        "Est. Frame Rate" => "Tahmini FPS",
        "Input Latency" => "Giriş Gecikmesi",
        "Perf Impact" => "Performans Etkisi",
        "VRAM Effect" => "VRAM Etkisi",
        "Reset Setting to Auto" => "Ayarı Otomatiğe Sıfırla",
        "Ready to play" => "Oynamaya hazır",
        "Auto-installs M0 on Play" => "Oynarken M0 otomatik kurulur",
        "Downloads port on Play" => "Oynarken port indirilir",
        "▶  PLAY" => "▶  OYNA",
        "DIRECT LAUNCH MODE" => "DOĞRUDAN BAŞLATMA MODU",
        "Series S • Max FPS" => "Series S • Maks FPS",
        "Series X • Full Pipeline" => "Series X • Tam Boru Hattı",
        "Trainer-Only Inject (F4)" => "Yalnızca Trainer Enjekte (F4)",
        "VODKA Launcher / Direct" => "VODKA Başlatıcı / Doğrudan",
        ">_ M0 UNIVERSAL ACTIVITY LOG" => ">_ M0 EVRENSEL ETKİNLİK GÜNLÜĞÜ",
        "Command Center" => "Komuta Merkezi",
        "Switch builds in the top bar — install, repair, pick a preset, or launch directly with one click." => {
            "Üst çubuktan sürüm seçin — tek tıkla kurun, onarın, ön ayar seçin veya doğrudan başlatın."
        }
        "Configure language, OTA updates, Administrator elevation, and per-build or complete launcher removal." => {
            "Dili, OTA güncellemelerini, Yönetici yetkisini ve sürüm/başlatıcı kaldırma ayarlarını yapılandırın."
        }
        "Queries the latest verified M0 Universal release tag in the background on launch." => {
            "Açılışta arka planda en son doğrulanmış M0 Universal sürümünü kontrol eder."
        }
        "Automatically stages SHA-256 verified DLSS 5 / FSR 4 runtime updates when available." => {
            "Mevcut olduğunda SHA-256 doğrulamalı DLSS 5 / FSR 4 güncellemelerini otomatik hazırlar."
        }
        "Minimizes memory overhead by closing M0 Universal Launcher after launching GTA VI." => {
            "GTA VI başlatıldıktan sonra bellek kullanımını azaltmak için başlatıcıyı kapatır."
        }
        "When enabled, also deletes M0 INI preferences & custom preset profiles during build uninstall." => {
            "Etkinleştirildiğinde sürüm kaldırılırken M0 INI tercihlerini ve özel ön ayarları da siler."
        }
        "Trainer Only injects live into running processes — select Larp, Vodka, Bogdy, or LMB in the top bar to uninstall a build." => {
            "Yalnızca Trainer çalışan süreçlere canlı enjekte olur — kaldırmak için üstten Larp, Vodka, Bogdy veya LMB seçin."
        }
        "Removes M0 proxy/mod DLL from this build and restores any preserved dxgi_chain.dll cleanly." => {
            "M0 proxy/mod DLL dosyasını kaldırır ve korunan dxgi_chain.dll dosyasını geri yükler."
        }
        "Uninstalls all detected builds, cleans %LOCALAPPDATA%\\M0ModMenu\\, and deletes M0-Universal-Launcher.exe." => {
            "Algılanan tüm sürümleri kaldırır, %LOCALAPPDATA%\\M0ModMenu\\ klasörünü temizler ve EXE'yi siler."
        }
        "This will cleanly remove M0-Universal-Launcher.exe and its local launcher settings." => {
            "M0-Universal-Launcher.exe ve yerel başlatıcı ayarları temiz bir şekilde kaldırılacaktır."
        }
        "Your GTA VI game installations and save files will NOT be modified or deleted." => {
            "GTA VI oyun kurulumlarınız ve kayıt dosyalarınız DEĞİŞTİRİLMEYECEK veya silinmeyecektir."
        }
        // Universal Save Manager
        "Universal Save Manager" => "Evrensel Kayıt Yöneticisi",
        "Single Universal Save Vault across all 9 builds with lossless Larp ↔ CNF v2 conversion & rollback backups." => {
            "Tüm 9 sürüm arasında kayıpsız Larp ↔ CNF v2 dönüşümü ve geri alma yedekleriyle tek Evrensel Kayıt Kasası."
        }
        "⇄ Sync Permitted Builds" => "⇄ İzinli Sürümleri Eşitle",
        "📂 Open Vault" => "📂 Kasayı Aç",
        "User Choice & Permissions" => "Kullanıcı Tercihi ve İzinler",
        "Universal Save Sync (Master Permission)" => "Evrensel Kayıt Eşitleme (Ana İzin)",
        "Master opt-in switch required before multi-build sync or Auto-Sync Before Play can write any saves." => {
            "Çoklu sürüm eşitleme veya Oyundan Önce Oto-Eşitleme için gerekli ana onay anahtarı."
        }
        "Auto-Sync Before Play" => "Oyundan Önce Oto-Eşitle",
        "When Master Permission is ON, syncs the active Read+Write build with the Universal Vault right before launch." => {
            "Ana izin AÇIKKEN, oyunu başlatmadan hemen önce aktif Okuma+Yazma sürümünü kasayla eşitler."
        }
        "Auto-Backup Before Overwrite" => "Üzerine Yazmadan Önce Yedekle",
        "Snapshots existing saves before any write (keeps newest 10 rollback backups per build)." => {
            "Herhangi bir yazma öncesinde mevcut kayıtları yedekler (sürüm başına en yeni 10 yedek tutulur)."
        }
        "Include Profile Settings" => "Profil Ayarlarını Dahil Et",
        "Includes SettingsProfileSettings when pulling into or pushing from the Universal Vault." => {
            "Kasaya çekerken veya gönderirken SettingsProfileSettings dosyasını dahil eder."
        }
        "Master Source:" => "Ana Kaynak:",
        "Auto (Newest Wins)" => "Oto (En Yeni Kazanır)",
        "Per-Build Save Permissions & Transfer (9 Builds)" => "Sürüm Bazlı Kayıt İzinleri ve Aktarım (9 Sürüm)",
        "✓ Read + Write" => "✓ Oku + Yaz",
        "↓ Pull Only" => "↓ Sadece Çek",
        "✕ Isolated" => "✕ Yalıtılmış",
        "↓ Pull" => "↓ Çek",
        "↑ Push" => "↑ Gönder",
        "↺ Undo" => "↺ Geri Al",
        "Universal Vault Slots" => "Evrensel Kasa Yuvaları",
        "Vault is empty — click ↓ Pull on any build with saves to populate it." => {
            "Kasa boş — doldurmak için kaydı olan herhangi bir sürümde ↓ Çek'e tıklayın."
        }
        _ => return None,
    })
}

fn uni_tr_chinese(key: &str) -> Option<&'static str> {
    Some(match key {
        // Left rail & topbar
        "Home" => "主页",
        "Graphics" => "画质",
        "Tuning" => "调优",
        "Saves" => "存档",
        "Binds" => "按键",
        "Settings" => "设置",
        "Unified Mod Platform" => "一体化模组平台",
        "All-in-One Mod Platform" => "一体化模组平台",
        "Find a setting, env, or DLL..." => "搜索设置、环境变量或 DLL...",
        "Check OTA" => "检查更新",
        "Checking..." => "检查中...",
        "Update!" => "有更新!",
        "Updating..." => "更新中...",
        "Offline" => "离线模式",
        "Profile 1" => "配置 1",
        "Clear" => "清除",
        "Close" => "关闭",
        "Cancel" => "取消",
        "Copy Log" => "复制日志",
        "Copied!" => "已复制!",
        "Dismiss" => "忽略",
        // Admin banner
        "🛡 Admin Rights Required:" => "🛡 需要管理员权限:",
        "🛡 Restart as Admin (UAC)" => "🛡 以管理员重启 (UAC)",
        "🛡 Restart as Administrator (UAC)" => "🛡 以管理员身份重启 (UAC)",
        "✓ Running as Administrator" => "✓ 已以管理员身份运行",
        "Standard User — UAC needed for driver profile / Program Files fixes" => {
            "标准用户 — 驱动配置 / Program Files 修复需要 UAC 权限"
        }
        // Home hero & telemetry
        "⚡ Fix & Install All Runtimes" => "⚡ 一键修复并安装全部运行库",
        "◈ Fine-Tune Graphics" => "◈ 精细画质调优",
        "Fine-Tune Graphics" => "精细画质调优",
        "GPU PIPELINE" => "显卡管线",
        "CPU & MEMORY" => "CPU 与内存",
        "DISPLAY" => "显示",
        "DISPLAY & FPS" => "显示与帧率",
        "BUILD STATUS" => "版本状态",
        "SYSTEM READY" => "系统就绪",
        "Est. VRAM" => "预估显存",
        "Core Mode" => "核心模式",
        "FPS Cap" => "帧率上限",
        "Uncapped" => "无上限",
        "Builds" => "个版本",
        "Port(s) Auto-Detected" => "个端口已自动检测",
        "Active Build Control" => "当前版本控制",
        "1-CLICK INSTALL" => "一键安装",
        "● M0 INSTALLED" => "● M0 已安装",
        "○ READY TO INSTALL" => "○ 准备安装",
        "○ FOLDER NOT SET" => "○ 未选择目录",
        "INSTALLED" => "已安装",
        "INSTALL" => "安装",
        "READY" => "就绪",
        "VERIFIED" => "已验证",
        "Browse Folder" => "浏览目录",
        "Safe Launch" => "安全启动",
        "Safe Launch Recovery" => "安全启动恢复",
        "Safe Launch Recovery (No FG/RT)" => "安全启动 (关闭帧生成/光追)",
        "SAFE RUN" => "安全启动",
        "RUN FIX" => "运行修复",
        "REPAIR INI" => "修复 INI",
        "OPEN DIR" => "打开目录",
        "PATCH" => "打补丁",
        "PATCHED" => "已打补丁",
        "SHIELD ON" => "护盾已开",
        "DLSS FG ON" => "DLSS 帧生成开",
        "CLASH (DISABLE)" => "冲突 (禁用)",
        "OFF (M0 F4 SAFE)" => "已关 (M0 F4 安全)",
        // Home Presets & Tools
        "Top 5 Performance Presets" => "五大一键性能预设",
        "Instant one-click graphics presets tuned for your active build & GPU" => {
            "针对当前版本与显卡定制的一键画质预设"
        }
        "Open Graphics Manager →" => "打开画质管理器 →",
        "↺ Undo Preset" => "↺ 撤销预设",
        "↺ Reset to Stock (0 M0 Gfx)" => "↺ 恢复原版 (0 M0 干预)",
        "✓ Stock (0 M0 Gfx)" => "✓ 原版 (0 M0 干预)",
        "✓ Stock Active (0 M0 Gfx)" => "✓ 原版生效中 (0 M0 干预)",
        "Stock (0 M0 Gfx)" => "原版 (0 M0 干预)",
        "Zero M0 preset/INI/env overrides; F4 stays on" => {
            "零 M0 预设/INI/env 覆盖；F4 正常可用"
        }
        // Round 11: Multi-Port Picker, Upstream Updater & Runtimes/Features Hub
        "↻ Ports" => "↻ 版本库",
        "Check All Repos" => "检查全部仓库",
        "↻ Check All Repos" => "↻ 检查全部仓库",
        "Select GTA VI Port / Build (9)" => "选择 GTA VI 移植版本 (9)",
        "↻ Check" => "↻ 检查",
        "⬇ Update" => "⬇ 更新",
        "⬇ Download" => "⬇ 下载",
        "Download" => "下载",
        "Downloadable" => "可下载",
        "Not installed yet — click Download or Browse Folder." => {
            "尚未安装 — 点击下载或浏览目录。"
        }
        "Repo ↗" => "仓库 ↗",
        "Runtimes & Features Hub" => "运行库与功能中心",
        "Port Tools" => "版本工具",
        "Required Runtimes" => "必备运行库",
        "Upscalers & Add-Ons" => "超分与扩展",
        "No features in this category." => "当前分类暂无项目。",
        "Active build uses upstream tracking — click Check to query latest release." => {
            "当前版本支持上游自动检查 — 点击检查获取最新版本。"
        }
        "UPDATES!" => "有更新!",
        "FOUND" => "已发现",
        "M0 OK" => "已装M0",
        "MISSING" => "未安装",
        "UPD!" => "新版本",
        "Max FPS" => "极限帧率",
        "Performance" => "性能优先",
        "Balanced" => "智能均衡",
        "Top-Notch" => "顶级画质",
        "Custom" => "自定义",
        "Series S • Low Latency" => "Series S • 超低延迟",
        "High FPS • Crisp Scale" => "高帧率 • 清晰缩放",
        "Auto-Tune • Smart Mix" => "自动调优 • 智能组合",
        "Ultra RT • Full Visuals" => "极致光追 • 满血画质",
        "Manual Fine-Tuning" => "手动精细调优",
        "Port Runtimes & Tools" => "版本运行库与工具",
        "Auto-Repair Larp INI & Launch Script" => "自动修复 Larp INI 与启动脚本",
        "Bogdy NVIDIA Shader Heap Fix (nvprofile)" => "Bogdy NVIDIA 着色器堆修复",
        "Bogdy Streamline 6-DLL Crash Shield" => "Bogdy Streamline 6-DLL 防崩溃护盾",
        "Patch Bogdy ENV_AMD.ps1" => "修补 Bogdy ENV_AMD.ps1",
        "Open bogdy-cache Folder" => "打开 bogdy-cache 目录",
        "LMB NVIDIA Shader Heap Fix (nvprofile)" => "LMB NVIDIA 着色器堆修复",
        "Toggle Beer RR Raw" => "切换 Beer RR 原始反射",
        "Cycle LMB FG Multiplier" => "切换 LMB 帧生成倍率",
        "Open LMB Cache" => "打开 LMB 缓存目录",
        "VISE 0.9.8 Trainer (F4/Insert Guard)" => "VISE 0.9.8 修改器 (F4/Insert 防冲突)",
        // Trainer-Only card
        "Live Trainer-Only Process Scanner & Injector (F4)" => {
            "实时纯修改器进程扫描与注入器 (F4)"
        }
        "↻ Scan" => "↻ 扫描",
        "Inject" => "注入",
        "INJECTED" => "已注入",
        "Export DLL" => "导出 DLL",
        "+ Custom DLL" => "+ 自定义 DLL",
        "No running GTA VI port detected yet." => "暂未检测到正在运行的 GTA VI 进程。",
        "● Auto-Inject on Game Launch: ON" => "● 游戏启动时自动注入: 开",
        "○ Auto-Inject on Game Launch: OFF" => "○ 游戏启动时自动注入: 关",
        // Graphics & Tuning sub-tabs
        "All Graphics" => "全部画质",
        "Image Quality" => "图像质量",
        "Ray Tracing" => "光线追踪",
        "Frame Gen" => "帧生成",
        "Display & Picture" => "显示与画面",
        "All Fine-Tuning" => "全部调优",
        "Engine & Booster" => "引擎与加速",
        "CPU / Mem / HDR" => "CPU / 内存 / HDR",
        "DLL Proxy & Safety" => "DLL 代理与安全",
        "External Fine-Tuning & Boosters" => "外部引擎调优与加速器",
        "Show changed" => "仅看已修改",
        "Reset Filters" => "重置筛选",
        "Reset section to Balanced defaults" => "重置此分区为均衡默认值",
        "No settings match your current filter." => "没有符合当前筛选条件的设置项。",
        "Smart Hardware Advisor" => "智能硬件顾问",
        // Keybinds tab
        "Unified Keybinds & Trainer Shortcuts" => "统一按键绑定与修改器快捷键",
        "Open M0 Booster & Visual Studio" => "打开 M0 加速器与视觉工作室",
        "Open GTA VI Trainer (Wardrobe, Protagonist Swap, Showroom)" => {
            "打开 GTA VI 修改器 (衣橱、主角切换、展厅)"
        }
        "Instant Waypoint Teleport" => "一键传送至导航标记点",
        "Controller — Open M0 Booster" => "手柄 — 打开 M0 加速器",
        "Controller — Open GTA VI Trainer" => "手柄 — 打开 GTA VI 修改器",
        "Controller — Waypoint Teleport" => "手柄 — 传送至导航标记点",
        "Press key..." => "请按键...",
        "Save Keybinds" => "保存按键",
        "Apply & Save Config" => "应用并保存配置",
        // Settings tab
        "Launcher Settings, Elevation & Uninstall" => "启动器设置、权限与卸载",
        "Launcher Preferences & Language" => "启动器偏好与语言",
        "Interface Language" => "界面语言",
        "Auto-Check GitHub Updates on Startup" => "启动时自动检查 GitHub 更新",
        "Auto-Install Verified DLL Updates" => "自动安装已校验的 DLL 更新",
        "Close Launcher Automatically on Play" => "启动游戏后自动关闭启动器",
        "Check GitHub OTA" => "检查 GitHub OTA",
        "✓ Check GitHub OTA" => "✓ 检查 GitHub OTA",
        "Install OTA Update" => "安装 OTA 更新",
        "Retry GitHub OTA" => "重试 GitHub OTA",
        "Checking OTA..." => "正在检查 OTA...",
        "Administrator & Elevation Status" => "管理员与权限状态",
        "Uninstall & Danger Zone" => "卸载与危险操作区",
        "Purge M0Config.ini & saved presets on uninstall" => {
            "卸载时同时清除 M0Config.ini 与已保存预设"
        }
        "Uninstall" => "卸载",
        "Nothing to Uninstall" => "无可卸载项",
        "Uninstall Complete Launcher EXE" => "完全卸载启动器 EXE",
        "Uninstall Complete Launcher EXE?" => "确定完全卸载启动器 EXE?",
        "Uninstall Launcher" => "卸载启动器",
        "Active Build: Trainer Only (No Installed DLL)" => {
            "当前版本: 仅修改器模式 (无已安装 DLL)"
        }
        // Inspector & Launch Dock
        "LIVE INSPECTOR" => "实时检查器",
        "VRAM Budget" => "显存预算",
        "Est. Frame Rate" => "预估帧率",
        "Input Latency" => "输入延迟",
        "Perf Impact" => "性能影响",
        "VRAM Effect" => "显存影响",
        "Reset Setting to Auto" => "重置此项为自动",
        "Ready to play" => "准备就绪",
        "Auto-installs M0 on Play" => "启动时自动安装 M0",
        "Downloads port on Play" => "启动时自动下载版本",
        "▶  PLAY" => "▶  启动游戏",
        "DIRECT LAUNCH MODE" => "直接启动模式",
        "Series S • Max FPS" => "Series S • 极限帧率",
        "Series X • Full Pipeline" => "Series X • 完整管线",
        "Trainer-Only Inject (F4)" => "仅注入修改器 (F4)",
        "VODKA Launcher / Direct" => "VODKA 启动器 / 直启",
        ">_ M0 UNIVERSAL ACTIVITY LOG" => ">_ M0 通用活动日志",
        "Command Center" => "控制中心",
        "Switch builds in the top bar — install, repair, pick a preset, or launch directly with one click." => {
            "在顶部切换版本 — 一键安装、修复、选择预设或直接启动游戏。"
        }
        "Configure language, OTA updates, Administrator elevation, and per-build or complete launcher removal." => {
            "配置界面语言、OTA 更新、管理员提权以及单版本或完整启动器卸载。"
        }
        "Queries the latest verified M0 Universal release tag in the background on launch." => {
            "启动时在后台查询最新的已校验 M0 Universal 发布版本。"
        }
        "Automatically stages SHA-256 verified DLSS 5 / FSR 4 runtime updates when available." => {
            "有可用更新时自动下载 SHA-256 校验的 DLSS 5 / FSR 4 运行库。"
        }
        "Minimizes memory overhead by closing M0 Universal Launcher after launching GTA VI." => {
            "启动 GTA VI 后自动关闭启动器以减少内存占用。"
        }
        "When enabled, also deletes M0 INI preferences & custom preset profiles during build uninstall." => {
            "启用后，卸载版本时会同时删除 M0 INI 偏好设置与自定义预设。"
        }
        "Trainer Only injects live into running processes — select Larp, Vodka, Bogdy, or LMB in the top bar to uninstall a build." => {
            "纯修改器仅向运行中进程实时注入 — 请在顶部选择 Larp、Vodka、Bogdy 或 LMB 进行卸载。"
        }
        "Removes M0 proxy/mod DLL from this build and restores any preserved dxgi_chain.dll cleanly." => {
            "从此版本移除 M0 代理/模组 DLL 并无损恢复保留的 dxgi_chain.dll。"
        }
        "Uninstalls all detected builds, cleans %LOCALAPPDATA%\\M0ModMenu\\, and deletes M0-Universal-Launcher.exe." => {
            "卸载所有已检测版本，清理 %LOCALAPPDATA%\\M0ModMenu\\ 并删除 M0-Universal-Launcher.exe。"
        }
        "This will cleanly remove M0-Universal-Launcher.exe and its local launcher settings." => {
            "这将彻底移除 M0-Universal-Launcher.exe 及其本地启动器设置。"
        }
        "Your GTA VI game installations and save files will NOT be modified or deleted." => {
            "您的 GTA VI 游戏本体与存档文件不会被修改或删除。"
        }
        // Universal Save Manager
        "Universal Save Manager" => "通用存档管理器",
        "Single Universal Save Vault across all 9 builds with lossless Larp ↔ CNF v2 conversion & rollback backups." => {
            "跨全部 9 个版本的通用存档保险库，支持无损 Larp ↔ CNF v2 双向转换与回滚备份。"
        }
        "⇄ Sync Permitted Builds" => "⇄ 同步已授权版本",
        "📂 Open Vault" => "📂 打开保险库",
        "User Choice & Permissions" => "用户选择与权限",
        "Universal Save Sync (Master Permission)" => "通用存档同步（总权限开关）",
        "Master opt-in switch required before multi-build sync or Auto-Sync Before Play can write any saves." => {
            "多版本同步或启动前自动同步写入任何存档前，必须开启此总授权开关。"
        }
        "Auto-Sync Before Play" => "启动前自动同步",
        "When Master Permission is ON, syncs the active Read+Write build with the Universal Vault right before launch." => {
            "总权限开启时，在启动游戏前自动将已授权可读写的当前版本与保险库同步。"
        }
        "Auto-Backup Before Overwrite" => "覆盖前自动备份",
        "Snapshots existing saves before any write (keeps newest 10 rollback backups per build)." => {
            "在任何写入前自动快照现有存档（每个版本最多保留最新 10 份回滚备份）。"
        }
        "Include Profile Settings" => "包含个人配置设置",
        "Includes SettingsProfileSettings when pulling into or pushing from the Universal Vault." => {
            "提取或写入通用存档保险库时包含 SettingsProfileSettings。"
        }
        "Master Source:" => "主存档源:",
        "Auto (Newest Wins)" => "自动（最新优先）",
        "Per-Build Save Permissions & Transfer (9 Builds)" => "各版本存档权限与互传（9 个版本）",
        "✓ Read + Write" => "✓ 可读可写",
        "↓ Pull Only" => "↓ 仅提取",
        "✕ Isolated" => "✕ 已隔离",
        "↓ Pull" => "↓ 提取",
        "↑ Push" => "↑ 写入",
        "↺ Undo" => "↺ 还原",
        "Universal Vault Slots" => "通用保险库存档槽位",
        "Vault is empty — click ↓ Pull on any build with saves to populate it." => {
            "保险库为空 — 请在任意有存档的版本上点击 ↓ 提取 以导入。"
        }
        _ => return None,
    })
}

/// Translates a `PresetChoice` display name into `lang` (sized to fit the 198px preset selector).
pub fn preset_name(lang: Language, preset: PresetChoice) -> &'static str {
    match lang {
        Language::English => preset.name(),
        Language::Turkish => match preset {
            PresetChoice::KeepCurrent => "Mevcut / Özel Ayarı Koru",
            PresetChoice::SmartBalanced => "Oto-Ayar (Akıllı Dengeli)",
            PresetChoice::MaxFpsSeriesS => "Maks FPS (Series S 1440p)",
            PresetChoice::SeriesXBalanced => "Series X Dengeli (1440p)",
            PresetChoice::MaxRtSeriesX2k => "Maks RT Series X — 2K",
            PresetChoice::MaxRtSeriesS2k => "Maks RT Series S — 2K",
            PresetChoice::MaxRtSeriesX4k => "Maks RT Series X — 4K",
            PresetChoice::MaxRtSeriesS4k => "Maks RT Series S — 4K",
            PresetChoice::MaxVisualsRt => "Üst Düzey Görsel (Ultra RT 4K)",
            PresetChoice::Ps5ProQuality => "PS5 Pro Kalite (12 GB+ RT)",
            PresetChoice::LowVramSafe => "Düşük VRAM Güvenli (8-12G)",
            PresetChoice::Dlss5Neural => "DLSS 5 Neural (F10 FG Yok)",
            PresetChoice::StockClean => "Stok Temiz (A/B Kıyasla)",
        },
        Language::Chinese => match preset {
            PresetChoice::KeepCurrent => "保留当前 / 自定义配置",
            PresetChoice::SmartBalanced => "智能自动调优 (推荐)",
            PresetChoice::MaxFpsSeriesS => "极限帧率 (Series S 2K)",
            PresetChoice::SeriesXBalanced => "Series X 均衡画质 (2K)",
            PresetChoice::MaxRtSeriesX2k => "满光追 Series X — 2K",
            PresetChoice::MaxRtSeriesS2k => "满光追 Series S — 2K",
            PresetChoice::MaxRtSeriesX4k => "满光追 Series X — 4K",
            PresetChoice::MaxRtSeriesS4k => "满光追 Series S — 4K",
            PresetChoice::MaxVisualsRt => "顶级画质 (Ultra RT 4K)",
            PresetChoice::Ps5ProQuality => "PS5 Pro 质量模式 (12 GB+ 光追)",
            PresetChoice::LowVramSafe => "低显存安全模式 (8-12GB)",
            PresetChoice::Dlss5Neural => "DLSS 5 神经网络 (无 F10 FG)",
            PresetChoice::StockClean => "纯净原版 (A/B 对比)",
        },
    }
}

/// Translates a `PresetChoice` one-line summary into `lang`.
pub fn preset_summary(lang: Language, preset: PresetChoice) -> &'static str {
    match lang {
        Language::English => preset.summary(),
        Language::Turkish => match preset {
            PresetChoice::KeepCurrent => "Kayıtlı özel ayarlarınızı ve F10 tercihlerinizi korur",
            PresetChoice::SmartBalanced => "GPU, VRAM, CPU ve RAM donanımınıza özel otomatik ayar (Önerilen)",
            PresetChoice::MaxFpsSeriesS => "En yüksek FPS ve en düşük VRAM — Series S + Kalite + 2x FG",
            PresetChoice::SeriesXBalanced => "Net 1440p Series X RT + Kalite + 2x FG + Netlik",
            PresetChoice::MaxRtSeriesX2k => "1440p Series X Tam RT + 4x FG (Şehir içi güvenli RT)",
            PresetChoice::MaxRtSeriesS2k => "1440p Series S Maks RT + 3x FG (Daha düşük VRAM/CPU yükü)",
            PresetChoice::MaxRtSeriesX4k => "4K 2160p Series X Maks RT + 4x FG (RTX 4090 / 5090 / 24-32G)",
            PresetChoice::MaxRtSeriesS4k => "4K 2160p Series S Maks RT + 3x FG (Akıcı 4K RT)",
            PresetChoice::MaxVisualsRt => "Ultra GI ve Yansıma • Ray Recon • Mip -0.5 • Otomatik Gündüz/Gece • 3x FG",
            PresetChoice::Ps5ProQuality => "PS5 Pro RT eşdeğeri • Tam doku • Yüksek LOD/Hacimsel • 12 GB+ VRAM önerilir",
            PresetChoice::LowVramSafe => "8-12 GB kartlar için güvenli — Series S + 1080p + 2x FG",
            PresetChoice::Dlss5Neural => "NVIDIA DLSS 5 NeuralScreen — F10 FG, Reflex 2 ve ek ayarlar kapalı",
            PresetChoice::StockClean => "Tüm M0 iyileştirmelerini kapatır, saf Larp ile kıyaslar",
        },
        Language::Chinese => match preset {
            PresetChoice::KeepCurrent => "保留您现有的自定义优化与 F10 画面设置不做改动",
            PresetChoice::SmartBalanced => "根据当前显卡、显存、CPU 与内存全自动调优 (推荐)",
            PresetChoice::MaxFpsSeriesS => "最高帧率与最低显存占用 — Series S + 质量档 + 2x 帧生成",
            PresetChoice::SeriesXBalanced => "清晰 2K Series X 光追 + 质量档 + 2x 帧生成 + 锐化清晰",
            PresetChoice::MaxRtSeriesX2k => "2K Series X 全光追 + 4x 帧生成 (防城区爆显存优化)",
            PresetChoice::MaxRtSeriesS2k => "2K Series S 满光追 + 3x 帧生成 (更低显存与 CPU 负载)",
            PresetChoice::MaxRtSeriesX4k => "4K 2160p Series X 满光追 + 4x 帧生成 (RTX 4090 / 5090)",
            PresetChoice::MaxRtSeriesS4k => "4K 2160p Series S 满光追 + 3x 帧生成 (流畅 4K 光追)",
            PresetChoice::MaxVisualsRt => "极致画质 — Ultra 全局光照/反射 • Mip -0.5 • 日夜自动视觉 • 3x FG",
            PresetChoice::Ps5ProQuality => "PS5 Pro 光追对标 • 满精度纹理 • 高 LOD/体积雾 • 推荐 12 GB+ 显存",
            PresetChoice::LowVramSafe => "8-12GB 显存安全档 — Series S + 1080p + 2x 帧生成",
            PresetChoice::Dlss5Neural => "NVIDIA 专属 DLSS 5 神经网络超清 — 自动关闭 F10 帧生成与冲突调优",
            PresetChoice::StockClean => "关闭全部 M0 加速开关，方便与原版 Larp 帧数对比",
        },
    }
}

/// Resolution-aware localized `PresetChoice` title clamped to `hw.display_res_tier()`.
pub fn preset_name_for_hw(
    lang: Language,
    preset: PresetChoice,
    hw: &m0_mod_menu::config::HardwareProfile,
) -> &'static str {
    let res = preset.effective_res_tier(hw);
    match lang {
        Language::English => preset.display_name(hw),
        Language::Turkish => match (preset, res) {
            (PresetChoice::MaxFpsSeriesS, 1080) => "Maks FPS (Series S 1080p)",
            (PresetChoice::MaxFpsSeriesS, _) => "Maks FPS (Series S 1440p)",
            (PresetChoice::SeriesXBalanced, 1080) => "Series X Dengeli (1080p)",
            (PresetChoice::SeriesXBalanced, 2160) => "Series X Dengeli (4K 2160p)",
            (PresetChoice::SeriesXBalanced, _) => "Series X Dengeli (1440p)",
            (PresetChoice::MaxRtSeriesX2k, 1080) => "Maks RT Series X — 1080p",
            (PresetChoice::MaxRtSeriesX2k, _) => "Maks RT Series X — 2K",
            (PresetChoice::MaxRtSeriesS2k, 1080) => "Maks RT Series S — 1080p",
            (PresetChoice::MaxRtSeriesS2k, _) => "Maks RT Series S — 2K",
            (PresetChoice::MaxRtSeriesX4k, 1080) => "Maks RT Series X — 1080p",
            (PresetChoice::MaxRtSeriesX4k, 1440) => "Maks RT Series X — 1440p",
            (PresetChoice::MaxRtSeriesS4k, 1080) => "Maks RT Series S — 1080p",
            (PresetChoice::MaxRtSeriesS4k, 1440) => "Maks RT Series S — 1440p",
            (PresetChoice::MaxVisualsRt, 1080) => "Üst Düzey Görsel (Ultra RT 1080p)",
            (PresetChoice::MaxVisualsRt, 1440) => "Üst Düzey Görsel (Ultra RT 1440p)",
            (PresetChoice::Ps5ProQuality, 1080) => "PS5 Pro Kalite (1080p RT)",
            (PresetChoice::Ps5ProQuality, 1440) => "PS5 Pro Kalite (1440p RT)",
            (PresetChoice::Ps5ProQuality, _) => "PS5 Pro Kalite (4K RT)",
            _ => preset_name(lang, preset),
        },
        Language::Chinese => match (preset, res) {
            (PresetChoice::MaxFpsSeriesS, 1080) => "极限帧率 (Series S 1080p)",
            (PresetChoice::MaxFpsSeriesS, _) => "极限帧率 (Series S 2K)",
            (PresetChoice::SeriesXBalanced, 1080) => "Series X 均衡画质 (1080p)",
            (PresetChoice::SeriesXBalanced, 2160) => "Series X 均衡画质 (4K)",
            (PresetChoice::SeriesXBalanced, _) => "Series X 均衡画质 (2K)",
            (PresetChoice::MaxRtSeriesX2k, 1080) => "满光追 Series X — 1080p",
            (PresetChoice::MaxRtSeriesX2k, _) => "满光追 Series X — 2K",
            (PresetChoice::MaxRtSeriesS2k, 1080) => "满光追 Series S — 1080p",
            (PresetChoice::MaxRtSeriesS2k, _) => "满光追 Series S — 2K",
            (PresetChoice::MaxRtSeriesX4k, 1080) => "满光追 Series X — 1080p",
            (PresetChoice::MaxRtSeriesX4k, 1440) => "满光追 Series X — 2K",
            (PresetChoice::MaxRtSeriesS4k, 1080) => "满光追 Series S — 1080p",
            (PresetChoice::MaxRtSeriesS4k, 1440) => "满光追 Series S — 2K",
            (PresetChoice::MaxVisualsRt, 1080) => "顶级画质 (Ultra RT 1080p)",
            (PresetChoice::MaxVisualsRt, 1440) => "顶级画质 (Ultra RT 1440p)",
            (PresetChoice::Ps5ProQuality, 1080) => "PS5 Pro 质量模式 (1080p 光追)",
            (PresetChoice::Ps5ProQuality, 1440) => "PS5 Pro 质量模式 (1440p 光追)",
            (PresetChoice::Ps5ProQuality, _) => "PS5 Pro 质量模式 (4K 光追)",
            _ => preset_name(lang, preset),
        },
    }
}

/// Resolution-aware localized `PresetChoice` one-line summary clamped to `hw.display_res_tier()`.
pub fn preset_summary_for_hw(
    lang: Language,
    preset: PresetChoice,
    hw: &m0_mod_menu::config::HardwareProfile,
) -> &'static str {
    let res = preset.effective_res_tier(hw);
    match lang {
        Language::English => preset.display_summary(hw),
        Language::Turkish => match (preset, res) {
            (PresetChoice::MaxFpsSeriesS, 1080) => {
                "En yüksek FPS ve en düşük VRAM — Series S 1080p + Kalite + 2x FG"
            }
            (PresetChoice::SeriesXBalanced, 1080) => {
                "Net 1080p Series X RT + Kalite + 2x FG + Netlik"
            }
            (PresetChoice::SeriesXBalanced, 2160) => {
                "Net 4K 2160p Series X RT + Kalite + 3x FG + Netlik"
            }
            (PresetChoice::MaxRtSeriesX2k, 1080) => {
                "1080p Series X Tam RT + 2x FG (Ekran çözünürlüğünüzde maks)"
            }
            (PresetChoice::MaxRtSeriesS2k, 1080) => {
                "1080p Series S Maks RT + 2x FG (Daha düşük VRAM/CPU yükü)"
            }
            (PresetChoice::MaxVisualsRt, 1080) => {
                "Ultra GI ve Yansıma • Ray Recon • Mip -0.5 • Otomatik Gündüz/Gece • 2x FG"
            }
            (PresetChoice::MaxVisualsRt, 1440) => {
                "Ultra GI ve Yansıma • Ray Recon • Mip -0.5 • Otomatik Gündüz/Gece • 2x FG"
            }
            (PresetChoice::Ps5ProQuality, 1080) => {
                "PS5 Pro RT eşdeğeri • Tam doku • Net AA • 2x FG (12 GB+ önerilir)"
            }
            (PresetChoice::Ps5ProQuality, 1440) => {
                "PS5 Pro RT eşdeğeri • Tam doku • Yüksek LOD/Hacimsel • 2x FG (12 GB+ önerilir)"
            }
            (PresetChoice::Ps5ProQuality, _) => {
                "PS5 Pro RT eşdeğeri • Tam doku • Yüksek LOD/Hacimsel • 3x FG (12 GB+ önerilir)"
            }
            _ => preset_summary(lang, preset),
        },
        Language::Chinese => match (preset, res) {
            (PresetChoice::MaxFpsSeriesS, 1080) => {
                "最高帧率与最低显存占用 — Series S 1080p + 质量档 + 2x 帧生成"
            }
            (PresetChoice::SeriesXBalanced, 1080) => {
                "清晰 1080p Series X 光追 + 质量档 + 2x 帧生成 + 锐化清晰"
            }
            (PresetChoice::SeriesXBalanced, 2160) => {
                "清晰 4K Series X 光追 + 质量档 + 3x 帧生成 + 锐化清晰"
            }
            (PresetChoice::MaxRtSeriesX2k, 1080) => {
                "1080p Series X 全光追 + 2x 帧生成 (匹配您的屏幕最高分辨率)"
            }
            (PresetChoice::MaxRtSeriesS2k, 1080) => {
                "1080p Series S 满光追 + 2x 帧生成 (更低显存与 CPU 负载)"
            }
            (PresetChoice::MaxVisualsRt, 1080) => {
                "极致画质 — Ultra 全局光照/反射 • Mip -0.5 • 日夜自动视觉 • 2x FG"
            }
            (PresetChoice::MaxVisualsRt, 1440) => {
                "极致画质 — Ultra 全局光照/反射 • Mip -0.5 • 日夜自动视觉 • 2x FG"
            }
            (PresetChoice::Ps5ProQuality, 1080) => {
                "PS5 Pro 光追对标 • 满精度纹理 • 清晰抗锯齿 • 2x FG (推荐 12 GB+)"
            }
            (PresetChoice::Ps5ProQuality, 1440) => {
                "PS5 Pro 光追对标 • 满精度纹理 • 高 LOD/体积雾 • 2x FG (推荐 12 GB+)"
            }
            (PresetChoice::Ps5ProQuality, _) => {
                "PS5 Pro 光追对标 • 满精度纹理 • 高 LOD/体积雾 • 3x FG (推荐 12 GB+)"
            }
            _ => preset_summary(lang, preset),
        },
    }
}

pub fn fmt_up_to_date(lang: Language, tag: &str) -> String {
    match lang {
        Language::English => format!("Up to date ({tag})"),
        Language::Turkish => format!("Güncel ({tag})"),
        Language::Chinese => format!("已是最新 ({tag})"),
    }
}

pub fn fmt_update_to(lang: Language, tag: &str) -> String {
    match lang {
        Language::English => format!("⬇ Update to {tag}"),
        Language::Turkish => format!("⬇ Güncelle: {tag}"),
        Language::Chinese => format!("⬇ 更新至 {tag}"),
    }
}

pub fn fmt_updating_tag(lang: Language, tag: &str) -> String {
    match lang {
        Language::English => format!("Updating {tag}..."),
        Language::Turkish => format!("Güncelleniyor {tag}..."),
        Language::Chinese => format!("正在更新 {tag}..."),
    }
}

pub fn fmt_updated_tag(lang: Language, tag: &str) -> String {
    match lang {
        Language::English => format!("✓ Updated ({tag})"),
        Language::Turkish => format!("✓ Güncellendi ({tag})"),
        Language::Chinese => format!("✓ 已更新 ({tag})"),
    }
}

pub fn fmt_auto_tune_tier(lang: Language, tier: &str) -> String {
    match lang {
        Language::English => format!("AUTO-TUNE  •  {tier}"),
        Language::Turkish => format!("OTO-AYAR  •  {tier}"),
        Language::Chinese => format!("自动调优  •  {tier}"),
    }
}

pub fn fmt_active_plan(
    lang: Language,
    up: &str,
    fg_gen: &str,
    fg_mult: &str,
    alias: &str,
    hint: &str,
) -> String {
    match lang {
        Language::English => {
            format!("ACTIVE PLAN: {up} + {fg_gen} FG {fg_mult}  •  {alias} VRAM  •  {hint}")
        }
        Language::Turkish => {
            format!("AKTİF PLAN: {up} + {fg_gen} FG {fg_mult}  •  {alias} VRAM  •  {hint}")
        }
        Language::Chinese => {
            format!("推荐方案: {up} + {fg_gen} 补帧 {fg_mult}  •  {alias} 显存  •  {hint}")
        }
    }
}

pub fn fmt_targets_found(lang: Language, n: usize) -> String {
    match lang {
        Language::English => format!("● {n} Target{}", if n == 1 { "" } else { "s" }),
        Language::Turkish => format!("● {n} Hedef"),
        Language::Chinese => format!("● 已发现 {n} 个目标"),
    }
}

pub fn fmt_custom_dll_desc(lang: Language, name: &str, full_path: &str) -> String {
    match lang {
        Language::English => format!("Custom x64 Mod DLL: {name}  ({full_path})"),
        Language::Turkish => format!("Özel x64 Mod DLL: {name}  ({full_path})"),
        Language::Chinese => format!("自定义 x64 Mod DLL: {name}  ({full_path})"),
    }
}

pub fn fmt_inject_custom(lang: Language, dll_up: &str, exe_up: &str) -> String {
    match lang {
        Language::English => format!("INJECT {dll_up} INTO {exe_up}"),
        Language::Turkish => format!("{dll_up} DOSYASINI {exe_up} İÇİNE ENJEKTE ET"),
        Language::Chinese => format!("将 {dll_up} 注入至 {exe_up}"),
    }
}

pub fn fmt_already_injected(lang: Language, exe_up: &str) -> String {
    match lang {
        Language::English => format!("✓ ALREADY INJECTED IN {exe_up}  (CLICK TO VERIFY)"),
        Language::Turkish => format!("✓ {exe_up} İÇİNE ZATEN ENJEKTE EDİLDİ  (DOĞRULA)"),
        Language::Chinese => format!("✓ 已注入 {exe_up}  (点击重新验证)"),
    }
}

pub fn fmt_inject_m0(lang: Language, exe_up: &str) -> String {
    match lang {
        Language::English => format!("INJECT M0 [F4] INTO {exe_up}"),
        Language::Turkish => format!("M0 [F4] MENÜSÜNÜ {exe_up} İÇİNE ENJEKTE ET"),
        Language::Chinese => format!("将 M0 [F4] 注入至 {exe_up}"),
    }
}

pub fn fmt_config_path(lang: Language, larp_path: &str) -> String {
    let trimmed = larp_path.trim_end_matches('\\');
    match lang {
        Language::English => format!("Config: {trimmed}\\M0ModMenu\\M0Config.ini"),
        Language::Turkish => format!("Ayar Dosyası: {trimmed}\\M0ModMenu\\M0Config.ini"),
        Language::Chinese => format!("配置文件: {trimmed}\\M0ModMenu\\M0Config.ini"),
    }
}

pub fn fmt_self_upd_stage(lang: Language, stage: &str, tag: &str) -> String {
    if stage.eq_ignore_ascii_case("Applying") {
        match lang {
            Language::English => format!("Swapping & Relaunching M0 Mod Menu {tag}..."),
            Language::Turkish => format!("M0 Mod Menu {tag} Değiştirilip Yeniden Başlatılıyor..."),
            Language::Chinese => format!("正在替换并重启 M0 Mod Menu {tag}..."),
        }
    } else if stage.eq_ignore_ascii_case("Verifying") {
        match lang {
            Language::English => format!("Verifying SHA-256 & Signature for M0 {tag}..."),
            Language::Turkish => format!("M0 {tag} için SHA-256 ve İmza Doğrulanıyor..."),
            Language::Chinese => format!("正在校验 M0 {tag} 的 SHA-256 与签名..."),
        }
    } else {
        match lang {
            Language::English => format!("Auto-Updating M0 Mod Menu to {tag}..."),
            Language::Turkish => format!("M0 Mod Menu {tag} Sürümüne Güncelleniyor..."),
            Language::Chinese => format!("正在自动更新 M0 Mod Menu 至 {tag}..."),
        }
    }
}

pub fn fmt_download_speed(lang: Language, mbps: f64, eta_secs: u64) -> String {
    match lang {
        Language::English => format!("{mbps:.1} MB/s  •  ETA {eta_secs}s"),
        Language::Turkish => format!("{mbps:.1} MB/sn  •  Kalan {eta_secs}sn"),
        Language::Chinese => format!("{mbps:.1} MB/s  •  预计剩余 {eta_secs} 秒"),
    }
}

pub fn fmt_lang_saved_banner(lang: Language) -> String {
    match lang {
        Language::English => "✓ Language set to English (Launcher & in-game saved)".to_owned(),
        Language::Turkish => "✓ Dil Türkçe olarak ayarlandı (Başlatıcı ve oyun içi kaydedildi)".to_owned(),
        Language::Chinese => "✓ 已切换为简体中文 (启动器与游戏内设置已同步保存)".to_owned(),
    }
}

pub fn fmt_theme_saved_banner(lang: Language, theme: crate::ui_state::LauncherTheme) -> String {
    let t_name = tr(lang, theme.display_name());
    match lang {
        Language::English => format!("✓ Theme switched to {t_name} (saved)"),
        Language::Turkish => format!("✓ Tema {t_name} olarak değiştirildi (kaydedildi)"),
        Language::Chinese => format!("✓ 界面主题已切换为 {t_name} (已保存)"),
    }
}

fn tr_turkish(en: &'static str) -> &'static str {
    match en {
        // Topbar & Sidebar
        "ALL PC PORTS" => "TÜM PORTLAR",
        "LARP EDITION" => "LARP SÜRÜM",
        "VODKA EDITION" => "VODKA SÜRÜM",
        "Injector" => "Enjektör",
        "Check Updates" => "Güncelleme Kontrol",
        "Checking GitHub..." => "GitHub Kontrol...",
        "Offline — Retry" => "Çevrimdışı — Tekrar",
        "Dashboard" => "Ana Panel",
        "Presets" => "Ön Ayarlar",
        "PERFORMANCE PRESETS" => "PERFORMANS ÖN AYARLARI",
        "Apply Preset" => "Ön Ayarı Uygula",
        "Apply Preset*" => "Ön Ayarı Uygula*",
        "ACTIVE" => "AKTİF",
        "NVIDIA" => "NVIDIA",
        "Click Apply Preset above (or Install on Dashboard) to write configs" => {
            "Ayarları yazmak için yukarıdan Ön Ayarı Uygula'ya (veya Ana Panelde Yükle'ye) tıklayın"
        }
        "F4 Trainer-Only mode is active — disable it on Dashboard to apply Boost presets" => {
            "F4 Yalnızca Trainer modu aktif — Boost ön ayarları için Ana Panelden kapatın"
        }
        "Standalone" => "Bağımsız",
        "Trainer Only" => "Trainer Mod",
        "Keybinds" => "Tuşlar",
        "Settings" => "Ayarlar",
        "CREATED BY" => "GELİŞTİRİCİ",
        "Created by" => "Geliştirici",
        "★ Buy Me a Coffee ↗" => "★ Destek Ol ↗",
        "Buy Me a Coffee ↗" => "Destek Ol ↗",
        "DISCORD" => "DISCORD",
        "Discord" => "Discord",
        "Join Discord ↗" => "Discord'a Katıl ↗",
        "Issues & Requests" => "Hata & İstekler",
        "Activity Log" => "İşlem Kaydı",
        "PS5 PRO" => "PS5 PRO",
        "12 GB+ VRAM recommended" => "12 GB+ VRAM önerilir",
        "Close launcher automatically when game starts" => "Oyun başladığında başlatıcıyı otomatik kapat",
        "Exits the launcher once the game runs (0 MB RAM / 0% CPU overhead)." => "Oyun açıldıktan sonra başlatıcıdan çıkar (0 MB RAM / %0 CPU yükü).",
        "Safe Launch (No FG/RT)" => "Güvenli Başlat (FG/RT Yok)",

        // Dashboard — Hero & Hardware Bento Row
        "Boost. Optimize. Perform." => "Hızlandır. Optimize Et. Performans.",
        "Take Control. Get More Performance." => "Kontrolü Ele Al. Daha Yüksek Performans.",
        "SYSTEM READY" => "SİSTEM HAZIR",
        "SELECT FOLDER  •  AUTO-TUNE" => "KLASÖR SEÇ  •  OTO-AYAR",
        "HARDWARE & AUTO-TUNE" => "DONANIM & OTO-AYAR",
        "GPU" => "GPU",
        "CPU & RAM" => "CPU & RAM",
        "DISPLAY" => "EKRAN",
        "STATUS" => "DURUM",
        "Optimized" => "Optimize",
        "High-Refresh" => "Yüksek Hz",
        "Standard" => "Standart",
        "OptiScaler Safe" => "OptiScaler Uyumlu",
        "F4-Only Active" => "Yalnız F4 Aktif",
        "Installed • Ready" => "Kurulu • Hazır",
        "Ready to Install" => "Kuruluma Hazır",
        "Select Folder" => "Klasör Seç",

        // Dashboard — Larp / VODKA Dropzone
        "LARP FOLDER (DRAG & DROP)" => "LARP KLASÖRÜ (SÜRÜKLE & BIRAK)",
        "VODKA FOLDER (DRAG & DROP)" => "VODKA KLASÖRÜ (SÜRÜKLE & BIRAK)",
        "LARP FOLDER LOCATION" => "LARP KLASÖRÜ KONUMU",
        "VODKA FOLDER LOCATION" => "VODKA KLASÖRÜ KONUMU",
        "Valid Larp Folder • Verified" => "Geçerli Larp Klasörü • Doğrulandı",
        "Valid VODKA Folder • Verified" => "Geçerli VODKA Klasörü • Doğrulandı",
        "✓ Valid Larp Folder • Ready to Update" => "✓ Geçerli Klasör • Güncellemeye Hazır",
        "✓ Valid Larp Folder • Ready to Install" => "✓ Geçerli Klasör • Kuruluma Hazır",
        "✓ Valid VODKA Folder • Ready to Update" => "✓ Geçerli VODKA • Güncellemeye Hazır",
        "✓ Valid VODKA Folder • Ready to Install" => "✓ Geçerli VODKA • Kuruluma Hazır",
        "Select Larp folder containing bin\\larp.exe" => "bin\\larp.exe içeren Larp klasörünü seçin",
        "Select VODKA folder containing vodka.exe" => "vodka.exe içeren VODKA klasörünü seçin",
        "Browse Folder..." => "Klasör Seç...",
        "Browse" => "Gözat",
        "OptiScaler detected — Install uses Standalone mods\\M0ModMenu.dll (zero dxgi.dll conflict, [F4] Mod Menu)." => {
            "OptiScaler algılandı — Kurulum mods\\M0ModMenu.dll kullanır (dxgi.dll çakışması yok, [F4] Mod Menüsü)."
        }
        "OptiScaler / AMDNR detected — Installs Full Booster + Trainer via mods\\M0ModMenu.dll ([Home] Boost, [Insert] free!)." => {
            "OptiScaler / AMDNR algılandı — Tam Booster + Trainer mods\\M0ModMenu.dll ile kurulur ([Home] Boost, [Insert] boş!)."
        }
        "Preserves existing dxgi.dll as dxgi_chain.dll (VODKA F4-Only — leaves VODKA config untouched)." => {
            "Mevcut dxgi.dll'i dxgi_chain.dll olarak korur (VODKA Yalnız F4 — ayarlara dokunulmaz)."
        }
        "Preserves dxgi.dll as dxgi_chain.dll • Syncs VODKA settings.ini & launcher-config.json (never writes options.ini)." => {
            "dxgi.dll'i korur • VODKA settings.ini & launcher-config.json eşitler (options.ini yazılmaz)."
        }
        "Preserves any existing dxgi.dll as dxgi_chain.dll (leaves options.ini untouched)." => {
            "Mevcut dxgi.dll dosyasını dxgi_chain.dll olarak korur (options.ini değiştirilmez)."
        }
        "Preserves any existing dxgi.dll as dxgi_chain.dll and auto-repairs Larp v1.2.4 options.ini." => {
            "Mevcut dxgi.dll dosyasını dxgi_chain.dll olarak korur ve Larp options.ini dosyasını onarır."
        }

        // Dashboard — Preset & Launch Pair
        "✓ F4 Only" => "✓ Yalnız F4",
        "F4 Only: OFF" => "F4 Mod: KPL",
        "MOD MENU [F4] ONLY" => "YALNIZCA [F4] MOD MENÜSÜ",
        "PERFORMANCE PRESET  •  UNSAVED" => "PERFORMANS PROFİLİ • KAYITSIZ",
        "PERFORMANCE PRESET" => "PERFORMANS PROFİLİ",
        "Injects ONLY [F4] Trainer — skips Boost & INI" => {
            "Yalnızca [F4] Trainer — Boost & INI atlanır"
        }
        "Keeps [Insert] free for OptiScaler/ReShade • Click pill to switch" => {
            "[Insert] OptiScaler/ReShade için boş kalır • Değiştirmek için tıklayın"
        }
        "Apply*" => "Uygula*",
        "Apply" => "Uygula",
        "Auto-Tune" => "Oto-Ayar",
        "(Smart Balanced)" => "(Akıllı Denge)",
        "(Smart)" => "(Akıllı)",
        "Top Visuals" => "Üst Görsel",
        "(Ultra RT)" => "(Ultra RT)",
        "Balanced" => "Dengeli",
        "Performance" => "Performans",
        "Max FPS" => "Maks FPS",
        "ULTRA RT" => "ULTRA RT",
        "DIRECT LAUNCH" => "DOĞRUDAN BAŞLAT",
        "Or use series-x / s.cmd" => "Veya series-x / s.cmd kullanın",
        "▶ VODKA App" => "▶ VODKA",
        "▶ Direct Play" => "▶ Doğrudan",
        "Or run vodka-launcher.exe" => "Veya vodka-launcher.exe",

        // Dashboard — Primary Action & Download Dock
        "UPDATE F4 MOD MENU ONLY" => "F4 MOD MENÜSÜNÜ GÜNCELLE",
        "INSTALL F4 MOD MENU ONLY" => "YALNIZCA F4 MOD MENÜSÜ KUR",
        "UPDATE M0 FOR VODKA" => "VODKA İÇİN M0 GÜNCELLE",
        "INSTALL M0 FOR VODKA" => "VODKA İÇİN M0 KUR",
        "UPDATE M0 MOD MENU" => "M0 MOD MENÜSÜNÜ GÜNCELLE",
        "INSTALL M0 MOD MENU" => "M0 MOD MENÜSÜNÜ KUR",
        "✓ DLSS 5 Ready" => "✓ DLSS 5 Hazır",
        "Download DLSS 5" => "DLSS 5 İndir",
        "✓ FSR 4.1.2 Ready" => "✓ FSR 4.1.2 Hazır",
        "Download FSR 4.1.2" => "FSR 4.1.2 İndir",
        "✓ DLSS 5 Ready  •  Official perseval-BLR/NeuralScreen v2.7.1 (SHA-256 verified)" => {
            "✓ DLSS 5 Hazır  •  Resmi perseval-BLR/NeuralScreen v2.7.1 (SHA-256 doğrulandı)"
        }
        "DLSS 5  •  Official perseval-BLR/NeuralScreen v2.7.1  •  SHA-256 verified (Click to Download)" => {
            "DLSS 5  •  Resmi perseval-BLR/NeuralScreen v2.7.1  •  SHA-256 doğrulamalı (İndirmek için tıkla)"
        }
        "✓ FSR 4.1.2 + FG 4.0.2 Ready  •  AMD FidelityFX SDK 2.4.0 (SHA-256 verified)" => {
            "✓ FSR 4.1.2 + FG 4.0.2 Hazır  •  AMD FidelityFX SDK 2.4.0 (SHA-256 doğrulandı)"
        }
        "AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0, SHA-256 verified) — Click to Install" => {
            "AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0, SHA-256 doğrulamalı) — Kurmak için tıkla"
        }
        "F4-Only" => "Yalnız F4",
        "DLSS 5 Neural Runtime  •  Official NeuralScreen v2.7.1 (SHA-256 verified)" => {
            "DLSS 5 Nöral Sürücü  •  Resmi NeuralScreen v2.7.1 (SHA-256 doğrulandı)"
        }
        "✓ DLSS 5 Installed" => "✓ DLSS 5 Kurulu",
        "DLSS 5 Neural Runtime  •  Not Installed (Official NeuralScreen v2.7.1, SHA-256)" => {
            "DLSS 5 Nöral Sürücü  •  Kurulu Değil (Resmi NeuralScreen v2.7.1, SHA-256)"
        }
        "↓ Click to Download" => "↓ İndirmek İçin Tıkla",
        "AMD FSR 4.1.2 + FG 4.0.2 & AMD DLSS 5 (AMDNR)  •  SHA-256 verified" => {
            "AMD FSR 4.1.2 + FG 4.0.2 ve AMD DLSS 5 (AMDNR)  •  SHA-256 doğrulandı"
        }
        "✓ Installed" => "✓ Kurulu",
        "AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0)  •  Ready (See Settings for AMDNR)" => {
            "AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0)  •  Hazır (AMDNR için Ayarlar)"
        }
        "✓ FSR Installed" => "✓ FSR Kurulu",
        "AMD DLSS 5 (AMDNR) Ready  •  Optional AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0)" => {
            "AMD DLSS 5 (AMDNR) Hazır  •  İsteğe Bağlı AMD FSR 4.1.2 + FG 4.0.2"
        }
        "↓ Click to Install FSR" => "↓ FSR Kurmak İçin Tıkla",
        "AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0, SHA-256)  •  Not Installed" => {
            "AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0, SHA-256)  •  Kurulu Değil"
        }
        "↓ Click to Install" => "↓ Kurmak İçin Tıkla",
        "DLSS 5 streams official perseval-BLR/NeuralScreen v2.7.1 (SHA-256 verified). Shift+Click to import local folder." => {
            "DLSS 5 resmi NeuralScreen v2.7.1'i indirir (SHA-256 doğrulamalı). Yerel klasör için Shift+Tık."
        }
        "AMD DLSS 5 detected! Coexists cleanly with M0. See Settings for AMDNR 0.3.5.8 / AMDLSS5 / NeuralHub." => {
            "AMD DLSS 5 algılandı! M0 ile uyumlu çalışır. AMDNR 0.3.5.8 / AMDLSS5 için Ayarlar'a bakın."
        }
        "1-click installs FSR 4.1.2 + FG 4.0.2 (RX 9000/7000/6000). See Settings for AMDNR 0.3.5.8 & AMDLSS5." => {
            "Tek tıkla FSR 4.1.2 + FG 4.0.2 kurar (RX 9000/7000/6000). AMDNR 0.3.5.8 için Ayarlar'a bakın."
        }
        "F4-Only Mode: installs dxgi.dll + Trainer DB only (skips Boost, HUD, Governor, DLSS 5 & options.ini)." => {
            "Yalnız F4 Modu: sadece dxgi.dll + Trainer kurar (Boost, HUD, DLSS 5 ve options.ini atlanır)."
        }

        // Download telemetry stages
        "Verifying SHA-256 of Official AMDNR Launcher..." => {
            "Resmi AMDNR Başlatıcı SHA-256 Doğrulanıyor..."
        }
        "Downloading Official AMDNR Launcher (Mochi + XeFG 6x)..." => {
            "Resmi AMDNR Başlatıcı İndiriliyor (Mochi + XeFG 6x)..."
        }
        "Verifying SHA-256 & Installing AMD FSR 4.1.2 (SDK 2.4.0)..." => {
            "SHA-256 Doğrulanıyor ve AMD FSR 4.1.2 (SDK 2.4.0) Kuruluyor..."
        }
        "Downloading AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0)..." => {
            "AMD FSR 4.1.2 + FG 4.0.2 İndiriliyor (SDK 2.4.0)..."
        }
        "Verifying SHA-256 of Official NeuralScreen v2.7.1..." => {
            "Resmi NeuralScreen v2.7.1 SHA-256 Doğrulanıyor..."
        }
        "SHA-256 Verified • Extracting 5 Native DLLs..." => {
            "SHA-256 Doğrulandı • 5 Yerel DLL Çıkarılıyor..."
        }
        "Downloading Official NeuralScreen v2.7.1 (DLSS 5)..." => {
            "Resmi NeuralScreen v2.7.1 (DLSS 5) İndiriliyor..."
        }
        "Atomic Swap  •  Relaunching Updated M0 Setup..." => {
            "Atomik Değişim  •  Güncel M0 Setup Yeniden Başlatılıyor..."
        }
        "Checking SHA256SUMS.txt  •  PE Marker Guard" => {
            "SHA256SUMS.txt Kontrol  •  PE İmza Koruması"
        }
        "Checking Pinned SHA-256  •  3zwr1/AMD-NR---OptiScaler" => {
            "Sabit SHA-256 Kontrolü  •  3zwr1/AMD-NR---OptiScaler"
        }
        "SHA-256 Verified  •  Placing into Larp\\bin\\fsr\\" => {
            "SHA-256 Doğrulandı  •  Larp\\bin\\fsr\\ içine kuruluyor"
        }
        "Checking Pinned SHA-256  •  perseval-BLR/NeuralScreen v2.7.1" => {
            "Sabit SHA-256 Kontrolü  •  perseval-BLR/NeuralScreen v2.7.1"
        }
        "SHA-256 + CRC-32 Verified  •  Placing into Larp\\M0ModMenu\\neural\\" => {
            "SHA-256 + CRC-32 Doğrulandı  •  Larp\\M0ModMenu\\neural\\ içine kuruluyor"
        }
        "Connecting to GitHub CDN..." => "GitHub CDN'e bağlanılıyor...",
        "↑ Update Required" => "↑ Güncelleme Gerekli",
        "UPDATE REQ" => "GÜNCELLE",
        "↑ Update FSR 4.1.2" => "↑ FSR 4.1.2 Güncelle",
        "↑ Update AMDNR" => "↑ AMDNR Güncelle",
        "DLSS 5 Neural Runtime  •  Update Required (v2.7.1 available, SHA-256)" => {
            "DLSS 5 Neural Runtime  •  Güncelleme Gerekli (v2.7.1 hazır, SHA-256)"
        }
        "DLSS 5 Neural • v2.7.1 update available • Click Dashboard bar" => {
            "DLSS 5 Neural • v2.7.1 güncellemesi mevcut • Ana Panelden güncelleyin"
        }
        "AMD FSR 4.1.2 + AMDNR  •  Update Required (Click to Update)" => {
            "AMD FSR 4.1.2 + AMDNR  •  Güncelleme Gerekli (Güncellemek için tıklayın)"
        }
        "AMD FSR < 2.4.0  •  Update Required (FSR 4.1.2 + FG 4.0.2 available)" => {
            "AMD FSR < 2.4.0  •  Güncelleme Gerekli (FSR 4.1.2 + FG 4.0.2 mevcut)"
        }
        "AMDNR Launcher Update Required  •  Click to Update" => {
            "AMDNR Başlatıcı Güncellemesi Gerekli  •  Güncellemek için tıklayın"
        }

        // Standalone / Trainer-Only Tab
        "Standalone Universal Injector" => "Bağımsız Evrensel Enjektör",
        "Universal GTA VI Trainer Injector" => "Evrensel GTA VI Trainer Enjektörü",
        "M0 Trainer-Only Injector (All PC Ports)" => "M0 Sadece Trainer Enjektörü (Tüm Portlar)",
        "Trainer-Only Universal Injector" => "Sadece Trainer Evrensel Enjektör",
        "Live-inject [F4] Mod Menu into Victory, Foxhunter, Darner, Vodka, Larp & any GTA VI PC port." => {
            "Victory, Foxhunter, Darner, Vodka, Larp ve tüm GTA VI PC portlarına canlı [F4] Mod Menüsü enjekte edin."
        }
        "Inject [F4] Trainer & Picture Settings into Darner, Victory, Foxhunter, Vodka, Larp & any port (no Booster)." => {
            "Darner, Victory, Foxhunter, Vodka, Larp ve tüm portlara [F4] Trainer ve Görüntü Ayarları enjekte eder."
        }
        "TARGET PROCESS  •  ALL GTA VI PC PORTS" => "HEDEF İŞLEM  •  TÜM GTA VI PC PORTLARI",
        "Refresh" => "Yenile",
        "○ Waiting for game" => "○ Oyun bekleniyor",
        "Launch Victory, Foxhunter, Darner, Vodka, Larp, or any GTA VI PC port..." => {
            "Victory, Foxhunter, Darner, Vodka, Larp veya herhangi bir GTA VI PC portunu başlatın..."
        }
        "Auto-detects any running port every 1.5s — or turn on Show All DX12 Apps below." => {
            "Çalışan portları her 1.5 sn'de bir algılar — veya aşağıdan Tüm DX12 Uygulamalarını açın."
        }
        "✓ INJECTED" => "✓ ENJEKTE",
        "ADMIN REQ" => "YÖNETİCİ",
        "STARTING..." => "BAŞLIYOR...",
        "READY" => "HAZIR",
        "Auto-Inject when game starts" => "Oyun başlayınca Oto-Enjekte",
        "Show all running DX12 apps" => "Tüm çalışan DX12 uygulamaları",
        "STANDALONE PAYLOAD  •  ZERO DXGI.DLL PROXY" => "BAĞIMSIZ YÜK  •  DXGI.DLL PROXY YOK",
        "TRAINER-ONLY PAYLOAD  •  ZERO DXGI.DLL PROXY" => "SADECE TRAINER  •  DXGI.DLL PROXY YOK",
        "CUSTOM DLL" => "ÖZEL DLL",
        "BUILT-IN [F4] ONLY" => "DAHİLİ YALNIZ [F4]",
        "Built-in M0ModMenu.dll + Trainer DB  •  [F4] Mod Menu Only (skips Boost & INI)" => {
            "Dahili M0ModMenu.dll + Trainer DB  •  Yalnızca [F4] Mod Menüsü (Boost/INI atlanır)"
        }
        "Built-in M0ModMenu.dll + Trainer DB  •  [F4] Trainer & Picture Settings (No Larp Booster)" => {
            "Dahili M0ModMenu.dll + Trainer DB  •  [F4] Trainer ve Görüntü Ayarları (Booster yok)"
        }
        "Use M0" => "M0 Kullan",
        "Pick Custom .dll / .asi Mod" => "Özel .dll / .asi Mod Seç",
        "Export M0ModMenu.dll to Port mods\\" => "M0ModMenu.dll'yi mods\\ Klasörüne Aktar",
        "WAITING FOR ANY GTA VI PC PORT  (CLICK TO SCAN)" => {
            "HERHANGİ BİR GTA VI PC PORTU BEKLENİYOR  (TARA)"
        }
        "Trainer-Only (All Ports) — Want Larp Booster & AMDNR / DLSS 5 Hub? Use M0-Mod-Menu-Larp.exe" => {
            "Sadece Trainer — Larp Booster ve AMDNR / DLSS 5 için M0-Mod-Menu-Larp.exe kullanın"
        }
        "Works on Darner, Victory, Foxhunter, Vodka, Larp, Clancy & all PC ports. Zero dxgi.dll edits." => {
            "Darner, Victory, Foxhunter, Vodka, Larp, Clancy ve tüm PC portlarında çalışır. dxgi.dll'ye dokunmaz."
        }
        "Works on Victory, Foxhunter, Darner, Vodka, Larp, Clancy & all PC ports. Zero dxgi.dll edits." => {
            "Victory, Foxhunter, Darner, Vodka, Larp, Clancy ve tüm PC portlarında çalışır. dxgi.dll'ye dokunmaz."
        }

        // Keybinds Tab
        "Hotkey Matrix" => "Kısayol Tuş Matrisi",
        "Click any keycap card below, then press a key to bind. Changes write cleanly to M0Config.ini." => {
            "Aşağıdaki bir tuş kartına tıklayın ve atamak istediğiniz tuşa basın. M0Config.ini'ye kaydedilir."
        }
        "M0 BOOST MENU" => "M0 BOOST MENÜSÜ",
        "Disabled (F4-Only Mode)" => "Devre Dışı (Yalnız F4)",
        "Disabled (Standalone Mode)" => "Devre Dışı (Bağımsız Mod)",
        "Disabled (Trainer-Only Mode)" => "Devre Dışı (Sadece Trainer)",
        "Open / close Boost overlay" => "Boost arayüzünü aç / kapat",
        "GTA VI TRAINER" => "GTA VI TRAINER",
        "Open Trainer & Swap" => "Trainer ve Karakter Değişim",
        "WAYPOINT TP" => "İŞARETE IŞINLAN",
        "Instant map teleport" => "Harita işaretine anında git",
        "Press any key..." => "Bir tuşa basın...",
        "Built-In Hotkey Conflict Guard" => "Dahili Tuş Çakışma Koruması",
        "Larp reserves F5 & F7–F10 (blocked automatically). Press Esc to cancel key capture." => {
            "Portlar F5 ve F7–F10 tuşlarını kullanır (otomatik engellenir). İptal için Esc'ye basın."
        }
        "Press Backspace or Delete while capturing Waypoint to disable it  •  Tab switches Boost / Trainer." => {
            "İşaret ışınlamayı kapatmak için Backspace/Delete'e basın  •  Tab menüler arası geçiş yapar."
        }
        "Unsaved hotkey changes — click Save Keys to apply" => {
            "Kaydedilmemiş tuş değişiklikleri — uygulamak için Kaydet'e tıklayın"
        }
        "Hotkeys synced with M0Config.ini" => "Kısayollar M0Config.ini ile eşitlendi",
        "Hotkeys synced with Standalone M0Config.ini" => "Kısayollar Bağımsız M0Config.ini ile eşitlendi",
        "Hotkeys synced with Trainer-Only M0Config.ini" => "Kısayollar Trainer-Only M0Config.ini ile eşitlendi",
        "Save Keys *" => "Kaydet *",
        "Save Keys" => "Tuşları Kaydet",

        // Settings Tab
        "Settings & Maintenance" => "Ayarlar ve Bakım",
        "Choose launcher & in-game language, theme, GitHub auto-updates, config behavior, and uninstallation." => {
            "Başlatıcı ve oyun içi dili, temayı, GitHub güncellemelerini ve temiz kaldırmayı yönetin."
        }
        "Choose launcher & in-game language, manage GitHub auto-updates, config behavior, and uninstallation." => {
            "Başlatıcı ve oyun içi dili seçin, GitHub güncellemelerini ve temiz kaldırmayı yönetin."
        }
        "Choose injector & in-game language, GitHub auto-updates, and standalone bundle maintenance." => {
            "Enjektör ve oyun içi dili seçin, GitHub güncellemelerini ve bağımsız paketi yönetin."
        }
        "Launcher Theme" => "Başlatıcı Teması",
        "Switch visual style instantly across all launcher tabs." => {
            "Tüm başlatıcı sekmelerinde görsel temayı anında değiştirin."
        }
        "Obsidian Blue" => "Obsidyen Mavi",
        "Monster Plush" => "Canavar Peluş",
        "Vice Glass" => "Vice Cam",
        "Cyber Violet" => "Siber Mor",
        "UNIVERSAL GTA VI PC PORT COMPATIBILITY" => "EVRENSEL GTA VI PC PORT UYUMLULUĞU",
        "ZERO DXGI.DLL PROXY" => "DXGI.DLL PROXY YOK",
        "Supports Victory, Foxhunter, Darner, Vodka, Larp, Clancy & any future DX12 GTA VI PC port." => {
            "Victory, Foxhunter, Darner, Vodka, Larp, Clancy ve tüm DX12 GTA VI PC portlarını destekler."
        }
        "Open Bundle Folder" => "Paket Klasörünü Aç",
        "Clean Staged Cache" => "Önbelleği Temizle",
        "Applies instantly to Launcher & in-game [F4] / [Insert]." => {
            "Başlatıcı ve oyun içi [F4] / [Insert] anında değişir."
        }
        "Only inject [F4] Mod Menu (Trainer Only)" => {
            "Yalnızca [F4] Mod Menüsünü enjekte et (Sadece Trainer)"
        }
        "Skips Boost, HUD, Governor, DLSS 5 & options.ini edits; keeps [Insert] free." => {
            "Boost, HUD, Governor, DLSS 5 ve options.ini ayarlarını atlar; [Insert] boş kalır."
        }
        "Auto-check GitHub for updates on launch" => {
            "Açılışta GitHub güncellemelerini otomatik kontrol et"
        }
        "Non-blocking WinHTTP check on startup in both Setup and in-game overlay." => {
            "Hem Başlatıcı hem oyun içi menüde arka planda hızlı WinHTTP güncelleme kontrolü."
        }
        "Auto-download & install M0 updates (SHA-256 verified)" => {
            "M0 güncellemelerini otomatik indir ve kur (SHA-256 doğrulamalı)"
        }
        "Self-updates Setup EXE & live-swaps dxgi.dll + trainer DB automatically." => {
            "Setup EXE'yi otomatik günceller, dxgi.dll ve trainer veritabanını yeniler."
        }
        "Delete saved M0ModMenu settings when uninstalling" => {
            "Kaldırırken kayıtlı M0ModMenu ayarlarını da sil"
        }
        "Also removes M0Config.ini, saved slots, and Protagonist Swap settings." => {
            "M0Config.ini, kayıtlı profiller ve Karakter Değişim ayarlarını da siler."
        }
        "AMD FSR 4.1.2 & AMD DLSS 5 ADD-ONS" => "AMD FSR 4.1.2 & AMD DLSS 5 EKLENTİLERİ",
        "SDK 2.4.0 (MIT Signed)" => "SDK 2.4.0 (MIT İmzalı)",
        "Config: (Select a Larp / VODKA folder on Dashboard first)" => {
            "Ayar: (Önce Ana Panelden bir Larp / VODKA klasörü seçin)"
        }
        "Config: (Select a Larp folder on Dashboard first)" => {
            "Ayar: (Önce Ana Panelden bir Larp klasörü seçin)"
        }
        "Install FSR 4.1.2" => "FSR 4.1.2 Kur",
        "▶ Launch AMDNR" => "▶ AMDNR Başlat",
        "DANGER ZONE" => "TEHLİKELİ BÖLGE",
        "Removes M0 dxgi.dll / mods\\M0ModMenu.dll and cleanly restores any chained dxgi_chain.dll." => {
            "M0 dxgi.dll / mods\\M0ModMenu.dll dosyalarını kaldırır ve varsa dxgi_chain.dll'yi geri yükler."
        }
        "Removes M0 dxgi.dll from Larp\\bin and cleanly restores any chained dxgi_chain.dll." => {
            "M0 dxgi.dll dosyasını Larp\\bin'den kaldırır ve varsa dxgi_chain.dll'yi geri yükler."
        }
        "Purge ON: saved M0ModMenu settings will also be deleted." => {
            "Temizleme AÇIK: kayıtlı M0ModMenu ayarları da silinecek."
        }
        "Purge OFF: your saved M0Config.ini & presets will be kept." => {
            "Temizleme KAPALI: kayıtlı M0Config.ini ve profilleriniz korunacak."
        }
        "Uninstall M0" => "M0'ı Kaldır",

        // Activity Log Drawer & Uninstall Modal
        "ACTIVITY LOG  •  CONSOLE" => "İŞLEM KAYDI  •  KONSOL",
        "✓ Copied!" => "✓ Kopyalandı!",
        "Copy Log" => "Kopyala",
        "Uninstall M0 Mod Menu?" => "M0 Mod Menu Kaldırılsın mı?",
        "This removes M0 dxgi.dll / mods\\M0ModMenu.dll and restores any" => {
            "Bu işlem M0 dxgi.dll / mods\\M0ModMenu.dll dosyalarını kaldırır"
        }
        "This removes dxgi.dll from Larp\\bin and restores any" => {
            "Bu işlem Larp\\bin klasöründen dxgi.dll dosyasını kaldırır"
        }
        "chained third-party overlay automatically." => {
            "ve varsa zincirli üçüncü parti katmanı otomatik geri yükler."
        }
        "PURGE ENABLED: Saved M0Config.ini & slots will be deleted." => {
            "TEMİZLEME AÇIK: Kayıtlı M0Config.ini ve profiller silinecek."
        }
        "Saved M0Config.ini & presets will be preserved." => {
            "Kayıtlı M0Config.ini ve profilleriniz korunacak."
        }
        "Cancel" => "İptal",
        "Yes, Uninstall" => "Evet, Kaldır",
        "LMB v0.8.1" => "LMB v0.8.1",
        "LARP-MORE-BETTER FOLDER LOCATION" => "LARP-MORE-BETTER KLASÖR KONUMU",
        "Valid LMB v0.8.1 • Verified" => "Geçerli LMB v0.8.1 • Doğrulandı",
        "Select LMB folder (larp-launcher.exe)" => "LMB klasörünü seçin (larp-launcher.exe)",
        "LMB-native mods\\M0ModMenu.dll ([F4] Trainer) • Syncs lmb.toml (Beer RR + Crisp RT • preserves D: cache)." => {
            "LMB-yerel mods\\M0ModMenu.dll ([F4] Trainer) • lmb.toml senkronu (Beer RR + Crisp RT • D: önbelleği korunur)."
        }
        "LARP-MORE-BETTER v0.8.1 SUITE" => "LARP-MORE-BETTER v0.8.1 PAKETİ",
        "▶ LMB App" => "▶ LMB Uygulaması",
        "Instant LMB boot • Syncs lmb.toml" => "Anında LMB açılışı • lmb.toml senkronu",
        "UPDATE M0 FOR LMB" => "LMB İÇİN M0 GÜNCELLE",
        "INSTALL M0 FOR LMB" => "LMB İÇİN M0 KUR",
        "LMB-native mods\\M0ModMenu.dll + lmb.toml presets (never touches bin\\dxgi.dll or options.ini)." => {
            "LMB-yerel mods\\M0ModMenu.dll + lmb.toml ön ayarları (bin\\dxgi.dll veya options.ini dosyasına dokunmaz)."
        }
        "Beer RR ON" => "Beer RR AÇIK",
        "LMB Safe" => "LMB Güvenli",

        other => other,
    }
}

fn tr_chinese(en: &'static str) -> &'static str {
    match en {
        // Topbar & Sidebar
        "ALL PC PORTS" => "全端口通用",
        "LARP EDITION" => "LARP 专用版",
        "VODKA EDITION" => "VODKA 专用版",
        "Injector" => "通用注入",
        "Check Updates" => "检查更新",
        "Checking GitHub..." => "正在检查 GitHub...",
        "Offline — Retry" => "离线 — 点击重试",
        "Dashboard" => "主面板",
        "Presets" => "性能预设",
        "PERFORMANCE PRESETS" => "性能预设中心",
        "Apply Preset" => "应用预设",
        "Apply Preset*" => "应用预设*",
        "ACTIVE" => "当前启用",
        "NVIDIA" => "NVIDIA 专属",
        "Click Apply Preset above (or Install on Dashboard) to write configs" => {
            "点击上方“应用预设”（或在主面板点击安装）即可立即写入配置文件"
        }
        "F4 Trainer-Only mode is active — disable it on Dashboard to apply Boost presets" => {
            "当前已开启仅 F4 修改器模式 — 请先在主面板关闭后再应用加速预设"
        }
        "Standalone" => "独立注入",
        "Trainer Only" => "纯修改器",
        "Keybinds" => "热键设置",
        "Settings" => "设置",
        "CREATED BY" => "开发者",
        "Created by" => "开发者",
        "★ Buy Me a Coffee ↗" => "★ 请作者喝咖啡 ↗",
        "Buy Me a Coffee ↗" => "请作者喝咖啡 ↗",
        "DISCORD" => "官方 DISCORD",
        "Discord" => "官方 Discord",
        "Join Discord ↗" => "加入 Discord ↗",
        "Issues & Requests" => "问题反馈与定制需求",
        "Activity Log" => "运行日志",
        "PS5 PRO" => "PS5 PRO",
        "12 GB+ VRAM recommended" => "推荐 12 GB+ 显存",
        "Close launcher automatically when game starts" => "游戏启动后自动关闭启动器",
        "Exits the launcher once the game runs (0 MB RAM / 0% CPU overhead)." => "游戏运行后退出启动器 (0 MB 内存 / 0% CPU 占用)。",
        "Safe Launch (No FG/RT)" => "安全启动 (关闭 FG/RT)",

        // Dashboard — Hero & Hardware Bento Row
        "Boost. Optimize. Perform." => "极速增效 · 智能调优 · 巅峰性能",
        "Take Control. Get More Performance." => "掌控全局 · 释放巅峰性能",
        "SYSTEM READY" => "系统就绪",
        "SELECT FOLDER  •  AUTO-TUNE" => "选择目录  •  智能调优",
        "HARDWARE & AUTO-TUNE" => "硬件检测与自动调优",
        "GPU" => "显卡 GPU",
        "CPU & RAM" => "处理器与内存",
        "DISPLAY" => "显示器",
        "STATUS" => "运行状态",
        "Optimized" => "已优化",
        "High-Refresh" => "高刷新率",
        "Standard" => "标准模式",
        "OptiScaler Safe" => "OptiScaler 兼容",
        "F4-Only Active" => "仅 F4 模式",
        "Installed • Ready" => "已安装 • 就绪",
        "Ready to Install" => "待安装",
        "Select Folder" => "请选择目录",

        // Dashboard — Larp / VODKA Dropzone
        "LARP FOLDER (DRAG & DROP)" => "LARP 目录 (支持拖放文件夹)",
        "VODKA FOLDER (DRAG & DROP)" => "VODKA 目录 (支持拖放文件夹)",
        "LARP FOLDER LOCATION" => "LARP 游戏目录路径",
        "VODKA FOLDER LOCATION" => "VODKA 游戏目录路径",
        "Valid Larp Folder • Verified" => "有效 Larp 目录 • 已验证",
        "Valid VODKA Folder • Verified" => "有效 VODKA 目录 • 已验证",
        "✓ Valid Larp Folder • Ready to Update" => "✓ 目录有效 • 可立即更新",
        "✓ Valid Larp Folder • Ready to Install" => "✓ 目录有效 • 可立即安装",
        "✓ Valid VODKA Folder • Ready to Update" => "✓ VODKA 有效 • 可立即更新",
        "✓ Valid VODKA Folder • Ready to Install" => "✓ VODKA 有效 • 可立即安装",
        "Select Larp folder containing bin\\larp.exe" => "请选择包含 bin\\larp.exe 的 Larp 目录",
        "Select VODKA folder containing vodka.exe" => "请选择包含 vodka.exe 的 VODKA 目录",
        "Browse Folder..." => "浏览文件夹...",
        "Browse" => "浏览",
        "OptiScaler detected — Install uses Standalone mods\\M0ModMenu.dll (zero dxgi.dll conflict, [F4] Mod Menu)." => {
            "检测到 OptiScaler — 将安装独立 mods\\M0ModMenu.dll (零 dxgi.dll 冲突，仅启用 [F4] 修改器)。"
        }
        "OptiScaler / AMDNR detected — Installs Full Booster + Trainer via mods\\M0ModMenu.dll ([Home] Boost, [Insert] free!)." => {
            "检测到 OptiScaler / AMDNR — 通过 mods\\M0ModMenu.dll 安装完整加速 + 修改器 ([Home] 加速，[Insert] 不冲突！)"
        }
        "Preserves existing dxgi.dll as dxgi_chain.dll (VODKA F4-Only — leaves VODKA config untouched)." => {
            "自动保留原有 dxgi.dll 为 dxgi_chain.dll (VODKA 仅 F4 模式，不改动 VODKA 配置)。"
        }
        "Preserves dxgi.dll as dxgi_chain.dll • Syncs VODKA settings.ini & launcher-config.json (never writes options.ini)." => {
            "自动保留原有 dxgi.dll • 同步 VODKA settings.ini 与 launcher-config.json (绝不写入 options.ini)。"
        }
        "Preserves any existing dxgi.dll as dxgi_chain.dll (leaves options.ini untouched)." => {
            "自动保留原有 dxgi.dll 为 dxgi_chain.dll (不会修改 options.ini)。"
        }
        "Preserves any existing dxgi.dll as dxgi_chain.dll and auto-repairs Larp v1.2.4 options.ini." => {
            "自动保留原有 dxgi.dll 为 dxgi_chain.dll，并自动修复 Larp options.ini。"
        }

        // Dashboard — Preset & Launch Pair
        "✓ F4 Only" => "✓ 仅 F4",
        "F4 Only: OFF" => "仅 F4: 关",
        "MOD MENU [F4] ONLY" => "仅 [F4] 修改器模式",
        "PERFORMANCE PRESET  •  UNSAVED" => "性能预设  •  未保存",
        "PERFORMANCE PRESET" => "性能预设方案",
        "Injects ONLY [F4] Trainer — skips Boost & INI" => {
            "仅注入 [F4] 修改器 — 跳过加速与 INI 修改"
        }
        "Keeps [Insert] free for OptiScaler/ReShade • Click pill to switch" => {
            "为 OptiScaler/ReShade 保留 [Insert] 热键 • 点击右上开关切换"
        }
        "Apply*" => "应用*",
        "Apply" => "应用",
        "Auto-Tune" => "智能调优",
        "(Smart Balanced)" => "(智能均衡)",
        "(Smart)" => "(智能)",
        "Top Visuals" => "顶级画质",
        "(Ultra RT)" => "(Ultra RT)",
        "Balanced" => "均衡画质",
        "Performance" => "极致帧率",
        "Max FPS" => "极限帧率",
        "ULTRA RT" => "ULTRA RT",
        "DIRECT LAUNCH" => "快速启动游戏",
        "Or use series-x / s.cmd" => "或使用 series-x / s.cmd 启动",
        "▶ VODKA App" => "▶ 启动器",
        "▶ Direct Play" => "▶ 直接运行",
        "Or run vodka-launcher.exe" => "或运行 vodka-launcher.exe",

        // Dashboard — Primary Action & Download Dock
        "UPDATE F4 MOD MENU ONLY" => "更新仅 [F4] 修改器",
        "INSTALL F4 MOD MENU ONLY" => "安装仅 [F4] 修改器",
        "UPDATE M0 FOR VODKA" => "为 VODKA 更新 M0 加速器",
        "INSTALL M0 FOR VODKA" => "为 VODKA 安装 M0 加速器",
        "UPDATE M0 MOD MENU" => "更新 M0 MOD MENU",
        "INSTALL M0 MOD MENU" => "安装 M0 MOD MENU",
        "✓ DLSS 5 Ready" => "✓ DLSS 5 已就绪",
        "Download DLSS 5" => "下载 DLSS 5",
        "✓ FSR 4.1.2 Ready" => "✓ FSR 4.1.2 已就绪",
        "Download FSR 4.1.2" => "下载 FSR 4.1.2",
        "✓ DLSS 5 Ready  •  Official perseval-BLR/NeuralScreen v2.7.1 (SHA-256 verified)" => {
            "✓ DLSS 5 已就绪  •  官方 perseval-BLR/NeuralScreen v2.7.1 (SHA-256 已校验)"
        }
        "DLSS 5  •  Official perseval-BLR/NeuralScreen v2.7.1  •  SHA-256 verified (Click to Download)" => {
            "DLSS 5  •  官方 perseval-BLR/NeuralScreen v2.7.1  •  SHA-256 校验 (点击下载)"
        }
        "✓ FSR 4.1.2 + FG 4.0.2 Ready  •  AMD FidelityFX SDK 2.4.0 (SHA-256 verified)" => {
            "✓ FSR 4.1.2 + FG 4.0.2 已就绪  •  AMD FidelityFX SDK 2.4.0 (SHA-256 已校验)"
        }
        "AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0, SHA-256 verified) — Click to Install" => {
            "AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0, SHA-256 校验) — 点击安装"
        }
        "F4-Only" => "仅 F4 模式",
        "DLSS 5 Neural Runtime  •  Official NeuralScreen v2.7.1 (SHA-256 verified)" => {
            "DLSS 5 神经网络运行库  •  官方 NeuralScreen v2.7.1 (SHA-256 已校验)"
        }
        "✓ DLSS 5 Installed" => "✓ DLSS 5 已安装",
        "DLSS 5 Neural Runtime  •  Not Installed (Official NeuralScreen v2.7.1, SHA-256)" => {
            "DLSS 5 神经网络运行库  •  尚未安装 (官方 NeuralScreen v2.7.1, SHA-256)"
        }
        "↓ Click to Download" => "↓ 点击下载",
        "AMD FSR 4.1.2 + FG 4.0.2 & AMD DLSS 5 (AMDNR)  •  SHA-256 verified" => {
            "AMD FSR 4.1.2 + FG 4.0.2 与 AMD DLSS 5 (AMDNR)  •  SHA-256 已校验"
        }
        "✓ Installed" => "✓ 已安装",
        "AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0)  •  Ready (See Settings for AMDNR)" => {
            "AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0)  •  已就绪 (AMDNR 请见设置页)"
        }
        "✓ FSR Installed" => "✓ FSR 已安装",
        "AMD DLSS 5 (AMDNR) Ready  •  Optional AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0)" => {
            "AMD DLSS 5 (AMDNR) 已就绪  •  可选安装 AMD FSR 4.1.2 + FG 4.0.2"
        }
        "↓ Click to Install FSR" => "↓ 点击安装 FSR",
        "AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0, SHA-256)  •  Not Installed" => {
            "AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0, SHA-256)  •  尚未安装"
        }
        "↓ Click to Install" => "↓ 点击安装",
        "DLSS 5 streams official perseval-BLR/NeuralScreen v2.7.1 (SHA-256 verified). Shift+Click to import local folder." => {
            "DLSS 5 直接拉取官方 NeuralScreen v2.7.1 (SHA-256 校验)。按住 Shift 点击可导入本地目录。"
        }
        "AMD DLSS 5 detected! Coexists cleanly with M0. See Settings for AMDNR 0.3.5.8 / AMDLSS5 / NeuralHub." => {
            "已检测到 AMD DLSS 5！可与 M0 完美共存，前往「设置」获取 AMDNR 0.3.5.8 与扩展工具。"
        }
        "1-click installs FSR 4.1.2 + FG 4.0.2 (RX 9000/7000/6000). See Settings for AMDNR 0.3.5.8 & AMDLSS5." => {
            "一键安装 FSR 4.1.2 + FG 4.0.2 (RX 9000/7000/6000)。前往「设置」下载 AMDNR 0.3.5.8。"
        }
        "F4-Only Mode: installs dxgi.dll + Trainer DB only (skips Boost, HUD, Governor, DLSS 5 & options.ini)." => {
            "仅 F4 模式：只安装 dxgi.dll 与修改器数据库 (跳过加速、HUD、DLSS 5 与 options.ini)。"
        }

        // Download telemetry stages
        "Verifying SHA-256 of Official AMDNR Launcher..." => {
            "正在校验官方 AMDNR 启动器 SHA-256..."
        }
        "Downloading Official AMDNR Launcher (Mochi + XeFG 6x)..." => {
            "正在下载官方 AMDNR 启动器 (Mochi + XeFG 6x)..."
        }
        "Verifying SHA-256 & Installing AMD FSR 4.1.2 (SDK 2.4.0)..." => {
            "正在校验 SHA-256 并安装 AMD FSR 4.1.2 (SDK 2.4.0)..."
        }
        "Downloading AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0)..." => {
            "正在下载 AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0)..."
        }
        "Verifying SHA-256 of Official NeuralScreen v2.7.1..." => {
            "正在校验官方 NeuralScreen v2.7.1 的 SHA-256..."
        }
        "SHA-256 Verified • Extracting 5 Native DLLs..." => {
            "SHA-256 校验通过 • 正在解压 5 个核心 DLL..."
        }
        "Downloading Official NeuralScreen v2.7.1 (DLSS 5)..." => {
            "正在下载官方 NeuralScreen v2.7.1 (DLSS 5)..."
        }
        "Atomic Swap  •  Relaunching Updated M0 Setup..." => {
            "原子替换完成  •  正在重启新版 M0 启动器..."
        }
        "Checking SHA256SUMS.txt  •  PE Marker Guard" => {
            "校验 SHA256SUMS.txt  •  PE 签名完整性保护"
        }
        "Checking Pinned SHA-256  •  3zwr1/AMD-NR---OptiScaler" => {
            "核对固定 SHA-256  •  3zwr1/AMD-NR---OptiScaler"
        }
        "SHA-256 Verified  •  Placing into Larp\\bin\\fsr\\" => {
            "SHA-256 校验通过  •  正在部署至 Larp\\bin\\fsr\\"
        }
        "Checking Pinned SHA-256  •  perseval-BLR/NeuralScreen v2.7.1" => {
            "核对固定 SHA-256  •  perseval-BLR/NeuralScreen v2.7.1"
        }
        "SHA-256 + CRC-32 Verified  •  Placing into Larp\\M0ModMenu\\neural\\" => {
            "SHA-256 + CRC-32 校验通过  •  正在部署至 Larp\\M0ModMenu\\neural\\"
        }
        "Connecting to GitHub CDN..." => "正在连接 GitHub CDN...",
        "↑ Update Required" => "↑ 需要更新",
        "UPDATE REQ" => "需更新",
        "↑ Update FSR 4.1.2" => "↑ 更新 FSR 4.1.2",
        "↑ Update AMDNR" => "↑ 更新 AMDNR",
        "DLSS 5 Neural Runtime  •  Update Required (v2.7.1 available, SHA-256)" => {
            "DLSS 5 神经网络运行库  •  需要更新 (v2.7.1 已就绪，SHA-256 校验)"
        }
        "DLSS 5 Neural • v2.7.1 update available • Click Dashboard bar" => {
            "DLSS 5 神经网络 • 有 v2.7.1 更新可用 • 请点击主面板状态栏更新"
        }
        "AMD FSR 4.1.2 + AMDNR  •  Update Required (Click to Update)" => {
            "AMD FSR 4.1.2 + AMDNR  •  需要更新 (点击立即更新)"
        }
        "AMD FSR < 2.4.0  •  Update Required (FSR 4.1.2 + FG 4.0.2 available)" => {
            "AMD FSR < 2.4.0  •  需要更新 (FSR 4.1.2 + FG 4.0.2 已可用)"
        }
        "AMDNR Launcher Update Required  •  Click to Update" => {
            "AMDNR 启动器需要更新  •  点击立即更新"
        }

        // Standalone / Trainer-Only Tab
        "Standalone Universal Injector" => "独立通用 Mod 注入器",
        "Universal GTA VI Trainer Injector" => "GTA VI 全端口通用修改器注入器",
        "M0 Trainer-Only Injector (All PC Ports)" => "M0 纯修改器注入器 (全 PC 端口通用)",
        "Trainer-Only Universal Injector" => "纯修改器全端口注入器",
        "Live-inject [F4] Mod Menu into Victory, Foxhunter, Darner, Vodka, Larp & any GTA VI PC port." => {
            "实时向 Victory、Foxhunter、Darner、Vodka、Larp 及任意 GTA VI PC 端口注入 [F4] 修改器。"
        }
        "Inject [F4] Trainer & Picture Settings into Darner, Victory, Foxhunter, Vodka, Larp & any port (no Booster)." => {
            "向 Darner、Victory、Foxhunter、Vodka、Larp 等所有端口注入 [F4] 修改器与画面调节 (不含 Larp 加速)。"
        }
        "TARGET PROCESS  •  ALL GTA VI PC PORTS" => "目标进程  •  兼容所有 GTA VI PC 端口",
        "Refresh" => "刷新",
        "○ Waiting for game" => "○ 等待游戏启动",
        "Launch Victory, Foxhunter, Darner, Vodka, Larp, or any GTA VI PC port..." => {
            "请先启动 Victory、Foxhunter、Darner、Vodka、Larp 或任意 GTA VI PC 端口..."
        }
        "Auto-detects any running port every 1.5s — or turn on Show All DX12 Apps below." => {
            "每 1.5 秒自动扫描运行中的游戏端口 — 或开启下方「显示全部 DX12 应用」。"
        }
        "✓ INJECTED" => "✓ 已注入",
        "ADMIN REQ" => "需管理员",
        "STARTING..." => "启动中...",
        "READY" => "就绪",
        "Auto-Inject when game starts" => "游戏启动时自动注入",
        "Show all running DX12 apps" => "显示全部运行中的 DX12 应用",
        "STANDALONE PAYLOAD  •  ZERO DXGI.DLL PROXY" => "独立注入模块  •  无需替换 DXGI.DLL",
        "TRAINER-ONLY PAYLOAD  •  ZERO DXGI.DLL PROXY" => "纯修改器模块  •  无需替换 DXGI.DLL",
        "CUSTOM DLL" => "自定义 DLL",
        "BUILT-IN [F4] ONLY" => "内置仅 [F4]",
        "Built-in M0ModMenu.dll + Trainer DB  •  [F4] Mod Menu Only (skips Boost & INI)" => {
            "内置 M0ModMenu.dll + 修改器数据  •  仅 [F4] 修改器 (跳过加速与 INI)"
        }
        "Built-in M0ModMenu.dll + Trainer DB  •  [F4] Trainer & Picture Settings (No Larp Booster)" => {
            "内置 M0ModMenu.dll + 修改器数据  •  [F4] 修改器与实时画面设置 (不含 Larp 加速)"
        }
        "Use M0" => "使用 M0",
        "Pick Custom .dll / .asi Mod" => "选择自定义 .dll / .asi 模组",
        "Export M0ModMenu.dll to Port mods\\" => "导出 M0ModMenu.dll 至端口 mods\\ 目录",
        "WAITING FOR ANY GTA VI PC PORT  (CLICK TO SCAN)" => {
            "等待任意 GTA VI PC 端口启动  (点击扫描)"
        }
        "Trainer-Only (All Ports) — Want Larp Booster & AMDNR / DLSS 5 Hub? Use M0-Mod-Menu-Larp.exe" => {
            "纯修改器版 — 如需 Larp 性能优化与 AMDNR / DLSS 5 中心，请用 M0-Mod-Menu-Larp.exe"
        }
        "Works on Darner, Victory, Foxhunter, Vodka, Larp, Clancy & all PC ports. Zero dxgi.dll edits." => {
            "全面兼容 Darner、Victory、Foxhunter、Vodka、Larp、Clancy 及所有 PC 端口，零 dxgi.dll 修改。"
        }
        "Works on Victory, Foxhunter, Darner, Vodka, Larp, Clancy & all PC ports. Zero dxgi.dll edits." => {
            "全面兼容 Victory、Foxhunter、Darner、Vodka、Larp、Clancy 及所有 PC 端口，零 dxgi.dll 修改。"
        }

        // Keybinds Tab
        "Hotkey Matrix" => "快捷键设置",
        "Click any keycap card below, then press a key to bind. Changes write cleanly to M0Config.ini." => {
            "点击下方任意按键卡片后按新键即可重新绑定，更改将自动保存至 M0Config.ini。"
        }
        "M0 BOOST MENU" => "M0 加速主菜单",
        "Disabled (F4-Only Mode)" => "已禁用 (仅 F4 模式)",
        "Disabled (Standalone Mode)" => "已禁用 (独立注入模式)",
        "Disabled (Trainer-Only Mode)" => "已禁用 (纯修改器模式)",
        "Open / close Boost overlay" => "打开 / 关闭加速面板",
        "GTA VI TRAINER" => "GTA VI 修改器",
        "Open Trainer & Swap" => "打开修改器与角色切换",
        "WAYPOINT TP" => "标点瞬间传送",
        "Instant map teleport" => "一键传送至地图标记点",
        "Press any key..." => "请按任意键...",
        "Built-In Hotkey Conflict Guard" => "内置热键冲突保护",
        "Larp reserves F5 & F7–F10 (blocked automatically). Press Esc to cancel key capture." => {
            "游戏端口占用 F5 与 F7–F10 (系统自动拦截)。按 Esc 键可取消按键录制。"
        }
        "Press Backspace or Delete while capturing Waypoint to disable it  •  Tab switches Boost / Trainer." => {
            "录制传送键时按 Backspace / Delete 可禁用该热键  •  游戏内按 Tab 切换加速 / 修改器。"
        }
        "Unsaved hotkey changes — click Save Keys to apply" => {
            "热键更改尚未保存 — 点击右侧「保存热键」立即生效"
        }
        "Hotkeys synced with M0Config.ini" => "热键已与 M0Config.ini 保持同步",
        "Hotkeys synced with Standalone M0Config.ini" => "热键已与独立版 M0Config.ini 保持同步",
        "Hotkeys synced with Trainer-Only M0Config.ini" => "热键已与纯修改器 M0Config.ini 保持同步",
        "Save Keys *" => "保存热键 *",
        "Save Keys" => "保存热键",

        // Settings Tab
        "Settings & Maintenance" => "设置与维护",
        "Choose launcher & in-game language, theme, GitHub auto-updates, config behavior, and uninstallation." => {
            "切换启动器与游戏内语言、界面主题、GitHub 自动更新、配置行为及一键干净卸载。"
        }
        "Choose launcher & in-game language, manage GitHub auto-updates, config behavior, and uninstallation." => {
            "切换启动器与游戏内语言、管理 GitHub 自动更新、配置行为及一键干净卸载。"
        }
        "Choose injector & in-game language, GitHub auto-updates, and standalone bundle maintenance." => {
            "切换注入器与游戏内语言、管理 GitHub 自动更新及独立运行包维护。"
        }
        "Launcher Theme" => "启动器外观主题",
        "Switch visual style instantly across all launcher tabs." => {
            "在所有启动器页面中即时切换界面视觉风格。"
        }
        "Obsidian Blue" => "曜石深蓝",
        "Monster Plush" => "毛绒怪兽",
        "Vice Glass" => "罪恶霓虹玻璃",
        "Cyber Violet" => "赛博紫晶",
        "UNIVERSAL GTA VI PC PORT COMPATIBILITY" => "全平台 GTA VI PC 端口兼容性",
        "ZERO DXGI.DLL PROXY" => "无需替换 DXGI.DLL",
        "Supports Victory, Foxhunter, Darner, Vodka, Larp, Clancy & any future DX12 GTA VI PC port." => {
            "全面支持 Victory、Foxhunter、Darner、Vodka、Larp、Clancy 及所有后续 DX12 PC 端口。"
        }
        "Open Bundle Folder" => "打开独立包目录",
        "Clean Staged Cache" => "清理临时缓存",
        "Applies instantly to Launcher & in-game [F4] / [Insert]." => {
            "立即同步应用到启动器及游戏内 [F4] / [Insert] 菜单。"
        }
        "Only inject [F4] Mod Menu (Trainer Only)" => {
            "仅注入 [F4] 修改器菜单 (纯修改器模式)"
        }
        "Skips Boost, HUD, Governor, DLSS 5 & options.ini edits; keeps [Insert] free." => {
            "跳过画质加速、HUD、调度、DLSS 5 与 options.ini 修改，完整保留 [Insert] 键。"
        }
        "Auto-check GitHub for updates on launch" => {
            "启动时自动检查 GitHub 新版本"
        }
        "Non-blocking WinHTTP check on startup in both Setup and in-game overlay." => {
            "在启动器与游戏内界面启动时静默通过 WinHTTP 检查更新，不卡顿。"
        }
        "Auto-download & install M0 updates (SHA-256 verified)" => {
            "自动下载并安装 M0 更新 (强制 SHA-256 校验)"
        }
        "Self-updates Setup EXE & live-swaps dxgi.dll + trainer DB automatically." => {
            "自动更新启动器 EXE，并安全热替换 dxgi.dll 与修改器数据库。"
        }
        "Delete saved M0ModMenu settings when uninstalling" => {
            "卸载时同时删除已保存的 M0ModMenu 配置文件"
        }
        "Also removes M0Config.ini, saved slots, and Protagonist Swap settings." => {
            "同时清除 M0Config.ini、自定义预设槽位与主角切换设置。"
        }
        "AMD FSR 4.1.2 & AMD DLSS 5 ADD-ONS" => "AMD FSR 4.1.2 与 AMD DLSS 5 扩展组件",
        "SDK 2.4.0 (MIT Signed)" => "SDK 2.4.0 (MIT 官方签名)",
        "Config: (Select a Larp / VODKA folder on Dashboard first)" => {
            "配置路径: (请先在主面板选择 Larp / VODKA 目录)"
        }
        "Config: (Select a Larp folder on Dashboard first)" => {
            "配置路径: (请先在主面板选择 Larp 目录)"
        }
        "Install FSR 4.1.2" => "安装 FSR 4.1.2",
        "▶ Launch AMDNR" => "▶ 启动 AMDNR",
        "AMDNR 0.3.5.8 ↓" => "下载 AMDNR ↓",
        "DANGER ZONE" => "危险操作区",
        "Removes M0 dxgi.dll / mods\\M0ModMenu.dll and cleanly restores any chained dxgi_chain.dll." => {
            "移除 M0 dxgi.dll / mods\\M0ModMenu.dll，并自动还原被链式加载的 dxgi_chain.dll。"
        }
        "Removes M0 dxgi.dll from Larp\\bin and cleanly restores any chained dxgi_chain.dll." => {
            "从 Larp\\bin 移除 M0 dxgi.dll，并自动还原被链式加载的 dxgi_chain.dll。"
        }
        "Purge ON: saved M0ModMenu settings will also be deleted." => {
            "彻底清除已开启：已保存的 M0ModMenu 配置也将被删除。"
        }
        "Purge OFF: your saved M0Config.ini & presets will be kept." => {
            "彻底清除已关闭：将保留您的 M0Config.ini 与自定义预设。"
        }
        "Uninstall M0" => "卸载 M0",

        // Activity Log Drawer & Uninstall Modal
        "ACTIVITY LOG  •  CONSOLE" => "运行日志  •  控制台",
        "✓ Copied!" => "✓ 已复制!",
        "Copy Log" => "复制日志",
        "Uninstall M0 Mod Menu?" => "确认卸载 M0 Mod Menu？",
        "This removes M0 dxgi.dll / mods\\M0ModMenu.dll and restores any" => {
            "此操作将移除 M0 dxgi.dll / mods\\M0ModMenu.dll，并自动还原"
        }
        "This removes dxgi.dll from Larp\\bin and restores any" => {
            "此操作将从 Larp\\bin 目录移除 dxgi.dll，并自动还原"
        }
        "chained third-party overlay automatically." => {
            "任何链式加载的第三方覆盖层或画质补丁。"
        }
        "PURGE ENABLED: Saved M0Config.ini & slots will be deleted." => {
            "已启用彻底清除：保存的 M0Config.ini 与预设槽位将被删除。"
        }
        "Saved M0Config.ini & presets will be preserved." => {
            "您保存的 M0Config.ini 与预设配置将被完整保留。"
        }
        "Cancel" => "取消",
        "Yes, Uninstall" => "确认卸载",
        "LMB v0.8.1" => "LMB v0.8.1",
        "LARP-MORE-BETTER FOLDER LOCATION" => "LARP-MORE-BETTER 安装目录",
        "Valid LMB v0.8.1 • Verified" => "有效 LMB v0.8.1 • 已验证",
        "Select LMB folder (larp-launcher.exe)" => "请选择 LMB 目录 (larp-launcher.exe)",
        "LMB-native mods\\M0ModMenu.dll ([F4] Trainer) • Syncs lmb.toml (Beer RR + Crisp RT • preserves D: cache)." => {
            "LMB 原生 mods\\M0ModMenu.dll ([F4] 修改器) • 同步 lmb.toml (Beer RR + Crisp RT • 保留 D 盘缓存)。"
        }
        "LARP-MORE-BETTER v0.8.1 SUITE" => "LARP-MORE-BETTER v0.8.1 套件",
        "▶ LMB App" => "▶ LMB 启动器",
        "Instant LMB boot • Syncs lmb.toml" => "快速启动 LMB • 自动同步 lmb.toml",
        "UPDATE M0 FOR LMB" => "为 LMB 更新 M0",
        "INSTALL M0 FOR LMB" => "为 LMB 安装 M0",
        "LMB-native mods\\M0ModMenu.dll + lmb.toml presets (never touches bin\\dxgi.dll or options.ini)." => {
            "LMB 原生 mods\\M0ModMenu.dll + lmb.toml 预设 (绝不修改 bin\\dxgi.dll 或 options.ini)。"
        }
        "Beer RR ON" => "Beer RR 开启",
        "LMB Safe" => "LMB 安全模式",

        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_i18n_translates_core_ui_and_presets_in_tr_and_zh() {
        for &key in &[
            "Dashboard",
            "Presets",
            "PERFORMANCE PRESETS",
            "Standalone",
            "Keybinds",
            "Settings",
            "INSTALL M0 MOD MENU",
            "UPDATE M0 MOD MENU",
            "Settings & Maintenance",
            "Hotkey Matrix",
            "Uninstall M0 Mod Menu?",
            "Activity Log",
            "Launcher Theme",
            "Obsidian Blue",
            "Monster Plush",
            "Vice Glass",
            "Cyber Violet",
            "Boost. Optimize. Perform.",
            "Take Control. Get More Performance.",
            "SYSTEM READY",
            "✓ DLSS 5 Installed",
            "↓ Click to Download",
            "✓ FSR Installed",
            "↓ Click to Install",
            "↑ Update Required",
            "UPDATE REQ",
            "↑ Update FSR 4.1.2",
            "↑ Update AMDNR",
            "Max FPS",
            "12 GB+ VRAM recommended",
            "Close launcher automatically when game starts",
            "Exits the launcher once the game runs (0 MB RAM / 0% CPU overhead).",
            "Safe Launch (No FG/RT)",
        ] {
            assert_eq!(tr(Language::English, key), key);
            assert_ne!(
                tr(Language::Turkish, key),
                key,
                "missing Turkish Setup translation for {key:?}"
            );
            assert_ne!(
                tr(Language::Chinese, key),
                key,
                "missing Chinese Setup translation for {key:?}"
            );
        }
        let hw_1080 = m0_mod_menu::config::HardwareProfile {
            display_w: 1920,
            display_h: 1080,
            display_hz: 144,
            ..Default::default()
        };
        for preset in PresetChoice::ALL {
            assert_ne!(preset_name(Language::Turkish, preset), preset.name());
            assert_ne!(preset_name(Language::Chinese, preset), preset.name());
            assert_ne!(preset_summary(Language::Turkish, preset), preset.summary());
            assert_ne!(preset_summary(Language::Chinese, preset), preset.summary());
            assert_ne!(
                preset_name_for_hw(Language::Turkish, preset, &hw_1080),
                preset.display_name(&hw_1080)
            );
            assert_ne!(
                preset_name_for_hw(Language::Chinese, preset, &hw_1080),
                preset.display_name(&hw_1080)
            );
        }
        // Verify Universal Launcher v3.1 `uni_t` covers all core tabs, presets, inspector & dock strings.
        for &key in &[
            "Home",
            "Graphics",
            "Tuning",
            "Binds",
            "Settings",
            "Unified Mod Platform",
            "Check OTA",
            "⚡ Fix & Install All Runtimes",
            "Top 5 Performance Presets",
            "Performance",
            "Balanced",
            "Top-Notch",
            "Custom",
            "↺ Undo Preset",
            "↺ Reset to Stock (0 M0 Gfx)",
            "✓ Stock (0 M0 Gfx)",
            "✓ Stock Active (0 M0 Gfx)",
            "Stock (0 M0 Gfx)",
            "Zero M0 preset/INI/env overrides; F4 stays on",
            "Select GTA VI Port / Build (9)",
            "↻ Check",
            "⬇ Update",
            "⬇ Download",
            "Download",
            "Downloadable",
            "Not installed yet — click Download or Browse Folder.",
            "Runtimes & Features Hub",
            "Port Tools",
            "Required Runtimes",
            "Upscalers & Add-Ons",
            "All Graphics",
            "Image Quality",
            "Ray Tracing",
            "Frame Gen",
            "Display & Picture",
            "Engine & Booster",
            "CPU / Mem / HDR",
            "DLL Proxy & Safety",
            "LIVE INSPECTOR",
            "VRAM Budget",
            "Reset Setting to Auto",
            "Ready to play",
            "Auto-installs M0 on Play",
            "Downloads port on Play",
            "▶  PLAY",
            "Launcher Preferences & Language",
            "Uninstall Complete Launcher EXE",
        ] {
            assert_eq!(uni_t(Language::English, key), key);
            assert_ne!(
                uni_t(Language::Turkish, key),
                key,
                "missing Turkish Universal translation for {key:?}"
            );
            assert_ne!(
                uni_t(Language::Chinese, key),
                key,
                "missing Chinese Universal translation for {key:?}"
            );
        }
    }
}
