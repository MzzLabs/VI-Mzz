//! Headless worker for Vice 1.x and external presentation for LMB.
#[cfg(windows)]
#[path="lmb_hud.rs"]
mod lmb_hud;
#[cfg(windows)]
pub(crate) use lmb_hud::start_lmb;
#[cfg(not(windows))]
pub(crate) fn start_lmb(_:u32,_:std::path::PathBuf,_:std::path::PathBuf){}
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
// Bound history per profile. No save content, private paths or account identifiers.
fn record_evidence(root: &Path, entry: serde_json::Value) -> io::Result<()> {
    let path = root.join("trophies/vice-receipts.json");
    std::fs::create_dir_all(path.parent().unwrap())?;
    let mut list: Vec<serde_json::Value> = match std::fs::metadata(&path) {
        Ok(m) if m.len() <= 1024 * 1024 => serde_json::from_slice(&std::fs::read(&path)?)?,
        Ok(_) => return Err(io::Error::other("unexpected journal size")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => vec![],
        Err(e) => return Err(e),
    };
    list.push(entry);
    let extra = list.len().saturating_sub(128);
    list.drain(..extra);
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&tmp, serde_json::to_vec(&list)?)?;
    std::fs::rename(tmp, path)
}

fn serve(
    root: &Path,
    data: &Path,
    mut input: impl Read,
    mut out: impl Write,
    v2: bool,
) -> io::Result<()> {
    let mut session = Session::default();
    let base = trophies::view(data, root, None, false);
    let mut snapshots = std::collections::HashMap::new();
    for s in &base.slots {
        snapshots.insert((s.profile.clone(), s.slot.clone()), s.sha256.clone());
    }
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
        let mut bytes = [0; 8];
        if v2 {
            input.read_exact(&mut bytes)?;
        }
        let version = u64::from_le_bytes(bytes);
        if v2 && &name == b"MZZTEST1" && version == 0 {
            let rgba = include_bytes!("../data/vice-preview.rgba");
            out.write_all(b"MZV1\x01")?;
            out.write_all(&(rgba.len() as u32).to_le_bytes())?;
            out.write_all(rgba)?;
            out.flush()?;
            continue;
        }
        if !name.starts_with(b"SARC") || !name[4..].iter().all(u8::is_ascii_digit) {
            return Err(io::Error::other("invalid save event"));
        }
        let slot = std::str::from_utf8(&name).unwrap();
        let mut ids = Vec::new();
        let view = if v2 {
            if version == 0 {
                return Err(io::Error::other("empty commit version"));
            }
            trophies::committed_view(data, root, slot, version)
        } else {
            Some(trophies::view(data, root, Some(slot), true))
        };
        if let Some(view) = view.filter(|v| v.stats.detailed) {
            if let Some(save) = view.save.filter(|s| s.slot == slot) {
                let key = (save.profile.clone(), save.slot.clone());
                let changed = snapshots.get(&key) != Some(&save.sha256);
                let stored = trophies::known_ids(root, &save.profile);
                if changed && view.current_awards.iter().all(|id| stored.contains(id)) {
                    snapshots.insert(key, save.sha256.clone());
                    ids = session.record(&save.profile, view.current_awards.into_iter(), true);
                    if v2 {
                        let evidence = serde_json::json!({"event":"Save Game Data","slot":slot,
                            "version":version,"sha256":save.sha256,"saved":save.saved_unix,
                            "new_ids":ids,"profile_awards":view.stats.awards_done});
                        if let Err(e) = record_evidence(root, evidence) {
                            eprintln!("Mzz trophy journal: {e}")
                        }
                    }
                }
            }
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
    let v2 = std::env::var("MZZ_TROPHY_PROTOCOL").as_deref() == Ok("2");
    let requested = std::env::var_os("MZZ_TROPHY_DATA").map(PathBuf::from);
    if !authorized(&root, &data, requested.as_deref(), v2) {
        return Err(io::Error::other("unapproved save directory"));
    }
    serve(&root, &data, io::stdin().lock(), io::stdout().lock(), v2)
}
fn authorized(root: &Path, data: &Path, requested: Option<&Path>, v2: bool) -> bool {
    if !data.is_absolute() || !data.is_dir() {
        return false;
    }
    let Ok(real) = data.canonicalize() else {
        return false;
    };
    if v2
        && !requested
            .is_some_and(|p| p.is_absolute() && p.canonicalize().ok().as_ref() == Some(&real))
    {
        return false;
    }
    if root
        .join("runtime-state")
        .canonicalize()
        .is_ok_and(|base| real.starts_with(base))
    {
        return true;
    }
    v2 && crate::mods_manager::selection::approved_external(root, data)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_preview_does_not_create_any_files() {
        let root = std::env::temp_dir().join(format!("preview-unwritten-{}", std::process::id()));
        assert!(!root.exists());
        let mut out = vec![];
        serve(
            &root,
            &root,
            b"MZZTEST1\0\0\0\0\0\0\0\0".as_slice(),
            &mut out,
            true,
        )
        .unwrap();
        assert_eq!(&out[..10], b"MZV1\0MZV1\x01");
        assert_eq!(out.len(), 14 + 652 * 112 * 4);
        assert!(serve(
            &root,
            &root,
            b"MZZTEST1\x01\0\0\0\0\0\0\0".as_slice(),
            &mut out,
            true
        )
        .is_err());
        assert!(serve(&root, &root, b"MZZTEST1".as_slice(), &mut out, false).is_err());
        assert!(!root.exists());
    }
    #[test]
    fn bounded_evidence_and_untrusted_data() {
        let root = std::env::temp_dir().join(format!("mzz-receipts-{}", std::process::id()));
        let data = root.join("runtime-state/active");
        std::fs::create_dir_all(&data).unwrap();
        assert!(authorized(&root, &data, Some(&data), true));
        assert!(!authorized(&root, &data, Some(&root), true));
        assert!(!authorized(&root, &root, Some(&root), true));
        for n in 0..130 {
            record_evidence(&root, serde_json::json!(n)).unwrap();
        }
        let entries: Vec<u32> = serde_json::from_slice(
            &std::fs::read(root.join("trophies/vice-receipts.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(entries, (2..130).collect::<Vec<_>>());
        std::fs::remove_dir_all(&root).unwrap();
    }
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
        serve(
            &root,
            &root,
            b"SARC0000SARC0015".as_slice(),
            &mut out,
            false,
        )
        .unwrap();
        assert_eq!(&out, b"MZV1\0MZV1\0MZV1\0");
        assert!(serve(&root, &root, b"SARC../0".as_slice(), &mut out, false).is_err());
    }
}
