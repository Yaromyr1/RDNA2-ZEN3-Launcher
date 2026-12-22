//! The YAO performance tracker. The configurable tracker hotkey cycles detailed, compact, off.
//! The corner samplers and compositor remain separate from the settings and loading cards.
//! Hidden does not collect timing samples; detailed refreshes at 250 ms and compact at 500 ms.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

mod usage;

/// The panel's size: off, small or medium.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Off = 0,
    Small = 1,
    Medium = 2,
}

impl Size {
    pub fn of(n: u32) -> Size {
        match n % 3 {
            1 => Size::Small,
            2 => Size::Medium,
            _ => Size::Off,
        }
    }
}

// UI option discriminants are part of the saved settings contract. Hotkey order is separate.
fn cycle_slot(size: Size) -> u32 {
    match size {
        Size::Off => 0,
        Size::Medium => 1,
        Size::Small => 2,
    }
}

fn cycle_size(n: u32) -> Size {
    match n % 3 {
        1 => Size::Medium,
        2 => Size::Small,
        _ => Size::Off,
    }
}

/// The current hotkey cycle position including completed cycles.
/// [`UNREAD`] until the environment was read.
static TOGGLES: AtomicU32 = AtomicU32::new(UNREAD);
const UNREAD: u32 = u32::MAX;

/// [`TOGGLES`], read from the environment the first time.
fn toggles() -> u32 {
    let t = TOGGLES.load(Ordering::Acquire);
    if t != UNREAD {
        return t;
    }
    let start = match std::env::var("LARP_PERF_OVERLAY").unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "" | "0" | "off" => Size::Off,
        "mini" | "small" => Size::Small,
        _ => Size::Medium,
    };
    let _ = TOGGLES.compare_exchange(UNREAD, cycle_slot(start), Ordering::AcqRel, Ordering::Acquire);
    TOGGLES.load(Ordering::Acquire)
}

/// The panel's size now.
pub fn size() -> Size {
    cycle_size(toggles())
}

/// Whether F9 is held, as last seen.
static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// F9 seen held or not (by the title's input or by [`poll_key`]): a press shows the next size.
pub fn key(held: bool) {
    if HELD.swap(held, Ordering::AcqRel) != held && held {
        toggle();
    }
}

/// F9 read while the game's window has the focus, at most every [`POLL_EVERY_MS`]: the title does not
/// poll its input at every moment (at the start, while it loads), and a press then was lost. (A
/// press is held for longer than that, and the queries are system calls: not made at each present.)
fn poll_key() {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + 1;
    let last = LAST.load(Ordering::Relaxed);
    if last != 0 && now - last < POLL_EVERY_MS {
        return;
    }
    LAST.store(now, Ordering::Relaxed);
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0u32;
    // SAFETY: plain queries of the foreground window and the key's state.
    let ours = unsafe {
        let window = GetForegroundWindow();
        !window.is_invalid() && GetWindowThreadProcessId(window, Some(&mut pid)) != 0 && pid == std::process::id()
    };
    if ours {
        // SAFETY: as above.
        key(unsafe { GetAsyncKeyState(i32::from(crate::hotkeys::get().performance)) } as u16 & 0x8000 != 0);
    }
}

/// The time between two readings of F9 by [`poll_key`].
const POLL_EVERY_MS: u64 = 50;

/// The next size: detailed, minimal, off, and detailed again.
pub fn toggle() {
    toggles();
    // Under the sampler's lock, so that a panel being made as it is hidden
    // is not shown after.
    let mut sampler = sampler::lock();
    *sampler = None;
    let now = cycle_size(TOGGLES.fetch_add(1, Ordering::AcqRel).wrapping_add(1));
    reset_view();
    super::painted::sized(now);
    // Clear the previous form, even when switching to another visible form.
    super::hide_corner();
}

/// Shows the panel at `size` from now on (the settings menu): as F9 would after enough presses.
pub fn set_size(size: Size) {
    let mut sampler = sampler::lock();
    let t = toggles();
    let ahead = (cycle_slot(size) + 3 - t % 3) % 3;
    if ahead == 0 {
        return;
    }
    *sampler=None;
    TOGGLES.store(t.wrapping_add(ahead), Ordering::Release);
    reset_view();
    super::painted::sized(size);
    super::hide_corner();
}

/// Sessions of the panel so far: one more each time it shows after being off, so that its history
/// starts anew then but not from size to size.
fn session(t: u32) -> u32 {
    // Each round of three presses is one session; the start size counts as the first round's.
    t / 3
}

