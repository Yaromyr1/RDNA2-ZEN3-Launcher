//! Decode independent, non-signalling Opus streams while the caller mixes
//! the preceding audio block. Only owned data crosses the thread boundary.
//! The connection lock still serializes submissions and result publication.

use super::{
    ApuResult, BAD_PACKET, Connection, DECODE_OPUS, Process, Stream, decode_into_scratch, report,
    write_pcm,
};
use opus_pure::OpusDecoder;
use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Instant;

#[cfg(windows)]
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, GetThreadPriority, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
    THREAD_PRIORITY_HIGHEST, THREAD_PRIORITY_TIME_CRITICAL,
};

// The mixer waits for all queued decodes before reading the next block.
// Never give unrelated connections critical priority, and never interpret
// GetThreadPriority's error sentinel as an elevated request.
#[cfg(windows)]
fn decoder_priority(producer: i32, legacy: bool) -> i32 {
    match producer {
        THREAD_PRIORITY_TIME_CRITICAL | THREAD_PRIORITY_HIGHEST if !legacy => producer,
        _ => THREAD_PRIORITY_ABOVE_NORMAL,
    }
}

// Aggregate only when this module's INFO logging is enabled. These are
// synchronous drain + PCM publication costs, not output underrun counts.
#[derive(Default)]
struct DrainStats {
    batches: u32,
    max_us: u64,
    ge1: u32,
    ge2: u32,
    ge5: u32,
    // Upper bounds in 250 us steps up to 7.75 ms. The last bin is overflow.
    bins: [u32; 32],
}

impl DrainStats {
    fn record(&mut self, us: u64) {
        self.batches += 1;
        self.max_us = self.max_us.max(us);
        self.ge1 += u32::from(us >= 1000);
        self.ge2 += u32::from(us >= 2000);
        self.ge5 += u32::from(us >= 5000);
        let bin = us.saturating_sub(1) / 250;
        self.bins[bin.min(31) as usize] += 1;
    }

    fn p95_bound(&self) -> u64 {
        let rank = (self.batches * 95).div_ceil(100);
        let mut total = 0;
        for (i, n) in self.bins[..31].iter().enumerate() {
            total += *n;
            if total >= rank {
                return (i as u64 + 1) * 250;
            }
        }
        self.max_us
    }

    fn sample(&mut self, us: u64) {
        self.record(us);
        if self.batches == 1024 {
            tracing::info!(
                batches = self.batches, p95_upper_us = self.p95_bound(), max_us = self.max_us,
                ge1ms = self.ge1, ge2ms = self.ge2, ge5ms = self.ge5,
                "Opus: ordered batch drain"
            );
            *self = Self::default();
        }
    }
}

#[derive(Default)]
struct Buffers {
    packet: Vec<u8>,
    pcm: Vec<f32>,
}

struct Job {
    #[cfg(windows)]
    priority: i32,
    decoder: Box<OpusDecoder>,
    buffers: Buffers,
    first: u32,
    limit: usize,
    samples: Option<usize>,
}

struct Lane {
    work: Option<Sender<Job>>,
    done: Receiver<Job>,
    worker: Option<JoinHandle<()>>,
}

impl Lane {
    fn new(index: usize) -> std::io::Result<Self> {
        let (work, input) = mpsc::channel::<Job>();
        let (output, done) = mpsc::channel();
        let worker = thread::Builder::new()
            .name(format!("Opus {index}"))
            .spawn(move || {
                #[cfg(windows)]
                let mut requested = None;
                for mut job in input {
                    #[cfg(windows)]
                    if requested != Some(job.priority) {
                        // SAFETY: this worker's own handle only. It sleeps on
                        // the channel between jobs. Never raise process priority.
                        let ok = unsafe { SetThreadPriority(GetCurrentThread(), job.priority) };
                        if ok == 0 {
                            tracing::warn!(index, priority = job.priority, "Opus: could not set decoder priority");
                            // SAFETY: return to VD's original setting if possible.
                            unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) };
                        }
                        requested = Some(job.priority);
                    }
                    job.samples = decode_into_scratch(
                        &mut job.decoder,
                        &job.buffers.packet,
                        &mut job.buffers.pcm,
                        job.first,
                        job.limit,
                    )
                    .map(<[f32]>::len);
                    if output.send(job).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            work: Some(work),
            done,
            worker: Some(worker),
        })
    }
}

