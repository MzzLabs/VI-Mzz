
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize)]
pub struct Library {
    path: String,
    folder: Option<String>,
    runtime: Option<String>,
    cache_sha: String,
    translator: String,
    version: String,
    state: String,
    updated_unix: u64,
    active: bool,
    shaders: bool,
    pipelines: bool,
    shader_counts: Option<(u64, u64)>,
    pipeline_counts: Option<(u64, u64)>,
    removable: bool,
    note: &'static str,
}

fn sha_key(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

use crate::data_library::plain_dir;

fn contains_files(path: &Path) -> bool {
    plain_dir(path) && fs::read_dir(path).is_ok_and(|mut entries| entries.any(|entry| entry.is_ok()))
}

fn only_entries(path: &Path, allowed: &[&str]) -> bool {
    fs::read_dir(path).is_ok_and(|mut entries| entries.all(|entry| {
        entry.is_ok_and(|entry| allowed.iter().any(|name| entry.file_name() == *name))
    }))
}

impl Library {
    fn managed(
        folder: &Path,
        active: &Path,
        runtimes: &[crate::runtime_manager::RuntimeRecord],
    ) -> Option<Self> {
        let key = folder.file_name()?.to_str()?;
        let cache = folder.join("cache");
        if !sha_key(key) || !plain_dir(folder) || !plain_dir(&cache) {
            return None;
        }
        let shaders = contains_files(&cache.join("shaders"));
        let pipelines = contains_files(&cache.join("pipelines"));
        if !shaders && !pipelines {
            return None;
        }
        let receipt = crate::read_preparation_receipt(folder);
        let status = receipt.as_ref().map(|receipt| &receipt.status);
        let translator = status.map_or("", |status| status.translator.trim());
        let identity = !translator.is_empty()
            && status.is_some_and(|status| status.cache_sha.trim().eq_ignore_ascii_case(key));
        let owners: Vec<_> = runtimes.iter().filter(|runtime| {
            runtime.cache_sha.eq_ignore_ascii_case(key) && runtime.translator.trim() == translator
        }).collect();
        let graphics_only = only_entries(folder, &["cache", "preparation.json", "book-merge.json"])
            && only_entries(&cache, &["shaders", "pipelines"])
            && ["shaders", "pipelines"].iter().all(|name| {
                let child = cache.join(name);
                !child.exists() || plain_dir(&child)
            });
        let active = folder == active || folder.canonicalize().ok() == active.canonicalize().ok();
        let note = if !identity {
            "Identité du cache non confirmée"
        } else if owners.len() > 1 {
            "Bibliothèque partagée par plusieurs versions"
        } else if !graphics_only {
            "Le dossier contient d’autres données"
        } else {
            ""
        };
        let version = owners.first().map_or_else(String::new, |runtime| {
            [runtime.name.as_str(), runtime.version.as_str()].join(" ")
        });
        Some(Self {
            path: folder.display().to_string(),
            folder: None,
            runtime: None,
            cache_sha: key.to_ascii_lowercase(),
            translator: translator.into(),
            version,
            state: status.map_or_else(String::new, |status| status.state.clone()),
            updated_unix: fs::metadata(folder.join("preparation.json")).and_then(|info| info.modified())
                .ok().and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |time| time.as_secs()),
            active,
            shaders,
            pipelines,
            shader_counts: status.filter(|_| identity).and_then(|status| {
                status.evidence.shaders_translated.zip(status.evidence.shaders_known)
            }),
            pipeline_counts: status.filter(|_| identity).and_then(|status| {
                status.evidence.library_ready.zip(status.evidence.library_total)
            }),
            removable: note.is_empty(),
            note,
        })
    }

    fn runtime_managed(settings: &crate::Settings) -> Option<Self> {
        if !crate::larp::selected(settings) {
            return None;
        }
        let profile = crate::larp::profile_snapshot(&crate::local_root(), settings).ok()?;
        let cache = PathBuf::from(profile.cache_dir);
        let shaders = contains_files(&cache.join("shaders"));
        let pipelines = contains_files(&cache.join("pipelines"));
        if !shaders && !pipelines {
            return None;
        }
        // A managed runtime names its own cache; only a community build that
        // declares no manifest falls back to the compatibility layer's name.
        let runtime = crate::runtime_manager::managed_manifest(&crate::app_paths(), Path::new(&profile.runtime))
            .map(|(manifest, _)| manifest.name.trim().to_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| match crate::larp::Kind::of(Path::new(&profile.runtime)) {
                crate::larp::Kind::Vodka => "VODKA".to_owned(),
                crate::larp::Kind::Larp => "LARP".to_owned(),
            });
        let folder = cache.parent().and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned());
        Some(Self {
            path: cache.display().to_string(), folder, runtime: Some(runtime),
            cache_sha: String::new(), translator: String::new(),
            version: String::new(), state: String::new(), updated_unix: 0, active: true, shaders,
            pipelines, shader_counts: None, pipeline_counts: None, removable: false, note: "Cache Stable géré par le runtime sélectionné",
        })
    }
}

#[tauri::command]
pub fn graphics_libraries() -> Vec<Library> {
    let settings = crate::load_settings();
    let paths = crate::app_paths();
    let active = crate::cache_root(&settings);
    let runtimes = crate::runtime_manager::inventory(&paths, &settings.runtime_path, &settings.runtime_sha);
    let mut libraries = vec![];
    if plain_dir(&paths.caches_dir) {
        libraries.extend(fs::read_dir(&paths.caches_dir).ok().into_iter().flatten().flatten()
            .filter_map(|entry| Library::managed(&entry.path(), &active, &runtimes)));
    }
    libraries.extend(Library::runtime_managed(&settings));
    libraries.sort_by_key(|library| (!library.active, std::cmp::Reverse(library.updated_unix)));
    libraries
}

