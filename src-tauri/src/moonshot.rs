//! NativeDirect contract verified against the 0.9.0 launcher. Never send hosted CLI switches.
mod vice;
pub(crate) use vice::*;
use crate::{larp::Profile, Settings};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
};

pub const SHA: &str = "4c84b798d380060bcdb57ef6c9a380d487873bcad927cfad85de206943548079";
// The native entrypoint is identical across DLL revisions. Keep XStore history separate.
pub(crate) const COMPAT_DLL: &str =
    "63fdda98f5cb3f2260039e42814b9c58383fa29cf70dccf4220ca747b65c3ad9";

// Keep the verified 2.1 contract for rollback. NativeDirect reuses larp.exe,
// so session evidence and recognition are scoped to the actual library.
pub(crate) const HOTFIX_DLL: &str =
    "a1e7a2a8478cfb0bf12de9398ace8a5701a37493150758212637c5a6bd7abb86";

pub(crate) const VICE23_DLL: &str = "503878d7d959c4d6ac240a4c1f297b86f758a35990ab6e8c7ddf1a9d9c327978";

pub(crate) const RC2_DLL: &str = "8abcca10a9c83a0ec07037e10bb0ca0b951402202ed27441c0beb4c38e5e2f97";
pub(crate) const RC1_DLL: &str = "8a7e892f72861f8c731c237095feca0006ae7fe04d749c892903c6361c3b6c57";

pub(crate) fn verified_edition(
    m: &crate::runtime_manager::RuntimeManifest,
) -> Option<&'static str> {
    if m.build_id != "mzz-lmb-090" || !m.sha256.eq_ignore_ascii_case(SHA) {
        return None;
    }
    let digest = m.dependencies.get("larp_runtime.dll")?;
    if m.version == "2.3 RC2" && digest.eq_ignore_ascii_case(RC2_DLL) {
        Some(RC2_DLL)
    } else if m.version == "2.3 RC1" && digest.eq_ignore_ascii_case(RC1_DLL) {
        Some(RC1_DLL)
    } else if m.version == "2.3" && digest.eq_ignore_ascii_case(VICE23_DLL) {
        Some(VICE23_DLL)
    } else if m.version == "2.2" && digest.eq_ignore_ascii_case(HOTFIX_DLL) {
        Some(HOTFIX_DLL)
    } else if m.version == "2.1" && digest.eq_ignore_ascii_case(COMPAT_DLL) {
        Some(COMPAT_DLL)
    } else {
        None
    }
}

pub(crate) fn is_compat(m: &crate::runtime_manager::RuntimeManifest) -> bool {
    verified_edition(m).is_some()
}

pub(crate) fn edition_key(settings: &Settings) -> &str {
    if selected(settings) {
        if let Some(key) = crate::runtime_manager::managed_manifest(
            &crate::app_paths(),
            Path::new(&settings.runtime_path),
        )
        .and_then(|(manifest, _)| verified_edition(&manifest))
        {
            return key;
        }
    }
    &settings.runtime_sha
}

#[test]
fn vice22_never_reuses_vice21_pack_responses() {
    let mut m = crate::runtime_manager::RuntimeManifest {
        build_id: "mzz-lmb-090".into(),
        sha256: SHA.into(),
        version: "2.2".into(),
        ..Default::default()
    };
    m.dependencies
        .insert("larp_runtime.dll".into(), COMPAT_DLL.into());
    assert_eq!(verified_edition(&m), None);
    m.dependencies
        .insert("larp_runtime.dll".into(), HOTFIX_DLL.into());
    assert_eq!(verified_edition(&m), Some(HOTFIX_DLL));
    assert_ne!(HOTFIX_DLL, COMPAT_DLL);
    assert_eq!(
        crate::ultimate_runtime::version(HOTFIX_DLL),
        Some("MZZvice 2.2")
    );
    m.version = "2.3".into();
    assert_eq!(verified_edition(&m), None);
    m.dependencies.insert("larp_runtime.dll".into(), VICE23_DLL.into());
    assert_eq!(verified_edition(&m), Some(VICE23_DLL));
    assert_ne!(VICE23_DLL, HOTFIX_DLL);
    assert_eq!(crate::ultimate_runtime::version(VICE23_DLL), Some("MZZvice 2.3"));
    m.version = "2.3 RC1".into();
    assert_eq!(verified_edition(&m), None);
    m.dependencies.insert("larp_runtime.dll".into(), RC1_DLL.into());
    assert_eq!(verified_edition(&m), Some(RC1_DLL));
    assert_eq!(crate::ultimate_runtime::version(RC1_DLL), Some("MZZvice 2.3 RC1"));
    assert_ne!(RC1_DLL, VICE23_DLL);
    m.version="2.3 RC2".into();
    assert_eq!(verified_edition(&m),None);
    m.dependencies.insert("larp_runtime.dll".into(),RC2_DLL.into());
    assert_eq!(verified_edition(&m),Some(RC2_DLL));
    assert_ne!(RC2_DLL,RC1_DLL);
    assert_eq!(crate::ultimate_runtime::version(RC2_DLL),Some("MZZvice 2.3 RC2"));
    m.version = "2.3".into();
    assert_eq!(verified_edition(&m), None);
    m.version = "2.1".into();
    assert_eq!(verified_edition(&m), None);
    m.dependencies
        .insert("larp_runtime.dll".into(), COMPAT_DLL.into());
    assert_eq!(verified_edition(&m), Some(COMPAT_DLL));
    m.sha256 = "stale".into();
    assert_eq!(verified_edition(&m), None);
}