/// Frame generation now: frames shown for each of the title's (0: off), its name, whether it is
/// AMD's (one added to each), and whether Streamline presents the generated frames (our presents
/// then count only the title's).
pub(super) fn generation() -> (u32, &'static str, bool, bool) {
    if crate::slfg::live() {
        let n = crate::slfg::shown_per_frame();
        return if n > 1 { (n, "DLSS", false, true) } else { (0, "", false, true) };
    }
    match crate::dlssfg::running() {
        Some(g) => (
            crate::dlssfg::generated_each() + 1,
            g.name(),
            matches!(g, crate::dlssfg::Generator::Fsr | crate::dlssfg::Generator::Ditto),
            false,
        ),
        None => (0, "", false, false),
    }
}

use std::{collections::VecDeque, sync::Mutex, time::Instant};

#[derive(Default)]
struct History {
    mode: (u32, bool, u32),
    last: Option<Instant>,
    samples: VecDeque<(f32, bool)>,
    ms: f64,
}

static HISTORY: Mutex<Option<History>> = Mutex::new(None);

fn mode() -> (u32, bool, u32) {
    let (times, _, _, external) = generation();
    (times, external, toggles())
}

fn reset_view() {
    usage::stop();
    *HISTORY.lock().unwrap_or_else(|e|e.into_inner())=None;
    BUSY.store(u32::MAX,Ordering::Relaxed);
    COPIED.store(u32::MAX,Ordering::Relaxed);
}

pub(crate) fn presented(insert: bool) {
    if size() == Size::Off { return; }
    let mut guard = HISTORY.lock().unwrap_or_else(|e| e.into_inner());
    let route=mode();
    if cycle_size(route.2) != Size::Off {
        guard.get_or_insert_with(History::default).push(Instant::now(), insert, route);
    }
}

impl History {
    fn push(&mut self, at: Instant, insert: bool, route: (u32,bool,u32)) {
        if route != self.mode {
            *self = History { mode: route, ..Default::default() };
        }
        if let Some(t) = self.last.replace(at) {
            let dt = at.duration_since(t).as_secs_f32() * 1000.0;
            self.ms += f64::from(dt);
            self.samples.push_back((dt, insert));
            while self.ms > 15_000.0 || self.samples.len() > 32768 {
                self.ms -= f64::from(self.samples.pop_front().unwrap().0);
            }
        }
    }

    fn rates(&self) -> super::tracker::Rates {
        use super::tracker::{FgRate, Rates};
        let mut ms = 0.0;
        let (mut real, mut generated) = (0,0);
        for &(dt, insert) in self.samples.iter().rev() {
            if ms >= 999.99 {break;}
            ms += f64::from(dt);
            if insert { generated += 1; } else { real += 1; }
        }
        if ms < 100.0 {return Rates::pending();}
        let hz = 1000.0 / ms;
        let fps = hz * f64::from(real);
        let fg = match self.mode {
            (0 | 1, ..) => FgRate::Off,
            (times,true,_) => FgRate::Estimated(fps * f64::from(times-1)),
            _ => FgRate::Presented(hz * f64::from(generated)),
        };
        let low = if self.mode.1 && self.mode.0 > 1 {None} else {
            frame_lows(self.samples.iter().map(|s| s.0)).map(|l| 1000.0 / f64::from(l[0]))
        };
        Rates {fps,fg,low}
    }
}

pub(super) fn rates() -> super::tracker::Rates {
    let guard = HISTORY.lock().unwrap_or_else(|e| e.into_inner());
    guard.as_ref().filter(|s| s.mode == mode()).map_or_else(super::tracker::Rates::pending, History::rates)
}

#[test]
fn tracker_counts_successful_inserts_and_output_lows() {
    let mut h = History::default();
    let mut t = Instant::now();
    for i in 0..=120 {
        h.push(t,i%5==0,(3,false,1));
        t += std::time::Duration::from_nanos(33_333_333);
    }
    let r = h.rates();
    assert_eq!((r.fps.round() as i32, r.fg.label(), r.total()),(24,"6".into(),"30".into()));
    assert_eq!(r.low.unwrap().round(),30.0);
    h.push(t,false,(2,false,1));
    assert_eq!(h.rates().total(),"--");
    for _ in 0..100 {
        t += std::time::Duration::from_millis(40);
        h.push(t,false,(2,false,1));
    }
    assert_eq!(h.rates().fg.label(),"0");
    assert_eq!(h.rates().total(),"25");
}