#[cfg(windows)]
pub(crate) fn runtime_process_present() -> Result<bool, String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    let names = ["grand theft auto vi.exe", "game_scarlett_master.exe", "vi mzz engine.exe",
        "larp.exe", "vodka-continued.exe", "vodka.exe", "vodka-launcher.exe", "darner.exe", "victory.exe"];
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err("Impossible de vérifier les processus Windows.".into());
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut valid = Process32FirstW(snapshot, &mut entry) != 0;
        let result = if !valid {
            Err("Impossible de lire les processus Windows.".into())
        } else {
            let mut found = false;
            while valid && !found {
                let len = entry.szExeFile.iter().position(|unit| *unit == 0).unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
                found = names.contains(&name.as_str());
                valid = !found && Process32NextW(snapshot, &mut entry) != 0;
            }
            Ok(found)
        };
        CloseHandle(snapshot);
        result
    }
}

#[tauri::command]
pub async fn delete_graphics_library(cache_sha: String, translator: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = crate::data_library::lock_idle()?;
        let settings = crate::load_settings();
        let paths = crate::app_paths();
        let active = crate::cache_root(&settings);
        let runtimes = crate::runtime_manager::inventory(&paths, &settings.runtime_path, &settings.runtime_sha);
        delete_managed(&paths.caches_dir, &cache_sha, &translator, &active, &runtimes)
    }).await.map_err(|error| error.to_string())?
}

#[tauri::command(async)]
pub fn archive_graphics_library(cache_sha: String, translator: String) -> Result<(), String> {
    let _guard = crate::data_library::lock_idle()?;
    let settings = crate::load_settings();
    let paths = crate::app_paths();
    let active = crate::cache_root(&settings);
    let runtimes = crate::runtime_manager::inventory(&paths, &settings.runtime_path, &settings.runtime_sha);
    let folder = validated_folder(&paths.caches_dir, &cache_sha, &translator, &active, &runtimes)?;
    let dest = crate::data_library::archive_destination("graphics", &cache_sha)?;
    fs::rename(folder, dest).map_err(|error| error.to_string())
}

fn delete_managed(
    root: &Path,
    key: &str,
    translator: &str,
    active: &Path,
    runtimes: &[crate::runtime_manager::RuntimeRecord],
) -> Result<(), String> {
    let folder = validated_folder(root, key, translator, active, runtimes)?;
    let root = folder.parent().ok_or("Dossier de bibliothèque invalide.")?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?.as_nanos();
    let staged = root.join(format!(".deleting-{key}-{stamp}"));
    // Move the entire identity together so a renderer can never see half of
    // the shaders/pipelines pair or a receipt claiming the removed files.
    fs::rename(&folder, &staged).map_err(|error| format!("Impossible d’isoler la bibliothèque : {error}"))?;
    fs::remove_dir_all(&staged).map_err(|error| format!(
        "Bibliothèque désactivée. Suppression incomplète dans {} : {error}", staged.display()
    ))
}

fn validated_folder(
    root: &Path,
    key: &str,
    translator: &str,
    active: &Path,
    runtimes: &[crate::runtime_manager::RuntimeRecord],
) -> Result<PathBuf, String> {
    if !sha_key(key) || translator.trim().is_empty() || !plain_dir(root) {
        return Err("Identité de bibliothèque invalide.".into());
    }
    let root = root.canonicalize().map_err(|error| error.to_string())?;
    let folder = root.join(key);
    let library = Library::managed(&folder, active, runtimes).ok_or("Bibliothèque introuvable.")?;
    if !library.removable || library.translator != translator {
        return Err("Cette bibliothèque n’est plus l’ensemble graphique sélectionné.".into());
    }
    Ok(folder)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deletes_only_the_confirmed_graphics_identity() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("mzz-graphics-library-{}-{stamp}", std::process::id()));
        let key = "0".repeat(64);
        let folder = root.join(&key);
        let cache = folder.join("cache");
        fs::create_dir_all(cache.join("shaders")).unwrap();
        fs::create_dir_all(cache.join("pipelines")).unwrap();
        fs::write(cache.join("shaders").join("shader"), b"shader").unwrap();
        fs::write(cache.join("pipelines").join("pipeline"), b"pipeline").unwrap();
        let neighbor = root.join("other");
        fs::write(&neighbor, b"keep").unwrap();
        let mut status = crate::idle_preload_status();
        status.cache_sha = key.clone();
        status.translator = "fixture 1".into();
        let receipt = crate::PreparationReceipt { status, artifacts: vec![], fingerprints: vec![] };
        fs::write(folder.join("preparation.json"), serde_json::to_vec(&receipt).unwrap()).unwrap();

        assert!(delete_managed(&root, "../other", "fixture 1", &folder, &[]).is_err());
        assert!(delete_managed(&root, &key, "fixture 2", &folder, &[]).is_err());
        let unrelated = cache.join("unrelated");
        fs::write(&unrelated, b"keep").unwrap();
        assert!(delete_managed(&root, &key, "fixture 1", &folder, &[]).is_err());
        fs::remove_file(unrelated).unwrap();

        delete_managed(&root, &key, "fixture 1", &folder, &[]).unwrap();
        assert!(!folder.exists());
        assert_eq!(fs::read(&neighbor).unwrap(), b"keep");
        fs::remove_file(neighbor).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
