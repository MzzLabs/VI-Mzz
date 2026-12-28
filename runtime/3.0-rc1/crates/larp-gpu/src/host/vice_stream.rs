//! Vice 3.0 RC1. Only atomic counters in the hot path. The existing host
//! report owns sampling, logging and the sorted present intervals.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

static SLOW: AtomicU64 = AtomicU64::new(0);
static MAX_US: AtomicU64 = AtomicU64::new(0);
static CAP_MB: AtomicU64 = AtomicU64::new(0);
static STEPS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
pub(crate) static REUSED: AtomicU64 = AtomicU64::new(0);
pub(crate) static EVICTED: AtomicU64 = AtomicU64::new(0);
pub(crate) static RETAINED: AtomicU64 = AtomicU64::new(0);

pub(crate) fn slow_submission(us: u64) {
    SLOW.fetch_add(1, Relaxed);
    MAX_US.fetch_max(us, Relaxed);
}

pub(crate) fn step(next: u64) {
    if let Some(counter) = STEPS.get(next as usize) {
        counter.fetch_add(1, Relaxed);
    }
}

pub(crate) fn cap(mb: u64) {
    CAP_MB.store(mb, Relaxed);
}

fn above(sorted: &[u32], threshold: u32) -> usize {
    sorted.len() - sorted.partition_point(|&us| us <= threshold)
}

pub(super) fn intervals(sorted: &[u32]) {
    if sorted.is_empty() {
        return;
    }
    tracing::info!(
        target: "mzz_stream",
        frames = sorted.len(),
        gt70 = above(sorted, 70_000),
        gt100 = above(sorted, 100_000),
        gt250 = above(sorted, 250_000),
        gt500 = above(sorted, 500_000),
        p999_us = sorted[((sorted.len() - 1) as f64 * 0.999).round() as usize],
        "Mzz Vice engine intervals"
    );
}

pub(super) fn report() {
    let ram = crate::ram::memory();
    let video = crate::cardmem::figures();
    let pool = crate::pager::pressure_sample();
    let [back_to_zero, to_one, to_two] = STEPS.each_ref().map(|n| n.swap(0, Relaxed));
    tracing::info!(
        target: "mzz_stream",
        free_ram_mib = ram.map(|r| r.free >> 20),
        free_commit_mib = ram.map(|r| r.commit_free >> 20),
        ram_reclaim = crate::ram::giving(),
        used_vram_mib = video.map(|v| v.used >> 20),
        budget_vram_mib = video.map(|v| v.budget >> 20),
        pressure = crate::cardmem::pressure_level(),
        thin_ge16 = SLOW.swap(0, Relaxed),
        slow_max_us = MAX_US.swap(0, Relaxed),
        budget_refused_total = pool.map(|p| p.0),
        space_refused_total = pool.map(|p| p.1),
        pool_mib = pool.map(|p| p.2 >> 20),
        pool_budget_mib = pool.map(|p| p.3 >> 20),
        reused = REUSED.swap(0, Relaxed),
        evicted = EVICTED.swap(0, Relaxed),
        retained = RETAINED.swap(0, Relaxed),
        kept_mib = crate::mips::kept_bytes() >> 20,
        kept_ceiling_mb = CAP_MB.load(Relaxed),
        back_to_zero, to_one, to_two,
        "Mzz Vice 3.0 RC1 submission and memory interval"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vice_thresholds_are_strict_and_include_all_frames() {
        let series = [1, 69_000, 70_000, 70_001, 100_000, 250_000, 500_001];
        assert_eq!([70, 100, 250, 500].map(|ms| above(&series, ms * 1000)), [4, 2, 1, 1]);
        assert_eq!(above(&[], 70_000), 0);
    }
}
