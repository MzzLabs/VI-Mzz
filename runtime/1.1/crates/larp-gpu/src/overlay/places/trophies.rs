//! One short-lived panel at a time. Nothing polls the game or its files.
//! The existing drawing worker owns the queue, raster upload and retirement.
use super::{Place, Scene, worker};
use crate::overlay::fit::Fit;
use larp_overlay::Picture;
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const DISPLAY: Duration = Duration::from_secs(4);
const MAX_WAIT: Duration = Duration::from_secs(120);
const MAX_QUEUE: usize = 12;
static QUEUE: Mutex<VecDeque<Picture>> = Mutex::new(VecDeque::new());

pub(super) struct Trophy {
    pub picture: Picture,
    armed: Instant,
    first_frame: OnceLock<Instant>,
}

impl Trophy {
    fn new(picture: Picture) -> Self {
        Self {
            picture,
            armed: Instant::now(),
            first_frame: OnceLock::new(),
        }
    }

    fn deadline(&self) -> Instant {
        // A minimized window, F10 or an unsupported output may stall the
        // first display. Bound retention even with no further presents.
        self.first_frame
            .get()
            .map_or(self.armed + MAX_WAIT, |t| *t + DISPLAY)
    }

    pub(super) fn submitted(&self) {
        if self.first_frame.get().is_none()
            && self.first_frame.set(Instant::now()).is_ok()
            && let Some(wake) = worker()
        {
            let _ = wake.try_send(());
        }
    }

    pub(super) fn opacity(&self) -> f32 {
        self.first_frame
            .get()
            .map_or(0.0, |time| fade(time.elapsed()))
    }
}

fn fade(elapsed: Duration) -> f32 {
    let incoming = elapsed.as_secs_f32() / 0.24;
    let outgoing = DISPLAY.saturating_sub(elapsed).as_secs_f32() / 0.28;
    incoming.min(outgoing).clamp(0.0, 1.0)
}

fn valid(picture: &Picture) -> bool {
    picture.width == 652
        && (1..=240).contains(&picture.height)
        && picture.pixels.len() == (picture.width * picture.height) as usize
        && picture.alpha.len() == picture.pixels.len()
}

/// Submit an already premultiplied trophy from a background producer.
/// Excess notifications may be omitted. This queue never tracks unlocks.
pub fn show_mzz_trophy(picture: Picture) {
    if !valid(&picture) {
        return;
    }
    let Some(wake) = worker() else { return };
    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    if queue.len() == MAX_QUEUE {
        tracing::warn!("Mzz trophy notification queue full");
        return;
    }
    queue.push_back(picture);
    drop(queue);
    let _ = wake.try_send(());
}

// Only the drawing worker creates and removes this slot. A submitted batch
// signals its own timer, so a late frame cannot start a different trophy.
pub(super) fn wait_for_work(requests: &Receiver<()>) -> bool {
    loop {
        let deadline = Place::Trophy.slot().as_ref().and_then(|slot| {
            if let Scene::Trophy(t) = &*slot.scene {
                Some(t.deadline())
            } else {
                None
            }
        });
        if let Some(deadline) = deadline {
            let now = Instant::now();
            if now < deadline {
                match requests.recv_timeout(deadline - now) {
                    Ok(()) => return true,
                    Err(RecvTimeoutError::Disconnected) => return false,
                    Err(RecvTimeoutError::Timeout) => continue,
                }
            }
            // Log on the drawing worker, never on the present thread.
            let submitted = Place::Trophy.slot().as_ref().is_some_and(|slot|
                matches!(&*slot.scene, Scene::Trophy(t) if t.first_frame.get().is_some()));
            tracing::info!(submitted,"Mzz Vice trophy panel retired");
            Place::Trophy.hide();
        }
        let next = QUEUE.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
        if let Some(card) = next {
            Place::Trophy.show(Scene::Trophy(Trophy::new(card)));
            continue;
        }
        return requests.recv().is_ok();
    }
}

