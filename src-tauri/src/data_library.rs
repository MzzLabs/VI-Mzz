use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize)]
pub struct DataLibrary {
    slots: Vec<crate::trophies::SaveSlot>,
    saves: Vec<ArchiveEntry>,
    graphics: Vec<ArchiveEntry>,
    runtimes: Vec<ArchiveEntry>,
}

#[derive(Serialize)]
struct ArchiveEntry {
    name: String,
    path: String,
    modified: u64,
    can_restore: bool,
}

pub(crate) fn plain_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|info| {
        if !info.is_dir() || info.file_type().is_symlink() {
            return false;
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if info.file_attributes() & 0x400 != 0 {
                return false;
            }
        }
        true
    })
}

pub(crate) fn archive_root(kind: &str) -> PathBuf {
    crate::app_paths().data_root.join("data-archives").join(kind)
}

pub(crate) fn archive_destination(kind: &str, name: &str) -> Result<PathBuf, String> {
    let root = archive_root(kind);
    fs::create_dir_all(&root).map_err(|error| error.to_string())?;
    if !plain_dir(&root) || !root.parent().is_some_and(plain_dir) {
        return Err("Dossier d’archives redirigé.".into());
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?.as_nanos();
    Ok(root.join(format!("{name}-{stamp}")))
}

fn entries(root: &Path, kind: &str) -> Vec<ArchiveEntry> {
    if !plain_dir(root) { return Vec::new(); }
    let mut list: Vec<_> = fs::read_dir(root).into_iter().flatten().flatten().filter_map(|entry| {
        let path = entry.path();
        let name = entry.file_name().into_string().ok()?;
        if name.starts_with('.') || !plain_dir(&path) { return None; }
        let modified = entry.metadata().and_then(|info| info.modified()).ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |time| time.as_secs());
        let can_restore = match kind {
            "saves" => path.join("archived-slot.json").is_file(),
            "graphics" | "runtimes" => archive_identity(&name).is_some(),
            _ => false,
        };
        Some(ArchiveEntry { name, path: path.display().to_string(), modified, can_restore })
    }).collect();
    list.sort_by_key(|item| std::cmp::Reverse(item.modified));
    list
}

#[tauri::command(async)]
pub fn data_library(app: tauri::AppHandle) -> DataLibrary {
    let settings = crate::load_settings();
    let data_dir = crate::trophies_data_dir(&settings);
    if data_dir.is_dir() { crate::trophies::watch(app, data_dir.clone()); }
    data_library_snapshot(&data_dir)
}

fn data_library_snapshot(data_dir: &Path) -> DataLibrary {
    let mut runtimes = entries(&archive_root("runtimes"), "runtimes");
    let retired = crate::app_paths().data_root.join("retired-runtimes-20261212");
    if plain_dir(&retired) {
        runtimes.extend(entries(&retired, "").into_iter().filter(|entry| entry.name != "store"));
        runtimes.extend(entries(&retired.join("store"), ""));
    }
    DataLibrary {
        slots: crate::trophies::save_slots(data_dir),
        saves: entries(&archive_root("saves"), "saves"),
        graphics: entries(&archive_root("graphics"), "graphics"),
        runtimes,
    }
}

fn save_container(selected: &str) -> Result<(PathBuf, crate::trophies::SaveSlot), String> {
    let settings = crate::load_settings();
    let root = crate::trophies_data_dir(&settings);
    let slot = crate::trophies::save_slots(&root).into_iter().find(|slot| slot.path == selected)
        .ok_or("Sauvegarde introuvable.")?;
    let file = Path::new(&slot.path);
    let container = file.parent().and_then(Path::parent).ok_or("Conteneur introuvable.")?;
    let relative = container.strip_prefix(&root).map_err(|error| error.to_string())?;
    let mut branch = root.clone();
    if !plain_dir(&branch) { return Err("Dossier de sauvegarde redirigé.".into()); }
    for component in relative.components() {
        branch.push(component);
        if !plain_dir(&branch) { return Err("Dossier de sauvegarde redirigé.".into()); }
    }
    Ok((container.to_path_buf(), slot))
}

