//! Exercise the public queue using scratch data only, no game/renderer.
use larp_gpu::pc_dstorage as pc;
#[test]
#[ignore = "run separately beside the release DirectStorage SDK pair, MZZ_STREAM=1 MZZ_RC2=1 LARP_PC_DSTORAGE=1 LARP_PC_DSTORAGE_STAGING_MIB=8"]
fn rc2_native_burst_round_trip() {
    use larp_core::flight::rc2;
    assert!(rc2::admission());
    const N: usize = 48;
    const SIZE: usize = 2 << 20;
    let path = std::env::temp_dir().join(format!("vice-rc2-{}.bin", std::process::id()));
    let mut payload = vec![0u8; N * SIZE];
    for (i, p) in payload.chunks_exact_mut(SIZE).enumerate() {
        p.fill(i as u8);
        p[SIZE - 1] = !p[0];
    }
    std::fs::write(&path, &payload).unwrap();
    pc::warm_start_for_volume(true);
    let archive = pc::open_archive(&path).unwrap().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let buffers = (0..N).map(|_| vec![0xffu8; SIZE]).collect::<Vec<_>>();
    for (i, mut bytes) in buffers.into_iter().enumerate() {
        let mut batch = pc::MemoryBatch::default();
        let at = (i * 17 % N) * SIZE;
        let r = archive
            .read_request(at as u64, SIZE as u32, SIZE as u32, false)
            .unwrap();
        // Keep ownership of each separate buffer until its callback runs.
        assert!(unsafe { batch.push(&r, bytes.as_mut_ptr()) });
        let tx = tx.clone();
        batch.submit(move |ok| {
            let _ = tx.send((ok, at, bytes));
        });
    }
    drop(tx);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..N {
        let (ok, at, data) = rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
        assert!(ok && seen.insert(at));
        assert!(data == payload[at..at + SIZE]);
    }
    assert!(rx.recv().is_err());
    eprintln!(
        "RC2: {} distinct transfers, {} admissions under pressure",
        seen.len(),
        rc2::stalls()
    );
    drop(archive);
    std::fs::remove_file(path).unwrap();
}