impl Drop for Lane {
    fn drop(&mut self) {
        drop(self.work.take());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct Pending {
    index: usize,
    lane: usize,
    start: usize,
    end: usize,
}

pub(super) struct Pool {
    lanes: Vec<Lane>,
    pending: Vec<Pending>,
    spare: Vec<Buffers>,
    #[cfg(windows)]
    priority: i32,
    #[cfg(windows)]
    legacy_priority: bool,
    stats: Option<DrainStats>,
}

impl Pool {
    pub(super) fn new(streams: usize) -> Option<Self> {
        if streams < 8 || thread::available_parallelism().map_or(0, usize::from) < 8 {
            return None;
        }
        Self::start(2)
    }

    pub(super) fn start(n: usize) -> Option<Self> {
        let lanes = (0..n)
            .map(Lane::new)
            .collect::<std::io::Result<Vec<_>>>()
            .ok()?;
        Some(Self {
            lanes,
            pending: Vec::new(),
            spare: Vec::new(),
            #[cfg(windows)]
            priority: THREAD_PRIORITY_ABOVE_NORMAL,
            #[cfg(windows)]
            legacy_priority: matches!(std::env::var("LARP_OPUS_LEGACY_PRIORITY").as_deref(), Ok("1")),
            stats: tracing::enabled!(tracing::Level::INFO).then(DrainStats::default),
        })
    }

    /// A later read of an earlier output must see the published PCM.
    /// Also serialize overlapping outputs, including partially shared ones.
    pub(super) fn overlaps(&self, cmd: &Process) -> bool {
        let input = cmd.input as usize;
        let output = cmd.output as usize;
        let input_end = input.saturating_add(cmd.input_length as usize);
        let output_end = output.saturating_add(cmd.output_length as usize);
        self.pending.iter().any(|p| {
            (p.start < input_end && input < p.end) || (p.start < output_end && output < p.end)
        })
    }

    pub(super) fn submit(
        &mut self,
        c: &Connection,
        cmd: &Process,
        index: usize,
        decoder: &mut Option<Box<OpusDecoder>>,
        result: &mut ApuResult,
    ) -> bool {
        let (input, bytes) = (cmd.input, cmd.input_length as usize);
        let (output, room) = (cmd.output, cmd.output_length as usize);
        let contains = |p: usize, len: usize| {
            p.checked_sub(c.memory as usize)
                .and_then(|i| i.checked_add(len))
                .is_some_and(|end| end <= c.layout.size())
        };
        if cmd.id.options != 0
            || bytes == 0
            || bytes > 4096
            || room == 0
            || !contains(input as usize, bytes)
            || !contains(output as usize, room)
        {
            return false;
        }
        let Some(d) = decoder.take() else {
            return false;
        };
        let mut buffers = self.spare.pop().unwrap_or_default();
        buffers.packet.clear();
        // SAFETY: checked against the live connection allocation above.
        // The original compressed bytes are never read on a worker.
        buffers
            .packet
            .extend_from_slice(unsafe { std::slice::from_raw_parts(input, bytes) });
        let limit = (cmd.frame_count as usize).min(room / (4 * d.channels()));
        #[cfg(windows)]
        if self.pending.is_empty() {
            // The title may create the connection on a setup thread. Read
            // the submitting thread on the first packet of each batch.
            // SAFETY: querying the calling thread's own pseudo-handle.
            let producer = unsafe { GetThreadPriority(GetCurrentThread()) };
            self.priority = decoder_priority(producer, self.legacy_priority);
        }
        let job = Job {
            #[cfg(windows)]
            priority: self.priority,
            decoder: d,
            buffers,
            first: cmd.first_frame,
            limit,
            samples: None,
        };
        let lane = self.pending.len() % self.lanes.len();
        // Each stream has at most one outstanding decoder. Both channels
        // together therefore hold no more jobs than the connection has streams.
        if let Err(e) = self.lanes[lane].work.as_ref().unwrap().send(job) {
            *decoder = Some(e.0.decoder);
            self.spare.push(e.0.buffers);
            return false;
        }
        self.pending.push(Pending {
            index,
            lane,
            start: output as usize,
            end: output as usize + room,
        });
        result.input = input;
        result.input_length = cmd.input_length;
        result.output = output;
        true
    }

    /// Never pop the result FIFO or reuse a busy decoder before this runs.
    /// Each lane is FIFO too, so the next reply belongs to this result.
    pub(super) fn finish(
        &mut self,
        streams: &mut [Option<Stream>],
        results: &mut VecDeque<ApuResult>,
        c: &Connection,
    ) {
        if self.pending.is_empty() {
            return;
        }
        let start = self.stats.as_ref().map(|_| Instant::now());
        for p in self.pending.drain(..) {
            let result = &mut results[p.index];
            let stream = result.id.stream as usize;
            match self.lanes[p.lane].done.recv() {
                Ok(job) => {
                    let channels = job.decoder.channels();
                    match job.samples {
                        Some(0) => {}
                        Some(samples) => {
                            let first = job.first as usize * channels;
                            let kept = &job.buffers.pcm[first..first + samples];
                            write_pcm(result, c.options, channels, kept);
                        }
                        None => result.error = BAD_PACKET,
                    }
                    streams[stream].as_mut().unwrap().decoder = Some(job.decoder);
                    report(&result.id, DECODE_OPUS, result, Some(&job.buffers.packet));
                    self.spare.push(job.buffers);
                }
                Err(_) => {
                    streams[stream] = None;
                    result.error = BAD_PACKET;
                    report(&result.id, DECODE_OPUS, result, Some(&[]));
                }
            }
            #[cfg(feature = "diagnostics")]
            super::opus_log(c, stream, Some(result.frames));
        }
        if let (Some(stats), Some(start)) = (&mut self.stats, start) {
            stats.sample(start.elapsed().as_micros() as u64);
        }
    }
}

#[cfg(test)]
mod deadline_tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn worker_only_follows_explicit_high_priority_mixers() {
        for p in [THREAD_PRIORITY_HIGHEST, THREAD_PRIORITY_TIME_CRITICAL] {
            assert_eq!(decoder_priority(p, false), p);
            assert_eq!(decoder_priority(p, true), THREAD_PRIORITY_ABOVE_NORMAL);
        }
        for p in [i32::MIN, -1, 0, 1, 3, 14, 16, i32::MAX] {
            assert_eq!(decoder_priority(p, false), THREAD_PRIORITY_ABOVE_NORMAL);
        }
    }

    #[test]
    fn drain_histogram_counts_nonempty_batches_and_bounds_tails() {
        let mut s = DrainStats::default();
        for us in [0, 999, 1000, 1999, 2000, 4999, 5000, 7750, 7751, 11000] {
            s.record(us);
        }
        assert_eq!((s.batches, s.ge1, s.ge2, s.ge5), (10, 8, 6, 4));
        assert_eq!(s.p95_bound(), 11000);
        let mut s = DrainStats::default();
        for _ in 0..95 {
            s.sample(251);
        }
        for _ in 0..5 {
            s.sample(8000);
        }
        assert_eq!(s.p95_bound(), 500);
        for _ in 100..1024 {
            s.sample(50);
        }
        assert_eq!((s.batches, s.max_us, s.ge5), (0, 0, 0));
    }
}
