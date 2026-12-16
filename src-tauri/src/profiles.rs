//! Factory graphics profiles shipped with every installation.
//!
//! They are only written when missing; an existing user copy is never
//! overwritten by an update. Restoration is an explicit command.

use std::fs;
use std::path::Path;

const FACTORY: &[(&str, &str)] = &[
    ("stable", include_str!("../profiles/stable.json")),
];

pub fn ensure(root: &Path) -> Result<(), String> {
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    for (name, body) in FACTORY {
        let path = root.join(format!("{name}.json"));
        if !path.exists() {
            fs::write(&path, body).map_err(|e| format!("profil {name}: {e}"))?;
        }
    }
    Ok(())
}

pub fn restore(root: &Path, name: &str) -> Result<(), String> {
    let (_, body) = FACTORY.iter().find(|(candidate, _)| *candidate == name).ok_or("profil d’usine inconnu")?;
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let path = root.join(format!("{name}.json"));
    if path.exists() {
        let _ = fs::copy(&path, path.with_extension("bak"));
    }
    fs::write(path, body).map_err(|e| e.to_string())
}