/// The frame line's figures of its last second, as f32 bits (NaN before
/// the first): the card's busy share in percent (NaN too while it is not
/// known), and the megabytes of title memory a frame copied.
static BUSY: AtomicU32 = AtomicU32::new(u32::MAX);
static COPIED: AtomicU32 = AtomicU32::new(u32::MAX);

/// The frame line's figures of the second just counted (`host`'s meter).
pub(crate) fn second(busy_percent: Option<f64>, copied_mb: f64) {
    if size()!=Size::Medium {return;}
    BUSY.store(
        (busy_percent.unwrap_or(f64::NAN) as f32).to_bits(),
        Ordering::Relaxed,
    );
    COPIED.store((copied_mb as f32).to_bits(), Ordering::Relaxed);
}

pub(crate) use sampler::frame;

/// Frame times (ms) for the 1% low, 0.1% low, and longest frame. Both F9
/// panels use the mean duration of the slowest fraction of title frames.
pub(super) fn frame_lows(times: impl ExactSizeIterator<Item = f32>) -> Option<[f32; 3]> {
    let count = times.len();
    if count < 100 {
        return None;
    }
    let mut samples: Vec<_> = times.collect();
    let one = count.div_ceil(100);
    let tenth = count.div_ceil(1000);
    let descending = |a: &f32, b: &f32| b.total_cmp(a);
    samples.select_nth_unstable_by(one - 1, descending);
    let tail = &mut samples[..one];
    tail.sort_unstable_by(descending);
    Some([tail.iter().sum::<f32>() / one as f32, tail[..tenth].iter().sum::<f32>() / tenth as f32, tail[0]])
}

#[cfg(test)]
#[test]
fn frame_lows_match_the_sorted_tail_across_cutoffs_and_ties() {
    for n in [0usize, 99, 100, 101, 200, 999, 1000, 1001, 3600] {
        let mut times: Vec<_> = (0..n).map(|i| (i * 37 % 53 + 5) as f32).collect();
        let got = frame_lows(times.iter().copied());
        if n < 100 {
            assert_eq!(got, None);
            continue;
        }
        times.sort_by(|a, b| b.total_cmp(a));
        let mean = |k: usize| times[..k].iter().sum::<f32>() / k as f32;
        assert_eq!(got, Some([mean(n.div_ceil(100)), mean(n.div_ceil(1000)), times[0]]));
    }
}

#[cfg(test)]
#[test]
fn tracker_hotkey_order_preserves_saved_menu_indices() {
    assert_eq!([Size::of(0), Size::of(1), Size::of(2)], [Size::Off, Size::Small, Size::Medium]);
    assert_eq!((0..7).map(cycle_size).collect::<Vec<_>>(),
        [Size::Off, Size::Medium, Size::Small, Size::Off, Size::Medium, Size::Small, Size::Off]);
    for n in [Size::Off, Size::Small, Size::Medium] {
        assert_eq!(cycle_size(cycle_slot(n)), n);
    }
}

