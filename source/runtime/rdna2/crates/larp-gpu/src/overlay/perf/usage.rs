//! Collect Windows counters away from the frame and presentation threads.
use super::{Size, size};
use std::{
    collections::HashMap,
    ptr,
    sync::Mutex,
    time::{Duration, Instant},
};
use windows_sys::Win32::System::Performance::*;

#[derive(Default, Clone, Copy)]
pub(super) struct Usage {
    pub cpu: Option<f64>,
    pub gpu: Option<f64>,
    hot: Option<f64>,
}

impl Usage {
    pub fn limit(self, fps: f64, cap: Option<f64>, queue: f32) -> &'static str {
        if !fps.is_finite() {
            return "Sampling";
        }
        if cap.is_some_and(|c| fps >= c * 0.975 && fps <= c * 1.025) {
            return "Frame cap";
        }
        let gpu = self.gpu.is_some_and(|n| n >= 94.0) || queue >= 95.0;
        let cpu = self.cpu.is_some_and(|n| n >= 90.0) || self.hot.is_some_and(|n| n >= 95.0);
        if gpu && cpu {
            "CPU + GPU"
        } else if gpu {
            "GPU"
        } else if cpu && self.gpu.is_some_and(|n| n < 88.0) {
            "CPU"
        } else {
            "Unclear"
        }
    }
}

static LAST: Mutex<Option<(Instant, Usage)>> = Mutex::new(None);
static WORKER: Mutex<Option<std::thread::Thread>> = Mutex::new(None);

pub(super) fn stop() {
    if let Some(t) = WORKER.lock().unwrap_or_else(|e| e.into_inner()).take() {
        t.unpark();
    }
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub(super) fn start(epoch: u32) {
    if let Some(host) = crate::host::host() {
        // SAFETY: live D3D12 device. Only the adapter identity leaves this thread.
        let id = unsafe { host.device.GetAdapterLuid() };
        let key = format!(
            "_luid_0x{:08x}_0x{:08x}_phys_",
            id.HighPart as u32, id.LowPart
        );
        if let Ok(worker) = std::thread::Builder::new()
            .name("YAO tracker".into())
            .spawn(move || sample(&key, epoch))
        {
            *WORKER.lock().unwrap_or_else(|e| e.into_inner()) = Some(worker.thread().clone());
        }
    }
}

pub(super) fn latest() -> Usage {
    LAST.try_lock()
        .ok()
        .and_then(|g| *g)
        .filter(|(at, _)| at.elapsed() < Duration::from_millis(2500))
        .map(|s| s.1)
        .unwrap_or_default()
}

struct Query(PDH_HQUERY);
impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: the query and its counters belong solely to this worker.
        unsafe {
            PdhCloseQuery(self.0);
        }
    }
}

fn sample(key: &str, epoch: u32) {
    let active = || size() == Size::Medium && super::toggles() == epoch;
    if !active() {
        return;
    }
    let mut q = ptr::null_mut();
    // SAFETY: local real-time source, writable output handle.
    if unsafe { PdhOpenQueryW(ptr::null(), 0, &mut q) } != 0 || q.is_null() {
        return;
    }
    let query = Query(q);
    let add = |path: &str| {
        let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let mut h = ptr::null_mut();
        // SAFETY: live query and NUL-terminated path.
        (unsafe { PdhAddEnglishCounterW(query.0, wide.as_ptr(), 0, &mut h) } == 0 && !h.is_null())
            .then_some(h)
    };
    let cpu = add(r"\Processor(*)\% Processor Time");
    let gpu = add(r"\GPU Engine(*)\Utilization Percentage");
    let mut primed = false;
    while active() {
        // SAFETY: query lives on this thread throughout the loop.
        if unsafe { PdhCollectQueryData(query.0) } != 0 {
            break;
        }
        if primed {
            let u = combine(key, array(cpu), array(gpu));
            let mut latest = LAST.lock().unwrap_or_else(|e| e.into_inner());
            if active() {
                *latest = Some((Instant::now(), u));
            }
        }
        primed = true;
        std::thread::park_timeout(Duration::from_secs(1));
    }
}

