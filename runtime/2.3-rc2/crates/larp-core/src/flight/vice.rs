//! Bounded, non-blocking RC1 telemetry. The presentation path only copies counters.
//! One reservation per native batch survives device completion and CPU retries.
use super::{FlightFrame, qpc_freq, qpc_now, qpc_to_us};
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
    mpsc::{self, SyncSender},
};
static AGES: [AtomicU64; 256] = [const { AtomicU64::new(0) }; 256];
static CURSOR: AtomicU64 = AtomicU64::new(0);
static OVER: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
static SUBMIT: AtomicU64 = AtomicU64::new(0);
static DONE: AtomicU64 = AtomicU64::new(0);
static DISPATCH: AtomicU64 = AtomicU64::new(0);
static RETRY: AtomicU64 = AtomicU64::new(0);
static DEVICE: AtomicU64 = AtomicU64::new(0);
pub struct Batch(usize, u64);
impl Batch {
    pub fn start() -> Self {
        static WATCH: OnceLock<bool> = OnceLock::new();
        if !*WATCH.get_or_init(|| {
            super::vice_sampling() || std::env::var("MZZ_STREAM").as_deref() == Ok("1")
        }) {
            return Self(256, 0);
        }
        let start = qpc_now().max(1);
        let pos = CURSOR.fetch_add(1, Relaxed) as usize;
        for off in 0..256 {
            let i = (pos + off) % 256;
            if AGES[i].compare_exchange(0, start, Relaxed, Relaxed).is_ok() {
                return Self(i, start);
            }
        }
        OVER.fetch_add(1, Relaxed);
        Self(256, start)
    }
    pub fn age(&self) -> u64 {
        qpc_to_us(qpc_now().saturating_sub(self.1), qpc_freq())
    }
    pub fn dispatch(&self) {
        if self.1 != 0 {
            DISPATCH.fetch_max(self.age(), Relaxed);
        }
    }
    pub fn retry(&self, count: usize) {
        if self.1 != 0 {
            RETRY.fetch_add(count as u64, Relaxed);
        }
    }
    pub fn device(&self) {
        if self.1 != 0 {
            DEVICE.fetch_max(self.age(), Relaxed);
        }
    }
    pub fn flushed(&self) {
        if self.1 != 0 {
            DONE.fetch_max(self.age(), Relaxed);
        }
    }
}
impl Drop for Batch {
    fn drop(&mut self) {
        if self.1 == 0 {
            return;
        }
        SUBMIT.fetch_max(self.age(), Relaxed);
        if self.0 < 256 {
            AGES[self.0].store(0, Relaxed);
        } else {
            OVER.fetch_sub(1, Relaxed);
        }
    }
}
fn oldest(now: u64) -> u64 {
    if OVER.load(Relaxed) != 0 {
        return u64::MAX;
    }
    let t = AGES
        .iter()
        .map(|a| a.load(Relaxed))
        .filter(|&v| v != 0)
        .min()
        .unwrap_or(now);
    qpc_to_us(now.saturating_sub(t), qpc_freq())
}
pub fn sample(now: u64) -> (u64, u64) {
    (
        PEAK.swap(0, Relaxed),
        oldest(now).max(SUBMIT.swap(0, Relaxed)),
    )
}
static LOST: AtomicU64 = AtomicU64::new(0);
static TX: OnceLock<Option<SyncSender<Row>>> = OnceLock::new();
static STREAM: [AtomicU64; 14] = [const { AtomicU64::new(0) }; 14];
pub fn report(values: [u64; 14]) {
    for (a, v) in STREAM.iter().zip(values) {
        a.store(v, Relaxed)
    }
}
type Row = (FlightFrame, [u64; 20]);
pub(super) fn record(f: FlightFrame, gap: u64) {
    PEAK.fetch_max(gap, Relaxed);
    let Some(Some(tx)) = TX.get() else { return };
    let mut m = [0; 20];
    for (dst, src) in m.iter_mut().zip(&STREAM) {
        *dst = src.load(Relaxed)
    }
    m[14] = DISPATCH.swap(0, Relaxed);
    m[15] = DEVICE.swap(0, Relaxed);
    m[16] = RETRY.load(Relaxed);
    m[17] = DONE.swap(0, Relaxed);
    m[18] = OVER.load(Relaxed);
    m[19] = LOST.load(Relaxed);
    if tx.try_send((f, m)).is_err() {
        LOST.fetch_add(1, Relaxed);
    }
}
pub(super) fn init(path: &std::path::Path) {
    super::rc2::init(path);
    TX.get_or_init(|| {
        let path = path.with_extension("frames.csv");
        let (tx, rx) = mpsc::sync_channel::<Row>(512);
        std::thread::Builder::new()
            .name("mzz-frame-log".into())
            .spawn(move || {
                if let Err(e) = save(&path, rx) {
                    tracing::warn!("RC1 frame recorder: {e}");
                }
            })
            .ok()
            .map(|_| tx)
    });
}
fn save(path: &std::path::Path, rx: mpsc::Receiver<Row>) -> std::io::Result<()> {
    use std::io::Write;
    let mut out = std::io::BufWriter::new(
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?,
    );
    writeln!(
        out,
        "present_id,end_us,gap_us,pre_us,fg,pso_us,ds_wait_us,mips_us,defer,draws,ram_free,commit_free,gpu_room,pool,step,extra,job_us,camera,mip_published,mip_failed,refused,queue_peak_us,gap_peak_us,gpu_pct,dispatch_us,device_us,retries,flush_us,overflow,lost"
    )?;
    let freq = qpc_freq();
    for (f, m) in rx {
        write!(
            out,
            "{},{},{},{},{},{},{},{},{},{}",
            f.present_id,
            qpc_to_us(f.present_end, freq),
            f.frame_gap_us(freq),
            f.pre_submit_gap_us(freq),
            f.fg_state,
            f.pso_wait_us,
            f.ds_wait_us,
            f.mips_us,
            f.mips_deferred,
            f.draws
        )?;
        for v in m {
            write!(out, ",{v}")?
        }
        writeln!(out)?;
        out.flush()?;
    }
    Ok(())
}
#[cfg(test)]
#[test]
fn vice_batch_outlives_retry() {
    let mut b = Batch::start();
    if b.1 == 0 {
        b = Batch(256, qpc_now().max(1));
        OVER.fetch_add(1, Relaxed);
    }
    let shared = std::sync::Arc::new(b);
    let retry = shared.clone();
    drop(shared);
    assert!(oldest(qpc_now() + qpc_freq()) >= 999_000);
    retry.retry(1);
    retry.flushed();
    drop(retry);
    assert_eq!(OVER.load(Relaxed), 0);
}