mod sampler {
    use std::collections::VecDeque;
    use std::sync::{Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    use super::super::{Band, Panel, Row, Span, Tone, tracker};
    use crate::hostmem::{Place, Pool};
    use super::{BUSY, COPIED, Ordering, Size, TOGGLES, cycle_size, session, toggles};

    /// The panel's width in characters with English labels: its values are
    /// laid against it, and [`Panel::fit`] widens the panel when a
    /// translated label needs more. The graph has a bar for each three
    /// pixels of the width before scaling ([`graph`] frames).
    const COLUMNS: u16 = 30;
    /// The frames the graph has bars for at a panel `columns` wide.
    fn graph(columns: u16) -> usize {
        usize::from(columns) * 4
    }
    /// How often the panel is made anew.
    const REFRESH: Duration = Duration::from_millis(250);
    /// The frames the lows and the longest frame are of: the last 15 seconds.
    const LOWS_OVER_MS: f32 = 15_000.0;
    /// What the panel is made from, kept while it shows.
    pub(super) struct Sampler {
        /// The [`session`] it was started in: shown again, it starts anew.
        session: u32,
        last: Instant,
        /// The last frames' times, milliseconds, oldest first.
        times: VecDeque<f32>,
        /// The times of the last [`LOWS_OVER_MS`] of frames, oldest first,
        /// and their sum.
        minute: VecDeque<f32>,
        minute_ms: f32,
        refreshed: Option<Instant>,
        /// The widest the panel was made while it shows: it does not
        /// narrow again as a row comes and goes or a figure loses a digit,
        /// which would move every value at the refresh.
        columns: u16,
    }

    static SAMPLER: Mutex<Option<Sampler>> = Mutex::new(None);

    pub(super) fn lock() -> MutexGuard<'static, Option<Sampler>> {
        SAMPLER.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// One of the title's frames reached the host's present (on either
    /// path).
    pub(crate) fn frame() {
        super::poll_key();
        let size = cycle_size(toggles());
        if size == Size::Off {
            return;
        }
        if size == Size::Small {
            // (The small panel is painted: its record is `painted`'s.)
            super::super::painted::frame();
            return;
        }
        let mut held = lock();
        let t = TOGGLES.load(Ordering::Acquire);
        if cycle_size(t) != Size::Medium {
            return;
        }
        let now = Instant::now();
        if held.as_ref().is_none_or(|s| s.session != session(t)) {
            super::usage::start(t);
            *held = Some(Sampler {
                session: session(t),
                last: now,
                times: VecDeque::with_capacity(graph(COLUMNS) + 1),
                minute: VecDeque::new(),
                minute_ms: 0.0,
                refreshed: None,
                columns: COLUMNS,
            });
        }
        let s = held.as_mut().expect("made above");
        if s.refreshed.is_some() {
            let ms = now.duration_since(s.last).as_secs_f32() * 1000.0;
            s.times.push_back(ms);
            while s.times.len() > graph(s.columns) {
                s.times.pop_front();
            }
            s.minute.push_back(ms);
            s.minute_ms += ms;
            while s.minute.len() > 1 && s.minute_ms - s.minute[0] >= LOWS_OVER_MS {
                s.minute_ms -= s.minute.pop_front().unwrap_or(0.0);
            }
        }
        s.last = now;
        if s.refreshed.is_some_and(|at| now.duration_since(at) < REFRESH) {
            return;
        }
        s.refreshed = Some(now);
        let panel = s.panel().fit(s.columns);
        s.columns = panel.columns;
        super::super::show_in_corner(panel);
    }

    fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
        Span {
            column,
            text: text.into(),
            tone,
        }
    }

    /// A span that ends at the panel's right edge.
    fn right(text: impl Into<String>, tone: Tone) -> Span {
        let text = text.into();
        span(COLUMNS.saturating_sub(larp_core::i18n::display_width(&text) as u16), text, tone)
    }

    /// A row of a label at the left and its value at the right.
    fn line(label: &str, value: impl Into<String>, tone: Tone) -> Row {
        Row {
            band: Band::Plain,
            spans: vec![span(0, label, Tone::Dim), right(value, tone)],
        }
    }

    /// A frame time as the rate it makes and itself, in the columns every
    /// such row shares: "<rate> fps  <time> ms", the time with a decimal
    /// under 100 ms.
    fn rate_and_time(ms: f32) -> String {
        let time = if ms < 99.95 { format!("{ms:.1}") } else { format!("{ms:.0}") };
        format!("{:>3.0} fps {time:>6} ms", 1000.0 / ms.max(0.001))
    }

    fn gb(bytes: u64) -> f64 {
        bytes as f64 / f64::from(1u32 << 30)
    }

    /// A size as the pools' rows give it: GB with a decimal from 1 GB on,
    /// else MB.
    fn size(bytes: u64) -> String {
        if bytes >= 1 << 30 { format!("{:.1} GB", gb(bytes)) } else { format!("{} MB", bytes >> 20) }
    }

    /// A pool's colour, distinct from the others' on the panel's dark
    /// ground.
    fn colour(pool: Pool) -> [u8; 3] {
        match pool {
            Pool::Streamed => [86, 156, 255],
            Pool::Textures => [255, 146, 72],
            Pool::Copies => [96, 206, 124],
            Pool::FedHeap => [236, 206, 76],
            Pool::Geometry => [184, 124, 255],
            Pool::RayTracing => [255, 98, 124],
            Pool::Bind => [80, 214, 214],
            Pool::FrameGen => [244, 124, 206],
            Pool::Sharpen => [140, 232, 176],
            Pool::Upload => [168, 196, 92],
            Pool::ReadBack => [204, 164, 126],
            Pool::Diagnostics => [164, 164, 196],
            Pool::AliasPool => [226, 232, 120],
        }
    }

    /// The free space of the layer's heaps, what is under [`ROW_LEAST`]
    /// together, and the card's memory no pool names.
    const FREE: [u8; 3] = [112, 132, 162];
    const OTHER: [u8; 3] = [136, 140, 150];
    const UNNAMED: [u8; 3] = [84, 92, 110];

