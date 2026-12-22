//! Opt-in recovery. No GPU waits and no file I/O on the rendering thread.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

const SECOND: Duration = Duration::from_secs(1);
const COOLDOWN: Duration = Duration::from_secs(30);
const AUTO_INTERVAL: Duration = Duration::from_secs(300);
const MIB: u64 = 1 << 20;

pub(crate) fn start() {
    static START: std::sync::Once = std::sync::Once::new();
    START.call_once(|| {
        if enabled("YAO_GPU_RECOVERY") {
            if let Err(error) = std::thread::Builder::new()
                .name("yao-recovery".into())
                .spawn(worker)
            {
                tracing::warn!(%error, "YAO GPU recovery unavailable");
            }
        }
    });
}

fn enabled(name: &str) -> bool {
    std::env::var(name).as_deref() == Ok("1")
}

fn hotkey(value: &str, keys: &crate::hotkeys::Hotkeys) -> Option<u8> {
    let vk = if let Some(hex) = value.strip_prefix("0x") {
        u8::from_str_radix(hex, 16).ok()?
    } else {
        let n = value.strip_prefix('F')?.parse::<u8>().ok()?;
        if !(1..=24).contains(&n) {
            return None;
        }
        n + 0x6f
    };
    let taken = [
        keys.settings,
        keys.performance,
        keys.perspective,
        keys.cursor,
        keys.vehicle_camera,
        keys.on_foot,
    ];
    ((7..=254).contains(&vk) && !taken.contains(&vk)).then_some(vk)
}

fn foreground() -> bool {
    let mut pid = 0;
    // SAFETY: query only, pid is writable for this call.
    unsafe {
        let window = GetForegroundWindow();
        !window.is_invalid()
            && GetWindowThreadProcessId(window, Some(&mut pid)) != 0
            && pid == std::process::id()
    }
}

fn edge(armed: &mut bool, focused: bool, down: bool) -> bool {
    let pressed = focused && down && *armed;
    *armed = focused && !down;
    pressed
}

// A test harness writes a positive, increasing decimal id by atomic rename.
// No path is modified. Files present at startup are treated as stale.
fn request(path: &Path) -> Option<u64> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let mut value = String::new();
    file.take(33).read_to_string(&mut value).ok()?;
    (value.len() <= 32)
        .then(|| value.trim().parse().ok())
        .flatten()
}

fn memory() -> Option<(u64, u64)> {
    let [local, _] = crate::host::host_if_initialized()?.video_memory_groups()?;
    Some((local[0], local[1]))
}

fn pressure(sample: Option<(u64, u64)>) -> bool {
    sample.is_some_and(|(budget, used)| budget > 0 && used.saturating_sub(budget) >= 128 * MIB)
}

fn remaining(last: Option<Instant>, now: Instant) -> Duration {
    last.map_or(Duration::ZERO, |t| {
        COOLDOWN.saturating_sub(now.saturating_duration_since(t))
    })
}

fn worker() {
    let key = hotkey(
        &std::env::var("YAO_GPU_RECOVERY_KEY").unwrap_or_else(|_| "F11".into()),
        crate::hotkeys::get(),
    );
    if key.is_none() {
        tracing::warn!("YAO GPU recovery invalid or conflicting hotkey, key disabled");
    }
    let path = std::env::var_os("YAO_GPU_RECOVERY_REQUEST")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    let mut seen = path.as_deref().and_then(request).unwrap_or_default();
    let auto = enabled("YAO_GPU_RECOVERY_AUTO");
    tracing::info!(
        "YAO GPU recovery ready vk={} auto={auto} benchmark={} initial_id={seen}",
        key.unwrap_or(0),
        path.is_some()
    );
    let mut armed = false;
    let mut last = None;
    let mut high_since = None;
    let mut next_auto = Instant::now();
    let mut next_check = next_auto;
    let mut next_file = next_auto;
    let mut notice: Option<(u64, Instant)> = None;
    loop {
        std::thread::sleep(Duration::from_millis(25));
        let now = Instant::now();
        if let Some((number, until)) = notice
            && now >= until
        {
            crate::overlay::recovery_hide(number);
            notice = None;
        }
        let focused = foreground();
        // SAFETY: plain key state query.
        let down = focused && key.is_some_and(|vk| unsafe { GetAsyncKeyState(i32::from(vk)) } < 0);
        let pressed = edge(&mut armed, focused, down);
        let mut automatic = false;
        if !focused {
            high_since = None;
        } else if auto && now >= next_auto && now >= next_check {
            next_check = now + SECOND;
            if pressure(memory()) {
                automatic = now.duration_since(*high_since.get_or_insert(now)) >= COOLDOWN;
            } else {
                high_since = None;
            }
        }
        let mut id = 0;
        if now >= next_file {
            next_file = now + Duration::from_millis(250);
            if let Some(found) = path.as_deref().and_then(request).filter(|&n| n > seen) {
                seen = found;
                id = found;
            }
        }
        let source = if id != 0 {
            "file"
        } else if pressed {
            "key"
        } else if automatic {
            "auto"
        } else {
            continue;
        };
        let wait = remaining(last, now);
        let text = if !wait.is_zero() {
            let seconds = wait.as_secs_f64().ceil() as u64;
            tracing::info!(
                "YAO GPU recovery cooldown request_id={id} source={source} remaining_s={seconds}"
            );
            format!("GPU recovery available in {seconds}s")
        } else {
            high_since = None;
            next_auto = now + AUTO_INTERVAL;
            // Auto never evicts reusable mips. Skip the notice and manual cooldown on a miss.
            let result = recover(id, source);
            if result.is_none() {
                continue;
            }
            last = Some(Instant::now());
            result.unwrap_or_default()
        };
        if let Some((number, _)) = notice.take() {
            crate::overlay::recovery_hide(number);
        }
        if let Some(number) = crate::overlay::recovery_notice(text) {
            notice = Some((number, Instant::now() + 4 * SECOND));
        }
        tracing::info!(
            "YAO GPU recovery notification request_id={id} queued={}",
            notice.is_some()
        );
    }
}

