//! Isolate process-wide recorder state from all other tests.
use larp_core::flight;
#[test]
fn vice_continuous_real_frames_and_hitch() {
    let root = std::env::temp_dir().join(format!("mzz-frames-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "vice_record_child"])
        .env("MZZ_FLIGHT", "1")
        .env("LARP_FLIGHT_RECORDER", root.join("flight.csv"))
        .env("MZZ_FLIGHT_UNIT_CHILD", "1")
        .status()
        .unwrap();
    assert!(status.success());
    let path = root.join("flight.frames.csv");
    let csv = std::fs::read_to_string(&path).unwrap();
    let records: Vec<_> = csv
        .lines()
        .skip(1)
        .map(|row| row.split(',').collect::<Vec<_>>())
        .collect();
    assert_eq!(records.len(), 125);
    for (i, r) in records.iter().enumerate() {
        assert_eq!(r.len(), 30);
        assert_eq!(r[0].parse::<usize>().unwrap(), i + 2);
        assert_eq!(r[2], if i == 18 { "250000" } else { "50000" });
        assert_eq!(r[4], if i < 64 { "0" } else { "29" });
        assert_eq!(r[29], "0");
    }
    let events = root.join("flight.events.csv");
    let s = std::fs::read_to_string(&events).unwrap();
    assert!(s.starts_with("t_us,kind,id,lane,a,b,c,d,lost"));
    assert!(
        s.lines()
            .any(|r| r.ends_with(",dispatch,15,7,500001,2,1,1,0"))
    );
    for file in [path, root.join("flight.csv"), events] {
        if file.is_file() {
            std::fs::remove_file(file).unwrap();
        }
    }
    std::fs::remove_dir(root).unwrap();
}
#[test]
fn vice_record_child() {
    if std::env::var("MZZ_FLIGHT_UNIT_CHILD").as_deref() != Ok("1") {
        return;
    }
    flight::init();
    for _ in 0..2300 {
        flight::rc2::event("dispatch", [15, 7, 500001, 2, 1, 1]);
    }
    let mut t = flight::qpc_now();
    let hz = flight::qpc_freq();
    assert!(hz > 0);
    for i in 1..=126 {
        t += if i == 20 { hz / 4 } else { hz / 20 };
        flight::on_present_end(
            t,
            1,
            0,
            0,
            if i < 66 {
                0
            } else {
                flight::encode_fg_state(1, true, 1, true, 0)
            },
        );
    }
    let (gap, _) = flight::vice::sample(t);
    assert_eq!(gap, 250000);
    assert_eq!(flight::vice::sample(t).0, 0);
    let file = std::path::PathBuf::from(std::env::var_os("LARP_FLIGHT_RECORDER").unwrap())
        .with_extension("frames.csv");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while !std::fs::read_to_string(file.with_file_name("flight.events.csv"))
        .is_ok_and(|s| s.contains(",dispatch,15,7,"))
        || !std::fs::read_to_string(&file)
            .is_ok_and(|s| s.ends_with('\n') && s.lines().count() == 126)
    {
        assert!(std::time::Instant::now() < until, "missing final record");
        std::thread::yield_now();
    }
}
