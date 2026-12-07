<p align="center">
  <img src="assets/m0_icon.png" alt="M0 Mod Menu Logo" width="144" height="144">
</p>

<h1 align="center">M0 Mod Menu</h1>

<p align="center">
  <strong>Universal Auto-Tuning DirectX 12 Performance Suite, Built-In GTA VI Trainer, Live Vehicle Showroom &amp; Protagonist Swap for Larp</strong>
</p>

<p align="center">
  <code>v1.0.0</code> • <code>Pure Rust</code> • <code>DX12 Drop-In Proxy</code> • <code>NVIDIA / AMD / Intel Auto-Tune</code> • <code>GPL-3.0-or-later</code>
</p>

---

## Highlights

- **Zero-Config Hardware Auto-Detection & First-Boot Auto-Tune** — Automatically probes your real **GPU vendor & architecture** (NVIDIA Blackwell / Ada / Ampere / Turing, AMD RDNA 2/3/4, Intel Arc), **dedicated VRAM**, **CPU thread count & hybrid/CCD topology** (CPUID), **system RAM**, and **display resolution/Hz** before Larp creates its D3D12 device. Applies optimal settings on launch #1 — and automatically re-tunes if you upgrade your GPU!
- **100% Vendor-Safe** — Automatically selects DLSS vs FSR, native DLSS-G / MFG vs FSR Frame Gen, Reflex Boost vs Off, and Blackwell `-Od` shadow sidecars vs disabled on AMD/Intel GPUs. Never injects NVIDIA-only switches on AMD Radeon or Intel Arc systems.
- **Built-In GTA VI 1.0.2.1 Trainer (`[F4]`)** — Full in-overlay trainer with mouse, keyboard, and gamepad navigation: Player & Superpowers, Story Cash, Vehicle Spawner & Customs, Weapons & 18 Fun Guns, Teleport Atlas + `[F6]` Instant Waypoint Teleport, World/Time/Weather/Gravity/Flood, Bodyguards & Chaos, plus full-pool Reset/Unfreeze/NPC reaction recovery.
- **Live Game-Resource Vehicle Showroom** — Dynamically decodes official 2D vehicle showroom renders directly from your locally installed `ttdb_ui.ttpf` + `data.rpf` in pure Rust (ZLIB + BCPack + AMD GFX10 detiling + BC7/BC1). **Zero copyrighted game assets are bundled.**
- **Built-In Crash-Shielded Protagonist Swap** — Merged Protagonist Swap `alpha 1.4` engine directly inside the trainer with a 3-layer rapid-swap crash shield (450 ms edit debounce, session streaming dedup, 650 ms live apply cooldown) and zero external DLL or `F5` conflicts.
- **Live OS & Thread Governor** — Tunes Larp's XMA audio (`+2`), frame pacer (`+1`), DirectStorage, and shader compiler threads live with Windows 11 Anti-EcoQoS, 1 ms timer resolution, optional RAM floor guard, and 100% clean revert (`Stock Clean` A/B compare).
- **Live SDR / HDR10 / scRGB Neural Clarity Shader & Telemetry HUD** — Zero-overshoot sharpening & RT contact-shadow contrast, 72-frame frametime sparkline, real-time VRAM / shared-RAM spillover bar, and live F10 Frame Generation sync.
- **Update-Proof Proxy Architecture** — Zero binary patching of `larp.exe`; automatically chains third-party `dxgi.dll` overlays (ReShade, SpecialK, etc.) as `dxgi_chain.dll`.

---

## Universal Hardware Auto-Tune Matrix

On first boot (or anytime via **Auto-Tune & Presets → Re-Detect & Auto-Tune My PC**), M0 Mod Menu automatically configures your system:

| Hardware Class | Upscaler / FG | VRAM Alias & Stream | Kept Mips / RT Pool | CPU / DirectStorage / RAM Floor |
| --- | --- | --- | --- | --- |
| **Ultra 20–32 GB** (RTX 4090 / 5090 / RX 7900 XTX) | DLSS 4.5 + 2x–4x FG *(NV)* / FSR 2x *(AMD)* | Dedicated • Full Stream | Auto Mips • 2048 MiB RT | Auto DS Workers • 128 MiB Staging • 12 GB RAM Floor *(32 GB+ RAM)* |
| **High 16 GB** (RTX 5060 Ti / 4070 Ti S / RX 7800 XT / Arc A770) | DLSS 4.5 + 2x–4x FG *(NV)* / FSR 2x *(AMD/Intel)* | Dedicated • Full Stream | Auto Mips • 1536 MiB RT | 6 DS Workers *(≤12T)* / Auto *(16T+)* • 128 MiB Staging *(32 GB RAM)* |
| **Mid 10–12 GB** (RTX 4070 / 3080 / RX 6700 XT) | DLSS SR + DLSS/FSR FG *(NV)* / FSR *(AMD)* | Shared • 3000 MB Stream | 768 MiB Mips • 1024 MiB RT | 6 DS Workers *(≤12T)* • 32–64 MiB Staging |
| **Standard 8 GB** (RTX 4060 / 3060 Ti / RX 6600 / Arc A750) | DLSS SR + DLSS/FSR FG *(NV)* / FSR *(AMD/Intel)* | Shared • 2500 MB Stream | 512 MiB Mips • Default RT | 4 DS Workers *(≤8T)* • 32 MiB Staging • Series S Rec |
| **Entry 6 GB** (GTX 1660 / RX 6500) | FSR + 2x FSR FG | Shared • 1500 MB Stream | 512 MiB Mips • Default RT | 4 DS Workers • Below Compiler Prio • Series S Rec |

- **NVIDIA RTX 50 (Blackwell):** Enables `-Od` shadow replacement sidecar (`LARP_NVIDIA_SHADOW_REPLACE=od`) to avoid 616–620 driver `ptxas` OOM crashes and unlocks 2x–6x Multi-Frame Generation.
- **NVIDIA RTX 40 (Ada):** Caps native FG sync at `2x` DLSS-G.
- **NVIDIA RTX 20/30 (Turing/Ampere):** Uses DLSS Super Resolution paired with `fsr` 2x Frame Gen.
- **AMD Radeon & Intel Arc:** Skips all NVIDIA-only environment variables (`LARP_DLSS_PRESET`, `LARP_NVIDIA_SHADOW_REPLACE`, `LARP_REFLEX_SLEEP`) and configures FSR + Reflex Off.
- **AMD Ryzen & Intel Hybrid (12th–15th Gen / Core Ultra):** Automatically sets `cores = fast` for optimal single-CCD / P-core scheduling.

---

## Quick Install