static DECODER_TRIM: std::sync::OnceLock<fn() -> usize> = std::sync::OnceLock::new();

/// Hook installed before the title starts. Returns idle host capacity released.
pub fn register_idle_decoder_trim(trim: fn() -> usize) {
    let _ = DECODER_TRIM.set(trim);
}

fn manual_trim(source: &str, hook: Option<fn() -> usize>) -> usize {
    if matches!(source, "key" | "file") {
        hook.map_or(0, |f| f())
    } else {
        0
    }
}

#[test]
fn runtime78_automatic_never_trims_decoder_storage() {
    for src in ["key", "file"] {
        assert_eq!(manual_trim(src, Some(|| 42)), 42);
        assert_eq!(manual_trim(src, None), 0);
    }
    assert_eq!(manual_trim("auto", Some(|| panic!())), 0);
}

fn recover(id: u64, source: &str) -> Option<String> {
    let start = Instant::now();
    let (budget, before) = memory().unwrap_or_default();
    let capacity = || crate::hostmem::now().total(crate::hostmem::Place::Card);
    let tracked = capacity();
    let kept = crate::mips::kept_bytes();
    let heap_bytes = crate::heaps::recovery_spares();
    let mut mip_bytes = 0;
    if source != "auto" {
        let mut cutoff = None;
        for _ in 0..128 {
            let (bytes, more) = crate::mips::recovery_batch(&mut cutoff);
            mip_bytes += bytes;
            if !more || start.elapsed() >= Duration::from_millis(500) {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    let decoder = manual_trim(source, DECODER_TRIM.get().copied());
    let kept_after = crate::mips::kept_bytes();
    let tracked_after = capacity();
    let (_, after) = memory().unwrap_or_default();
    let us = start.elapsed().as_micros();
    tracing::info!(
        "YAO GPU recovery complete request_id={id} source={source} heap_bytes={heap_bytes} mip_bytes={mip_bytes} idle_decoder_bytes={decoder} kept_before={kept} kept_after={kept_after} tracked_before={tracked} tracked_after={tracked_after} local_before={before} local_after={after} budget={budget} elapsed_us={us}"
    );
    if source == "auto" && heap_bytes == 0 {
        return None;
    }
    if source != "auto" {
        return Some(format!(
            "Runtime Refresh - heaps {:.1} MiB, mips {:.1} MiB, decoder {:.1} MiB",
            heap_bytes as f64 / MIB as f64,
            mip_bytes as f64 / MIB as f64,
            decoder as f64 / MIB as f64,
        ));
    }
    Some(if heap_bytes == 0 && mip_bytes == 0 {
        "GPU recovery - no idle memory available".into()
    } else {
        format!(
            "GPU recovery - {} MiB spare heaps released, {:.1} MiB cache evicted",
            heap_bytes / MIB,
            mip_bytes as f64 / MIB as f64
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_edge_requires_focused_release() {
        let mut armed = false;
        for (focused, down, wanted) in [
            (true, true, false),
            (true, false, false),
            (true, true, true),
            (true, true, false),
            (false, false, false),
            (true, true, false),
        ] {
            assert_eq!(edge(&mut armed, focused, down), wanted);
        }
    }

    #[test]
    fn recovery_pressure_and_cooldown() {
        assert!(!pressure(None));
        assert!(!pressure(Some((0, 512 * MIB))));
        assert!(!pressure(Some((MIB, 129 * MIB - 1))));
        assert!(pressure(Some((MIB, 129 * MIB))));
        let start = Instant::now();
        assert_eq!(remaining(None, start), Duration::ZERO);
        assert_eq!(remaining(Some(start), start + 29 * SECOND), SECOND);
        assert_eq!(remaining(Some(start), start + 30 * SECOND), Duration::ZERO);
    }

    #[test]
    fn recovery_hotkeys() {
        let keys = crate::hotkeys::Hotkeys {
            settings: 0x79,
            performance: 0x78,
            perspective: 0x76,
            cursor: 0x75,
            vehicle_camera: 0x77,
            on_foot: 0x74,
        };
        assert_eq!(hotkey("F11", &keys), Some(0x7a));
        assert_eq!(hotkey("0x7a", &keys), Some(0x7a));
        for bad in ["F9", "F0", "F25", "0x79", "0x00", "0xFF", "junk"] {
            assert_eq!(hotkey(bad, &keys), None);
        }
    }
}
