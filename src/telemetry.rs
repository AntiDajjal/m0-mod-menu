//! Live real-time frame-time ring buffer (zero heap allocations on Present!),
//! DXGI VRAM + OS RAM/paging telemetry, and Larp-specific Smart Bottleneck Advisor.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

static REFLEX2_ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn set_reflex2_active(active: bool) {
    REFLEX2_ACTIVE.store(active, Ordering::Release);
}

#[inline]
pub fn is_reflex2_active() -> bool {
    REFLEX2_ACTIVE.load(Ordering::Acquire)
}

pub const HISTORY_LEN: usize = 180;
pub const SPARKLINE_LEN: usize = 72;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BottleneckSeverity {
    Optimal,
    Info,
    Warn,
    Critical,
}

#[derive(Clone, Debug)]
pub struct BottleneckAdvice {
    pub severity: BottleneckSeverity,
    pub badge: &'static str,
    pub detail: String,
}

impl Default for BottleneckAdvice {
    fn default() -> Self {
        Self {
            severity: BottleneckSeverity::Optimal,
            badge: "OPTIMAL",
            detail: "Frame pacing, VRAM, and RAM are within healthy bounds.".into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct TelemetrySnapshot {
    pub fps: f32,
    pub frame_ms: f32,
    pub median_ms: f32,
    pub p95_ms: f32,
    pub one_pct_low_fps: f32,
    pub stutters_50ms: u32,
    pub hitches_100ms: u32,
    pub sparkline: [f32; SPARKLINE_LEN],
    pub sparkline_len: usize,

    pub vram_used_mb: u32,
    pub vram_budget_mb: u32,
    pub shared_vram_mb: u32,
    pub ram_ws_mb: u32,
    pub ram_commit_mb: u32,
    pub ram_paged_mb: u32,
    pub pc_free_ram_mb: u32,
    pub pc_total_ram_mb: u32,

    pub bottleneck: BottleneckAdvice,
}

impl Default for TelemetrySnapshot {
    fn default() -> Self {
        Self {
            fps: 0.0,
            frame_ms: 0.0,
            median_ms: 0.0,
            p95_ms: 0.0,
            one_pct_low_fps: 0.0,
            stutters_50ms: 0,
            hitches_100ms: 0,
            sparkline: [0.0; SPARKLINE_LEN],
            sparkline_len: 0,
            vram_used_mb: 0,
            vram_budget_mb: 0,
            shared_vram_mb: 0,
            ram_ws_mb: 0,
            ram_commit_mb: 0,
            ram_paged_mb: 0,
            pc_free_ram_mb: 0,
            pc_total_ram_mb: 0,
            bottleneck: BottleneckAdvice::default(),
        }
    }
}

struct TelemetryRing {
    samples: [f32; HISTORY_LEN],
    write_idx: usize,
    count: usize,
    last_present: Option<Instant>,
    stutters_50ms: u32,
    hitches_100ms: u32,
    snap: TelemetrySnapshot,
    frames_since_recompute: u32,
}

impl Default for TelemetryRing {
    fn default() -> Self {
        Self {
            samples: [0.0; HISTORY_LEN],
            write_idx: 0,
            count: 0,
            last_present: None,
            stutters_50ms: 0,
            hitches_100ms: 0,
            snap: TelemetrySnapshot::default(),
            frames_since_recompute: 0,
        }
    }
}

static TELEMETRY: OnceLock<Mutex<TelemetryRing>> = OnceLock::new();

fn ring() -> &'static Mutex<TelemetryRing> {
    TELEMETRY.get_or_init(|| Mutex::new(TelemetryRing::default()))
}

pub fn record_present_frame() {
    let now = Instant::now();
    let Ok(mut r) = ring().lock() else {
        return;
    };
    if let Some(prev) = r.last_present {
        let dt_ms = now.saturating_duration_since(prev).as_secs_f32() * 1000.0;
        if dt_ms > 0.1 && dt_ms < 2500.0 {
            let idx = r.write_idx;
            r.samples[idx] = dt_ms;
            r.write_idx = (idx + 1) % HISTORY_LEN;
            if r.count < HISTORY_LEN {
                r.count += 1;
            }
            if dt_ms >= 50.0 {
                r.stutters_50ms = r.stutters_50ms.saturating_add(1);
            }
            if dt_ms >= 100.0 {
                r.hitches_100ms = r.hitches_100ms.saturating_add(1);
            }
            r.frames_since_recompute += 1;
            if r.frames_since_recompute >= 4 || r.count <= 8 {
                r.frames_since_recompute = 0;
                recompute_stats(&mut r);
            }
        }
    }
    r.last_present = Some(now);
}

pub fn push_sample_ms(dt_ms: f32) {
    let Ok(mut r) = ring().lock() else {
        return;
    };
    let idx = r.write_idx;
    r.samples[idx] = dt_ms;
    r.write_idx = (idx + 1) % HISTORY_LEN;
    if r.count < HISTORY_LEN {
        r.count += 1;
    }
    if dt_ms >= 50.0 {
        r.stutters_50ms = r.stutters_50ms.saturating_add(1);
    }
    if dt_ms >= 100.0 {
        r.hitches_100ms = r.hitches_100ms.saturating_add(1);
    }
    recompute_stats(&mut r);
}

pub fn update_memory(
    vram_used_mb: u32,
    vram_budget_mb: u32,
    shared_vram_mb: u32,
    ram_ws_mb: u32,
    ram_commit_mb: u32,
    pc_free_ram_mb: u32,
    pc_total_ram_mb: u32,
) {
    let Ok(mut r) = ring().lock() else {
        return;
    };
    r.snap.vram_used_mb = vram_used_mb;
    r.snap.vram_budget_mb = vram_budget_mb;
    r.snap.shared_vram_mb = shared_vram_mb;
    r.snap.ram_ws_mb = ram_ws_mb;
    r.snap.ram_commit_mb = ram_commit_mb;
    r.snap.ram_paged_mb = ram_commit_mb.saturating_sub(ram_ws_mb);
    r.snap.pc_free_ram_mb = pc_free_ram_mb;
    r.snap.pc_total_ram_mb = pc_total_ram_mb;
    r.snap.bottleneck = diagnose_bottleneck(&r.snap);
}

pub fn reset_stutter_counters() {
    if let Ok(mut r) = ring().lock() {
        r.stutters_50ms = 0;
        r.hitches_100ms = 0;
        r.snap.stutters_50ms = 0;
        r.snap.hitches_100ms = 0;
    }
}

pub fn latest() -> TelemetrySnapshot {
    ring().lock().map(|g| g.snap.clone()).unwrap_or_default()
}

fn recompute_stats(r: &mut TelemetryRing) {
    let n = r.count;
    if n == 0 {
        return;
    }
    let mut buf = [0.0f32; HISTORY_LEN];
    buf[..n].copy_from_slice(&r.samples[..n]);
    buf[..n].sort_by(|a, b| a.total_cmp(b));

    let median_ms = buf[n / 2];
    let p95_idx = ((n - 1) * 95) / 100;
    let p99_idx = ((n - 1) * 99) / 100;
    let p95_ms = buf[p95_idx];
    let p99_ms = buf[p99_idx];

    let recent_n = n.min(24);
    let mut sum = 0.0f32;
    for i in 0..recent_n {
        let idx = (r.write_idx + HISTORY_LEN - 1 - i) % HISTORY_LEN;
        sum += r.samples[idx];
    }
    let avg_ms = (sum / recent_n as f32).max(0.1);

    let take = n.min(SPARKLINE_LEN);
    let mut spark = [0.0f32; SPARKLINE_LEN];
    for i in 0..take {
        let back = take - 1 - i;
        let idx = (r.write_idx + HISTORY_LEN - 1 - back) % HISTORY_LEN;
        spark[i] = r.samples[idx];
    }

    r.snap.frame_ms = avg_ms;
    r.snap.fps = 1000.0 / avg_ms;
    r.snap.median_ms = median_ms;
    r.snap.p95_ms = p95_ms;
    r.snap.one_pct_low_fps = 1000.0 / p99_ms.max(0.1);
    r.snap.stutters_50ms = r.stutters_50ms;
    r.snap.hitches_100ms = r.hitches_100ms;
    r.snap.sparkline = spark;
    r.snap.sparkline_len = take;
    r.snap.bottleneck = diagnose_bottleneck(&r.snap);
}

/// Returns `true` only when `ram_paged_mb` (Commit - WorkingSet) actually reflects SSD paging
/// pressure under low physical RAM rather than untouched virtual heap reservations on 32-64 GB PCs.
pub fn is_ram_paging_pressure(s: &TelemetrySnapshot) -> bool {
    if s.ram_paged_mb < 4096 {
        return false;
    }
    if s.pc_total_ram_mb == 0 {
        return true;
    }
    s.pc_free_ram_mb < 4096 || (s.pc_free_ram_mb < 6144 && s.ram_paged_mb >= 6144)
}

pub fn diagnose_bottleneck(s: &TelemetrySnapshot) -> BottleneckAdvice {
    let fg_mult = crate::injector::active_framegen_multiplier().unwrap_or(1);
    diagnose_bottleneck_full(s, fg_mult, is_reflex2_active())
}

pub fn diagnose_bottleneck_with_fg(s: &TelemetrySnapshot, fg_mult: u32) -> BottleneckAdvice {
    diagnose_bottleneck_full(s, fg_mult, false)
}

pub fn diagnose_bottleneck_full(
    s: &TelemetrySnapshot,
    fg_mult: u32,
    reflex2_active: bool,
) -> BottleneckAdvice {
    let mult = fg_mult.max(1);
    let mult_f = mult as f32;
    let base_fps = s.fps / mult_f;

    let vram_ratio = if s.vram_budget_mb > 0 {
        s.vram_used_mb as f32 / s.vram_budget_mb as f32
    } else {
        0.0
    };
    if vram_ratio >= 0.94
        || s.shared_vram_mb >= 2048
        || (vram_ratio >= 0.80 && s.shared_vram_mb >= 1024)
    {
        return BottleneckAdvice {
            severity: BottleneckSeverity::Critical,
            badge: "VRAM SPILLOVER",
            detail: format!(
                "{} MB in PC RAM (VRAM {}/{} MB) — lower Texture Detail in F10 or set stream_budget",
                s.shared_vram_mb, s.vram_used_mb, s.vram_budget_mb
            ),
        };
    }

    if base_fps > 1.0 && base_fps < 15.0 {
        let detail = if mult >= 2 {
            format!(
                "{:.1} base FPS ({:.1} @ {}xFG, <15 FPS cliff) — try Series S preset or DLSS Balanced/Perf in F10",
                base_fps, s.fps, mult
            )
        } else {
            format!(
                "{:.1} FPS (<15 FPS RAGE cliff) — try Series S preset or DLSS Balanced/Perf in F10",
                s.fps
            )
        };
        return BottleneckAdvice {
            severity: BottleneckSeverity::Critical,
            badge: "BELOW 15 FPS CLIFF",
            detail,
        };
    }

    if is_ram_paging_pressure(s) {
        return BottleneckAdvice {
            severity: BottleneckSeverity::Warn,
            badge: "RAM PAGING TO SSD",
            detail: format!(
                "{} MB paged out (free RAM {} MB) — close browser/apps or enable RAM Guard",
                s.ram_paged_mb, s.pc_free_ram_mb
            ),
        };
    }

    if reflex2_active && s.fps > 1.0 && s.fps < 70.0 {
        return BottleneckAdvice {
            severity: BottleneckSeverity::Warn,
            badge: "REFLEX 2 < 70 FPS",
            detail: format!(
                "{:.1} FPS (<70 FPS floor for Frame Warp) — lower resolution/RT or switch to Reflex 1 + FG",
                s.fps
            ),
        };
    }

    if s.p95_ms * mult_f >= 75.0 && s.median_ms > 0.1 && s.p95_ms > s.median_ms * 1.75 {
        return BottleneckAdvice {
            severity: BottleneckSeverity::Warn,
            badge: "SHADER / CPU SPIKES",
            detail: format!(
                "p95 {:.1}ms vs med {:.1}ms — verify LARP_PIPELINE_WAIT_MS=3-4, Render +1, Compiler Lowest",
                s.p95_ms, s.median_ms
            ),
        };
    }

    if vram_ratio >= 0.88 || (vram_ratio >= 0.78 && s.shared_vram_mb >= 768) {
        return BottleneckAdvice {
            severity: BottleneckSeverity::Info,
            badge: "VRAM HEADROOM TIGHT",
            detail: format!(
                "VRAM {}/{} MB (shared {} MB) — enable LARP_ALIAS_SHARE=1 or drop Texture Detail -1 in F10",
                s.vram_used_mb, s.vram_budget_mb, s.shared_vram_mb
            ),
        };
    }

    BottleneckAdvice {
        severity: BottleneckSeverity::Optimal,
        badge: "OPTIMAL — SMOOTH",
        detail: if s.fps > 1.0 {
            format!(
                "{:.1} FPS (med {:.1}ms, p95 {:.1}ms, 1% low {:.1} FPS)",
                s.fps, s.median_ms, s.p95_ms, s.one_pct_low_fps
            )
        } else {
            "Larp Boost Governor & Engine Injector armed — waiting for frames".into()
        },
    }
}

#[cfg(windows)]
pub fn query_process_and_system_ram() -> (u32, u32, u32, u32) {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let mut ws_mb = 0u32;
    let mut commit_mb = 0u32;
    let mut pmc = PROCESS_MEMORY_COUNTERS_EX {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..unsafe { std::mem::zeroed() }
    };
    if unsafe {
        K32GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            pmc.cb,
        ) != 0
    } {
        ws_mb = (pmc.WorkingSetSize / (1024 * 1024)) as u32;
        commit_mb = (pmc.PrivateUsage / (1024 * 1024)) as u32;
    }

    let mut free_mb = 0u32;
    let mut total_mb = 0u32;
    let mut ms = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..unsafe { std::mem::zeroed() }
    };
    if unsafe { GlobalMemoryStatusEx(&mut ms) } != 0 {
        free_mb = (ms.ullAvailPhys / (1024 * 1024)) as u32;
        total_mb = (ms.ullTotalPhys / (1024 * 1024)) as u32;
    }

