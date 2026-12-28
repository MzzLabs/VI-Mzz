use super::{selected_id, LOCK};
use crate::data_library::plain_dir;
use std::{
    fs,
    path::{Path, PathBuf},
};

const PICK: &str = "play-selection.txt";
const TITLE: &str = "7952987A";
fn branch(name: &str) -> bool {
    if name == "data-mods" {
        return true;
    }
    name.strip_prefix("data-play-")
        .is_some_and(|s| s.len() == 19 && s.bytes().all(|c| c.is_ascii_digit()))
}
fn valid(base: &Path, name: &str) -> bool {
    let dir = base.join(name);
    plain_dir(base)
        && plain_dir(&dir)
        && plain_dir(&dir.join(TITLE))
        && plain_dir(&dir.join(TITLE).join("saves"))
}
const VICE_LAYOUT: &str = "mzz-vodka-092-lite1";

#[derive(serde::Serialize, serde::Deserialize)]
struct External {
    external: String,
    previous: String,
}

fn external_pick(base: &Path) -> Option<External> {
    if base.file_name()?.to_str()? != VICE_LAYOUT {
        return None;
    }
    let bytes = fs::read(base.join(PICK)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn local_folder(path: &Path) -> bool {
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return false;
    }
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        let Some(Component::Prefix(prefix)) = path.components().next() else {
            return false;
        };
        let Prefix::Disk(letter) = prefix.kind() else {
            return false;
        };
        let drive = [letter as u16, 58, 92, 0];
        // SAFETY: NUL-terminated drive root, no retained references.
        let kind =
            unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(drive.as_ptr()) };
        if !matches!(kind, 2 | 3) {
            return false;
        }
    }
    path.ancestors().all(plain_dir)
}

fn external_root_ok(root: &Path, data: &Path) -> bool {
    if !local_folder(data)
        || !plain_dir(&data.join(TITLE))
        || !plain_dir(&data.join(TITLE).join("saves"))
        || data.join("saves").exists()
    {
        return false;
    }
    let (Ok(canonical), Ok(own)) = (data.canonicalize(), root.canonicalize()) else {
        return false;
    };
    let own = PathBuf::from(own.to_string_lossy().to_lowercase());
    let canonical = PathBuf::from(canonical.to_string_lossy().to_lowercase());
    !canonical.starts_with(&own) && !own.starts_with(&canonical)
}

fn clean_tree(dir: &Path, depth: usize, budget: &mut usize) -> bool {
    if depth > 9 || !plain_dir(dir) {
        return false;
    }
    let Ok(items) = fs::read_dir(dir) else {
        return false;
    };
    for entry in items {
        if *budget == 0 {
            return false;
        }
        *budget -= 1;
        let Ok(entry) = entry else { return false };
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            return false;
        };
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                return false;
            }
        }
        if meta.is_dir() {
            if !clean_tree(&path, depth + 1, budget) {
                return false;
            }
        } else if !meta.is_file() {
            return false;
        }
    }
    true
}

fn readable_external(root: &Path, data: &Path) -> bool {
    external_root_ok(root, data)
        && clean_tree(&data.join(TITLE), 0, &mut 16384)
        && !crate::trophies::save_slots(&data.join(TITLE)).is_empty()
}

pub(crate) fn approved_external(root: &Path, data: &Path) -> bool {
    let base = root.join("runtime-state").join(VICE_LAYOUT);
    let Some(pick) = external_pick(&base) else {
        return false;
    };
    let approved = Path::new(&pick.external);
    approved == data && readable_external(root, approved)
}

