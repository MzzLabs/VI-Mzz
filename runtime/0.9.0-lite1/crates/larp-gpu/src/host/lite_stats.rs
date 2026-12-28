//! One summary per host reporting period. No extra sampling on individual reads.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

static SLOW: AtomicU64 = AtomicU64::new(0);
static MAX_US: AtomicU64 = AtomicU64::new(0);
static BUDGET: AtomicU64 = AtomicU64::new(0);
static SPACE: AtomicU64 = AtomicU64::new(0);
static CAP_MB: AtomicU64 = AtomicU64::new(0);

pub(crate) fn slow_submission(us: u64) {
    SLOW.fetch_add(1, Relaxed);
    MAX_US.fetch_max(us, Relaxed);
}

pub(crate) fn refused(budget: u64, space: u64) {
    BUDGET.fetch_add(budget, Relaxed);
    SPACE.fetch_add(space, Relaxed);
}

pub(crate) static REUSED: AtomicU64 = AtomicU64::new(0);
pub(crate) static EVICTED: AtomicU64 = AtomicU64::new(0);
pub(crate) static RETAINED: AtomicU64 = AtomicU64::new(0);

pub(crate) fn cap(mb: u64) {
    CAP_MB.store(mb, Relaxed);
}

pub(super) fn report() {
    let [thin_ge16, slow_max_us, budget_refused, space_refused] =
        [&SLOW, &MAX_US, &BUDGET, &SPACE].map(|n| n.swap(0, Relaxed));
    let video = crate::cardmem::figures();
    tracing::info!(
        target: "mzz_stream",
        free_ram_mib = super::available_physical_ram().map(|n| n >> 20),
        free_commit_mib = super::available_commit_headroom().map(|n| n >> 20),
        used_vram_mib = video.map(|v| v.used >> 20),
        budget_vram_mib = video.map(|v| v.budget >> 20),
        pressure = crate::cardmem::pressure_level(),
        selection = ?crate::lite_policies(),
        thin_ge16,
        slow_max_us,
        budget_refused,
        space_refused,
        reused = REUSED.swap(0, Relaxed),
        evicted = EVICTED.swap(0, Relaxed),
        retained = RETAINED.swap(0, Relaxed),
        kept_mib = crate::mips::kept_bytes() >> 20,
        kept_ceiling_mb = CAP_MB.load(Relaxed),
        "Mzz 0.9.0 Lite 1 submission and memory interval"
    );
}
