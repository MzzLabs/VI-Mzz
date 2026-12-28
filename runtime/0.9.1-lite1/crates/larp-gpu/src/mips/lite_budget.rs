//! One window per texture store, updated under the existing store lock.
//! Only the explicit 768 MiB test profile opts in. Keep the driver's
//! reserve. The 0.9 base target already excludes temporary FG burst space.
use crate::cardmem::{self, Figures};

const BASE: u64 = 512 << 20;
const MAX: u64 = 768 << 20;
const STEP: u64 = 64 << 20;

#[derive(Default)]
pub(super) struct Window {
    last: Option<u64>,
    good: u8,
    extra: u64,
}

impl Window {
    pub(super) fn limit(
        &mut self,
        frame: u64,
        card: Option<Figures>,
        cap: Option<u64>,
    ) -> Option<u64> {
        if cap != Some(MAX) {
            return cap;
        }
        let spare = cardmem::pressure_figures(card)
            .filter(|f| f.budget >= 9 << 30 && f.used != 0 && f.system != 0)
            .map(|f| {
                f.base_target()
                    .saturating_sub(f.used)
                    .saturating_sub(f.reserve())
            })
            .unwrap_or(0);
        Some(self.step(frame, spare, cardmem::pressure_level() > 0))
    }

    fn step(&mut self, frame: u64, spare: u64, pressure: bool) -> u64 {
        // React even on a second card sample within the same frame.
        if pressure || spare < 512 << 20 {
            *self = Self::default();
        } else if spare < 1024 << 20 {
            self.good = 0;
        } else if self.last != Some(frame) && self.extra < MAX - BASE {
            self.good = if self.last == frame.checked_sub(1) {
                self.good + 1
            } else {
                1
            };
            if self.good >= 60 {
                self.extra += STEP;
                self.good = 0;
            }
        }
        self.last = Some(frame);
        BASE + self.extra
    }
}

#[test]
fn lite_kept_growth_and_immediate_recovery() {
    let mut w = Window::default();
    for frame in 1..=300 {
        for _ in 0..3 {
            assert_eq!(
                w.step(frame, 2 << 30, false),
                BASE + (frame / 60).min(4) * STEP
            );
        }
    }
    assert_eq!(w.step(301, 700 << 20, false), MAX);
    assert_eq!(w.step(301, 500 << 20, false), BASE);
    for frame in 302..362 {
        w.step(frame, 2 << 30, false);
    }
    assert_eq!(w.step(362, 2 << 30, true), BASE);
    assert_eq!(w.limit(363, None, Some(MAX)), Some(BASE));
    assert_eq!(w.limit(364, None, Some(0)), Some(0));
    assert_eq!(w.limit(365, None, None), None);
}

#[test]
fn lite_no_growth_with_discontinuous_or_marginal_samples() {
    let mut w = Window::default();
    for frame in (0..400).step_by(2) {
        assert_eq!(w.step(frame, 2 << 30, false), BASE);
    }
    for frame in 400..500 {
        let spare = if frame == 449 { 800 << 20 } else { 2 << 30 };
        assert_eq!(w.step(frame, spare, false), BASE);
    }
}
