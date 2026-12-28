//! Advisory priority only. A hint never completes anything or reads through a saved pointer.
use super::*;
use std::sync::mpsc::Receiver;
static POLLED: [AtomicUsize; 2048] = [const { AtomicUsize::new(0) }; 2048];
fn cell(key: usize) -> &'static AtomicUsize {
    &POLLED[(key >> 2) % POLLED.len()]
}
pub(crate) fn mark_poll(entry: &AtomicI32) {
    let key = entry as *const _ as usize;
    if cell(key).load(Ordering::Relaxed) != key {
        cell(key).store(key, Ordering::Relaxed);
    }
}
pub(crate) fn reset_poll(entry: &AtomicI32) {
    let key = entry as *const _ as usize;
    let _ = cell(key).compare_exchange(key, 0, Ordering::Relaxed, Ordering::Relaxed);
}
fn polled(key: usize) -> bool {
    key != 0 && cell(key).load(Ordering::Relaxed) == key
}
const WINDOW: usize = 32;
const MAX_SKIPS: u8 = 4;
#[derive(Clone, Copy, Default)]
struct Head {
    lane: u64,
    lo: usize,
    hi: usize,
    deadline: u64,
    skips: u8,
}
fn independent(a: Head, b: Head) -> bool {
    a.lane != b.lane && (a.hi <= b.lo || b.hi <= a.lo)
}
fn choose(heads: &[Head]) -> usize {
    let mut best = 0;
    for (i, &h) in heads.iter().enumerate() {
        if h.deadline < heads[best].deadline && heads[..i].iter().all(|&a| independent(a, h)) {
            best = i;
        }
        if h.skips >= MAX_SKIPS {
            break;
        }
    }
    best
}
struct Group {
    jobs: std::vec::IntoIter<Job>,
    head: Head,
    id: u64,
    hint: usize,
    first: bool,
    start: u64,
}
impl Group {
    fn new(jobs: Vec<Job>, hint: usize) -> Self {
        let j = &jobs[0];
        let mut head = Head {
            lane: j.lane,
            lo: usize::MAX,
            ..Default::default()
        };
        for job in &jobs {
            if let Some((at, n)) = job
                .request
                .address_destination()
                .filter(|(at, n)| *at != 0 && *n != 0 && job.request.options & MEMORY_SOURCE == 0)
            {
                head.lo = head.lo.min(at);
                head.hi = head.hi.max(at.saturating_add(n));
            } else {
                head.lo = 0;
                head.hi = usize::MAX;
                break;
            }
        }
        let start = rc2::now().saturating_sub(j.request.remaining.as_ref().unwrap().1.age());
        Self {
            id: j.seq + 1,
            head,
            hint,
            first: true,
            start,
            jobs: jobs.into_iter(),
        }
    }
    fn rank(&self) -> Head {
        let class = self.jobs.as_slice()[0].class.min(3);
        // Estimated service targets, never engine deadlines. Absolute due times
        // age in FIFO order. Only explicitly polled barriers get the short target.
        let target = if polled(self.hint) {
            2000
        } else {
            [60000, 32000, 16000, 8000][class]
        };
        Head {
            deadline: self.start.saturating_add(target),
            ..self.head
        }
    }
}
pub(super) fn run(scheduler: &'static Scheduler, rx: Receiver<(Vec<Job>, usize)>) {
    let active = rc2::dispatch();
    let mut window = Vec::<Group>::with_capacity(WINDOW);
    loop {
        if window.is_empty() {
            let Ok((jobs, hint)) = rx.recv() else { return };
            window.push(Group::new(jobs, hint));
        }
        if active {
            while window.len() < WINDOW {
                let Ok((jobs, hint)) = rx.try_recv() else {
                    break;
                };
                window.push(Group::new(jobs, hint));
            }
        }
        let mut heads = [Head::default(); WINDOW];
        for (h, g) in heads.iter_mut().zip(&window) {
            *h = g.rank();
        }
        let i = choose(&heads[..window.len()]);
        for g in &mut window[..i] {
            g.head.skips += 1;
        }
        let depth = window.len();
        let g = &mut window[i];
        g.head.skips = 0;
        let batch = &g.jobs.as_slice()[0].request.remaining.as_ref().unwrap().1;
        if g.first {
            batch.dispatch();
        }
        let age = batch.age();
        let urgent = polled(g.hint);
        let mut bytes = 0u64;
        let mut n = 0;
        // Split only at request boundaries. Oversized single requests still run.
        for j in g.jobs.as_slice() {
            let size = j.request.source_size.max(j.request.destination_size) as u64;
            if active && n != 0 && (n >= 64 || bytes + size > 8 << 20) {
                break;
            }
            n += 1;
            bytes += size;
        }
        let seq = g.jobs.as_slice()[0].seq + 1;
        let part = g.jobs.by_ref().take(n).collect();
        rc2::event(
            if g.first { "dispatch" } else { "resume" },
            [
                g.id,
                g.head.lane,
                age,
                depth as u64,
                i as u64,
                urgent as u64,
            ],
        );
        g.first = false;
        let t = rc2::now();
        rc2::scope(g.id, || dispatch(scheduler, part));
        rc2::event(
            "chunk",
            [
                g.id,
                g.head.lane,
                seq,
                n as u64,
                bytes,
                rc2::now().saturating_sub(t),
            ],
        );
        if g.jobs.len() == 0 {
            window.remove(i);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vice_barrier_priority_dependency_and_aging() {
        let a = Head {
            lane: 1,
            lo: 10,
            hi: 30,
            deadline: 60000,
            skips: 0,
        };
        let b = Head {
            lane: 2,
            lo: 30,
            hi: 60,
            deadline: 2000,
            skips: 0,
        };
        assert_eq!(choose(&[a, b]), 1);
        assert_eq!(choose(&[a, Head { lane: 1, ..b }]), 0);
        assert_eq!(choose(&[a, Head { lo: 29, ..b }]), 0);
        assert_eq!(
            choose(&[
                Head {
                    skips: MAX_SKIPS,
                    ..a
                },
                b
            ]),
            0
        );
        assert_eq!(
            choose(&[
                a,
                Head {
                    deadline: 62000,
                    ..b
                }
            ]),
            0
        );
        let entry = AtomicI32::new(E_PENDING);
        let key = &entry as *const _ as usize;
        mark_poll(&entry);
        assert!(polled(key));
        reset_poll(&entry);
        assert!(!polled(key));
    }
}