    /// A pool with less than this on the card has no row of its own.
    const ROW_LEAST: u64 = 64 << 20;

    /// The card's memory by the layer's pools, under the `VRAM` row: a bar
    /// of the pools and the free space of the layer's heaps stacked,
    /// largest first, and the memory no pool names after them, on a scale
    /// whose whole width is the larger of `budget` and `used` (or of what
    /// the pools hold), with a mark at the budget; then, largest first, a
    /// row for each of these of [`ROW_LEAST`] or more, its name in its
    /// colour and its size, with a bar of its share of the same scale
    /// under it; the smaller ones, whatever they are, in one row.
    fn memory(rows: &mut Vec<Row>, budget: u64, used: u64) {
        let a = crate::hostmem::now();
        let mut parts: Vec<(&str, u64, [u8; 3])> =
            a.largest(Place::Card).into_iter().map(|(p, bytes)| (p.name(), bytes, colour(p))).collect();
        if a.free[Place::Card as usize] > 0 {
            parts.push((larp_core::i18n::text("perf.heaps_free"), a.free[Place::Card as usize], FREE));
        }
        parts.sort_by_key(|&(_, bytes, _)| std::cmp::Reverse(bytes));
        let named = a.total(Place::Card);
        let unnamed = used.saturating_sub(named);
        let scale = budget.max(used).max(named).max(1);
        let share = |bytes: u64| (u128::from(bytes) * u128::from(u16::MAX) / u128::from(scale)) as u16;
        let meter = |parts: Vec<(u16, [u8; 3])>, mark: Option<u16>, thick: u8| Row {
            band: Band::Meter { parts, mark, thick },
            spans: Vec::new(),
        };
        let stacked = parts.iter().map(|&(_, bytes, c)| (share(bytes), c)).chain([(share(unnamed), UNNAMED)]).collect();
        rows.push(meter(stacked, Some(share(budget)), 4));
        if unnamed > 0 {
            let at = parts.iter().position(|p| p.1 < unnamed).unwrap_or(parts.len());
            parts.insert(at, (larp_core::i18n::text("perf.unnamed_vram"), unnamed, UNNAMED));
        }
        let small: u64 = parts.iter().filter(|p| p.1 < ROW_LEAST).map(|p| p.1).sum();
        parts.retain(|p| p.1 >= ROW_LEAST);
        if small > 0 {
            parts.push((larp_core::i18n::text("perf.smaller_pools"), small, OTHER));
        }
        for (name, bytes, c) in parts {
            // The remainder's name in the panel's dim tone: its colour is
            // dimmer, as its bar's place is.
            let tone = if c == UNNAMED { Tone::Dim } else { Tone::Rgb(c) };
            let spans = vec![span(0, name, tone), right(size(bytes), Tone::Text)];
            rows.push(Row { band: Band::Plain, spans });
            rows.push(meter(vec![(share(bytes), c)], None, 2));
        }
    }