#[tauri::command(async)]
pub fn open_save_slot(path: String) -> Result<(), String> {
    crate::open_path(&save_container(&path)?.0)
}

#[tauri::command(async)]
pub fn open_data_archive(path: String) -> Result<(), String> {
    let list = data_library_snapshot(&crate::trophies_data_dir(&crate::load_settings()));
    if list.saves.iter().chain(&list.graphics).chain(&list.runtimes).any(|entry| entry.path == path) {
        return crate::open_path(Path::new(&path));
    }
    Err("Archive introuvable.".into())
}

pub(crate) fn lock_idle() -> Result<std::sync::MutexGuard<'static, ()>, String> {
    let guard = crate::save_operation_lock()?;
    #[cfg(windows)]
    if crate::cache_library::runtime_process_present()? {
        return Err("Quittez le runtime avant de modifier la bibliothèque.".into());
    }
    Ok(guard)
}

#[tauri::command(async)]
pub fn archive_save_slot(path: String) -> Result<(), String> {
    let _guard = lock_idle()?;
    let (container, slot) = save_container(&path)?;
    let root = crate::trophies_data_dir(&crate::load_settings());
    let relative = container.strip_prefix(&root).map_err(|error| error.to_string())?;
    let name = slot.slot;
    if !name.starts_with("SARC") || !name.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("Nom de sauvegarde invalide.".into());
    }
    let dest = archive_destination("saves", &name)?;
    let staging = crate::save_staging_path(&dest, "save-archive")?;
    let payload = staging.join("container");
    checked_copy(&container, &payload)?;
    let origin = serde_json::to_vec(relative).map_err(|error| error.to_string())?;
    fs::write(staging.join("archived-slot.json"), origin).map_err(|error| error.to_string())?;
    fs::rename(staging, dest).map_err(|error| error.to_string())
}

pub(crate) fn checked_copy(source: &Path, target: &Path) -> Result<(), String> {
    let original = verified_files(source)?;
    if original.is_empty() { return Err("La sauvegarde est vide.".into()); }
    crate::copy_tree(source, target)?;
    if verified_files(target)? != original || verified_files(source)? != original {
        return Err("Échec de la vérification de la copie.".into());
    }
    Ok(())
}

fn archive_identity(name: &str) -> Option<&str> {
    let (id, stamp) = name.rsplit_once('-')?;
    if id.is_empty() || id.starts_with('.') || !id.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
        || stamp.parse::<u128>().is_err() {
        return None;
    }
    Some(id)
}

#[tauri::command(async)]
pub fn restore_data_archive(path: String, kind: String) -> Result<(), String> {
    let _guard = lock_idle()?;
    if !matches!(kind.as_str(), "saves" | "graphics" | "runtimes") {
        return Err("Type d’archive invalide.".into());
    }
    let root = archive_root(&kind);
    let source = Path::new(&path);
    if !plain_dir(&root) || !root.parent().is_some_and(plain_dir) ||
        source.parent() != Some(&root) || source.file_name().is_none() || !plain_dir(source) {
        return Err("Archive introuvable.".into());
    }
    if kind == "saves" {
        return restore_save_archive(source);
    }
    let id = source.file_name().and_then(|name| name.to_str()).and_then(archive_identity)
        .ok_or("Archive sans identité connue.")?;
    let paths = crate::app_paths();
    let dest_root = if kind == "graphics" {
        let receipt = crate::read_preparation_receipt(source).ok_or("Identité du cache introuvable.")?;
        if !receipt.status.cache_sha.eq_ignore_ascii_case(id) || receipt.status.translator.trim().is_empty() {
            return Err("Identité du cache invalide.".into());
        }
        paths.caches_dir
    } else {
        if !source.join("VI Mzz Engine.json").is_file() {
            return Err("Manifeste du runtime introuvable.".into());
        }
        paths.runtimes_dir
    };
    fs::create_dir_all(&dest_root).map_err(|error| error.to_string())?;
    if !plain_dir(&dest_root) { return Err("Dossier de destination redirigé.".into()); }
    let dest = dest_root.join(id);
    if fs::symlink_metadata(&dest).is_ok() { return Err("Une version de même identité est déjà présente.".into()); }
    fs::rename(source, dest).map_err(|error| error.to_string())
}