fn selection_value(base: &Path, mode: &str, key: &str) -> Result<String, String> {
    if base.file_name().and_then(|n| n.to_str()) != Some(VICE_LAYOUT) {
        return Err("Sélection externe indisponible sur ce moteur.".into());
    }
    let old = external_pick(base);
    let previous = match old {
        Some(pick) => pick.previous,
        None => selected(base)?.unwrap_or_else(|| "auto".to_owned()),
    };
    if previous != "auto" && !(branch(&previous) && valid(base, &previous)) {
        return Err("Partie précédente indisponible. Choisis une autre partie dans Mods.".into());
    }
    if mode == "restore-data" {
        return Ok(previous);
    }
    let root = base
        .parent()
        .and_then(Path::parent)
        .ok_or("Racine invalide")?;
    if !readable_external(root, Path::new(key)) {
        return Err("Choisis un dossier Data local indépendant contenant une partie lisible dans 7952987A/saves. Les liens et dossiers gérés par Mzz sont exclus.".into());
    }
    serde_json::to_string(&External {
        external: key.into(),
        previous,
    })
    .map_err(|e| e.to_string())
}

pub(crate) fn selected(base: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(base.join(PICK)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Ok(id) if id.starts_with('{') => {
            let pick = external_pick(base).ok_or("Dossier Data externe invalide.")?;
            let root = base
                .parent()
                .and_then(Path::parent)
                .ok_or("Racine invalide")?;
            if !external_root_ok(root, Path::new(&pick.external)) {
                return Err(
                    "Dossier externe indisponible. Rétablis le dossier précédent dans Data.".into(),
                );
            }
            Ok(Some(pick.external))
        }
        Ok(id) if id == "auto" => Ok(None),
        Ok(id) if branch(&id) && valid(base, &id) => Ok(Some(id)),
        _ => Err("Partie sélectionnée indisponible. Choisis une autre partie dans Mods.".into()),
    }
}
#[derive(serde::Serialize)]
pub struct Choice {
    folder: String,
    slot: crate::trophies::SaveSlot,
}
fn continued_base(base: &Path) -> bool {
    base.file_name().and_then(|n| n.to_str()) == Some(crate::continued::ID)
}

fn allowed_folder(folder: &str, continued: bool) -> bool {
    matches!(folder, "data" | "data-kerosene") || branch(folder)
        || (!continued && matches!(folder, "data-garage" | "data-chainsaw" | "data-bbc"))
}

fn order_choices(list: &mut [Choice], continued: bool) {
    // Match the story reader. Break identical timestamp/version ties in favour
    // of an isolated copy, so toggling Kerosene cannot affect the main save.
    list.sort_by(|a, b| {
        b.slot.saved_unix.cmp(&a.slot.saved_unix)
            .then(b.slot.version.cmp(&a.slot.version))
            .then_with(|| if continued {
                branch(&b.folder).cmp(&branch(&a.folder))
                    .then((a.folder == "data").cmp(&(b.folder == "data")))
                    .then(b.folder.cmp(&a.folder))
            } else {
                a.folder.cmp(&b.folder)
            })
    });
}

fn choices(base: &Path) -> Result<Vec<Choice>, String> {
    let mut list = Vec::new();
    let continued = continued_base(base);
    for entry in fs::read_dir(base).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let folder = entry.file_name().to_string_lossy().into_owned();
        if !allowed_folder(&folder, continued) || !valid(base, &folder) {
            continue;
        }
        for slot in crate::trophies::save_slots(&entry.path().join(TITLE)) {
            if slot.profile == TITLE {
                list.push(Choice {
                    folder: folder.clone(),
                    slot,
                });
            }
        }
    }
    order_choices(&mut list, continued);
    Ok(list)
}

pub(crate) fn latest_folder(base: &Path) -> Result<Option<String>, String> {
    Ok(choices(base)?.into_iter().next().map(|c| c.folder))
}

pub(super) fn check_kerosene(base: &Path, pinned: Option<&str>) -> Result<(), String> {
    if pinned.is_none() {
        let latest = latest_folder(base)?;
        if latest.as_deref() == Some("data") || (latest.is_none() && !valid(base, "data-kerosene")) {
            return Err("Choisis une copie de ta partie dans Mods avant d’utiliser Kerosene.".into());
        }
    }
    Ok(())
}

