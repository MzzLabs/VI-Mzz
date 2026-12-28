//! One PDH query on a separate launcher thread. A 1 s system sample is
//! contextual information only. No handle for VM access or game control.
use std::{
    io::Write,
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, WAIT_TIMEOUT},
    System::{
        Performance::*,
        Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE},
    },
};
struct Query(PDH_HQUERY);
impl Drop for Query {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.0);
        }
    }
}
impl Query {
    fn new() -> Option<Self> {
        let mut h = null_mut();
        (unsafe { PdhOpenQueryW(null(), 0, &mut h) } == 0).then(|| Self(h))
    }
    fn add(&self, name: &str) -> PDH_HCOUNTER {
        let mut c = null_mut();
        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        if unsafe { PdhAddEnglishCounterW(self.0, name.as_ptr(), 0, &mut c) } != 0 {
            return null_mut();
        }
        c
    }
}
fn number(v: PDH_FMT_COUNTERVALUE) -> Option<f64> {
    if v.CStatus > 1 {
        return None;
    }
    // PDH_FMT_DOUBLE was used on both paths.
    let x = unsafe { v.Anonymous.doubleValue };
    x.is_finite().then_some(x)
}
fn scalar(c: PDH_HCOUNTER) -> Option<f64> {
    let mut v = PDH_FMT_COUNTERVALUE::default();
    if c.is_null()
        || unsafe { PdhGetFormattedCounterValue(c, PDH_FMT_DOUBLE, null_mut(), &mut v) } != 0
    {
        return None;
    }
    number(v)
}
fn array(c: PDH_HCOUNTER, mut consume: impl FnMut(&str, f64)) {
    if c.is_null() {
        return;
    }
    let (mut bytes, mut count) = (0, 0);
    if unsafe {
        PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut bytes, &mut count, null_mut())
    } != PDH_MORE_DATA
        || bytes == 0
        || bytes > 2_097_152
    {
        return;
    }
    // SDK writes a packed array followed by name storage. Retain the aligned backing buffer.
    let mut buf = vec![0u64; (bytes as usize).div_ceil(8)];
    let base = buf.as_mut_ptr() as usize;
    let end = base + buf.len() * 8;
    let ptr = buf.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    if unsafe { PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut bytes, &mut count, ptr) } != 0
        || count as usize > buf.len() * 8 / std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()
    {
        return;
    }
    for item in unsafe { std::slice::from_raw_parts(ptr, count as usize) } {
        let Some(value) = number(item.FmtValue) else {
            continue;
        };
        let at = item.szName as usize;
        if at < base || at >= end || at % 2 != 0 {
            continue;
        }
        let name = unsafe { std::slice::from_raw_parts(item.szName, ((end - at) / 2).min(512)) };
        if let Some(n) = name.iter().position(|v| *v == 0) {
            consume(&String::from_utf16_lossy(&name[..n]), value)
        }
    }
}
fn qpc() -> Option<u64> {
    let (mut f, mut t) = (0, 0);
    if unsafe { QueryPerformanceFrequency(&mut f) } == 0
        || f <= 0
        || unsafe { QueryPerformanceCounter(&mut t) } == 0
        || t < 0
    {
        return None;
    }
    Some((t as u128 * 1_000_000 / f as u128) as u64)
}
fn read(
    query: &Query,
    c: &[PDH_HCOUNTER; 6],
    pid: u32,
    file: &mut std::fs::File,
) -> std::io::Result<()> {
    if unsafe { PdhCollectQueryData(query.0) } != 0 {
        return Ok(());
    }
    let Some(t) = qpc() else { return Ok(()) };
    let prefix = format!("pid_{pid}_");
    let mut rows = String::new();
    use std::fmt::Write as _;
    // Correlate monotonic QPC samples with UTC runtime logs even across focus changes.
    if let Ok(now) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        let _ = writeln!(rows, "{t},utc_us,0,{}", now.as_micros());
    }
    array(c[0], |name, v| {
        if let Ok(i) = name.parse::<u16>() {
            let _ = writeln!(rows, "{t},cpu,{i},{v:.2}");
        }
    });
    array(c[1], |name, v| {
        if !name.starts_with(&prefix) {
            return;
        }
        if let Some((_, kind)) = name.rsplit_once("_engtype_") {
            let kind = if kind.starts_with("Compute") {
                "compute"
            } else if kind.starts_with("Copy") {
                "copy"
            } else if kind.starts_with("3D") {
                "3d"
            } else {
                return;
            };
            let i = name
                .split("_eng_")
                .nth(1)
                .and_then(|s| s.split('_').next()?.parse::<u32>().ok());
            if let Some(i) = i {
                let _ = writeln!(rows, "{t},{kind},{i},{v:.2}");
            }
        }
    });
    for (name, counter) in [("pages_in_sec", c[2]), ("context_switches_sec", c[3]), ("available_mib", c[4]), ("committed_bytes", c[5])] {
        if let Some(v) = scalar(counter) {
            let _ = writeln!(rows, "{t},{name},0,{v:.2}");
        }
    }
    file.write_all(rows.as_bytes())
}
fn sample(pid: u32, path: PathBuf) -> std::io::Result<()> {
    let Some(q) = Query::new() else { return Ok(()) };
    let counters = [
        q.add(r"\Processor(*)\% Processor Time"),
        q.add(r"\GPU Engine(*)\Utilization Percentage"),
        q.add(r"\Memory\Pages Input/sec"),
        q.add(r"\System\Context Switches/sec"),
        q.add(r"\Memory\Available MBytes"),
        q.add(r"\Memory\Committed Bytes"),
    ];
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)?;
    writeln!(file, "t_us,kind,instance,value")?;
    struct Proc(windows_sys::Win32::Foundation::HANDLE);
    impl Drop for Proc {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if process.is_null() {
        return Ok(());
    }
    let proc = Proc(process);
    unsafe {
        PdhCollectQueryData(q.0);
    }
    while unsafe { WaitForSingleObject(proc.0, 1000) } == WAIT_TIMEOUT {
        read(&q, &counters, pid, &mut file)?;
    }
    Ok(())
}
pub(crate) fn start(pid: u32, path: PathBuf) {
    let _ = std::thread::Builder::new()
        .name("mzz-system-sample".into())
        .spawn(move || {
            if let Err(e) = sample(pid, path) {
                eprintln!("Mzz system sample: {e}");
            }
        });
}

#[cfg(test)]
#[test]
fn vice_pdh_returns_sane_time_without_a_renderer() {
    assert!(qpc().unwrap() > 0);
    let Some(q) = Query::new() else { return };
    let c = q.add(r"\Processor(*)\% Processor Time");
    unsafe {
        PdhCollectQueryData(q.0);
    }
    array(c, |_, v| assert!(v.is_finite()));
}