    (ws_mb, commit_mb, free_mb, total_mb)
}

#[cfg(not(windows))]
pub fn query_process_and_system_ram() -> (u32, u32, u32, u32) {
    (0, 0, 0, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bottleneck_advisor_flags_vram_cliff_and_fg_base_fps() {
        let mut s = TelemetrySnapshot::default();
        s.fps = 24.0;
        s.median_ms = 41.6;
        s.p95_ms = 48.0;
        s.vram_used_mb = 12_417;
        s.vram_budget_mb = 14_754;
        s.shared_vram_mb = 3_146;
        let b = diagnose_bottleneck_with_fg(&s, 1);
        assert_eq!(b.severity, BottleneckSeverity::Critical);
        assert_eq!(b.badge, "VRAM SPILLOVER");

        s.shared_vram_mb = 200;
        s.vram_used_mb = 9_500;
        s.fps = 24.0;
        // 24 display FPS @ 2x FG == 12 base FPS -> catches <15 FPS cliff!
        let b2 = diagnose_bottleneck_with_fg(&s, 2);
        assert_eq!(b2.badge, "BELOW 15 FPS CLIFF");
        assert!(b2.detail.contains("12.0 base FPS"));

        // 72 display FPS @ 3x FG == 24 base FPS -> healthy OPTIMAL!
        s.fps = 72.0;
        s.median_ms = 13.8;
        s.p95_ms = 15.2;
        let b3 = diagnose_bottleneck_with_fg(&s, 3);
        assert_eq!(b3.severity, BottleneckSeverity::Optimal);

        // 64 GB PC with 31.4 GB free RAM & 8.9 GB untouched commit delta MUST NOT false-alarm!
        s.ram_ws_mb = 15_770;
        s.ram_commit_mb = 24_884;
        s.ram_paged_mb = 9_114;
        s.pc_free_ram_mb = 32_154;
        s.pc_total_ram_mb = 65_536;
        assert!(!is_ram_paging_pressure(&s));
        let b4 = diagnose_bottleneck_with_fg(&s, 3);
        assert_eq!(b4.severity, BottleneckSeverity::Optimal);

        // 16 GB PC with only 2.5 GB free RAM & 5 GB paged out MUST still warn!
        s.ram_paged_mb = 5_120;
        s.pc_free_ram_mb = 2_560;
        s.pc_total_ram_mb = 16_384;
        assert!(is_ram_paging_pressure(&s));
        let b5 = diagnose_bottleneck_with_fg(&s, 1);
        assert_eq!(b5.badge, "RAM PAGING TO SSD");

        // Reflex 2 warns below 70 FPS and clears to OPTIMAL at >= 70 FPS.
        s.ram_paged_mb = 512;
        s.pc_free_ram_mb = 20_000;
        s.fps = 64.0;
        s.median_ms = 15.6;
        s.p95_ms = 18.0;
        let b6 = diagnose_bottleneck_full(&s, 1, true);
        assert_eq!(b6.severity, BottleneckSeverity::Warn);
        assert_eq!(b6.badge, "REFLEX 2 < 70 FPS");
        s.fps = 88.0;
        let b7 = diagnose_bottleneck_full(&s, 1, true);
        assert_eq!(b7.severity, BottleneckSeverity::Optimal);
    }
}