fn array(h: Option<PDH_HCOUNTER>) -> Vec<(String, f64)> {
    let mut data = Vec::new();
    let Some(h) = h else { return data };
    let (mut bytes, mut n) = (0, 0);
    // SAFETY: query the byte count first. Storage is aligned for PDH
    // values and includes the trailing instance names. On churn, retry next tick.
    if unsafe {
        PdhGetFormattedCounterArrayW(h, PDH_FMT_DOUBLE, &mut bytes, &mut n, ptr::null_mut())
    } != PDH_MORE_DATA
        || !(1..=8_388_608).contains(&bytes)
    {
        return data;
    }
    let mut buf = vec![0u64; (bytes as usize).div_ceil(8)];
    let base = buf.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    // SAFETY: the buffer holds at least the supplied byte count.
    if unsafe { PdhGetFormattedCounterArrayW(h, PDH_FMT_DOUBLE, &mut bytes, &mut n, base) } != 0
        || bytes as usize > buf.len() * 8
        || n as usize > bytes as usize / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()
    {
        return data;
    }
    for i in 0..n as usize {
        // SAFETY: validated item count and PDH_FMT_DOUBLE above.
        let item = unsafe { base.add(i).read() };
        if !matches!(
            item.FmtValue.CStatus,
            PDH_CSTATUS_NEW_DATA | PDH_CSTATUS_VALID_DATA
        ) {
            continue;
        }
        let Some(pos) = (item.szName as usize).checked_sub(base as usize) else {
            continue;
        };
        if pos >= bytes as usize || pos % 2 != 0 {
            continue;
        }
        // SAFETY: bounded to the string storage in the same buffer.
        let name = unsafe {
            std::slice::from_raw_parts(base.cast::<u16>().add(pos / 2), (bytes as usize - pos) / 2)
        };
        let Some(end) = name.iter().take(512).position(|v| *v == 0) else {
            continue;
        };
        // SAFETY: requested doubles for the validated counter values.
        let value = unsafe { item.FmtValue.Anonymous.doubleValue };
        if value.is_finite() && value >= 0.0 {
            data.push((
                String::from_utf16_lossy(&name[..end]).to_ascii_lowercase(),
                value.min(100.0),
            ));
        }
    }
    data
}

fn combine(key: &str, cpu: Vec<(String, f64)>, gpu: Vec<(String, f64)>) -> Usage {
    let mut out = Usage::default();
    let mut engines = HashMap::new();
    for (name, v) in gpu {
        if let Some((_, engine)) = name.split_once(key)
            && let Some((idx, _)) = engine.split_once("_engtype_")
        {
            *engines.entry(idx.to_owned()).or_insert(0.0) += v;
        }
    }
    out.gpu = engines.into_values().reduce(f64::max).map(|v| v.min(100.0));
    let mut sum = 0.0;
    let mut n = 0;
    for (name, v) in cpu {
        if name == "_total" {
            out.cpu = Some(v);
        } else if name.parse::<u32>().is_ok() {
            sum += v;
            n += 1;
            out.hot = Some(out.hot.unwrap_or(0.0).max(v));
        }
    }
    if n > 0 && out.cpu.is_none() {
        out.cpu = Some(sum / f64::from(n));
    }
    out
}

#[test]
fn usage_groups_by_adapter_and_engine() {
    let u = combine(
        "_gpu_",
        vec![("0".into(), 96.0), ("1".into(), 12.0)],
        vec![
            ("a_gpu_0_eng_0_engtype_3d".into(), 52.0),
            ("b_gpu_0_eng_0_engtype_3d".into(), 18.0),
            ("b_gpu_0_eng_1_engtype_copy".into(), 14.0),
            ("c_other_0_eng_0_engtype_3d".into(), 99.0),
        ],
    );
    assert_eq!((u.cpu, u.gpu), (Some(54.0), Some(70.0)));
    assert_eq!(u.limit(30.0, Some(30.0), 70.0), "Frame cap");
    assert_eq!(u.limit(24.0, Some(30.0), 70.0), "CPU");
    assert_eq!(Usage::default().limit(20.0, None, 99.0), "GPU");
    assert_eq!(Usage::default().limit(20.0, None, f32::NAN), "Unclear");
}
