//! Bounded interval counters. Dispatch and status use the original batch
//! timestamp. The report samples outstanding work without waiting for lanes.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use super::{BCPACK, Request, SCHEDULER, ZLIB};

#[derive(Default)]
struct Delays {
    bins: [AtomicU64; 5],
    max_us: AtomicU64,
}

impl Delays {
    const fn new() -> Self {
        Self {
            bins: [const { AtomicU64::new(0) }; 5],
            max_us: AtomicU64::new(0),
        }
    }

    fn count(&self, age: Duration) {
        let bin = match age.as_millis() {
            0..=15 => 0,
            16..=49 => 1,
            50..=99 => 2,
            100..=249 => 3,
            _ => 4,
        };
        self.bins[bin].fetch_add(1, Relaxed);
        self.max_us.fetch_max(micros(age), Relaxed);
    }

    fn drain(&self) -> ([u64; 5], u64) {
        (self.bins.each_ref().map(take), take(&self.max_us))
    }
}

fn micros(age: Duration) -> u64 {
    age.as_micros().min(u128::from(u64::MAX)) as u64
}

fn take(counter: &AtomicU64) -> u64 {
    counter.swap(0, Relaxed)
}

static WAITS: Delays = Delays::new();
static STATUS: Delays = Delays::new();
static EXTENDED: AtomicU64 = AtomicU64::new(0);
static PROMOTED: AtomicU64 = AtomicU64::new(0);
static HITS: AtomicU64 = AtomicU64::new(0);
static MISSES: AtomicU64 = AtomicU64::new(0);
static PEAK_WAITING: AtomicU64 = AtomicU64::new(0);
static STAGING_BLOCKS: AtomicU64 = AtomicU64::new(0);

// Logical source bytes of successful reads, including memory and cache hits.
#[derive(Default)]
struct SourceBytes {
    plain: AtomicU64,
    zlib: AtomicU64,
    bcpack: [AtomicU64; 15],
    zlib_bcpack: [AtomicU64; 15],
}

impl SourceBytes {
    const fn new() -> Self {
        Self {
            plain: AtomicU64::new(0),
            zlib: AtomicU64::new(0),
            bcpack: [const { AtomicU64::new(0) }; 15],
            zlib_bcpack: [const { AtomicU64::new(0) }; 15],
        }
    }

    fn count(&self, options: u64, size: u32) {
        let bc = ((options & BCPACK) >> 1) as usize;
        let counter = match (options & ZLIB != 0, bc) {
            (false, 0) => &self.plain,
            (true, 0) => &self.zlib,
            (false, bc) => &self.bcpack[bc - 1],
            (true, bc) => &self.zlib_bcpack[bc - 1],
        };
        counter.fetch_add(u64::from(size), Relaxed);
    }
}

static SOURCE_BYTES: SourceBytes = SourceBytes::new();

pub(super) fn reuse(hit: bool) {
    (if hit { &HITS } else { &MISSES }).fetch_add(1, Relaxed);
}

// Delayed dispatch only. A BCpack request indicates compressed blocks,
// not which texture the game needs or when that texture becomes visible.
// Existing class order: low, normal, high, realtime. No per-request logging.
#[derive(Default)]
struct Late {
    bcpack: [AtomicU64; 4],
    other: [AtomicU64; 4],
}

impl Late {
    fn record(&self, age: Duration, options: u64, class: usize) {
        if age >= Duration::from_millis(250) {
            let bins = if options & BCPACK != 0 { &self.bcpack } else { &self.other };
            if let Some(bin) = bins.get(class) {
                bin.fetch_add(1, Relaxed);
            }
        }
    }

    fn drain(&self) -> ([u64; 4], [u64; 4]) {
        (self.bcpack.each_ref().map(take), self.other.each_ref().map(take))
    }
}

static LATE: Late = Late {
    bcpack: [const { AtomicU64::new(0) }; 4],
    other: [const { AtomicU64::new(0) }; 4],
};

pub(super) fn record(age: Duration, promoted: Option<bool>, options: u64, class: usize) {
    LATE.record(age, options, class);
    if let Some(extended) = promoted {
        (if extended { &EXTENDED } else { &PROMOTED }).fetch_add(1, Relaxed);
    }
    WAITS.count(age);
}

pub(super) fn served(request: &Request) {
    SOURCE_BYTES.count(request.options, request.source_size);
}

pub(super) fn status_written(age: Duration) {
    STATUS.count(age);
}

pub(super) fn peak_waiting(waiting: usize) {
    PEAK_WAITING.fetch_max(waiting as u64, Relaxed);
}

pub(super) fn staging_blocked() {
    STAGING_BLOCKS.fetch_add(1, Relaxed);
}