pub(super) fn layout(pic: &Picture, (w, h): (u32, u32)) -> Option<(Fit, u32, u32)> {
    let scale = (w as f32 / 1920.0).min(h as f32 / 1080.0).min(2.0);
    let width = (pic.width as f32 * scale).round() as u32;
    let height = (pic.height as f32 * scale).round() as u32;
    if width == 0 || height == 0 {
        return None;
    }
    Some((
        Fit {
            x: (w - width) / 2,
            y: (88.0 * scale).round() as u32,
            scale,
            most: pic.width as f32,
        },
        width,
        height,
    ))
}

// Pixel centers, using premultiplied RGB for clean edges. Never called on
// present. The 1080p path passes the source directly to copy::prepare.
pub(super) fn resize(src: &Picture, width: u32, height: u32) -> Picture {
    let coord = |i: u32, from: u32, to: u32| {
        let x = ((i as f32 + 0.5) * from as f32 / to as f32 - 0.5).clamp(0.0, (from - 1) as f32);
        (x as usize, (x as u32 + 1).min(from - 1) as usize, x.fract())
    };
    let columns: Vec<_> = (0..width).map(|x| coord(x, src.width, width)).collect();
    let count = width as usize * height as usize;
    let mut pixels = Vec::with_capacity(count);
    let mut alpha = Vec::with_capacity(count);
    let stride = src.width as usize;
    for y in 0..height {
        let (top, bottom, dy) = coord(y, src.height, height);
        for &(left, right, dx) in &columns {
            let blend = |get: &dyn Fn(usize) -> u8| {
                let row = |j| {
                    get(j * stride + left) as f32 * (1.0 - dx) + get(j * stride + right) as f32 * dx
                };
                (row(top) * (1.0 - dy) + row(bottom) * dy).round() as u8
            };
            pixels.push(std::array::from_fn(|i| blend(&|at| src.pixels[at][i])));
            alpha.push(blend(&|at| src.alpha[at]));
        }
    }
    Picture {
        width,
        height,
        pixels,
        alpha,
        corner: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_seconds_start_only_on_first_submit() {
        let t = Trophy::new(Picture {
            width: 652,
            height: 112,
            pixels: vec![],
            alpha: vec![],
            corner: 0,
        });
        assert_eq!(t.deadline(), t.armed + MAX_WAIT);
        let first = t.armed + Duration::from_secs(3);
        t.first_frame.set(first).unwrap();
        t.submitted();
        assert_eq!(t.deadline(), first + DISPLAY);
        assert!(fade(Duration::ZERO) < 0.01);
        assert_eq!(fade(Duration::from_millis(120)), 0.5);
        assert_eq!(fade(Duration::from_millis(240)), 1.0);
        assert_eq!(fade(Duration::from_secs(3)), 1.0);
        assert!((fade(Duration::from_millis(3860)) - 0.5).abs() < 0.001);
        assert_eq!(fade(DISPLAY), 0.0);
        assert_eq!(fade(DISPLAY + DISPLAY), 0.0);
    }

    #[test]
    fn centered_below_compass_and_validated_before_queueing() {
        let mut pic = Picture {
            width: 652,
            height: 112,
            pixels: vec![[10; 3]; 652 * 112],
            alpha: vec![20; 652 * 112],
            corner: 16,
        };
        assert!(valid(&pic));
        for (size, want) in [
            ((1920, 1080), (634, 88, 652, 112)),
            ((3840, 2160), (1268, 176, 1304, 224)),
            ((2560, 1080), (954, 88, 652, 112)),
        ] {
            let (fit, w, h) = layout(&pic, size).unwrap();
            assert_eq!((fit.x, fit.y, w, h), want);
        }
        assert!(layout(&pic, (0, 0)).is_none());
        let small = resize(&pic, 326, 56);
        assert_eq!(small.pixels, vec![[10; 3]; 326 * 56]);
        assert_eq!(small.alpha, vec![20; 326 * 56]);
        pic.alpha.pop();
        assert!(!valid(&pic));
    }
}
