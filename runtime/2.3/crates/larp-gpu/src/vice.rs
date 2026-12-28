//! MZZvice 2.3. All scheduling changes are opt-in. The title still owns its
//! queues, visibility, collisions and in-flight read/graphics lifetimes.
use larp_core::flight::{last_gap_us, qpc_freq, qpc_now, qpc_to_us};
use std::sync::{
    Mutex, OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
};

fn flag(name: &str, fallback: bool) -> bool {
    std::env::var(name).map_or(fallback, |v| v == "1")
}
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| flag("MZZ_STREAM", false))
}
macro_rules! feature {
    ($name:ident, $env:literal) => {
        pub(crate) fn $name() -> bool {
            static ON: OnceLock<bool> = OnceLock::new();
            *ON.get_or_init(|| enabled() && flag($env, true))
        }
    };
}
feature!(material_backoff, "MZZ_MATERIAL_BACKOFF");
feature!(bands, "MZZ_LOOKAHEAD");
feature!(jobs, "MZZ_JOBS");
feature!(keep, "MZZ_RETENTION");

static LAST: AtomicU64 = AtomicU64::new(0);
static FREE: AtomicU64 = AtomicU64::new(0);
static COMMIT: AtomicU64 = AtomicU64::new(0);
static HEADROOM: AtomicU64 = AtomicU64::new(0);
static STEP: AtomicU64 = AtomicU64::new(0);
static EXTRA: AtomicU64 = AtomicU64::new(0);
static COUNT: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static MAX: AtomicU64 = AtomicU64::new(0);
static SLOW: AtomicU64 = AtomicU64::new(0);
static RETRIES: AtomicU64 = AtomicU64::new(0);
static FAILURES: AtomicU64 = AtomicU64::new(0);
static MOVEMENT: AtomicU64 = AtomicU64::new(0);
static MOVED: AtomicU64 = AtomicU64::new(0);
static POOL: AtomicU64 = AtomicU64::new(0);
static READY: AtomicU64 = AtomicU64::new(0);

pub(crate) fn pool(bytes: u64) {
    POOL.store(bytes >> 20, Relaxed);
}
pub(crate) fn refused(last: bool) {
    if enabled() {
        (if last { &FAILURES } else { &RETRIES }).fetch_add(1, Relaxed);
    }
}
pub(crate) fn start(read: bool) -> u64 {
    if read && enabled() { qpc_now() } else { 0 }
}
pub(crate) fn complete(start: u64, hosted: bool) {
    if start == 0 || !hosted {
        return;
    }
    let elapsed = qpc_to_us(qpc_now().saturating_sub(start), qpc_freq());
    COUNT.fetch_add(1, Relaxed);
    SUM.fetch_add(elapsed, Relaxed);
    MAX.fetch_max(elapsed, Relaxed);
    if elapsed > 66_667 {
        SLOW.fetch_add(1, Relaxed);
    }
}

// Camera already sampled for the active upscaler. No extra reads of title memory.
// Reject cuts and camera jumps. An abrupt turn cancels the predictive margin.
fn motion(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4], us: u64) -> u64 {
    if !(4_000..=250_000).contains(&us) {
        return 0;
    }
    let mut dist = 0.0;
    let mut dot = 0.0;
    for i in 0..3 {
        dist += (a[3][i] - b[3][i]).powi(2);
        dot += a[2][i] * b[2][i];
    }
    let speed = dist.sqrt() * 1e6 / us as f32;
    if !(0.85..=1.05).contains(&dot) || !(6.0..=115.0).contains(&speed) {
        return 0;
    }
    (speed * 100.0) as u64
}
pub(crate) fn camera(view: &[[f32; 4]; 4]) {
    if !bands() {
        return;
    }
    static PREV: Mutex<Option<(u64, [[f32; 4]; 4])>> = Mutex::new(None);
    let Ok(mut seen) = PREV.try_lock() else {
        return;
    };
    let now = qpc_now();
    if let Some((t, old)) = seen.as_ref() {
        let us = qpc_to_us(now.saturating_sub(*t), qpc_freq());
        if us < 4_000 {
            return;
        }
        let speed = motion(old, view, us);
        MOVEMENT.store(speed, Relaxed);
        MOVED.store(now, Relaxed);
        if speed == 0 {
            EXTRA.store(0, Relaxed);
        }
    }
    *seen = Some((now, *view));
}

