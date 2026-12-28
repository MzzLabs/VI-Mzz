//! One summary per host reporting period. No extra clock reads or locks.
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

#[cfg(feature = "lite-mips")]
pub(crate) fn cap(mb: u64) {
    CAP_MB.store(mb, Relaxed);
}

pub(super) fn report() {
    let [thin_ge16, slow_max_us, budget_refused, space_refused] =
        [&SLOW, &MAX_US, &BUDGET, &SPACE].map(|n| n.swap(0, Relaxed));
    tracing::info!(
        thin_ge16,
        slow_max_us,
        budget_refused,
        space_refused,
        kept_ceiling_mb = CAP_MB.load(Relaxed),
        "Mzz Lite2 submission and memory interval"
    );
}