    impl Sampler {
        fn panel(&self) -> Panel {
            let rates = super::rates();
            let title_rate = Some(rates.fps);
            let frame_time = title_rate.map(|f| 1000.0 / f);
            let longest = self.times.iter().copied().fold(0.0f32, f32::max);
            let rate = tracker::numeric(title_rate, 0);
            let after = rate.chars().count() as u16 * 2 + 2;
            let white = Tone::Rgb(tracker::INK);
            let accent = Tone::Rgb(tracker::ACCENT);
            let dim = Tone::Rgb(tracker::LABEL);
            let mut rows = vec![
                Row { band: Band::Title, spans: vec![span(0, "YAO / PERFORMANCE", accent)] },
                Row {
                    band: Band::Head { squeezer: crate::squeeze::active() },
                    spans: vec![span(0, rate, white), span(after, "REAL FPS", dim)],
                },
                line("Frame time", format!("{} ms", tracker::numeric(frame_time, 1)), white),
                line("FG FPS", rates.fg.label(), accent),
                line("TOTAL FPS", rates.total(), white),
                line("1% LOW (TOTAL)", tracker::numeric(rates.low,1), white),
                Row { band: Band::Rule, spans: Vec::new() },
            ];
            // The frames' times, a bar each, the top of the graph the
            // longest (at least 33.3 ms, a frame at 30 fps); one more than
            // half again as long as the median is a hitch.
            let mut sorted: Vec<f32> = self.times.iter().copied().collect();
            sorted.sort_by(f32::total_cmp);
            let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
            let top = longest.max(1000.0 / 30.0);
            let bars = self
                .times
                .iter()
                .map(|&ms| {
                    let tone = if ms > 1.5 * median { Tone::Rgb(tracker::HITCH) } else { accent };
                    ((ms / top * 255.0).clamp(0.0, 255.0) as u8, tone)
                })
                .collect();
            rows.push(Row {
                band: Band::Bars(bars),
                spans: Vec::new(),
            });
            // The last 15 seconds of frames: the slowest hundredth and the
            // slowest thousandth of them, each as the mean of those
            // frames' times (at least one frame), and the longest.
            if let Some([one, tenth, longest]) = super::frame_lows(self.minute.iter().copied()) {
                rows.push(line("1% LOW (REAL)", rate_and_time(one), Tone::Value));
                rows.push(line(larp_core::i18n::text("perf.01pct_low"), rate_and_time(tenth), Tone::Value));
                rows.push(line(larp_core::i18n::text("perf.longest"), rate_and_time(longest), Tone::Dim));
            } else {
                rows.push(line("1% LOW (REAL)", "-", Tone::Dim));
                for key in ["perf.01pct_low", "perf.longest"] {
                    rows.push(line(larp_core::i18n::text(key), "-", Tone::Dim));
                }
            }
            // The card's last second, from the frame line.
            let [busy, copied] =
                [&BUSY, &COPIED].map(|v| f32::from_bits(v.load(Ordering::Relaxed)));
            let usage=super::usage::latest();
            let percent = |v: Option<f64>| v.map_or_else(|| "--".to_string(), |p| format!("{p:.0}%"));
            let limit=usage.limit(rates.fps,crate::frame::tracker_cap(),busy);
            rows.push(line("CPU usage",percent(usage.cpu),white));
            rows.push(line("GPU usage",percent(usage.gpu),white));
            let red=Tone::Rgb([255,74,74]);
            rows.push(Row {band: Band::Plain, spans:vec![span(0,"Bottleneck",red),right(limit,red)]});
            if !copied.is_nan() {
                let busy = if busy.is_nan() {
                    "-".to_owned()
                } else {
                    format!("{busy:.0}%")
                };
                rows.push(line(
                    "Queue busy / copies",
                    format!("{busy}  {copied:.0} MB/frame"),
                    white,
                ));
            }
            // Memory: the process's committed private memory, labelled
            // Commit, not RAM: it counts pages committed whether in the PC's
            // physical memory or not, so it reads above the resident figure
            // (`crate::host::private_bytes`: one counter, no walk of the
            // working set on the present thread); the card's own memory in
            // use, the target the layer aims to stay under
            // (`crate::cardmem`) and the budget, then that memory by the
            // layer's pools ([`memory`]); and the PC's memory shared with
            // the card once it is used.
            rows.push(line("Commit", format!("{:.1} GB", gb(crate::host::private_bytes())), Tone::Value));
            if let Some(g) = crate::host::host().and_then(|h| h.video_memory_groups()) {
                let over = |group: [u64; 4]| if group[1] > group[0] { Tone::Fixed } else { Tone::Value };
                let target = crate::cardmem::figures().map_or(g[0][0], |f| f.target());
                rows.push(line("VRAM", format!("{:.1} / {:.1} / {:.1} GB", gb(g[0][1]), gb(target), gb(g[0][0])), over(g[0])));
                memory(&mut rows, g[0][0], g[0][1]);
                if g[1][1] >= 1 << 29 {
                    rows.push(line(
                        larp_core::i18n::text("perf.shared"),
                        format!("{:.1} / {:.1} GB", gb(g[1][1]), gb(g[1][0])),
                        over(g[1]),
                    ));
                }
            }
            // Host pipelines made and loaded so far; and, while any is being
            // made, those being made now and those queued behind them (the
            // queue's count holds both).
            let [made, loaded, making, waiting] = crate::pipeline::host_counts();
            rows.push(line(larp_core::i18n::text("perf.pipelines"), format!("{}", made + loaded), Tone::Value));
            if waiting > 0 {
                let queued = waiting.saturating_sub(making);
                rows.push(line(
                    larp_core::i18n::text("perf.compiling"),
                    larp_core::i18n::format("perf.compiling_detail", &[&making, &queued]),
                    Tone::Fixed,
                ));
            }
            Panel { columns: COLUMNS, rows }
        }
    }
}