#[derive(Default)]
struct Control {
    stable: u8,
    level: u64,
    cool: u8,
    last_refused: u64,
    last_slow: u64,
}
impl Control {
    fn update(&mut self, ram: u64, commit: u64, gpu: u64, gap: u64, demand: bool) -> u64 {
        if ram < 2048 || commit < 3072 || gpu < 768 || gap == 0 || gap > 90_000 {
            self.level = 0;
            self.stable = 0;
            self.cool = 8;
        } else if self.cool > 0 {
            self.cool -= 1;
        } else if ram >= 3584 && commit >= 5120 && gpu >= 1280 && gap <= 70_000 && demand {
            self.stable += 1;
            if self.stable >= 4 {
                self.level = (self.level + 1).min(4);
                self.stable = 0;
            }
        } else {
            self.stable = 0;
            self.level = self.level.saturating_sub(1);
        }
        self.level
    }
}
pub(crate) fn tick() {
    if !enabled() {
        return;
    }
    let now = qpc_now();
    let last = LAST.load(Relaxed);
    if qpc_to_us(now.saturating_sub(last), qpc_freq()) < 250_000
        || LAST.compare_exchange(last, now, Relaxed, Relaxed).is_err()
    {
        return;
    }
    static CONTROL: std::sync::LazyLock<Mutex<Control>> =
        std::sync::LazyLock::new(Default::default);
    let Ok(mut c) = CONTROL.try_lock() else {
        return;
    };
    let Some((ram, commit)) = crate::pager::vice_memory() else {
        STEP.store(0, Relaxed);
        EXTRA.store(0, Relaxed);
        READY.store(0, Relaxed);
        *c = Control::default();
        return;
    };
    let Some(f) = crate::cardmem::figures_readonly(false) else {
        STEP.store(0, Relaxed);
        EXTRA.store(0, Relaxed);
        READY.store(0, Relaxed);
        *c = Control::default();
        return;
    };
    let gpu = f.target().saturating_sub(f.used) >> 20;
    FREE.store(ram, Relaxed);
    COMMIT.store(commit, Relaxed);
    HEADROOM.store(gpu, Relaxed);
    READY.store(1, Relaxed);
    let refused = crate::pager::pressure_sample().unwrap_or_default();
    let slow = SLOW.load(Relaxed);
    let speed = if qpc_to_us(now.saturating_sub(MOVED.load(Relaxed)), qpc_freq()) < 350_000 {
        MOVEMENT.load(Relaxed)
    } else {
        0
    };
    let demand = speed > 0 || slow > c.last_slow || refused > c.last_refused;
    c.last_slow = slow;
    c.last_refused = refused;
    let level = c.update(ram, commit, gpu, last_gap_us(), demand);
    STEP.store(level, Relaxed);
    let mean = SUM.load(Relaxed) / COUNT.load(Relaxed).max(1);
    // Up to 12% additional distance. Faster travel and longer observed
    // change latency raise the margin, never above the output mip band.
    let margin = (speed * mean.clamp(40_000, 250_000) / 5_000_000).min(30 * level);
    EXTRA.store(margin, Relaxed);
}
pub(crate) fn anticipate(base: f32, limit: f32, explicit: bool) -> f32 {
    if explicit || !bands() || limit <= base || !limit.is_finite() {
        return base;
    }
    (base * (1.0 + EXTRA.load(Relaxed) as f32 / 1000.)).min(limit)
}
pub(crate) fn retention(base: u64) -> u64 {
    if !keep() {
        return base;
    }
    (base + (STEP.load(Relaxed) * 32 << 20))
        .min(512 << 20)
        .max(base)
}
fn slice(base: u64, step: u64, gap: u64, ready: bool) -> u64 {
    if base != 3000 || !ready || gap == 0 {
        return base;
    }
    if gap >= 80_000 {
        2000
    } else if gap > 66_667 {
        2500
    } else if gap < 57_000 {
        3000 + 250 * step.min(4)
    } else {
        base
    }
}
pub fn job_budget(base: u64) -> u64 {
    static USER: OnceLock<bool> = OnceLock::new();
    if !jobs() || *USER.get_or_init(|| std::env::var_os("LARP_MIPS_FRAME_BUDGET_US").is_some()) {
        return base;
    }
    slice(
        base,
        STEP.load(Relaxed),
        last_gap_us(),
        READY.load(Relaxed) != 0,
    )
}
pub(crate) fn snapshot() -> String {
    let get = |a: &AtomicU64| a.load(Relaxed);
    format!(
        r#"{{"enabled":{},"sample_valid":{},"ram_free_mib":{},"commit_free_mib":{},"gpu_room_mib":{},"pool_mib":{},"step":{},"margin_per_mille":{},"job_us":{},"mip_changes":{},"mip_total_us":{},"mip_max_us":{},"mip_late":{},"page_retries":{},"page_exhausted":{}}}"#,
        enabled(),
        get(&READY),
        get(&FREE),
        get(&COMMIT),
        get(&HEADROOM),
        get(&POOL),
        get(&STEP),
        get(&EXTRA),
        job_budget(3000),
        get(&COUNT),
        get(&SUM),
        get(&MAX),
        get(&SLOW),
        get(&RETRIES),
        get(&FAILURES)
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vice_slow_growth_fast_brake() {
        let mut c = Control::default();
        for _ in 0..20 {
            c.update(4000, 6000, 1600, 60000, true);
        }
        assert_eq!(c.level, 4);
        for (ram, commit, gpu) in [(1900, 6000, 1600), (4000, 1000, 1600), (4000, 6000, 100)] {
            c.level = 4;
            assert_eq!(c.update(ram, commit, gpu, 60000, true), 0);
            for _ in 0..11 {
                assert_eq!(c.update(4000, 6000, 1600, 60000, true), 0);
            }
            assert_eq!(c.update(4000, 6000, 1600, 60000, true), 1);
        }
        assert_eq!(c.update(4000, 6000, 1600, 60000, false), 0);
    }
    #[test]
    fn vice_cuts_and_turns() {
        let mut a = [[0.; 4]; 4];
        a[2][2] = 1.;
        let mut b = a;
        b[3][0] = 2.;
        assert_eq!(motion(&a, &b, 50000), 4000);
        b[2][2] = 0.;
        assert_eq!(motion(&a, &b, 50000), 0);
        b[2][2] = 1.;
        b[3][0] = 50.;
        assert_eq!(motion(&a, &b, 50000), 0);
        b[3][0] = f32::NAN;
        assert_eq!(motion(&a, &b, 50000), 0);
    }
    #[test]
    fn vice_preserves_overrides() {
        assert_eq!(slice(0, 4, 50000, true), 0);
        assert_eq!(slice(3000, 4, 50000, false), 3000);
        assert_eq!(slice(3000, 4, 50000, true), 4000);
        assert_eq!(slice(3000, 4, 90000, true), 2000);
    }
}
