//! Correlated JSONL logging. One session id per process, UTC milliseconds,
//! monotonic duration support, daily files with a size cap.

use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

static LOGGER: OnceLock<Mutex<Logger>> = OnceLock::new();
static START: OnceLock<Instant> = OnceLock::new();
static MAX_BYTES: AtomicU64 = AtomicU64::new(10 * 1024 * 1024);

pub struct Logger {
    root: PathBuf,
    session: String,
}

impl Logger {
    pub fn new(root: PathBuf) -> Self {
        let session = new_session_id();
        Self { root, session }
    }

    fn path_for(&self, component: &str) -> PathBuf {
        let day = utc_day();
        self.root.join("launcher").join(day).join(format!("{component}.jsonl"))
    }

    pub fn write(&self, component: &str, level: &str, event: &str, context: Value) -> std::io::Result<()> {
        let path = self.path_for(component);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut line = json!({
            "ts": iso8601_ms(),
            "ts_ms": now_ms(),
            "mono_ms": START.get_or_init(Instant::now).elapsed().as_millis() as u64,
            "session": self.session,
            "component": component,
            "level": level,
            "event": event,
            "context": context,
        });
        let mut text = serde_json::to_string(&line).unwrap_or_else(|_| "{}".into());
        text.push('\n');
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        if size + text.len() as u64 > MAX_BYTES.load(Ordering::Relaxed) {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("launcher.jsonl");
            let rotated = path.with_file_name(format!("{name}.1"));
            let _ = fs::remove_file(&rotated);
            let _ = fs::rename(&path, &rotated);
        }
        let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
        file.write_all(text.as_bytes())
    }
}

pub fn init(root: &Path) -> std::io::Result<()> {
    let logger = Logger::new(root.to_path_buf());
    logger.write("launcher", "info", "session_start", json!({
        "pid": std::process::id(),
        "version": env!("CARGO_PKG_VERSION"),
    }))?;
    let _ = START.set(Instant::now());
    let _ = LOGGER.set(Mutex::new(logger));
    Ok(())
}

pub fn event(component: &str, level: &str, name: &str, context: Value) {
    if let Some(logger) = LOGGER.get() {
        if let Ok(logger) = logger.lock() {
            let _ = logger.write(component, level, name, context);
        }
    }
}

fn new_session_id() -> String {
    format!("{}-{}", now_ms(), std::process::id())
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn utc_day() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let days = secs / 86_400;
    let (y, m, d) = civil_from_days(days as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

fn iso8601_ms() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = now.as_secs();
    let millis = now.subsec_millis();
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (y, m, d) = civil_from_days(days as i64);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{millis:03}Z", rem / 3600, (rem % 3600) / 60, rem % 60)
}

/// Howard Hinnant's civil_from_days, no dependency.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_plausible() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_000), (2022, 1, 8));
        let ts = iso8601_ms();
        assert!(ts.ends_with('Z'));
        assert!(ts.contains('T'));
    }

    #[test]
    fn logger_writes_jsonl_with_session_and_context() {
        let root = std::env::temp_dir().join(format!("mzz-log-{}", new_session_id()));
        let logger = Logger::new(root.clone());
        logger.write("launcher", "info", "test_event", json!({"answer": 42})).unwrap();
        let day = utc_day();
        let path = root.join("launcher").join(day).join("launcher.jsonl");
        let text = fs::read_to_string(path).unwrap();
        let value: Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
        assert_eq!(value["event"], "test_event");
        assert_eq!(value["context"]["answer"], 42);
        assert!(value["session"].as_str().unwrap().contains('-'));
        let _ = fs::remove_dir_all(root);
    }
}
