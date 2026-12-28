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
feature!(fast_views, "MZZ_VIEW_REFRESH");
feature!(guard, "MZZ_PRESSURE_GUARD");
feature!(native_camera, "MZZ_NATIVE_CAMERA");
feature!(jobs, "MZZ_JOBS");
feature!(keep, "MZZ_RETENTION");

static ASKED: AtomicU64 = AtomicU64::new(0);
static SKIPPED: AtomicU64 = AtomicU64::new(0);
static SEEN: AtomicU64 = AtomicU64::new(0);
static JOB: AtomicU64 = AtomicU64::new(0);
static BASE_POOL: AtomicU64 = AtomicU64::new(0);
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

pub(crate) fn pool(base: u64, bytes: u64) {
    BASE_POOL.store(base >> 20, Relaxed);
    POOL.store(bytes >> 20, Relaxed);
}
pub(crate) fn refused(last: bool) {
    if enabled() {
        (if last { &FAILURES } else { &RETRIES }).fetch_add(1, Relaxed);
    }
}
pub(crate) fn start(read: bool) -> u64 {
    if read && enabled() {
        ASKED.fetch_add(1, Relaxed);
        qpc_now()
    } else {
        0
    }
}
pub(crate) fn complete(start: u64, published: bool) {
    if start == 0 {
        return;
    }
    if !published {
        SKIPPED.fetch_add(1, Relaxed);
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
pub(crate) fn camera(view: Option<&[[f32; 4]; 4]>) {
    if !bands() {
        return;
    }
    static PREV: Mutex<Option<(u64, [[f32; 4]; 4])>> = Mutex::new(None);
    let Ok(mut seen) = PREV.try_lock() else {
        return;
    };
    let Some(view) = view else {
        *seen = None;
        MOVEMENT.store(0, Relaxed);
        EXTRA.store(0, Relaxed);
        return;
    };
    static FRAME: AtomicU64 = AtomicU64::new(u64::MAX);
    let id = larp_core::flight::present_count();
    if FRAME.swap(id, Relaxed) == id {
        return;
    }
    SEEN.fetch_add(1, Relaxed);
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
    last_failures: u64,
    count: u64,
    sum: u64,
    recent: u64,
    recovery: u64,
    hold: u8,
}
impl Control {
    // Demand is computed independently of capacity. The latter limits how
    // much speculative distance may actually be applied this interval.
    fn plan(&mut self, speed: u64, mean: u64, bail: bool, tight: bool, busy: bool) -> (u64, u64) {
        let want = (speed * mean.clamp(40_000, 250_000) / 5_000_000).min(120);
        if bail {
            self.hold = 8;
        }
        if self.hold != 0 {
            self.hold -= 1;
            return (want, 0);
        }
        let cap = if tight {
            0
        } else if busy {
            15
        } else {
            30 + 25 * self.level.min(4)
        };
        (want, want.min(cap))
    }
    fn interval(&mut self, count: u64, sum: u64) -> u64 {
        let n = count.saturating_sub(self.count);
        let mean = sum.saturating_sub(self.sum) / n.max(1);
        self.count = count;
        self.sum = sum;
        let obs = if n == 0 {
            40_000
        } else {
            mean.clamp(1, 250_000)
        };
        self.recent = if self.recent == 0 {
            obs
        } else {
            (self.recent * 3 + obs) / 4
        };
        self.recent
    }
    fn brake(&mut self, pct: u64, queue: u64, trouble: bool, now_us: u64) -> bool {
        if pct >= 93 || pct == 0 || trouble || queue > 90_000 {
            self.recovery = now_us.saturating_add(5_000_000);
            self.level = 0;
            self.stable = 0;
        }
        if self.recovery != 0 && now_us >= self.recovery && pct <= 91 {
            self.recovery = 0;
        }
        self.recovery != 0 || queue > 25_000 || pct >= 87
    }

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
    let refused = crate::pager::pressure_sample();
    let slow = SLOW.load(Relaxed);
    let failures = FAILURES.load(Relaxed);
    let speed = if qpc_to_us(now.saturating_sub(MOVED.load(Relaxed)), qpc_freq()) < 350_000 {
        MOVEMENT.load(Relaxed)
    } else {
        0
    };
    let (peak, queue) = larp_core::flight::vice::sample(now);
    let pct = if f.budget == 0 {
        100
    } else {
        f.used.saturating_mul(100) / f.budget
    };
    let trouble = refused.is_none_or(|v| v > c.last_refused)
        || failures > c.last_failures
        || crate::cardmem::pressure_level() > 0;
    use larp_core::flight::rc2;
    let stalls = rc2::stalls();
    let adaptive = guard() && rc2::predict();
    let bail = trouble
        || pct == 0
        || pct >= 93
        || ram < 2048
        || commit < 3072
        || gpu < 768
        || peak == 0
        || peak > 100_000
        || queue == u64::MAX;
    let tight =
        pct >= 87 || ram < 3072 || commit < 4096 || gpu < 1024 || peak > 80_000 || stalls > 8;
    let busy = queue > 90_000 || stalls != 0 || peak > 70_000;
    let blocked = if adaptive {
        bail || tight || busy || c.hold > 0
    } else {
        guard() && c.brake(pct, queue, trouble, qpc_to_us(now, qpc_freq()))
    };
    let rising = slow > c.last_slow;
    let demand = if guard() {
        speed > 0 && !blocked && !rising
    } else {
        speed > 0 || rising || refused.unwrap_or_default() > c.last_refused
    };
    c.last_slow = slow;
    c.last_failures = failures;
    c.last_refused = refused.unwrap_or_default();
    let gap = if guard() { peak } else { last_gap_us() };
    let level = if adaptive && blocked {
        c.level = 0;
        c.stable = 0;
        0
    } else {
        c.update(ram, commit, gpu, gap, demand)
    };
    STEP.store(level, Relaxed);
    let mean = if guard() {
        c.interval(COUNT.load(Relaxed), SUM.load(Relaxed))
    } else {
        SUM.load(Relaxed) / COUNT.load(Relaxed).max(1)
    };
    let motion_speed = speed;
    let speed = if blocked || guard() && rising {
        0
    } else {
        speed
    };
    // Up to 12% additional distance. Faster travel and longer observed
    // change latency raise the margin, never above the output mip band.
    let margin = (speed * mean.clamp(40_000, 250_000) / 5_000_000).min(30 * level);
    let (wanted, margin) = if adaptive {
        c.plan(motion_speed, mean, bail, tight, busy)
    } else {
        (margin, margin)
    };
    rc2::event(
        "plan",
        [
            motion_speed,
            mean,
            wanted,
            margin,
            stalls,
            bail as u64 | (tight as u64) << 1 | (busy as u64) << 2,
        ],
    );
    crate::keptagain::record();
    EXTRA.store(margin, Relaxed);
    larp_core::flight::vice::report([
        ram,
        commit,
        gpu,
        POOL.load(Relaxed),
        level,
        margin,
        JOB.load(Relaxed),
        SEEN.load(Relaxed),
        COUNT.load(Relaxed),
        SKIPPED.load(Relaxed),
        c.last_refused,
        queue,
        peak,
        pct,
    ]);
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
pub fn last_budget(base: u64) -> u64 {
    match JOB.load(Relaxed) {
        0 => base,
        n => n,
    }
}
pub fn job_budget(base: u64) -> u64 {
    let v = effective(base);
    JOB.store(v, Relaxed);
    v
}
fn effective(base: u64) -> u64 {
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
        r#"{{"enabled":{},"sample_valid":{},"ram_free_mib":{},"commit_free_mib":{},"gpu_room_mib":{},"pool_mib":{},"step":{},"margin_per_mille":{},"job_us":{},"mip_changes":{},"mip_total_us":{},"mip_max_us":{},"mip_late":{},"page_retries":{},"page_exhausted":{},"camera_frames":{},"mip_started":{},"mip_unpublished":{},"pool_base_mib":{}}}"#,
        enabled(),
        get(&READY),
        get(&FREE),
        get(&COMMIT),
        get(&HEADROOM),
        get(&POOL),
        get(&STEP),
        get(&EXTRA),
        get(&JOB),
        get(&COUNT),
        get(&SUM),
        get(&MAX),
        get(&SLOW),
        get(&RETRIES),
        get(&FAILURES),
        get(&SEEN),
        get(&ASKED),
        get(&SKIPPED),
        get(&BASE_POOL)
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
    fn vice_guard_checks_queue_and_recovers() {
        let mut c = Control::default();
        c.level = 3;
        assert!(c.brake(85, 25001, false, 1));
        assert!(c.brake(93, 0, false, 2));
        assert_eq!(c.level, 0);
        assert!(c.brake(70, 0, false, 4_999_999));
        assert!(!c.brake(70, 0, false, 5_000_002));
        assert!(c.brake(60, 0, true, 5_000_003));
        assert_eq!(c.interval(2, 400_000), 200_000);
        assert_eq!(c.interval(3, 440_000), 160_000);
        assert_eq!(c.update(4000, 6000, 1800, 100001, true), 0);
    }
    #[test]
    fn vice_motion_does_not_raise_processing_under_load() {
        let mut c = Control::default();
        assert_eq!(c.plan(5000, 180000, false, false, true), (120, 15));
        assert_eq!(c.level, 0);
        assert_eq!(c.plan(5000, 180000, false, true, true), (120, 0));
        assert_eq!(c.plan(5000, 180000, true, false, false), (120, 0));
        for _ in 0..7 {
            assert_eq!(c.plan(5000, 180000, false, false, false).1, 0);
        }
        assert_eq!(c.plan(5000, 180000, false, false, false).1, 30);
        assert_eq!(c.plan(0, 200000, false, false, false), (0, 0));
    }
    #[test]
    fn vice_preserves_overrides() {
        assert_eq!(slice(0, 4, 50000, true), 0);
        assert_eq!(slice(3000, 4, 50000, false), 3000);
        assert_eq!(slice(3000, 4, 50000, true), 4000);
        assert_eq!(slice(3000, 4, 90000, true), 2000);
    }
}
