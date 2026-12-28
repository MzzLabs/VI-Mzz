//! Mzz Vice. Only try_send runs on the save path, after a successful commit.
//! One local child (no WebView) holds the baseline and does save decoding off-thread.
//! Its anonymous pipes die with this session. No shared port, polling or game memory reads.
use larp_overlay::Picture;
use std::io::{self, Read, Write};
use std::sync::{OnceLock, mpsc};

static FEED: OnceLock<mpsc::SyncSender<Event>> = OnceLock::new();
const WIDTH: usize = 652;
const MAX_BATCH: u8 = 55;
const MAGIC: &[u8; 4] = b"MZV1";

fn story_slot(name: &str) -> Option<[u8; 8]> {
    let slot: [u8; 8] = name.as_bytes().try_into().ok()?;
    (slot.starts_with(b"SARC") && slot[4..].iter().all(u8::is_ascii_digit)).then_some(slot)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Event {
    Story([u8; 8], u64),
    Preview,
}
impl Event {
    fn encode(self) -> [u8; 16] {
        let (tag, number) = match self {
            Self::Preview => (*b"MZZTEST1", 0),
            Self::Story(slot, n) => (slot, n),
        };
        let mut data = [0; 16];
        data[..8].copy_from_slice(&tag);
        data[8..].copy_from_slice(&number.to_le_bytes());
        data
    }
}
pub(crate) fn preview() -> bool {
    FEED.get()
        .is_some_and(|tx| tx.try_send(Event::Preview).is_ok())
}

fn story_write(changes: &[(String, Option<Vec<u8>>)]) -> bool {
    changes.iter().any(|(key, value)| {
        key == "Save Game Data"
            && value
                .as_ref()
                .is_some_and(|bytes| bytes.starts_with(b"ASAV"))
    })
}

pub(super) fn committed(name: &str, version: u64, changes: &[(String, Option<Vec<u8>>)]) {
    if let Some(tx) = FEED.get()
        && let Some(slot) = story_slot(name)
        && story_write(changes)
    {
        // A dropped request never affects the save. The next sync can recover it.
        let _ = tx.try_send(Event::Story(slot, version));
    }
}

fn picture(input: &mut impl Read) -> io::Result<Picture> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    let len = u32::from_le_bytes(bytes) as usize;
    if len != WIDTH * 112 * 4 && len != WIDTH * 154 * 4 {
        return Err(io::Error::other("invalid trophy dimensions"));
    }
    let mut buf = vec![0; len];
    input.read_exact(&mut buf)?;
    let mut pixels = Vec::with_capacity(len / 4);
    let mut alpha = Vec::with_capacity(len / 4);
    for rgba in buf.chunks_exact(4) {
        let a = rgba[3];
        let premul = |v: u8| ((u16::from(v) * u16::from(a) + 127) / 255) as u8;
        pixels.push([premul(rgba[0]), premul(rgba[1]), premul(rgba[2])]);
        alpha.push(a);
    }
    Ok(Picture {
        width: WIDTH as u32,
        height: (len / (4 * WIDTH)) as u32,
        pixels,
        alpha,
        corner: 16,
    })
}

fn receive(input: &mut impl Read, mut show: impl FnMut(Picture)) -> io::Result<u8> {
    let mut header = [0; 5];
    input.read_exact(&mut header)?;
    if &header[..4] != MAGIC || header[4] > MAX_BATCH {
        return Err(io::Error::other("invalid trophy response"));
    }
    for _ in 0..header[4] {
        show(picture(input)?);
    }
    Ok(header[4])
}

#[cfg(windows)]
fn worker(rx: mpsc::Receiver<Event>) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    // Fixed installed helper only. Never run a command from a profile or mod.
    let helper = std::path::Path::new(r"C:\Program Files\VI Mzz Launcher\vi-mzz-launcher.exe");
    let mut child = Command::new(helper)
        .arg("--mzz-trophy-worker")
        .env("MZZ_TROPHY_PROTOCOL", "2")
        .current_dir(helper.parent().unwrap())
        .creation_flags(0x0800_0000 | 0x0000_4000) // CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;
    let result = (|| {
        let mut writer = child.stdin.take().unwrap();
        let mut reader = child.stdout.take().unwrap();
        if receive(&mut reader, |_| {})? != 0 {
            return Err(io::Error::other("invalid baseline"));
        }
        tracing::info!("Mzz Vice 1.1 trophies ready, committed saves + Ctrl+Shift+F8 preview");
        for event in rx {
            writer.write_all(&event.encode())?;
            let count = receive(&mut reader, larp_gpu::overlay::show_mzz_trophy)?;
            tracing::info!(?event, count, "Mzz Vice trophy receipt");
            if count > 0 {
                tracing::info!(count, "Mzz Vice trophies queued");
            }
        }
        Ok(())
    })();
    drop(child.stdin.take());
    let _ = child.wait();
    result
}

pub fn start() {
    #[cfg(windows)]
    if std::env::var("MZZ_TROPHY_OVERLAY").as_deref() == Ok("1") {
        let (tx, rx) = mpsc::sync_channel(32);
        if FEED.set(tx).is_err() {
            return;
        }
        let spawned = std::thread::Builder::new()
            .name("mzz-trophies".into())
            .spawn(move || {
                if let Err(error) = worker(rx) {
                    tracing::warn!(%error, "Mzz Vice trophy worker offline");
                }
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "Mzz Vice trophy startup");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_test_and_verified_story_changes() {
        assert_eq!(&Event::Preview.encode()[..8], b"MZZTEST1");
        assert_eq!(
            &Event::Story(*b"SARC0015", 247).encode()[8..],
            &247u64.to_le_bytes()
        );
        assert!(!story_write(&[("Exchange".into(), Some(b"ASAV".to_vec()))]));
        assert!(!story_write(&[("Save Game Data".into(), None)]));
        assert!(story_write(&[(
            "Save Game Data".into(),
            Some(b"ASAV".to_vec())
        )]));
    }
    #[test]
    fn only_story_slots() {
        assert_eq!(story_slot("SARC0015"), Some(*b"SARC0015"));
        assert!(
            ["Player", "SARC0/00", "SARC0", "SARC00001", "SARC00é"]
                .iter()
                .all(|s| story_slot(s).is_none())
        );
    }
    #[test]
    fn invalid_or_truncated_packets_never_draw() {
        for bytes in [
            b"FAIL\x00".as_slice(),
            b"MZV1\xff",
            b"MZV1\x01\xff\xff\xff\xff",
            b"MZV1\x01",
        ] {
            assert!(receive(&mut &bytes[..], |_| panic!("unexpected draw")).is_err());
        }
    }
    #[test]
    fn wire_to_overlay() {
        let mut buf = b"MZV1\x01".to_vec();
        let size = WIDTH * 112 * 4;
        buf.extend((size as u32).to_le_bytes());
        buf.extend([255, 0, 100, 128]);
        buf.resize(9 + size, 0);
        let mut seen = 0;
        receive(&mut buf.as_slice(), |p| {
            assert_eq!(p.pixels[0], [128, 0, 50]);
            assert_eq!((p.width, p.height, p.alpha[0]), (652, 112, 128));
            seen += 1;
        })
        .unwrap();
        assert_eq!(seen, 1);
    }
}
