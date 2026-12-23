use super::{selected_id, LOCK};
use crate::data_library::plain_dir;
use std::{
    fs,
    path::{Path, PathBuf},
};

const PICK: &str = "play-selection.txt";
const TITLE: &str = "7952987A";
fn branch(name: &str) -> bool {
    if name == "data-mods" { return true; }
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
pub(super) fn selected(base: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(base.join(PICK)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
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
fn choices(base: &Path) -> Result<Vec<Choice>, String> {
    let mut list = Vec::new();
    for entry in fs::read_dir(base).map_err(|e| e.to_string())?.flatten() {
        let folder = entry.file_name().to_string_lossy().into_owned();
        if !(matches!(
            folder.as_str(),
            "data" | "data-garage" | "data-kerosene" | "data-chainsaw" | "data-bbc"
        ) || branch(&folder))
            || !valid(base, &folder)
        {
            continue;
        }
        for slot in crate::trophies::save_slots(&entry.path()) {
            if slot.profile == TITLE {
                list.push(Choice {
                    folder: folder.clone(),
                    slot,
                });
            }
        }
    }
    list.sort_by(|a, b| {
        b.slot
            .saved_unix
            .cmp(&a.slot.saved_unix)
            .then(b.slot.version.cmp(&a.slot.version))
            .then(a.folder.cmp(&b.folder))
    });
    Ok(list)
}
#[derive(serde::Serialize)]
pub struct Options {
    selected: Option<String>,
    entries: Vec<Choice>,
}
fn base() -> Result<PathBuf, String> {
    let root = crate::local_root();
    let id = selected_id(&root).ok_or("Choix de partie indisponible pour ce moteur.")?;
    Ok(root.join("runtime-state").join(id))
}
#[tauri::command(async)]
pub fn play_choices() -> Result<Options, String> {
    let _guard = LOCK.lock().map_err(|e| e.to_string())?;
    let base = base()?;
    Ok(Options {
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
        "auto" => "auto".to_string(),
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
            if mode == "latest" && selected(&base).ok().flatten().is_some_and(|id|
                list.iter().any(|entry|entry.folder==id && entry.slot.sha256==chosen.slot.sha256 && entry.slot.slot==chosen.slot.slot)) {
                return Ok(());
            }
            if mode == "latest" && branch(&chosen.folder) {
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
    fn only_private_branches_can_be_pinned() {
        assert!(!branch("../data"));
        assert!(!branch("data"));
        assert!(branch("data-mods"));
        assert!(!branch("data-play-123/456"));
        assert!(branch("data-play-1797975214526867700"));
    }
}