fn restore_save_archive(source: &Path) -> Result<(), String> {
    let bytes = fs::read(source.join("archived-slot.json")).map_err(|error| error.to_string())?;
    let relative: PathBuf = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    let mut dest = crate::trophies_data_dir(&crate::load_settings());
    if !plain_dir(&dest) || !relative.components().all(|part| matches!(part, std::path::Component::Normal(_))) {
        return Err("Emplacement de sauvegarde invalide.".into());
    }
    let parent = relative.parent().ok_or("Emplacement de sauvegarde invalide.")?;
    for part in parent.components() {
        dest.push(part);
        if !plain_dir(&dest) { return Err("Ce profil de jeu n’existe plus ou a été redirigé.".into()); }
    }
    let name = relative.file_name().ok_or("Emplacement de sauvegarde invalide.")?;
    dest.push(name);
    if fs::symlink_metadata(&dest).is_ok() { return Err("Une sauvegarde occupe déjà cet emplacement.".into()); }
    preserve_save_profile(&dest)?;
    let staged = crate::save_staging_path(&dest, "restore-slot")?;
    checked_copy(&source.join("container"), &staged)?;
    #[cfg(windows)]
    if crate::cache_library::runtime_process_present()? {
        return Err("Le runtime a démarré pendant la vérification.".into());
    }
    fs::rename(staged, dest).map_err(|error| error.to_string())
}


fn verified_files(root: &Path) -> Result<Vec<(PathBuf, u64, String)>, String> {
    fn walk(root: &Path, dir: &Path, files: &mut Vec<(PathBuf, u64, String)>) -> Result<(), String> {
        if !plain_dir(dir) { return Err("Dossier de données redirigé.".into()); }
        for entry in fs::read_dir(dir).map_err(|error| error.to_string())? {
            let path = entry.map_err(|error| error.to_string())?.path();
            let info = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
            if info.is_dir() {
                walk(root, &path, files)?;
            } else {
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    if info.file_attributes() & 0x400 != 0 { return Err("Fichier de données redirigé.".into()); }
                }
                if !info.is_file() || info.file_type().is_symlink() {
                    return Err("Fichier de données redirigé.".into());
                }
                let sha = crate::hash_file(&path);
                if sha.is_empty() { return Err("Fichier de données illisible.".into()); }
                files.push((path.strip_prefix(root).map_err(|error| error.to_string())?.into(), info.len(), sha));
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(root, root, &mut files)?;
    files.sort();
    Ok(files)
}

pub(crate) fn preserve_save_profile(source: &Path) -> Result<(), String> {
    let title_dir = source.ancestors().find(|ancestor| ancestor.file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("7952987A")))
        .ok_or("Impossible d’identifier le dossier 7952987A pour la sauvegarde de sécurité.")?;
    let desktop = crate::shortcuts::desktop_dir()?.join("VI Mzz - récupération");
    let secondary = Path::new("D:/mzz-archive/save-recovery");
    let work = archive_destination("save-recovery-work", "7952987A")?;
    let name = work.file_name().ok_or("Dossier de copie invalide.")?;
    let copies = [desktop.join(name).join("7952987A"), secondary.join(name).join("7952987A"), work.join("7952987A")];
    let expected = verified_files(title_dir)?;
    if expected.is_empty() { return Err("Aucune donnée à protéger.".into()); }
    for copy in &copies {
        crate::copy_tree(title_dir, copy)?;
        if verified_files(copy)? != expected { return Err("La copie de récupération est incomplète.".into()); }
    }
    if verified_files(title_dir)? != expected {
        return Err("Les sauvegardes ont changé pendant la vérification.".into());
    }
    Ok(())
}

#[tauri::command(async)]
pub fn delete_save_slot(path: String) -> Result<(), String> {
    let _guard = lock_idle()?;
    let (source, slot) = save_container(&path)?;
    preserve_save_profile(&source)?;
    #[cfg(windows)]
    if crate::cache_library::runtime_process_present()? {
        return Err("Le runtime a démarré pendant la vérification.".into());
    }
    if crate::hash_file(Path::new(&slot.path)) != slot.sha256 {
        return Err("Les sauvegardes ont changé pendant la vérification.".into());
    }
    let staged = crate::save_staging_path(&source, "delete-slot")?;
    fs::rename(&source, &staged).map_err(|error| error.to_string())?;
    fs::remove_dir_all(&staged).map_err(|error| format!("Suppression incomplète dans {} : {error}", staged.display()))
}

#[tauri::command(async)]
pub fn retire_runtime(id: String, archive: bool) -> Result<(), String> {
    let _guard = lock_idle()?;
    if id.is_empty() || id.starts_with('.') ||
        !id.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte)) {
        return Err("Identifiant de runtime invalide.".into());
    }
    let settings = crate::load_settings();
    let paths = crate::app_paths();
    let runtime = crate::runtime_manager::inventory(&paths, &settings.runtime_path, &settings.runtime_sha)
        .into_iter().find(|runtime| runtime.managed && runtime.id == id)
        .ok_or("Runtime géré introuvable.")?;
    let source = paths.runtimes_dir.join(&id);
    if !plain_dir(&paths.runtimes_dir) || !plain_dir(&source) {
        return Err("Dossier du runtime redirigé.".into());
    }
    let resolved = source.canonicalize().map_err(|error| error.to_string())?;
    let active = Path::new(&settings.runtime_path).canonicalize().ok();
    if runtime.active || active.is_some_and(|path| path.starts_with(&resolved)) {
        return Err("Sélectionnez un autre runtime avant de retirer celui-ci.".into());
    }
    if archive {
        let dest = archive_destination("runtimes", &id)?;
        return fs::rename(&source, &dest).map_err(|error| error.to_string());
    }
    let staged = crate::save_staging_path(&source, "delete-runtime")?;
    fs::rename(&source, &staged).map_err(|error| error.to_string())?;
    fs::remove_dir_all(&staged).map_err(|error| format!("Suppression incomplète dans {} : {error}", staged.display()))
}



