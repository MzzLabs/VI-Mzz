//! Transactional, replayable migration from the portable 0.6.x layout.
//!
//! Migration copies; it never moves or deletes the source. The destination is
//! only marked complete by writing `MIGRATION.json` after the settings file.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Serialize)]
pub struct MigrationPreview {
    pub source: String,
    pub target: String,
    pub found: bool,
    pub already_migrated: bool,
    pub settings: bool,
    pub profiles: u64,
    pub saves: u64,
    pub cache_bytes: u64,
    pub runtime_receipts: u64,
    pub warnings: Vec<String>,
}

fn count_files(root: &Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.is_file() {
                total += 1;
            }
        }
    }
    total
}

fn dir_bytes(root: &Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Ok(meta) = entry.metadata() {
                total += meta.len();
            }
        }
    }
    total
}

pub fn candidate_sources() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(root) = std::env::var_os("MZZ_MIGRATION_ROOT").filter(|v| !v.is_empty()) {
        out.push(PathBuf::from(root));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("settings.json").is_file() {
                out.push(dir.to_path_buf());
            }
        }
    }
    if let Some(base) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        out.push(base.join("VI Mzz Launcher"));
        out.push(base.join("Mzz"));
    }
    out
}

pub fn preview(source: Option<&Path>, target: &Path) -> MigrationPreview {
    let source = source
        .map(Path::to_path_buf)
        .or_else(|| candidate_sources().into_iter().find(|path| path.join("settings.json").is_file()));
    let Some(source) = source else {
        return MigrationPreview { target: target.display().to_string(), ..Default::default() };
    };
    let settings = source.join("settings.json").is_file();
    let already = target.join("settings.json").is_file() && target != source;
    let mut warnings = Vec::new();
    if !settings {
        warnings.push("Aucun settings.json dans la source.".into());
    }
    if already {
        warnings.push("La destination contient déjà un settings.json : migration refusée.".into());
    }
    if source == target {
        warnings.push("Source et destination identiques.".into());
    }
    MigrationPreview {
        source: source.display().to_string(),
        target: target.display().to_string(),
        found: settings,
        already_migrated: already,
        settings,
        profiles: fs::read_dir(source.join("profiles")).map(|entries| entries.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).count() as u64).unwrap_or(0),
        saves: count_files(&source.join("data")),
        cache_bytes: dir_bytes(&source.join("runtime-caches")),
        runtime_receipts: fs::read_dir(source.join("runtimes")).map(|entries| entries.flatten().count() as u64).unwrap_or(0),
        warnings,
    }
}

pub fn apply(source: &Path, target: &Path, include_caches: bool) -> Result<MigrationPreview, String> {
    let preview = preview(Some(source), target);
    if !preview.found {
        return Err("Aucune installation portable à migrer.".into());
    }
    if preview.already_migrated || source == target {
        return Err("Migration impossible : destination déjà initialisée ou identique à la source.".into());
    }
    fs::create_dir_all(target).map_err(|e| e.to_string())?;
    for dir in ["profiles", "data", "runtimes", "backups", "logs"] {
        let from = source.join(dir);
        if from.is_dir() {
            crate::copy_tree(&from, &target.join(dir))?;
        }
    }
    if include_caches {
        let from = source.join("runtime-caches");
        if from.is_dir() {
            crate::copy_tree(&from, &target.join("runtime-caches"))?;
        }
    }
    let receipt = serde_json::json!({
        "schema": 1,
        "migrated_at": crate::launcher_state::now_iso(),
        "source": source.display().to_string(),
        "target": target.display().to_string(),
        "include_caches": include_caches,
        "profiles": preview.profiles,
        "saves": preview.saves,
        "cache_bytes": preview.cache_bytes,
    });
    fs::write(target.join("MIGRATION.json"), serde_json::to_vec_pretty(&receipt).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    // settings.json is the completion marker and is written last.
    fs::copy(source.join("settings.json"), target.join("settings.json")).map_err(|e| e.to_string())?;
    Ok(preview)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_and_apply_copy_without_deleting_the_source() {
        let root = std::env::temp_dir().join(format!("mzz-migrate-{}", std::process::id()));
        let source = root.join("portable");
        let target = root.join("installed");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(source.join("profiles")).unwrap();
        fs::create_dir_all(source.join("data/7952987A/saves")).unwrap();
        fs::write(source.join("settings.json"), b"{}").unwrap();
        fs::write(source.join("profiles/stable.json"), b"{}").unwrap();
        fs::write(source.join("data/7952987A/saves/a.sav"), b"save").unwrap();
        let preview = preview(Some(&source), &target);
        assert!(preview.found);
        assert_eq!(preview.profiles, 1);
        assert_eq!(preview.saves, 1);
        apply(&source, &target, false).unwrap();
        assert!(target.join("settings.json").is_file());
        assert!(target.join("MIGRATION.json").is_file());
        assert!(source.join("settings.json").is_file());
        assert!(apply(&source, &target, false).is_err());
        let _ = fs::remove_dir_all(root);
    }
}
