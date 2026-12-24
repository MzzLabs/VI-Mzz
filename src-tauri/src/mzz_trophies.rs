//! Headless worker. Only the game owns the HUD. All I/O stays on this side of the pipe.
use crate::trophies;
use std::{
    collections::HashSet,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

fn card(id: &str) -> io::Result<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(io::Cursor::new(
        include_bytes!("../data/mzz-cards.zip").as_slice(),
    ))?;
    let item = zip.by_name(id)?;
    let len = item.size();
    if len != 652 * 112 * 4 && len != 652 * 154 * 4 {
        return Err(io::Error::other("unexpected card dimensions"));
    }
    let mut bytes = Vec::with_capacity(len as usize);
    item.take(len + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != len {
        return Err(io::Error::other("incomplete card"));
    }
    Ok(bytes)
}
fn packet(out: &mut impl Write, ids: &[String]) -> io::Result<()> {
    let cards: Vec<_> = ids.iter().take(55).filter_map(|id| card(id).ok()).collect();
    out.write_all(b"MZV1")?;
    out.write_all(&[cards.len() as u8])?;
    for bytes in cards {
        out.write_all(&(bytes.len() as u32).to_le_bytes())?;
        out.write_all(&bytes)?;
    }
    out.flush()
}
#[derive(Default)]
struct Session {
    profile: String,
    seen: HashSet<String>,
    ready: bool,
}
impl Session {
    fn record(
        &mut self,
        profile: &str,
        ids: impl Iterator<Item = String>,
        detailed: bool,
    ) -> Vec<String> {
        if self.profile != profile {
            self.profile = profile.to_owned();
            self.seen.clear();
            self.ready = false;
        }
        let notify = self.ready && detailed;
        let mut new = Vec::new();
        for id in ids {
            if self.seen.insert(id.clone()) && notify {
                new.push(id)
            }
        }
        self.ready |= detailed;
        new
    }
}
fn empty_profile(data: &Path) -> bool {
    fn no_slots(path: &Path, depth: u8) -> bool {
        let entries = match std::fs::read_dir(path) {
            Ok(dir) => dir,
            Err(e) => return e.kind() == io::ErrorKind::NotFound,
        };
        for entry in entries {
            let Ok(entry) = entry else { return false };
            if entry.file_name().to_string_lossy().starts_with("SARC") {
                return false;
            }
            if depth > 0 && entry.path().is_dir() && !no_slots(&entry.path(), depth - 1) {
                return false;
            }
        }
        true
    }
    data.is_dir() && no_slots(&data.join("7952987A/saves"), 3)
}
fn serve(root: &Path, data: &Path, mut input: impl Read, mut out: impl Write) -> io::Result<()> {
    let mut session = Session::default();
    let base = trophies::view(data, root, None, true);
    if base.available {
        session.record(
            &base.profile,
            base.trophies
                .into_iter()
                .filter(|r| r.state == "obtained")
                .map(|r| r.id),
            base.stats.detailed,
        );
    } else if empty_profile(data) {
        // A truly empty profile can earn its first trophy on the first commit.
        session.record(
            "7952987A",
            trophies::known_ids(root, "7952987A").into_iter(),
            true,
        );
    }
    packet(&mut out, &[])?;
    let mut name = [0u8; 8];
    loop {
        if input.read(&mut name[..1])? == 0 {
            return Ok(());
        }
        input.read_exact(&mut name[1..])?;
        if !name.starts_with(b"SARC") || !name[4..].iter().all(u8::is_ascii_digit) {
            return Err(io::Error::other("invalid save event"));
        }
        let slot = std::str::from_utf8(&name).unwrap();
        let view = trophies::view(data, root, Some(slot), true);
        let mut ids = Vec::new();
        if view.save.as_ref().is_some_and(|s| s.slot == slot) && view.stats.detailed {
            ids = session.record(&view.profile, view.current_awards.into_iter(), true);
        }
        packet(&mut out, &ids)?;
    }
}
pub fn run() -> io::Result<()> {
    if std::env::var("MZZ_TROPHY_OVERLAY").as_deref() != Ok("1") {
        return Err(io::Error::other("worker disabled"));
    }
    let root = crate::local_root();
    let data = PathBuf::from(
        std::env::var_os("LARP_DATA_DIR").ok_or_else(|| io::Error::other("missing data"))?,
    );
    if !data
        .canonicalize()?
        .starts_with(root.join("runtime-state").canonicalize()?)
    {
        return Err(io::Error::other("unmanaged save directory"));
    }
    serve(&root, &data, io::stdin().lock(), io::stdout().lock())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cards_cover_catalogue_and_fit_renderer() {
        let catalog: serde_json::Value =
            serde_json::from_str(include_str!("../data/trophies.json")).unwrap();
        let entries = catalog["trophies"].as_array().unwrap();
        assert_eq!(entries.len(), 55);
        for entry in entries {
            let id = entry["id"].as_str().unwrap();
            let mut out = vec![];
            packet(&mut out, &[id.to_owned()]).unwrap();
            assert_eq!(&out[..5], b"MZV1\x01", "{id}");
            assert_eq!(
                out.len() - 9,
                u32::from_le_bytes(out[5..9].try_into().unwrap()) as usize
            );
        }
    }
    #[test]
    fn silent_then_once_even_when_saves_alternate() {
        let mut session = Session::default();
        let mut feed = |profile: &str, ids: &[&str], ok| {
            session.record(profile, ids.iter().map(|x| x.to_string()), ok)
        };
        assert!(feed("A", &["a"], true).is_empty());
        assert_eq!(feed("A", &["a", "b", "b", "c"], true), ["b", "c"]);
        assert!(feed("A", &["a"], true).is_empty());
        assert!(feed("A", &["c"], true).is_empty());
        assert!(feed("B", &["d"], true).is_empty());
    }
    #[test]
    fn pipe_handles_missing_save_and_rejects_bad_names() {
        let root = std::env::temp_dir().join("vice-not-a-save");
        let mut out = vec![];
        serve(&root, &root, b"SARC0000SARC0015".as_slice(), &mut out).unwrap();
        assert_eq!(&out, b"MZV1\0MZV1\0MZV1\0");
        assert!(serve(&root, &root, b"SARC../0".as_slice(), &mut out).is_err());
    }
}
