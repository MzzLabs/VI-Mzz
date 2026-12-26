//! NativeDirect contract verified against the 0.9.0 launcher. Never send hosted CLI switches.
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

pub(crate) fn is_compat(manifest: &crate::runtime_manager::RuntimeManifest) -> bool {
    manifest.build_id == "mzz-lmb-090"
        && manifest.sha256.eq_ignore_ascii_case(SHA)
        && manifest
            .dependencies
            .get("larp_runtime.dll")
            .is_some_and(|h| h.eq_ignore_ascii_case(COMPAT_DLL))
}

pub(crate) fn edition_key(settings: &Settings) -> &str {
    if selected(settings)
        && crate::runtime_manager::managed_manifest(
            &crate::app_paths(),
            Path::new(&settings.runtime_path),
        )
        .is_some_and(|(m, _)| is_compat(&m))
    {
        COMPAT_DLL
    } else {
        &settings.runtime_sha
    }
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
    if p.mfg_unlocker && p.frame_generation != "off" {
        let proxy = dir.join("bin/mfg/MFGUnlocker.dll");
        if !proxy.is_file() {
            return Err("MFG Unlocker absent de ce runtime.".into());
        }
        cmd.env("LARP_MFG_UNLOCKER_DLL", proxy);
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
            graphics
                .get("rr_preset")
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
