//! Read-only validation of an existing game installation.
//!
//! The launcher no longer installs or downloads game content. It only locates
//! `game_scarlett_master.exe`, checks its size and, when a receipt exists,
//! checks the recorded hash.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize)]
pub struct GameValidation {
    pub detected: bool,
    pub exe: String,
    pub size: u64,
    pub structural: bool,
    pub essential: bool,
    pub integrity: String,
    pub receipt: String,
    pub compatible: bool,
    pub message: String,
}

fn find_exe(root: &Path, depth: usize) -> Option<PathBuf> {
    if depth > 2 {
        return None;
    }
    let entries = fs::read_dir(root).ok()?;
    let mut dirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path.file_name().is_some_and(|name| name.eq_ignore_ascii_case("game_scarlett_master.exe"))
        {
            return Some(path);
        }
        if path.is_dir() {
            dirs.push(path);
        }
    }
    for dir in dirs {
        if let Some(found) = find_exe(&dir, depth + 1) {
            return Some(found);
        }
    }
    None
}

pub fn validate(root: &Path) -> GameValidation {
    let Some(exe) = find_exe(root, 0) else {
        return GameValidation {
            detected: false,
            exe: String::new(),
            size: 0,
            structural: false,
            essential: false,
            integrity: "NOT_TESTED".into(),
            receipt: String::new(),
            compatible: false,
            message: "game_scarlett_master.exe introuvable.".into(),
        };
    };
    let size = fs::metadata(&exe).map(|m| m.len()).unwrap_or(0);
    let receipt_path = root.join("VI Mzz Game.json");
    let receipt = fs::read(&receipt_path)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
    let integrity = receipt
        .as_ref()
        .and_then(|r| r.get("exe_sha256").and_then(|v| v.as_str()))
        .filter(|expected| !expected.is_empty())
        .map(|expected| if crate::hash_file(&exe).eq_ignore_ascii_case(expected) { "VERIFIED" } else { "MISMATCH" })
        .unwrap_or("NOT_VERIFIED")
        .to_string();
    let essential = size > 100_000_000;
    GameValidation {
        detected: true,
        exe: exe.display().to_string(),
        size,
        structural: true,
        essential,
        integrity,
        receipt: if receipt_path.is_file() { receipt_path.display().to_string() } else { String::new() },
        compatible: essential,
        message: if essential { "Installation du jeu détectée.".into() } else { "Exécutable présent mais taille inattendue.".into() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_finds_the_exe_at_depth_one() {
        let root = std::env::temp_dir().join(format!("mzz-game-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("inner")).unwrap();
        fs::write(root.join("inner/game_scarlett_master.exe"), vec![0u8; 1024]).unwrap();
        let v = validate(&root);
        assert!(v.structural);
        assert!(!v.essential);
        assert_eq!(v.integrity, "NOT_VERIFIED");
        let _ = fs::remove_dir_all(root);
    }
}