#[derive(serde::Serialize)]
pub struct Options {
    external: Option<String>,
    can_pick_external: bool,
    selected: Option<String>,
    entries: Vec<Choice>,
}
fn base() -> Result<PathBuf, String> {
    let root = crate::local_root();
    if crate::continued::selected(&crate::load_settings()) { return Ok(crate::continued::base(&root)); }
    if crate::progress::managed(&root,&crate::load_settings()) { return Ok(crate::progress::base(&root)); }
    let id = selected_id(&root).ok_or("Choix de partie indisponible pour ce moteur.")?;
    Ok(root.join("runtime-state").join(id))
}
#[tauri::command(async)]
pub fn play_choices() -> Result<Options, String> {
    let _guard = LOCK.lock().map_err(|e| e.to_string())?;
    let base = base()?;
    Ok(Options {
        external: external_pick(&base).map(|p| p.external),
        can_pick_external: base.file_name().and_then(|n| n.to_str()) == Some(VICE_LAYOUT),
        selected: selected(&base).unwrap_or_else(|_| Some("missing".into())),
        entries: choices(&base)?,
    })
}
fn fork(base: &Path, chosen: &Choice, all: bool) -> Result<String, String> {
    let src = base.join(&chosen.folder).join(TITLE);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let name = format!("data-play-{stamp}");
    let dest = base.join(&name);
    let staging = crate::save_staging_path(&dest, "play")?;
    let out = staging.join(TITLE);
    let source = Path::new(&chosen.slot.path)
        .parent()
        .and_then(Path::parent)
        .ok_or("Emplacement invalide")?;
    let container = source.strip_prefix(&src).map_err(|e| e.to_string())?;
    crate::data_library::preserve_save_profile(&src)?;
    fs::create_dir(&staging).map_err(|e| e.to_string())?;
    crate::data_library::checked_copy(&src, &out)?;
    if !all {
        // Only move siblings in the new private staging directory. Never change the source.
        let keep = out.join(container);
        let excluded = staging.join("other-slots");
        fs::create_dir(&excluded).map_err(|e| e.to_string())?;
        for item in
            fs::read_dir(keep.parent().ok_or("Conteneur invalide")?).map_err(|e| e.to_string())?
        {
            let item = item.map_err(|e| e.to_string())?;
            if item.path() != keep && item.file_name().to_string_lossy().starts_with("SARC") {
                fs::rename(item.path(), excluded.join(item.file_name()))
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    let slots = crate::trophies::save_slots(&out);
    if (!all && slots.len() != 1)
        || !slots
            .first()
            .is_some_and(|s| s.sha256 == chosen.slot.sha256 && s.slot == chosen.slot.slot)
    {
        return Err("Copie non validée. La sélection reste inchangée.".into());
    }
    fs::rename(staging, dest).map_err(|e| e.to_string())?;
    Ok(name)
}
#[tauri::command(async)]
pub fn select_play_save(mode: String, key: String) -> Result<(), String> {
    let _idle = crate::data_library::lock_idle()?;
    let _guard = LOCK.lock().map_err(|e| e.to_string())?;
    let base = base()?;
    let id = match mode.as_str() {
        "external" | "restore-data" => selection_value(&base, &mode, &key)?,
        "auto" => {
            if continued_base(&base) {
                super::require_pinned_for_local(&crate::local_root())?;
            }
            if continued_base(&base) && crate::local_root().join("runtimes")
                .join(crate::continued::ID).join("bin/plugins/Kerosene.asi").is_file()
            {
                check_kerosene(&base, None)?;
            }
            "auto".to_string()
        }
        "resume" if branch(&key) && valid(&base, &key) => key,
        "latest" | "slot" => {
            let list = choices(&base)?;
            let chosen = if mode == "latest" {
                list.first()
            } else {
                list.iter()
                    .find(|c| format!("{}|{}", c.slot.path, c.slot.sha256) == key)
            }
            .ok_or("Sauvegarde introuvable ou modifiée. Actualise la liste.")?;
            if mode == "latest"
                && selected(&base).ok().flatten().is_some_and(|id| {
                    list.iter().any(|entry| {
                        entry.folder == id
                            && entry.slot.sha256 == chosen.slot.sha256
                            && entry.slot.slot == chosen.slot.slot
                    })
                })
            {
                return Ok(());
            }
            // "Latest" pins today's choice. Only explicit "auto" follows future saves on Continued.
            if mode == "latest" && chosen.folder == "data" && crate::moonshot::selected(&crate::load_settings()) {
                "auto".into()
            } else if mode == "latest" && branch(&chosen.folder) {
                chosen.folder.clone()
            } else {
                fork(&base, chosen, mode == "latest")?
            }
        }
        _ => return Err("Sélection invalide.".into()),
    };
    crate::atomic_write(&base.join(PICK), id.as_bytes())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn external_paths_must_be_explicit_local_readable_and_isolated() {
        let temp = std::env::temp_dir().join(format!("mzz-vice-data-{}", std::process::id()));
        let root = temp.join("launcher");
        let base = root.join("runtime-state").join(VICE_LAYOUT);
        let data = temp.join("player");
        let main = base.join("data");
        for dir in [&main, &data] {
            fs::create_dir_all(dir.join(TITLE).join("saves")).unwrap();
        }
        assert!(!external_root_ok(&root, &main));
        assert!(!local_folder(Path::new("../data")));
        assert!(!local_folder(Path::new(r"\server\share")));
        assert!(external_root_ok(&root, &data));
        assert!(!approved_external(&root, &data));
        assert!(selection_value(&base, "external", data.to_str().unwrap()).is_err());
        let mark = External {
            external: data.display().to_string(),
            previous: "auto".into(),
        };
        fs::write(base.join(PICK), serde_json::to_vec(&mark).unwrap()).unwrap();
        assert_eq!(selected(&base).unwrap(), Some(mark.external));
        assert!(!approved_external(&root, &data));
        assert_eq!(selection_value(&base, "restore-data", "").unwrap(), "auto");
        fs::remove_dir_all(&temp).unwrap();
    }
    #[test]
    fn continued_empty_auto_and_missing_pin_are_distinct() {
        let root = std::env::temp_dir().join(format!("mzz-vc-latest-{}", std::process::id()));
        let base = root.join(crate::continued::ID);
        fs::create_dir_all(base.join("data/7952987A/saves")).unwrap();
        assert_eq!(latest_folder(&base).unwrap(), None);
        assert!(check_kerosene(&base, None).is_err());
        fs::create_dir_all(base.join("data-kerosene/7952987A/saves")).unwrap();
        assert!(check_kerosene(&base, None).is_ok());
        fs::write(base.join(PICK), "data-play-1797975214526867700").unwrap();
        assert!(selected(&base).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn continued_orders_saved_dates_before_private_ties() {
        fn entry(folder: &str, saved_unix: u64) -> Choice {
            Choice {
                folder: folder.into(),
                slot: crate::trophies::SaveSlot {
                    profile: TITLE.into(), slot: "SARC0001".into(), autosave: false,
                    title: "Test".into(), saved_unix, completion: 0.0, version: 3,
                    path: String::new(), size: 0, sha256: "aa".into(),
                },
            }
        }
        let private = "data-play-1797975214526867700";
        let mut list = [entry("data", 10), entry("data-kerosene", 10), entry(private, 10)];
        order_choices(&mut list, true);
        assert_eq!(list[0].folder, private);
        assert_eq!(list[1].folder, "data-kerosene");
        list[2].slot.saved_unix = 11;
        order_choices(&mut list, true);
        assert_eq!(list[0].folder, "data");
        assert!(!allowed_folder("data-chainsaw", true));
        assert!(allowed_folder("data-chainsaw", false));
        assert!(!allowed_folder("data-play-../evil", true));
    }

    #[test]
    fn only_private_branches_can_be_pinned() {
        assert!(!branch("../data"));
        assert!(!branch("data"));
        assert!(branch("data-mods"));
        assert!(!branch("data-play-123/456"));
        assert!(branch("data-play-1797975214526867700"));
    }
}
