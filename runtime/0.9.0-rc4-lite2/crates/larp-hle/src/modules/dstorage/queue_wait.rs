//! Submission to dispatch only. Use the existing scheduler timestamp, then
//! count outside its lock. Each bin is drained independently at report time.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

type Bins = [AtomicU64; 5];
static WAITS: Bins = [const { AtomicU64::new(0) }; 5];

fn count(bins: &Bins, age: Duration) {
    let bin = match age.as_millis() {
        0..=15 => 0,
        16..=49 => 1,
        50..=99 => 2,
        100..=249 => 3,
        _ => 4,
    };
    bins[bin].fetch_add(1, Relaxed);
}

static EXTENDED: AtomicU64 = AtomicU64::new(0);
static PROMOTED: AtomicU64 = AtomicU64::new(0);
static HITS: AtomicU64 = AtomicU64::new(0);
static MISSES: AtomicU64 = AtomicU64::new(0);

pub(super) fn reuse(hit: bool) {
    (if hit { &HITS } else { &MISSES }).fetch_add(1, Relaxed);
}

pub(super) fn record(age: Duration, promoted: Option<bool>) {
    if let Some(extended) = promoted {
        (if extended { &EXTENDED } else { &PROMOTED }).fetch_add(1, Relaxed);
    }
    count(&WAITS, age);
}

fn drain(bins: &Bins) -> [u64; 5] {
    bins.each_ref().map(|n| n.swap(0, Relaxed))
}

pub(super) fn report() {
    let [lt16, ms16_49, ms50_99, ms100_249, ge250] = drain(&WAITS);
    let reads = lt16 + ms16_49 + ms50_99 + ms100_249 + ge250;
    let [short, extended, hits, misses] =
        [&PROMOTED, &EXTENDED, &HITS, &MISSES].map(|n| n.swap(0, Relaxed));
    let promoted = short + extended;
    if reads != 0 || promoted + hits + misses != 0 {
        tracing::info!(
            reads,
            lt16,
            ms16_49,
            ms50_99,
            ms100_249,
            ge250,
            promoted,
            extended,
            hits,
            misses,
            "Mzz DirectStorage queue wait (ms)"
        );
    }
}

#[test]
fn boundaries_and_reset() {
    let bins = Bins::default();
    for ms in [0, 15, 16, 49, 50, 99, 100, 249, 250, 3000] {
        count(&bins, Duration::from_millis(ms));
    }
    assert_eq!(drain(&bins), [2; 5]);
    assert_eq!(drain(&bins), [0; 5]);
}