### Option 1 — Native Windows Installer (Recommended)
1. Download **`M0-Mod-Menu-Setup.exe`** from [Releases](https://github.com/AntiDajjal/m0-mod-menu/releases/latest) *(single self-contained `.exe` — no `.cmd`, `.ps1`, or `.sh` scripts needed)*.
2. Double-click **`M0-Mod-Menu-Setup.exe`**:
   - Automatically detects your GPU, VRAM, CPU, RAM & monitor and previews your Auto-Tune plan.
   - Automatically finds your **`Larp`** folder (or click **`Browse...`** / drag & drop your `Larp` folder onto the window).
   - Click **`INSTALL M0 MOD MENU`** — preserves any existing third-party `dxgi.dll` as `dxgi_chain.dll`, installs the trainer database, migrates any `protagonist-swap.ini`, and disables duplicate standalone `protagonist-swap.dll`.
3. Launch Larp normally (`series-x.cmd` or `series-s.cmd`). On first launch, M0 auto-tunes itself for your exact PC.

> **Clean Uninstall:** Re-open **`M0-Mod-Menu-Setup.exe`** and click **`UNINSTALL M0`** to remove `dxgi.dll` and restore any chained overlay or standalone mod DLL automatically.
> **Silent CLI (Mod Managers):** `M0-Mod-Menu-Setup.exe --install "C:\Path\To\Larp"` or `--uninstall "C:\Path\To\Larp" [--purge]`.

### Option 2 — Manual Drop-In ZIP
Download **`M0-Mod-Menu-v1.0.0-Manual-Windows-x64.zip`** and copy:
- `dxgi.dll` → `Larp\bin\dxgi.dll`
- `assets\trainer\rvas.json` & `names.json` → `Larp\M0ModMenu\trainer\`

---

## Controls & Hotkeys

| Input | Action |
| --- | --- |
| **`Insert`** *(customizable)* | Open / Close **M0 Mod Menu** (Boost & Auto-Tune) |
| **`F4`** | Open / Close **Built-In GTA VI Trainer & Protagonist Swap** |
| **`Tab`** | Switch live between **Boost** and **Trainer** tabs |
| **`F6`** | Instant **Teleport to Waypoint** (works even when menu is closed) |
| **`Ctrl + Insert`** | Toggle Telemetry HUD on/off |
| **`Alt + Insert`** | Cycle Smart Performance Presets |
| **`Shift + Insert`** | Toggle optional DLSS 5 Neural Engine *(if installed in `Larp\M0ModMenu\neural\`)* |
| **Mouse** | Full hover, Left-Click select/adjust, Right-Click back, Scroll Wheel *(zero camera spin!)* |
| **Keyboard** | Arrow keys / Numpad `8/2/4/6/5/0`, `Enter`, `Backspace` / `Esc`, `PgUp` / `PgDn` |
| **Gamepad (XInput)** | **`LB + D-Pad Right`** toggle • `LB`/`RB` tabs • D-Pad navigate • `A` select • `B` back |

> **Zero Hotkey Collisions:** Reserves `F5` (Protagonist Swap), `F7`–`F10` (Larp native controls & settings) cleanly.

---

## Screenshots

| M0 Mod Menu (Auto-Tuned Home) | Hardware Auto-Tune & Presets |
| :---: | :---: |
| ![M0 Mod Menu Home](docs/screenshots/m0_01_main_neon.png) | ![Presets & Auto-Tune](docs/screenshots/m0_02_presets_autotune.png) |

| Built-In Protagonist Swap | Live Game-Resource Vehicle Showroom |
| :---: | :---: |
| ![Protagonist Swap](docs/screenshots/m0_07_protag_swap.png) | ![Vehicle Showroom](docs/screenshots/m0_09_veh_showroom_bcpack.png) |

---

## Building from Source

Requires **Rust 1.88+** (`x86_64-pc-windows-msvc`) and **Visual Studio 2022 Build Tools (MSVC + Windows SDK)**:

```cmd
Build-M0.cmd
```

This runs the full workspace unit test suite (including the 6-PC hardware auto-tune matrix, vendor-safety, and installer roundtrip tests) and outputs:
- `target\release\dxgi.dll`
- `target\release\M0-Mod-Menu-Setup.exe` (self-contained single-file Windows GUI installer with embedded `M0` icon)

---

## License & Credits

Licensed under **GNU GPL-3.0-or-later** (see [`LICENSE`](LICENSE)).

Built with gratitude to the open-source GTA / Larp community:
- [`menyoo-dx12`](https://github.com/joeplenty/menyoo-dx12) (MIT) — Pure-Rust DX12 overlay inspiration & trainer architecture
- [`protagonist-swap-mod`](https://github.com/Sweet-Victory/protagonist-swap-mod) (GPL-3.0-or-later) — Protagonist & outfit swap engine (`alpha 1.4`)
- `leonida-formats` (MIT / Apache-2.0) — Cleanroom BCPack texture decompression algorithm
