//! The Vice save family is independent from profile, graphics cache and install path.
//! Reuse the original physical directory on upgraded machines. Never copy a save on launch.
use crate::Settings;
use std::path::{Path, PathBuf};

pub(crate) fn base(root: &Path) -> PathBuf {
    let store = root.join("runtime-state");
    let existing = store.join("mzz-lmb-090");
    if existing.join("data").is_dir() || !store.join("vice-main").is_dir() && existing.is_dir() {
        existing
    } else {
        store.join("vice-main")
    }
}

pub(crate) fn managed(root: &Path, cfg: &Settings) -> bool {
    let exe = Path::new(&cfg.runtime_path);
    crate::moonshot::selected(cfg)
        && exe.starts_with(root.join("runtimes"))
        && !exe
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        && (exe == root.join("runtimes/mzz-lmb-090/larp.exe")
            || crate::runtime_manager::managed_manifest(&crate::app_paths(), exe)
                .is_some_and(|(m, _)| crate::moonshot::is_compat(&m)))
}

pub(crate) fn active(root: &Path) -> Result<PathBuf, String> {
    let folder = base(root);
    let name = crate::mods_manager::selection::selected(&folder)?.unwrap_or_else(|| "data".into());
    let data = folder.join(name);
    if data.parent() != Some(folder.as_path())
        || (data.exists() && !crate::data_library::plain_dir(&data))
    {
        return Err("Partie active inaccessible. Vérifie la sélection dans Mods.".into());
    }
    Ok(data)
}

#[test]
fn vice_keeps_the_existing_save_and_refuses_a_lost_copy() {
    let p = std::env::temp_dir().join(format!(
        "vice-save-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    assert_eq!(base(&p), p.join("runtime-state/vice-main"));
    let old = p.join("runtime-state/mzz-lmb-090");
    std::fs::create_dir_all(old.join("data/7952987A/saves")).unwrap();
    assert_eq!(active(&p).unwrap(), old.join("data"));
    let copy = "data-play-1798305576504682000";
    std::fs::write(old.join("play-selection.txt"), copy).unwrap();
    assert!(active(&p).is_err());
    std::fs::create_dir_all(old.join(copy).join("7952987A/saves")).unwrap();
    assert_eq!(active(&p).unwrap(), old.join(copy));
    std::fs::write(old.join("play-selection.txt"), "auto").unwrap();
    assert_eq!(active(&p).unwrap(), old.join("data"));
    std::fs::remove_dir_all(&p).unwrap();
}
