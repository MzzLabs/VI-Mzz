use super::*;
use larp_settings::store::Ini;
use serde::{Deserialize, Serialize};
const MAX_RECORDS: usize = 3;

fn allowed(path: &str) -> bool {
    matches!(path, "options.ini" | "env.ini")
        || path
            .strip_prefix("data/")
            .and_then(|tail| tail.strip_suffix("/settings.ini"))
            .is_some_and(discover::valid_title_id)
}

const LIMIT: u64 = 4 << 20;
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Stamp {
    hash: String,
    identity: String,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
struct Record {
    path: String,
    old: Option<Stamp>,
    new: String,
    #[serde(default)]
    remove: bool,
}
#[derive(Serialize, Deserialize)]
struct Journal {
    id: String,
    records: Vec<Record>,
    written: usize,
}
pub struct Edit {
    record: Record,
    before: Vec<u8>,
    after: Vec<u8>,
}
fn snapshot(path: &Path) -> Result<(Option<Stamp>, Vec<u8>)> {
    clean(path)?;
    if !path.try_exists()? {
        return Ok((None, vec![]));
    }
    let md = path.metadata()?;
    #[cfg(unix)]
    let identity = {
        use std::os::unix::fs::MetadataExt;
        ensure!(md.nlink() == 1);
        format!("{}:{}:{:?}", md.dev(), md.ino(), md.modified()?)
    };
    #[cfg(windows)]
    let identity = format!("{:?}:{:?}", md.created()?, md.modified()?);
    let b = read(path, LIMIT)?;
    Ok((
        Some(Stamp {
            hash: digest(&b),
            identity,
        }),
        b,
    ))
}
pub fn preview(
    root: &Path,
    path: &str,
    change: impl FnOnce(&mut Ini) -> Result<()>,
) -> Result<Option<Edit>> {
    ensure!(allowed(path));
    let (old, before) = snapshot(&inside(root, Path::new(path))?)?;
    let mut i = Ini::decode(&before)?;
    change(&mut i)?;
    let after = i.encode();
    ensure!(after.len() as u64 <= LIMIT && Ini::decode(&after)?.encode() == after);
    Ok((before != after).then(|| Edit {
        record: Record {
            path: path.into(),
            old,
            new: digest(&after),
            remove: false,
        },
        before,
        after,
    }))
}
pub fn archive_legacy(root: &Path) -> Result<Vec<Edit>> {
    let mut edits = vec![];
    for name in [
        "options.ini",
        "env.ini",
        &discover::settings_rel(&discover::title_id(root, None)),
    ] {
        if let Some(e) = preview(root, name, |i| {
            i.migrate();
            Ok(())
        })? {
            edits.push(e)
        }
    }
    Ok(edits)
}
fn journal(root: &Path) -> PathBuf {
    root.join("settings-backup/pending.json")
}
fn recover_locked(root: &Path) -> Result<()> {
    let path = inside(root, Path::new("settings-backup/pending.json"))?;
    clean(&path)?;
    if !path.try_exists()? {
        return Ok(());
    }
    let j: Journal = parse(&read(&path, LIMIT)?)?;
    ensure!(
        !j.id.is_empty()
            && j.id.bytes().all(|b| b.is_ascii_digit() || b == b'-')
            && j.records.len() <= MAX_RECORDS
    );
    let dir = inside(root, &Path::new("settings-backup").join(&j.id))?;
    for (n, e) in j.records.iter().enumerate().rev() {
        ensure!(allowed(&e.path));
        let p = inside(root, Path::new(&e.path))?;
        let (now, _) = snapshot(&p)?;
        let hash = now.as_ref().map(|x| &x.hash);
        if hash == e.old.as_ref().map(|x| &x.hash) {
            continue;
        }
        ensure!(
            hash == if e.remove { None } else { Some(&e.new) },
            "external edit during recovery"
        );
        if let Some(old) = &e.old {
            let b = read(&dir.join(format!("{n}.bak")), LIMIT)?;
            ensure!(digest(&b) == old.hash);
            atomic(&p, &b)?
        } else {
            fs::remove_file(&p)?
        }
    }
    atomic(&dir.join("rolled-back.json"), &canonical(&j)?)?;
    remove_pending(root)
}
fn remove_pending(root: &Path) -> Result<()> {
    fs::remove_file(journal(root))?;
    #[cfg(unix)]
    fs::File::open(root.join("settings-backup"))?.sync_all()?;
    Ok(())
}
pub(crate) fn recover_for_play(root: &Path) -> Result<()> {
    recover_locked(root)
}
pub fn apply(root: &Path, edits: &[Edit]) -> Result<()> {
    save(root, edits).map(|_| ())
}
pub fn save(root: &Path, edits: &[Edit]) -> Result<Option<String>> {
    let _lock = lock(root, ".launcher-start.lock")?;
    crate::launch::ensure_idle(root)?;
    recover_locked(root)?;
    save_locked(root, edits)
}
pub(crate) fn save_locked(root: &Path, edits: &[Edit]) -> Result<Option<String>> {
    if edits.is_empty() {
        return Ok(None);
    }
    let result = commit(root, edits, usize::MAX);
    if result.is_err() {
        recover_locked(root)?
    }
    let id = result?;
    if let Err(e) = prune(root) {
        eprintln!("Backup cleanup: {e:#}");
    }
    Ok(Some(id))
}

// Delete only files we own. Never recurse into unexpected subdirectories.
fn prune(root: &Path) -> Result<()> {
    for id in snapshots(root)?.into_iter().skip(50) {
        let dir = inside(root, &Path::new("settings-backup").join(&id))?;
        if dir.join("pinned").try_exists()? || dir.join(".pinned").try_exists()? {
            continue;
        }
        let applied = dir.join("applied.json");
        let Ok(j) = read(&applied, LIMIT).and_then(|bytes| parse::<Journal>(&bytes)) else {
            continue;
        };
        if j.id != id || j.written != j.records.len() || j.written > MAX_RECORDS {
            continue;
        }
        for name in (0..j.written)
            .map(|i| format!("{i}.bak"))
            .chain(["journal.json".into(), "applied.json".into()])
        {
            let p = inside(&dir, Path::new(&name))?;
            if p.is_file() {
                fs::remove_file(p)?;
            }
        }
        let _ = fs::remove_dir(&dir);
    }
    Ok(())
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit() || b == b'-')
}
pub fn snapshots(root: &Path) -> Result<Vec<String>> {
    let dir = inside(root, Path::new("settings-backup"))?;
    clean(&dir)?;
    let mut ids = vec![];
    if dir.try_exists()? {
        for item in fs::read_dir(dir)? {
            let item = item?;
            let id = item.file_name().to_string_lossy().into_owned();
            if valid_id(&id)
                && clean(&item.path()).is_ok()
                && item.path().join("applied.json").is_file()
            {
                ids.push(id)
            }
        }
    }
    ids.sort_by_key(|id| {
        std::cmp::Reverse(
            id.split('-')
                .next_back()
                .and_then(|s| s.parse::<u128>().ok()),
        )
    });
    Ok(ids)
}
pub fn restore(root: &Path, id: &str, undo: bool) -> Result<Option<String>> {
    ensure!(valid_id(id));
    let dir = inside(root, &Path::new("settings-backup").join(id))?;
    let j: Journal = parse(&read(&dir.join("applied.json"), LIMIT)?)?;
    ensure!(j.id == id && j.records.len() == j.written && j.written <= MAX_RECORDS);
    let mut edits = vec![];
    for (n, e) in j.records.iter().enumerate() {
        ensure!(allowed(&e.path));
        let (old, before) = snapshot(&inside(root, Path::new(&e.path))?)?;
        if undo {
            ensure!(
                old.as_ref().map(|s| &s.hash) == if e.remove { None } else { Some(&e.new) },
                "Settings changed since save"
            );
        }
        let after = read(&dir.join(format!("{n}.bak")), LIMIT)?;
        let new = digest(&after);
        ensure!(e.old.as_ref().map_or(after.is_empty(), |s| s.hash == new));
        Ini::decode(&after)?;
        if before != after || old.is_some() != e.old.is_some() {
            edits.push(Edit {
                record: Record {
                    path: e.path.clone(),
                    old,
                    new,
                    remove: e.old.is_none(),
                },
                before,
                after,
            });
        }
    }
    save(root, &edits)
}
fn commit(root: &Path, edits: &[Edit], interrupt_at: usize) -> Result<String> {
    let mut j = Journal {
        id: nonce(),
        records: edits.iter().map(|e| e.record.clone()).collect(),
        written: 0,
    };
    let dir = inside(root, &Path::new("settings-backup").join(&j.id))?;
    clean(&dir)?;
    fs::create_dir_all(&dir)?;
    let mut paths = std::collections::BTreeSet::new();
    for (n, e) in edits.iter().enumerate() {
        let p = inside(root, Path::new(&e.record.path))?;
        ensure!(
            paths.insert(p.clone()) && snapshot(&p)?.0 == e.record.old,
            "stale edit"
        );
        atomic(&dir.join(format!("{n}.bak")), &e.before)?
    }
    atomic(&dir.join("journal.json"), &canonical(&j)?)?;
    atomic(&journal(root), &canonical(&j)?)?;
    for (n, e) in edits.iter().enumerate() {
        let p = inside(root, Path::new(&e.record.path))?;
        ensure!(snapshot(&p)?.0 == e.record.old, "changed since preview");
        fs::create_dir_all(p.parent().unwrap())?;
        if e.record.remove {
            fs::remove_file(&p)?
        } else {
            atomic(&p, &e.after)?;
        }
        ensure!(n != interrupt_at, "interrupt");
        if !e.record.remove {
            ensure!(Ini::decode(&read(&p, LIMIT)?)?.encode() == e.after);
        }
        j.written += 1;
        atomic(&journal(root), &canonical(&j)?)?
    }
    atomic(&dir.join("applied.json"), &canonical(&j)?)?;
    remove_pending(root)?;
    Ok(j.id)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crash_recover_and_retry() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        let orig = b"frame_cap=auto\r\n; keep\r\n";
        fs::write(root.join("options.ini"), orig).unwrap();
        fs::write(root.join("env.ini"), b"LARP_FRAME_PACING=1").unwrap();
        for at in 0..2 {
            let edits = archive_legacy(root).unwrap();
            assert!(commit(root, &edits, at).is_err());
            recover_locked(root).unwrap();
            assert_eq!(fs::read(root.join("options.ini")).unwrap(), orig)
        }
        apply(root, &archive_legacy(root).unwrap()).unwrap();
        assert!(archive_legacy(root).unwrap().is_empty());
    }
    #[test]
    fn changed_and_excluded() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        assert!(preview(root, "saves/config", |_| Ok(())).is_err());
        let edit = preview(root, "options.ini", |i| i.set("", "vsync", "off"))
            .unwrap()
            .unwrap();
        fs::write(root.join("options.ini"), "external").unwrap();
        assert!(apply(root, &[edit]).is_err());
        assert_eq!(fs::read(root.join("options.ini")).unwrap(), b"external")
    }
}

