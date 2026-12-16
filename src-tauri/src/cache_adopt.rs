//! Discovery and adoption of compatible caches found outside the active root.
//!
//! A cache is never merged or moved implicitly. The launcher lists candidates
//! whose receipt names the expected identity, then copies one into the active
//! `runtime-caches/<cache_sha>` directory and verifies the copied receipt.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{Settings, PathStatus};

#[derive(Clone, Debug, Serialize)]
pub struct CacheCandidate {
    pub path: String,
    pub cache_sha: String,
    pub translator: String,
    pub state: String,
    pub verified: bool,
    pub bytes: u64,
    pub book_bytes: u64,
    pub files: u64,
    pub compatible: bool,
    pub active: bool,
    pub reason: String,
}

fn hex_sha(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn path_stats(root: &Path) -> (u64, u64) {
    let mut files = 0u64;
    let mut bytes = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Ok(meta) = entry.metadata() {
                files += 1;
                bytes = bytes.saturating_add(meta.len());
            }
        }
    }
    (files, bytes)
}

fn expected_translator(settings: &Settings) -> String {
    crate::translator_beside(Path::new(&settings.game_dir))
        .or_else(|| crate::translator_of_library(&crate::cache_root(settings)))
        .unwrap_or_default()
}

/// Roots that may hold a previous launcher's caches. Only known locations are
/// scanned, never an entire disk.
fn search_roots(settings: &Settings) -> Vec<PathBuf> {
    let mut roots = vec![crate::data_root(settings).join("runtime-caches")];
    if let Some(portable) = crate::portable_root() {
        roots.push(portable.join("runtime-caches"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        roots.push(local.join("VI Mzz Launcher").join("runtime-caches"));
        roots.push(local.join("Mzz").join("runtime-caches"));
    }
    if let Some(parent) = Path::new(&settings.game_dir).parent() {
        roots.push(parent.join("Mazz VIctory RTX 3060").join("MzzLauncher").join("runtime-caches"));
        roots.push(parent.join("MzzLauncher").join("runtime-caches"));
    }
    // Local archives of previous launcher generations. The user keeps the
    // historical caches outside the installed data root; only known archive
    // layouts are scanned, never an entire disk.
    let archive = Path::new(r"D:\mzz-archive");
    if let Ok(entries) = fs::read_dir(archive) {
        for entry in entries.flatten() {
            if !entry.path().is_dir() { continue; }
            for relative in [
                r"mzz-candidate\perm-data
untime-caches",
                r"localappdata-MzzLabs-VI-Mzz-Launcher
untime-caches",
                r"mzz-candidate\launcher-1.0-visual
untime-caches",
            ] {
                let candidate = entry.path().join(relative);
                if candidate.is_dir() { roots.push(candidate); }
            }
        }
    }
    for extra in std::env::var("MZZ_CACHE_ROOTS").unwrap_or_default().split(';') {
        if !extra.trim().is_empty() {
            roots.push(PathBuf::from(extra.trim()));
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    roots.retain(|root| {
        let key = root.canonicalize().unwrap_or_else(|_| root.clone());
        seen.insert(key)
    });
    roots
}

fn inspect_candidate(root: &Path, active: &Path, expected_sha: &str, expected_translator: &str) -> Option<CacheCandidate> {
    let receipt: serde_json::Value = serde_json::from_slice(&fs::read(root.join("preparation.json")).ok()?).ok()?;
    let status = receipt.get("status")?;
    let directory_sha = root.file_name()?.to_string_lossy().to_ascii_lowercase();
    let recorded_sha = status.get("cache_sha").and_then(|v| v.as_str()).unwrap_or("").trim().to_ascii_lowercase();
    let cache_sha = if hex_sha(&recorded_sha) { recorded_sha } else { directory_sha.clone() };
    let translator = status.get("translator").and_then(|v| v.as_str()).unwrap_or("").trim().to_owned();
    let state = status.get("state").and_then(|v| v.as_str()).unwrap_or("").to_owned();
    let verified = status.get("verified").and_then(|v| v.as_bool()).unwrap_or(false);
    let cache_present = root.join("cache").is_dir();
    let (files, bytes) = path_stats(&root.join("cache"));
    let book_bytes = BOOK_FILES.iter().filter_map(|name| {
        fs::metadata(root.join("cache").join("pipelines").join(name)).ok().map(|m| m.len())
    }).sum::<u64>();
    if files == 0 || !cache_present {
        return None;
    }
    let sha_ok = hex_sha(&cache_sha) && cache_sha.eq_ignore_ascii_case(expected_sha);
    let translator_ok = expected_translator.is_empty()
        || translator.is_empty()
        || translator.eq_ignore_ascii_case(expected_translator);
    let done = state == "done";
    let compatible = done && sha_ok && translator_ok;
    let reason = if !done {
        format!("préparation non terminée ({state})")
    } else if !sha_ok {
        "identité de cache différente".to_owned()
    } else if !translator_ok {
        "traducteur différent".to_owned()
    } else if translator.is_empty() {
        "identité vérifiée, traducteur non inscrit dans le reçu".to_owned()
    } else {
        "identité et traducteur concordants".to_owned()
    };
    let active = active.canonicalize().ok() == root.canonicalize().ok();
    Some(CacheCandidate {
        path: root.display().to_string(),
        cache_sha,
        translator,
        state,
        verified,
        bytes,
        book_bytes,
        files,
        compatible,
        active,
        reason,
    })
}

pub fn candidates(settings: &Settings) -> Vec<CacheCandidate> {
    let active = crate::cache_root(settings);
    let expected_sha = active.file_name().and_then(|name| name.to_str()).unwrap_or("").to_ascii_lowercase();
    let expected_translator = expected_translator(settings);
    let mut out = Vec::new();
    for root in search_roots(settings) {
        let Ok(entries) = fs::read_dir(&root) else { continue };
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with('.') || !entry.path().is_dir() {
                continue;
            }
            if let Some(candidate) = inspect_candidate(&entry.path(), &active, &expected_sha, &expected_translator) {
                out.push(candidate);
            }
        }
    }
    out.sort_by(|a, b| b.compatible.cmp(&a.compatible).then(b.bytes.cmp(&a.bytes)));
    out.dedup_by(|a, b| a.path.eq_ignore_ascii_case(&b.path));
    out
}

#[cfg(windows)]
fn free_space(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut available = 0u64;
    let mut total = 0u64;
    let mut free = 0u64;
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut available, &mut total, &mut free) };
    (ok != 0).then_some(available)
}

#[cfg(not(windows))]
fn free_space(_path: &Path) -> Option<u64> {
    None
}

/// Files that hold the title's recipe book and its tracking marks, but not the
/// host PSO library. These are the portable part of a cache: they name what the
/// title has made and can be rebuilt by a full preparation on the current
/// runtime.
const BOOK_FILES: &[&str] = &[
    "known-pipelines.bin",
    "known-shaders.bin",
    "early-pipelines.txt",
    "slow-pipelines.txt",
    "warm-done.txt",
    "warm-bad.txt",
    "static-samplers.txt",
];

fn copy_book(source: &Path, staging: &Path) -> Result<(u64, u64), String> {
    let from = source.join("cache").join("pipelines");
    let to = staging.join("cache").join("pipelines");
    fs::create_dir_all(&to).map_err(|e| e.to_string())?;
    let mut files = 0u64;
    let mut bytes = 0u64;
    for name in BOOK_FILES {
        let source_file = from.join(name);
        if !source_file.is_file() {
            continue;
        }
        let target = to.join(name);
        fs::copy(&source_file, &target).map_err(|e| format!("copie de {name}: {e}"))?;
        files += 1;
        bytes = bytes.saturating_add(fs::metadata(&target).map_err(|e| e.to_string())?.len());
    }
    if !to.join("known-pipelines.bin").is_file() {
        return Err("Le cache source ne contient pas known-pipelines.bin.".into());
    }
    Ok((files, bytes))
}

/// Publish the already-staged recipe book into a non-empty active cache.
/// Shader files and the existing host library are never touched. Each target
/// file is moved to a dated backup before the staged one is renamed into place;
/// on any failure the previous files are restored.
fn publish_book(staging: &Path, active: &Path, source: &Path, cache_sha: &str) -> Result<(u64, u64), String> {
    let to = active.join("cache").join("pipelines");
    fs::create_dir_all(&to).map_err(|e| e.to_string())?;
    if !staging.join("known-pipelines.bin").is_file() {
        return Err("La copie des recettes ne contient pas known-pipelines.bin.".into());
    }
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_millis();
    let backup = active.join("book-backups").join(stamp.to_string());
    fs::create_dir_all(&backup).map_err(|e| e.to_string())?;
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut published: Vec<String> = Vec::new();
    let mut files = 0u64;
    let mut bytes = 0u64;
    for name in BOOK_FILES {
        let from = staging.join(name);
        if !from.is_file() { continue; }
        let to_file = to.join(name);
        if to_file.exists() {
            let backup_file = backup.join(name);
            fs::rename(&to_file, &backup_file).map_err(|e| format!("sauvegarde de {name}: {e}"))?;
            moved.push((to_file.clone(), backup_file));
        }
        if let Err(error) = fs::rename(&from, &to_file) {
            for (target, previous) in moved.iter().rev() {
                let _ = fs::rename(previous, target);
            }
            return Err(format!("publication de {name}: {error}"));
        }
        let len = fs::metadata(&to_file).map(|m| m.len()).unwrap_or(0);
        files += 1;
        bytes = bytes.saturating_add(len);
        published.push(name.to_string());
    }
    let recipes = fs::read(source.join("preparation.json")).ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|value| value.get("status")?.get("pipelines_known")?.as_u64())
        .unwrap_or(0);
    let receipt = serde_json::json!({
        "schema": 1,
        "merged_at": crate::launcher_state::now_iso(),
        "source": source.display().to_string(),
        "cache_sha": cache_sha,
        "recipes": recipes,
        "files": published,
        "bytes": bytes,
        "backup": if moved.is_empty() { serde_json::Value::Null } else { serde_json::Value::String(backup.display().to_string()) }
    });
    fs::write(active.join("book-merge.json"), serde_json::to_vec_pretty(&receipt).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    Ok((files, bytes))
}

pub fn adopt(settings: &Settings, source: &str, book_only: bool) -> Result<PathStatus, String> {
    let source = PathBuf::from(source).canonicalize().map_err(|e| format!("Cache source introuvable : {e}"))?;
    let active = crate::cache_root(settings);
    let expected_sha = active.file_name().and_then(|name| name.to_str()).unwrap_or("").to_ascii_lowercase();
    let expected_translator = expected_translator(settings);
    crate::logging::event("cache", "info", "cache_adopt_started", serde_json::json!({"source": source.display().to_string(), "target": active.display().to_string()}));
    let candidate = inspect_candidate(&source, &active, &expected_sha, &expected_translator)
        .ok_or("Cache candidat introuvable ou sans contenu.")?;
    if !candidate.compatible {
        return Err(format!("Cache incompatible : {}", candidate.reason));
    }
    if candidate.active {
        return Err("Ce cache est déjà le cache actif.".into());
    }
    let active_has_content = active.join("preparation.json").is_file()
        || path_stats(&active.join("cache")).0 > 0;
    if active_has_content {
        return Err("Un cache actif existe déjà : aucune fusion implicite.".into());
    }
    let required = candidate.bytes.saturating_add(512 * 1024 * 1024);
    if let Some(available) = free_space(&active) {
        if available < required {
            return Err(format!(
                "Espace insuffisant : {:.2} Go disponibles, {:.2} Go nécessaires (copie + marge).",
                available as f64 / 1_073_741_824.0,
                required as f64 / 1_073_741_824.0
            ));
        }
    }
    crate::logging::event("cache", "info", "cache_adopt_space_checked", serde_json::json!({"bytes": candidate.bytes, "required": required}));
    let parent = active.parent().ok_or("Emplacement de cache invalide.")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_millis();
    let staging = parent.join(format!(".adopt-{}-{stamp}", candidate.cache_sha));
    let _ = fs::remove_dir_all(&staging);
    crate::logging::event("cache", "info", "cache_adopt_copy_started", serde_json::json!({"source": source.display().to_string(), "staging": staging.display().to_string()}));
    if book_only {
        if let Err(error) = copy_book(&source, &staging) {
            let _ = fs::remove_dir_all(&staging);
            return Err(format!("Copie des recettes interrompue : {error}"));
        }
    } else if let Err(error) = crate::copy_tree(&source, &staging) {
        let _ = fs::remove_dir_all(&staging);
        return Err(format!("Copie du cache interrompue : {error}"));
    }
    crate::logging::event("cache", "info", if book_only { "cache_book_copy_finished" } else { "cache_adopt_copy_finished" }, serde_json::json!({"staging": staging.display().to_string()}));
    if book_only {
        let active_has_content = active.exists()
            && (path_stats(&active.join("cache")).0 > 0 || active.join("preparation.json").is_file());
        if active_has_content {
            // The active cache contains the translated shaders. Merge only the
            // recipe book; never replace the shader cache or the host library.
            if let Err(error) = publish_book(&staging, &active, &source, &candidate.cache_sha) {
                let _ = fs::remove_dir_all(&staging);
                return Err(format!("Fusion des recettes interrompue, cache actif intact : {error}"));
            }
            let _ = fs::remove_dir_all(&staging);
            crate::logging::event("cache", "info", "cache_book_merged", serde_json::json!({
                "source": source.display().to_string(),
                "target": active.display().to_string(),
                "sha256": candidate.cache_sha,
            }));
            return Ok(crate::path_status_at(&active.join("cache"), &active, "cache-"));
        }
        if active.exists() {
            fs::remove_dir_all(&active).map_err(|e| format!("Nettoyage du dossier actif vide impossible : {e}"))?;
        }
        if let Err(error) = fs::rename(&staging, &active) {
            let _ = fs::remove_dir_all(&staging);
            return Err(format!("Activation des recettes copiées impossible : {error}"));
        }
        crate::logging::event("cache", "info", "cache_book_adopted", serde_json::json!({
            "source": source.display().to_string(),
            "target": active.display().to_string(),
            "sha256": candidate.cache_sha,
        }));
        return Ok(crate::path_status_at(&active.join("cache"), &active, "cache-"));
    }
    let copied_receipt = staging.join("preparation.json");
    let copied_ok = serde_json::from_slice::<serde_json::Value>(&fs::read(&copied_receipt).map_err(|e| e.to_string())?)
        .ok()
        .and_then(|value| value.get("status")?.get("cache_sha")?.as_str().map(str::to_owned))
        .is_some_and(|sha| sha.eq_ignore_ascii_case(&candidate.cache_sha));
    let (copied_files, copied_bytes) = path_stats(&staging.join("cache"));
    if !copied_ok || copied_files != candidate.files || copied_bytes != candidate.bytes {
        let _ = fs::remove_dir_all(&staging);
        return Err("Vérification de la copie échouée ; le cache source est intact.".into());
    }
    if active.exists() {
        let active_files = path_stats(&active.join("cache")).0;
        if active_files > 0 || active.join("preparation.json").is_file() {
            let _ = fs::remove_dir_all(&staging);
            return Err("Le dossier de cache actif n’est pas vide.".into());
        }
        fs::remove_dir_all(&active).map_err(|e| format!("Nettoyage du dossier actif vide impossible : {e}"))?;
    }
    if let Err(error) = fs::rename(&staging, &active) {
        let _ = fs::remove_dir_all(&staging);
        return Err(format!("Activation du cache copié impossible : {error}"));
    }
    crate::logging::event("cache", "info", "cache_adopted", serde_json::json!({
        "source": source.display().to_string(),
        "target": active.display().to_string(),
        "sha256": candidate.cache_sha,
        "bytes": candidate.bytes,
        "files": candidate.files,
    }));
    Ok(crate::path_status_at(&active.join("cache"), &active, "cache-"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn receipt(root: &Path, sha: &str, state: &str, translator: &str) {
        fs::create_dir_all(root.join("cache")).unwrap();
        fs::write(root.join("cache/artifact.bin"), b"cache").unwrap();
        let body = serde_json::json!({"status": {"state": state, "cache_sha": sha, "translator": translator, "verified": false}});
        fs::write(root.join("preparation.json"), serde_json::to_vec(&body).unwrap()).unwrap();
    }

    #[test]
    fn a_book_merge_preserves_shaders_and_backs_up_the_previous_book() {
        let root = std::env::temp_dir().join(format!("mzz-book-merge-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let staging = root.join("staging");
        let active = root.join("active");
        fs::create_dir_all(&staging).unwrap();
        fs::create_dir_all(active.join("cache/shaders")).unwrap();
        fs::create_dir_all(active.join("cache/pipelines")).unwrap();
        fs::write(staging.join("known-pipelines.bin"), b"new book").unwrap();
        fs::write(staging.join("known-shaders.bin"), b"new shaders").unwrap();
        fs::write(active.join("cache/shaders/keep.bin"), b"translated").unwrap();
        fs::write(active.join("cache/pipelines/known-pipelines.bin"), b"old book").unwrap();
        let (files, bytes) = publish_book(&staging, &active, Path::new("source"), &"a".repeat(64)).unwrap();
        assert_eq!(files, 2);
        assert_eq!(bytes, 19);
        assert_eq!(fs::read(active.join("cache/shaders/keep.bin")).unwrap(), b"translated");
        assert_eq!(fs::read(active.join("cache/pipelines/known-pipelines.bin")).unwrap(), b"new book");
        assert!(active.join("book-merge.json").is_file());
        assert!(fs::read_dir(active.join("book-backups")).unwrap().next().is_some());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn only_matching_done_receipts_are_compatible() {
        let base = std::env::temp_dir().join(format!("mzz-cache-candidate-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let active = base.join("active").join("a".repeat(64));
        let good = base.join("good").join("a".repeat(64));
        let stale = base.join("stale").join("b".repeat(64));
        receipt(&good, &"a".repeat(64), "done", "translator 1");
        receipt(&stale, &"b".repeat(64), "done", "translator 1");
        let expected = "a".repeat(64);
        let good = inspect_candidate(&good, &active, &expected, "translator 1").unwrap();
        let stale = inspect_candidate(&stale, &active, &expected, "translator 1").unwrap();
        assert!(good.compatible);
        assert!(!stale.compatible);
        assert!(!stale.reason.is_empty());
        let _ = fs::remove_dir_all(base);
    }
}