pub(super) fn report() {
    let (dispatch, max_dispatch_us) = WAITS.drain();
    let (bcpack_ge250_by_class, other_ge250_by_class) = LATE.drain();
    let [lt16, ms16_49, ms50_99, ms100_249, ge250] = dispatch;
    let reads = dispatch.into_iter().sum::<u64>();
    let (status_ms_bins, max_status_us) = STATUS.drain();
    let statuses = status_ms_bins.into_iter().sum::<u64>();
    let [short, extended, hits, misses, peak_waiting, staging_blocks] = [
        &PROMOTED, &EXTENDED, &HITS, &MISSES, &PEAK_WAITING, &STAGING_BLOCKS,
    ].map(take);
    let promoted = short + extended;
    let plain_source_bytes = take(&SOURCE_BYTES.plain);
    let zlib_source_bytes = take(&SOURCE_BYTES.zlib);
    let bcpack_source_bytes = SOURCE_BYTES.bcpack.each_ref().map(take);
    let zlib_bcpack_source_bytes = SOURCE_BYTES.zlib_bcpack.each_ref().map(take);

    let sample = SCHEDULER.get().and_then(|scheduler| {
        let lanes = scheduler.lanes.try_lock().ok()?;
        let (waiting, oldest, _) = lanes.queued_pressure();
        Some((waiting, oldest, lanes.lanes.values().map(|l| l.running.len()).sum::<usize>()))
    });
    let sampled = sample.is_some();
    let (waiting, oldest, active) = sample.unwrap_or_default();
    let now = Instant::now();
    let oldest_waiting_us = oldest.map_or(0, |at| micros(now.saturating_duration_since(at)));
    let peak_waiting = peak_waiting.max(waiting as u64);
    let has_bytes = plain_source_bytes != 0 || zlib_source_bytes != 0
        || bcpack_source_bytes.iter().chain(&zlib_bcpack_source_bytes).any(|&n| n != 0);

    if bcpack_ge250_by_class != [0; 4] || other_ge250_by_class != [0; 4]
        || reads != 0 || statuses != 0 || promoted + hits + misses != 0 || peak_waiting != 0
        || active != 0 || staging_blocks != 0 || has_bytes
    {
        tracing::info!(
            target: "mzz_stream",
            reads,
            lt16,
            ms16_49,
            ms50_99,
            ms100_249,
            ge250,
            max_dispatch_us,
            ?bcpack_ge250_by_class,
            ?other_ge250_by_class,
            max_observed_wait_us = max_dispatch_us.max(oldest_waiting_us),
            sampled,
            waiting,
            active,
            peak_waiting,
            oldest_waiting_us,
            staging_blocks,
            promoted,
            short,
            extended,
            hits,
            misses,
            statuses,
            ?status_ms_bins,
            max_status_us,
            plain_source_bytes,
            zlib_source_bytes,
            ?bcpack_source_bytes,
            ?zlib_bcpack_source_bytes,
            "Mzz DirectStorage queue wait (ms)"
        );
    }
}

#[test]
fn late_reads_split_by_class_format_and_reset() {
    let late = Late::default();
    late.record(Duration::from_micros(249_999), 2, 0);
    late.record(Duration::from_millis(250), 2 | ZLIB, 3);
    late.record(Duration::from_millis(310), ZLIB, 2);
    late.record(Duration::from_secs(1), 0, 0);
    assert_eq!(late.drain(), ([0, 0, 0, 1], [1, 0, 1, 0]));
    assert_eq!(late.drain(), ([0; 4], [0; 4]));
}

#[test]
fn boundaries_and_reset() {
    let delays = Delays::default();
    for ms in [0, 15, 16, 49, 50, 99, 100, 249, 250, 3000] {
        delays.count(Duration::from_millis(ms));
    }
    assert_eq!(delays.drain(), ([2; 5], 3_000_000));
    assert_eq!(delays.drain(), ([0; 5], 0));
}

#[test]
fn source_bytes_are_separate_by_format_and_reset() {
    let bytes = SourceBytes::default();
    for (options, size) in [(0, 17), (ZLIB, 19), (2, 23), (2 | ZLIB, 29), (BCPACK, 31)] {
        bytes.count(options, size);
    }
    assert_eq!(take(&bytes.plain), 17);
    assert_eq!(take(&bytes.zlib), 19);
    let bcpack = bytes.bcpack.each_ref().map(take);
    assert_eq!((bcpack[0], bcpack[14], bcpack.into_iter().sum::<u64>()), (23, 31, 54));
    let zlib_bcpack = bytes.zlib_bcpack.each_ref().map(take);
    assert_eq!((zlib_bcpack[0], zlib_bcpack.into_iter().sum::<u64>()), (29, 29));
    assert_eq!(bytes.bcpack.each_ref().map(take), [0; 15]);
}