#[tauri::command(async)]
pub fn delete_data_archive(path: String, kind: String) -> Result<(), String> {
    let _guard = lock_idle()?;
    let paths = crate::app_paths();
    let candidate = Path::new(&path);
    let mut allowed = match kind.as_str() {
        "saves" | "graphics" | "runtimes" => vec![archive_root(&kind)],
        _ => return Err("Type d’archive invalide.".into()),
    };
    if kind == "runtimes" {
        let retired = paths.data_root.join("retired-runtimes-20261212");
        allowed.push(retired.join("store"));
        allowed.push(retired);
    }
    let root = allowed.iter().find(|root| candidate.parent() == Some(root.as_path()))
        .ok_or("Archive introuvable.")?;
    let name = candidate.file_name().and_then(|part| part.to_str()).ok_or("Nom d’archive invalide.")?;
    if name.starts_with('.') || (kind == "runtimes" && name.eq_ignore_ascii_case("store"))
        || !plain_dir(candidate) || !plain_dir(root)
        || !root.parent().is_some_and(plain_dir) {
        return Err("Dossier d’archive non autorisé.".into());
    }
    let resolved_root = root.canonicalize().map_err(|e| e.to_string())?;
    let resolved = candidate.canonicalize().map_err(|e| e.to_string())?;
    if resolved.parent() != Some(&resolved_root) {
        return Err("L’archive est hors de son dossier.".into());
    }
    let settings = crate::load_settings();
    let mut protected = vec![crate::trophies_data_dir(&settings), PathBuf::from(&settings.runtime_path)];
    protected.extend(settings.registered_renderers.keys().map(PathBuf::from));
    if let Ok(profile) = crate::larp::profile_snapshot(&crate::local_root(), &settings) {
        protected.push(PathBuf::from(profile.cache_dir));
    }
    if protected.iter().filter_map(|path| path.canonicalize().ok())
        .any(|active| active.starts_with(&resolved) || resolved.starts_with(active)) {
        return Err("Cette archive correspond à des données en cours d’utilisation.".into());
    }
    fs::remove_dir_all(&resolved).map_err(|e| e.to_string())
}
