//! Offline analysis of one completed process. Raw timestamps are QPC microseconds,
//! not wall clock. No inference of collisions or displayed frames from these samples.
#[cfg(windows)]
pub(crate) mod hardware;
use serde_json::{json, Value};
use std::io::{self, BufRead, Read};
use std::path::Path;
#[derive(Default)]
struct Distribution(Vec<u64>);
impl Distribution {
    fn stats(&mut self) -> Value {
        let v = &mut self.0;
        if v.is_empty() {
            return Value::Null;
        }
        v.sort_unstable();
        let pct = |p: usize| v[(p * v.len()).div_ceil(1000) - 1];
        let count = |limit| v.len() - v.partition_point(|x| *x <= limit);
        json!({"samples":v.len(),"p50":pct(500),"p95":pct(950),"p99":pct(990),"p999":pct(999),"max":v.last(),
            "over_70ms":count(70000),"over_100ms":count(100000),"over_500ms":count(500000)})
    }
}
fn each(path: &Path, mut apply: impl FnMut(&[&str]) -> Option<()>) -> io::Result<u64> {
    let file = std::fs::File::open(path)?;
    if file.metadata()?.len() > 192 * 1024 * 1024 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut r = io::BufReader::new(file);
    let mut bad = 0;
    let mut line = String::new();

    loop {
        line.clear();
        if (&mut r).take(1024).read_line(&mut line)? == 0 {
            break;
        }
        if line.len() >= 1024 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if line.starts_with("present_id,") || line.starts_with("t_us,") {
            continue;
        }
        let mut row = [""; 30];
        let mut n = 0;
        for v in line.trim_end().split(',') {
            if n == 30 {
                n = 31;
                break;
            }
            row[n] = v;
            n += 1;
        }
        if n > 30 || apply(&row[..n]).is_none() {
            bad += 1;
        }
    }
    Ok(bad)
}
fn summarize(events: &Path, frames: &Path) -> io::Result<Value> {
    let (mut gap, mut tick, mut dispatch, mut service, mut admission, mut submit) = (
        Distribution::default(),
        Distribution::default(),
        Distribution::default(),
        Distribution::default(),
        Distribution::default(),
        Distribution::default(),
    );
    let mut spikes = Vec::new();
    let mut late = Vec::new();
    let (mut lost, mut lost_frames, mut parks, mut blocked, mut passes, mut cuts) =
        (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    let mut active = 0u64;
    let (mut frame_span, mut event_span) = ([u64::MAX, 0u64], [u64::MAX, 0u64]);
    let mut holes = 0u64;
    let mut previous: Option<u64> = None;
    let mut bad = each(frames, |row| {
        if row.len() != 30 {
            return None;
        }
        let t = row[1].parse::<u64>().ok()?;
        let us = row[2].parse::<u64>().ok()?;
        let seq = row[0].parse::<u64>().ok()?;
        if previous.is_some_and(|id| id.checked_add(1) != Some(seq)) {
            holes += 1;
        }
        previous = Some(seq);
        frame_span[0] = frame_span[0].min(t);
        frame_span[1] = frame_span[1].max(t);
        lost_frames = lost_frames.max(row[29].parse().ok()?);
        if us > 0 {
            gap.0.push(us);
        }
        if us > 70000 {
            spikes.push(t);
        }
        Some(())
    })?;
    bad += each(events, |row| {
        if row.len() != 9 {
            return None;
        }
        let val = |i: usize| row[i].parse::<u64>().ok();
        let t = val(0)?;
        lost = lost.max(val(8)?);
        event_span[0] = event_span[0].min(t);
        event_span[1] = event_span[1].max(t);
        match row[1] {
            "dispatch" => {
                let dt = val(4)?;
                dispatch.0.push(dt);
                if dt > 100000 {
                    late.push(t);
                }
                passes += (val(6)? > 0) as u64;
            }
            "resume" => passes += (val(6)? > 0) as u64,
            "tick" => tick.0.push(val(5)?),
            "return" => service.0.push(val(5)?),
            "issue" => {
                admission.0.push(val(5)?);
                submit.0.push(val(6)?);
            }
            "block" => blocked += 1,
            "park" => parks += 1,
            "plan" => active += (val(5)? > 0) as u64,
            "truncated" => cuts += 1,
            _ => {}
        }
        Some(())
    })?;
    spikes.sort_unstable();
    // Count each late dispatch once per window even if several gaps follow.
    let near = |before: u64, after: u64| {
        late.iter()
            .filter(|&&t| {
                let i = spikes.partition_point(|&s| s < t.saturating_sub(before));
                spikes.get(i).is_some_and(|&s| s <= t.saturating_add(after))
            })
            .count()
    };
    Ok(
        json!({"schema":1,"scope":"whole_process_including_menus_and_loading","unit":"us",
        "engine_gap":gap.stats(),"tick_including_end":tick.stats(),"reservation_to_dispatch":dispatch.stats(),
        "submit_entry_to_admission":admission.stats(),"issue_to_return":service.stats(),"enqueue_and_submit":submit.stats(),
        "parked":parks,"blocking_admission":blocked,"overtaking_chunks":passes,"samples_with_margin":active,
        "dispatch_over_100ms_near_gap_over_70ms":{"total":late.len(),"preceding_1s":near(1000000,0),"following_1s":near(0,1000000),"following_5s":near(0,5000000)},
        "gaps_qpc_us":spikes.iter().take(2048).collect::<Vec<_>>(),
        "frame_span_us":(frame_span[0]<=frame_span[1]).then_some(frame_span),
        "event_span_us":(event_span[0]<=event_span[1]).then_some(event_span),
        "frame_sequence_breaks":holes,"events_lost":lost,"frames_lost":lost_frames,"invalid_rows":bad,"event_limit_reached":cuts!=0}),
    )
}
pub(crate) fn after_exit(log: &Path) {
    let flight = if log.file_name().is_some_and(|n| n == "renderer.log") {
        log.with_file_name("flight.csv")
    } else {
        log.with_extension("flight.csv")
    };
    let events = flight.with_extension("events.csv");
    if !events.is_file() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("mzz-flight-summary".into())
        .spawn(move || {
            let dst = flight.with_extension("summary.json");
            match summarize(&events, &flight.with_extension("frames.csv")) {
                Ok(value) => {
                    if let Ok(bytes) = serde_json::to_vec_pretty(&value) {
                        if let Err(e) = crate::atomic_write(&dst, &bytes) {
                            eprintln!("Mzz RC2 summary: {e}");
                        }
                    }
                }
                Err(e) => eprintln!("Mzz RC2 trace: {e}"),
            }
        });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vice_distinguishes_incidents_and_missing_data() {
        let base = std::env::temp_dir().join(format!("mzz-rc2-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let events = base.join("events.csv");
        let frames = base.join("frames.csv");
        std::fs::write(&events,"1000000,dispatch,1,1,501000,2,1,1,0\n2000000,dispatch,2,1,100000,1,0,1,2\n2000001,park,3,1,4,0,1,0,2\nbroken\n").unwrap();
        let mut row = ["0"; 30];
        row[1] = "1500000";
        row[2] = "70001";
        row[0] = "10";
        let a = row.join(",");
        row[0] = "12";
        row[1] = "1600000";
        row[2] = "70000";
        std::fs::write(&frames, format!("{a}\n{}\n", row.join(","))).unwrap();
        let result = summarize(&events, &frames).unwrap();
        assert_eq!(result["engine_gap"]["over_70ms"], 1);
        assert_eq!(result["engine_gap"]["p999"], 70001);
        assert_eq!(
            result["dispatch_over_100ms_near_gap_over_70ms"]["following_1s"],
            1
        );
        assert_eq!(
            result["dispatch_over_100ms_near_gap_over_70ms"]["preceding_1s"],
            0
        );
        assert_eq!(result["events_lost"], 2);
        assert_eq!(result["frame_sequence_breaks"], 1);
        assert_eq!(result["event_span_us"], json!([1000000, 2000001]));
        assert_eq!(result["invalid_rows"], 1);
        assert!(result["tick_including_end"].is_null());
        for f in [frames, events] {
            std::fs::remove_file(f).unwrap();
        }
        std::fs::remove_dir(base).unwrap();
    }
}