pub fn selected(settings: &Settings) -> bool {
    settings.runtime_sha.eq_ignore_ascii_case(SHA)
}

#[derive(serde::Deserialize)]
struct Pack {
    path: PathBuf,
    size: u64,
}

fn verify_packs(dir: &Path) -> Result<(), String> {
    let bytes = fs::read(dir.join("mzz-packs.json"))
        .map_err(|_| "Préparation Moonshot incomplète. Les textures .txp sont requises.")?;
    let entries: Vec<Pack> = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let mut names = std::collections::HashSet::new();
    if entries.len() != 57 {
        return Err("Inventaire Moonshot incomplet pour ce titre.".into());
    }
    for item in entries {
        let p = &item.path;
        if !p
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
            || p.extension().and_then(|x| x.to_str()) != Some("txp")
            || !names.insert(p.to_string_lossy().to_lowercase())
            || item.size <= 64
            || !dir
                .join("packs")
                .join(p)
                .metadata()
                .is_ok_and(|m| m.is_file() && m.len() == item.size)
            || !fs::File::open(dir.join("packs").join(p)).is_ok_and(|mut f| {
                let mut magic = [0; 8];
                f.read_exact(&mut magic).is_ok() && &magic == b"NVTXP001"
            })
        {
            return Err(format!(
                "Texture Moonshot absente ou incomplète — {}",
                p.display()
            ));
        }
    }
    Ok(())
}

