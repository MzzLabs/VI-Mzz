//! QPC telemetry. No waiting on consumers, file access or CSV formatting on producers.
//! id = first reserved sequence + 1, or zero when there is no title batch.
use super::{qpc_freq, qpc_now, qpc_to_us};
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
    mpsc::{self, SyncSender},
};
macro_rules! feature {
    ($fn:ident,$env:literal) => {
        pub fn $fn() -> bool {
            static ENABLE: OnceLock<bool> = OnceLock::new();
            *ENABLE.get_or_init(|| {
                std::env::var("MZZ_STREAM").as_deref() == Ok("1")
                    && std::env::var("MZZ_RC2").as_deref() == Ok("1")
                    && std::env::var($env).as_deref() != Ok("0")
            })
        }
    };
}
feature!(dispatch, "MZZ_DISPATCH");
feature!(admission, "MZZ_ADMISSION");
feature!(predict, "MZZ_PREDICT");
feature!(pool24, "MZZ_POOL24");
feature!(reuse, "MZZ_REUSE");
static LOST: AtomicU64 = AtomicU64::new(0);
static JOINS: AtomicU64 = AtomicU64::new(0);
static PRESSURE: AtomicU64 = AtomicU64::new(0);
pub fn joined() {
    JOINS.fetch_add(1, Relaxed);
}
pub fn joins() -> u64 {
    JOINS.load(Relaxed)
}
pub fn pressure() {
    PRESSURE.fetch_add(1, Relaxed);
}
pub fn stalls() -> u64 {
    PRESSURE.swap(0, Relaxed)
}
pub fn now() -> u64 {
    qpc_to_us(qpc_now(), qpc_freq())
}
type Row = (u64, &'static str, [u64; 6], u64);
static TX: OnceLock<Option<SyncSender<Row>>> = OnceLock::new();
pub fn event(kind: &'static str, fields: [u64; 6]) {
    if let Some(Some(tx)) = TX.get() {
        if tx
            .try_send((now(), kind, fields, LOST.load(Relaxed)))
            .is_err()
        {
            LOST.fetch_add(1, Relaxed);
        }
    }
}
thread_local! {static ACTIVE:std::cell::Cell<u64>=const{std::cell::Cell::new(0)};}
pub fn current() -> u64 {
    ACTIVE.get()
}
pub fn scope(id: u64, work: impl FnOnce()) {
    struct Reset(u64);
    impl Drop for Reset {
        fn drop(&mut self) {
            ACTIVE.set(self.0)
        }
    }
    let _reset = Reset(ACTIVE.replace(id));
    work()
}
pub(super) fn init(path: &std::path::Path) {
    TX.get_or_init(|| {
        let path = path.with_extension("events.csv");
        let (tx, rx) = mpsc::sync_channel::<Row>(8192);
        std::thread::Builder::new()
            .name("mzz-events".into())
            .spawn(move || {
                if let Err(e) = save(&path, rx) {
                    tracing::warn!("RC2 event recorder: {e}");
                }
            })
            .ok()
            .map(|_| tx)
    });
}
fn save(path: &std::path::Path, rx: mpsc::Receiver<Row>) -> std::io::Result<()> {
    use std::io::Write;
    let mut out = std::io::BufWriter::with_capacity(65536, std::fs::File::create(path)?);
    writeln!(out, "t_us,kind,id,lane,a,b,c,d,lost")?;
    let mut last = std::time::Instant::now();
    for (i, (t, kind, [id, lane, a, b, c, d], lost)) in rx.into_iter().enumerate() {
        if i >= 1_500_000 {
            writeln!(out, "{t},truncated,0,0,0,0,0,0,{lost}")?;
            return out.flush();
        }
        writeln!(out, "{t},{kind},{id},{lane},{a},{b},{c},{d},{lost}")?;
        if last.elapsed().as_millis() >= 250 {
            out.flush()?;
            last = std::time::Instant::now();
        }
    }
    out.flush()
}
#[test]
fn vice_context_is_local_and_nested() {
    scope(17, || {
        scope(42, || assert_eq!(current(), 42));
        assert_eq!(current(), 17)
    });
    assert_eq!(current(), 0);
}