#[test]
fn bounded_history_preserves_pins() -> Result<()> {
    let d = tempfile::tempdir()?;
    for i in 0..54 {
        let dir = d.path().join(format!("settings-backup/1-{i}"));
        fs::create_dir_all(&dir)?;
        let j = Journal {
            id: format!("1-{i}"),
            records: vec![],
            written: 0,
        };
        fs::write(dir.join("applied.json"), canonical(&j)?)?;
        if i == 1 {
            fs::write(dir.join("pinned"), [])?;
        }
    }
    prune(d.path())?;
    let left = snapshots(d.path())?;
    ensure!(left.len() == 51 && left.contains(&"1-1".into()) && left[0] == "1-53");
    Ok(())
}

#[test]
fn journal_accepts_only_canonical_settings_paths() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let valid = "data/1234ABCD/settings.ini";
    fs::create_dir_all(root.join("data/1234ABCD"))?;
    let edit = preview(root, valid, |i| i.set_game("frame_rate", "60"))?.unwrap();
    let id = save(root, &[edit])?.unwrap();
    assert!(root.join(valid).is_file());
    restore(root, &id, true)?;
    assert!(!root.join(valid).exists());
    for name in [
        "data/../settings.ini",
        "data/ZZZZZZZZ/settings.ini",
        "data/1234ABCD/../settings.ini",
        "data/1234567/settings.ini",
        "data/123456789/settings.ini",
        "data/1234ABCD/settings.ini.bak",
        "controls.ini",
    ] {
        assert!(preview(root, name, |_| Ok(())).is_err());
    }
    Ok(())
}