pub fn configure(cmd: &mut Command, exe: &Path, game: &Path, p: &Profile) -> Result<(), String> {
    let dir = exe.parent().ok_or("Dossier Moonshot introuvable")?;
    let source = game.parent().ok_or("Dossier du jeu introuvable")?;
    let expected = fs::read_to_string(dir.join("larp-game-dir.txt")).map_err(|e| e.to_string())?;
    let actual = source.canonicalize().map_err(|e| e.to_string())?;
    if Path::new(expected.trim()).canonicalize().ok().as_ref() != Some(&actual) {
        return Err("Le jeu sélectionné ne correspond pas à la conversion Moonshot.".into());
    }
    verify_packs(dir)?;
    let config = dir.join("lmb.toml");
    let text = fs::read_to_string(&config).map_err(|e| e.to_string())?;
    let doc: toml::Table = toml::from_str(&text).map_err(|e| format!("lmb.toml invalide — {e}"))?;
    let graphics = doc
        .get("graphics")
        .and_then(|v| v.as_table())
        .ok_or("Profil graphique Moonshot absent")?;
    let rr = graphics
        .get("ray_reconstruction")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let output = dir.join("logs");
    fs::create_dir_all(&output).map_err(|e| e.to_string())?;
    if p.mfg_unlocker {
        let proxy = dir.join("bin/mfg/MFGUnlocker.dll");
        if !proxy.is_file() && p.frame_generation != "off" {
            return Err("MFG Unlocker absent de ce runtime.".into());
        }
        if proxy.is_file() {
            cmd.env("LARP_MFG_UNLOCKER_DLL", proxy);
        }
    }
    // Keep the 0.9.0 settings registry authoritative for F10. The launcher owns
    // display selection, data/cache isolation and the selected profile.
    cmd.current_dir(dir)
        .env_remove("MZZ_LOCK_FRAME_GENERATION")
        .env_remove("LARP_OWNED")
        .env_remove("LARP_PRELOAD_THREADS")
        .env("LARP_CONFIG", config)
        .env("LARP_GAME_DIR", source)
        .env("LARP_PROGRESS_FILE", output.join("prewarm-progress.json"))
        .env("LARP_TTPF_PACKS", dir.join("packs"))
        .env("LARP_PC_DSTORAGE", "1")
        .env("LARP_STREAMLINE_DIR", dir.join("bin/streamline"))
        .env("LARP_DLSS_PATH", dir.join("bin/streamline"))
        .env("LARP_XESS_PATH", dir.join("bin/xess"))
        .env("LARP_SHADER_PACK_ONLY", "0")
        .env("LARP_PREWARM_TIER", "smart")
        .env("LARP_MFG_UNLOCKER", if p.mfg_unlocker { "1" } else { "0" })
        .env("LARP_FG_BACKEND", "streamline")
        .env("LARP_DLSS_RR", if rr { "1" } else { "0" })
        .env(
            "LARP_DLSS_RR_PRESET",
            doc.get("overrides").and_then(|v| v.get("LARP_DLSS_RR_PRESET"))
                .or_else(|| graphics.get("rr_preset"))
                .and_then(|v| v.as_str())
                .unwrap_or("E"),
        )
        .env("LARP_VSYNC", if p.vsync { "1" } else { "0" })
        .env("LARP_DS_HAPTICS", if p.ds_haptics { "1" } else { "0" })
        .env(
            "LARP_UPSCALER",
            if rr && p.upscaler == "dlss" {
                "dlss-rr"
            } else {
                p.upscaler.as_str()
            },
        );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_commands_do_not_use_hosted_arguments() {
        let mut cfg = Settings::default();
        let p = Profile::default();
        let title = Path::new("game.exe");
        cfg.runtime_sha = crate::ultimate::LMB_081.into();
        assert_eq!(crate::larp::play_args(&cfg, title, &p)[0], "run");
        cfg.runtime_sha = SHA.into();
        assert!(crate::larp::play_args(&cfg, title, &p).is_empty());
    }
    #[test]
    fn preflight_checks_all_textures_and_does_not_spawn() {
        let home = std::env::temp_dir().join(format!(
            "mzz-21-fixture-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&home).unwrap();
        fs::create_dir(home.join("packs")).unwrap();
        fs::write(home.join("larp-game-dir.txt"), home.to_str().unwrap()).unwrap();
        fs::write(
            home.join("lmb.toml"),
            "[graphics]\nray_reconstruction = true\n",
        )
        .unwrap();
        let packs = (0..57)
            .map(|i| {
                let path = format!("fixture-{i}.txp");
                let mut stub = [0u8; 80];
                stub[..8].copy_from_slice(b"NVTXP001");
                fs::write(home.join("packs").join(&path), stub).unwrap();
                serde_json::json!({"path":path,"size":80})
            })
            .collect::<Vec<_>>();
        fs::write(
            home.join("mzz-packs.json"),
            serde_json::to_vec(&packs).unwrap(),
        )
        .unwrap();
        let exe = home.join("larp.exe");
        let mut cmd = Command::new(&exe);
        let mut profile = Profile::default();
        profile.upscaler = "dlss".into();
        configure(&mut cmd, &exe, &home.join("game.exe"), &profile).unwrap();
        let env = cmd
            .get_envs()
            .filter_map(|(k, v)| Some((k.to_str()?, v?.to_str()?)))
            .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(env["LARP_UPSCALER"], "dlss-rr");
        assert_eq!(env["LARP_DLSS_RR_PRESET"], "E");
        assert_eq!(env["LARP_PC_DSTORAGE"], "1");
        assert!(!env.contains_key("LARP_OWNED"));
        assert_eq!(cmd.get_args().count(), 0);
        fs::write(home.join("packs/fixture-38.txp"), [0u8; 80]).unwrap();
        assert!(verify_packs(&home).is_err());
        fs::write(home.join("packs/fixture-38.txp"), b"bad").unwrap();
        assert!(verify_packs(&home).is_err());
        fs::remove_dir_all(&home).unwrap();
    }
    #[test]
    fn missing_packs_block_play() {
        assert!(verify_packs(Path::new("unknown-moonshot-folder")).is_err());
    }
}
