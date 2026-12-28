//! Vodka Continued official renderer, direct launch. No vendor UI or LMB overrides.
use crate::{larp::Profile, Settings};
use std::path::{Path, PathBuf};

pub const SHA: &str = "ac3d36b67a41988170afa00452b36c09badc64d01a2bb0816cd497492b492c01";
pub const ID: &str = "mzz-vc-113";
pub const EXE: &str = "bin/vodka-continued.exe";
pub const TITLE: &str = "Vodka Continued 1.1.3";

pub fn selected(cfg: &Settings) -> bool {
    supported(&cfg.runtime_sha)
}

// Both builds use the same validated cache and data layout. Runtime-specific
// history, pack observations and executable integrity still use the exact SHA.
pub const VICE_SHA: &str = "2d63c1c2f43dfc883594a616f0217871d8ca5ed7e9d39fdf62d990a05def97e4";
pub const VICE_TITLE: &str = "Mzz Vice 3.0 RC1";
pub fn supported(sha: &str) -> bool {
    sha.eq_ignore_ascii_case(SHA) || sha.eq_ignore_ascii_case(VICE_SHA)
}
pub fn vice(cfg: &Settings) -> bool {
    cfg.runtime_sha.eq_ignore_ascii_case(VICE_SHA)
}
pub fn compatible_cache(previous: &str, current: &str) -> bool {
    supported(previous) && supported(current)
}

pub fn base(root: &Path) -> PathBuf {
    root.join("runtime-state").join(ID)
}

fn automatic_data(root: &Path) -> &'static str {
    if root.join("runtimes").join(ID).join("bin/plugins/Kerosene.asi").is_file() {
        "data-kerosene"
    } else {
        "data"
    }
}

pub fn active(root: &Path) -> Result<PathBuf, String> {
    let dir = base(root);
    let name = match crate::mods_manager::selection::selected(&dir)? {
        Some(pinned) => pinned,
        None => {
            crate::mods_manager::require_pinned_for_local(root)?;
            let default = automatic_data(root);
            let latest = crate::mods_manager::selection::latest_folder(&dir)?;
            if default == "data-kerosene" && latest.as_deref() == Some("data") {
                return Err("Choisis une copie de ta partie dans Mods avant d’utiliser Kerosene.".into());
            }
            latest.unwrap_or_else(|| default.to_owned())
        }
    };
    let path = dir.join(name);
    if path.parent() != Some(dir.as_path())
        || ![
            dir,
            path.clone(),
            path.join("7952987A"),
            path.join("7952987A/saves"),
        ]
        .iter()
        .all(|p| crate::data_library::plain_dir(p))
    {
        return Err("Partie Vodka Continued manquante ou non isolée. Vérifie Data.".into());
    }
    Ok(path)
}

pub fn args(game: &Path, p: &Profile) -> Vec<String> {
    let mut args = vec![
        "run".into(),
        game.display().to_string(),
        "--execute".into(),
        "--console".into(),
        p.console.clone(),
        "--".into(),
    ];
    if p.skip_intro {
        args.push("-skipToIIS".into());
    }
    args
}

pub fn prepare(game: &Path, p: &Profile) -> Vec<String> {
    vec![
        "prepare-shaders".into(),
        game.display().to_string(),
        "--console".into(),
        p.console.clone(),
        "--prepare-mode".into(),
        "full".into(),
        "--jobs".into(),
        "6".into(),
    ]
}

pub fn environment(cfg: &Settings, p: &Profile, env: &mut Vec<(String, String)>) {
    // The F10 picture file owns the live values. Leave adapter selection,
    // residency and binding policy to this release.
    env.retain(|(k, _)| {
        !k.starts_with("MZZ_")
            && !matches!(
                k.as_str(),
                "LARP_PROMOTED_REPLACEMENTS"
                    | "LARP_PERF_OVERLAY"
                    | "LARP_PROMOTE_BINDINGS"
                    | "LARP_SKIP_INTRO"
                    | "LARP_DS_TRIGGERS"
                    | "LARP_DS_HAPTICS"
                    | "LARP_THIN_STREAM_YIELD"
                    | "LARP_THIN_ADAPTIVE_SHED"
                    | "LARP_THIN_TRACE_MS"
                    | "LARP_THIN_EARLY_PRIORITY"
                    | "LARP_KEPT_MIPS_MB"
                    | "LARP_SUBRENDER_WORKERS"
                    | "LARP_NO_TEARING"
            )
    });
    if vice(cfg) {
        // Opt in per profile. No fixed thread cap or legacy stream-yield policy.
        env.push(("LARP_THIN_ADAPTIVE_SHED".into(), if p.adaptive_cpu { "1" } else { "0" }.into()));
        env.push(("LARP_THIN_EARLY_PRIORITY".into(), "1".into()));
        env.push(("LARP_THIN_TRACE_MS".into(), "50".into()));
    }
    if !cfg.monitor.is_empty() {
        env.push(("LARP_DISPLAY".into(), cfg.monitor.clone()));
    }
    env.push(("LARP_GAME_DIR".into(), cfg.game_dir.clone()));
    env.push(("LARP_ULTRAWIDE".into(), "0".into()));
    env.push(("LARP_NO_LETTERBOX".into(), "1".into()));
    env.push(("LARP_RAIN_FIX".into(), "1".into()));
    if !p.dualsense_triggers {
        env.push(("LARP_DS_TRIGGERS".into(), "0".into()));
    }
    if !p.ds_haptics {
        env.push(("LARP_DS_HAPTICS".into(), "0".into()));
    }
}

pub fn packs(cmd: &mut std::process::Command, root: &Path) -> Result<[bool; 2], String> {
    cmd.env_remove("LARP_OWNED");
    let requested = crate::ultimate::continued_preferences(root)?;
    crate::ultimate::apply_packs(cmd, requested);
    Ok(requested)
}

/// Record exactly what F10 could read before spawn. Never collect bindings,
/// paths or credentials from other sections of settings.ini.
pub(crate) fn session_picture(data: &Path) -> (Option<String>, Option<serde_json::Value>) {
    use sha2::{Digest, Sha256};
    let path = data.join("7952987A/settings.ini");
    if !path.symlink_metadata().is_ok_and(|m| m.is_file() && m.len() <= 256 * 1024) {
        return (None, None);
    }
    let Ok(bytes) = std::fs::read(path) else { return (None, None) };
    let hash = Some(hex::encode(Sha256::digest(&bytes)));
    let Ok(text) = std::str::from_utf8(&bytes) else { return (hash,None) };
    (hash, Some(picture_fields(text)))
}

fn picture_fields(text: &str) -> serde_json::Value {
    let mut result = serde_json::json!({});
    let mut section = "";
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if line.starts_with('[') {
            section = match line { "[picture]" => "picture", "[untested]" => "untested", _ => "" };
            continue;
        }
        let Some((key,value)) = line.split_once('=') else { continue };
        let key = key.trim();
        let value = value.split([';', '#']).next().unwrap_or("").trim();
        if section.is_empty() || value.len()>64 || !matches!(key,
            "perf_overlay"|"display_mode"|"hdr"|"frame_rate"|"upscaler"|"upscaler_mode"|
            "upscaler_sharpening"|"frame_generation"|"frame_generator"|"reflex"|
            "frame_pacing"|"frame_warp"|"ray_reconstruction"|"raw_reflections"|
            "neural_rendering"|"texture_detail"|"texture_sharpness"|"anisotropic_filtering"|
            "shadow_smoothing"|"full_reflections"|"motion_blur"|"depth_of_field"|"vignette"|
            "aim_vignette"|"dark_edges"|"heat_haze"|"color_filter"|"draw_scale"|"crowd_density"|
            "traffic_density"|"rt_local_shadows"|"local_shadow_quality"|"directional_shadow_quality"|
            "rt_dynamic_shadows"|"reflection_quality"|"mirror_quality"|"water_reflection_ssr"|
            "water_lighting_quality"|"lod_scale"|"tex_lod_scale_global"|"texture_streaming_quality"|
            "max_tex_upgrades_per_frame"|"vehicle_max_texture_quality"|"bvh_quality"
        ) {continue;}
        result[section][key] = value.into();
    }
    result
}

fn summary_line(line: &str) -> Option<(u64, u64)> {
    let mut fields = line.split_whitespace();
    if fields.next()? != "prepared" {
        return None;
    }
    let (a, b) = fields.next()?.split_once('/')?;
    let (done, total) = (a.parse().ok()?, b.parse().ok()?);
    (fields.next()? == "shaders" && done > 0 && done <= total).then_some((done, total))
}

pub fn preparation_summary(path: &Path) -> Option<(u64, u64)> {
    use std::io::BufRead;
    std::io::BufReader::new(std::fs::File::open(path).ok()?)
        .lines()
        .map_while(Result::ok)
        .find_map(|line| summary_line(&line))
}

/// Report only the active build. Previous runtime replies cannot qualify it.
pub fn report(cfg: &Settings) -> Result<serde_json::Value, String> {
    if !selected(cfg) {
        return Err("Sélectionne Mzz Vice 3.0 RC1 ou Vodka Continued 1.1.3.".into());
    }
    let root = crate::local_root();
    let data = active(&root)?;
    let preview = crate::launch_preview(cfg.clone())?;
    let profile = crate::larp::profile_snapshot(&root, cfg)?;
    let args = prepare(Path::new(&cfg.game_dir), &profile);
    let library = crate::trophies::view(&data, &root, None, false);
    let edition = crate::ultimate_runtime::status(&root, &cfg.runtime_sha, false);
    let version = if vice(cfg) { VICE_TITLE } else { TITLE };
    Ok(serde_json::json!({
        "version":version, "sha256":cfg.runtime_sha, "play":preview.args, "prepare":args,
        "selected":cfg.profile, "profile":profile,
        "requested":crate::ultimate::continued_preferences(&root)?,
        "last_session":edition.session, "packs":edition.packs,
        "slots":library.slots.len(), "obtained":library.counts.obtained,
        "total":library.trophies.len(), "stats":library.stats,
        "menu":preview.menu_file, "native_preload":crate::runtime_manager::capabilities(Path::new(&cfg.runtime_path)).is_some_and(|c|c.native_preload)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preparation_requires_actual_shader_counts() {
        assert_eq!(
            summary_line(
                "prepared  30/32 shaders (25 cached, 5 newly translated, 64 pipelines, 2 skipped)"
            ),
            Some((30, 32))
        );
        assert_eq!(
            summary_line("prepared 0/0 shaders (no shader containers found)"),
            None
        );
        assert_eq!(summary_line("prepared 4/3 shaders"), None);
        assert_eq!(summary_line("prepared 42/42 pipelines"), None);
    }
    #[test]
    fn run_and_preparation_are_distinct_and_consistent() {
        let p = Profile {
            native_picture_settings: true,
            frame_generation: "2x".into(),
            ..Profile::default()
        };
        let cfg = Settings {
            runtime_sha: SHA.into(),
            monitor: r"\\.\DISPLAY2".into(),
            ..Settings::default()
        };
        let game = Path::new("C:/Test Title");
        let run = args(game, &p);
        assert!(run.contains(&"--execute".into()));
        let warm = prepare(game, &p);
        assert!(!warm.contains(&"--execute".into()));
        for cmd in [run, warm] {
            assert!(cmd.windows(2).any(|s| s == ["--console", "series-s"]));
        }
        let mut env = vec![
            ("MZZ_RC2".to_string(), "1".into()),
            ("LARP_PROMOTE_BINDINGS".into(), "0".into()),
        ];
        environment(&cfg, &p, &mut env);
        assert!(env.contains(&("LARP_DISPLAY".into(), cfg.monitor)));
        assert!(!env.iter().any(|(k, _)| k.starts_with("MZZ_")
            || matches!(
                k.as_str(),
                "LARP_PROMOTE_BINDINGS" | "LARP_FRAME_GENERATION"
            )));
    }
    #[test]
    fn vice_only_enables_adaptive_translation_for_opted_in_profiles() {
        let cfg = Settings { runtime_sha: VICE_SHA.into(), ..Settings::default() };
        for active in [true, false] {
            let p = Profile {adaptive_cpu:active, ..Profile::default()};
            let mut vars = vec![("LARP_THIN_ADAPTIVE_SHED".into(),"previous".into())];
            environment(&cfg, &p, &mut vars);
            let values: Vec<_> = vars.iter().filter(|(k,_)| k=="LARP_THIN_ADAPTIVE_SHED")
                .map(|(_,v)|v.as_str()).collect();
            assert_eq!(values, [if active {"1"} else {"0"}]);
            assert!(!vars.iter().any(|(k,_)| k=="LARP_KEPT_MIPS_MB" || k=="LARP_THIN_STREAM_YIELD"));
        }
        assert!(compatible_cache(SHA,VICE_SHA));
        assert!(!compatible_cache("unknown",VICE_SHA));
        assert!(!supported(""));
    }
    #[test]
    fn picture_snapshot_is_scoped_and_excludes_unrelated_settings() {
        let v = picture_fields("[picture]\nupscaler_mode = quality ; note\nunknown = ignore\n[untested]\nlod_scale=1\n[keys]\nlod_scale=42");
        assert_eq!(v, serde_json::json!({"picture":{"upscaler_mode":"quality"},"untested":{"lod_scale":"1"}}));
    }
    #[test]
    fn never_use_lmb_as_fallback() {
        let root = std::env::temp_dir().join(format!("mzz-vc-{}", std::process::id()));
        let dir = base(&root);
        std::fs::create_dir_all(dir.join("data/7952987A/saves")).unwrap();
        assert_eq!(active(&root).unwrap(), dir.join("data"));
        std::fs::write(
            dir.join("play-selection.txt"),
            "data-play-1798305576504682000",
        )
        .unwrap();
        assert!(active(&root).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn kerosene_copy_is_automatic_and_pinned_copy_wins() {
        let root = std::env::temp_dir().join(format!("mzz-vc-kerosene-{}", std::process::id()));
        let dir = base(&root);
        let pinned = "data-play-1798305576504682000";
        std::fs::create_dir_all(dir.join("data/7952987A/saves")).unwrap();
        std::fs::create_dir_all(dir.join(pinned).join("7952987A/saves")).unwrap();
        let asi = root.join("runtimes").join(ID).join("bin/plugins/Kerosene.asi");
        std::fs::create_dir_all(asi.parent().unwrap()).unwrap();
        assert_eq!(active(&root).unwrap(), dir.join("data"));
        std::fs::write(&asi, "demo").unwrap();
        assert!(active(&root).is_err());
        std::fs::create_dir_all(dir.join("data-kerosene/7952987A/saves")).unwrap();
        assert_eq!(active(&root).unwrap(), dir.join("data-kerosene"));
        std::fs::write(dir.join("play-selection.txt"), pinned).unwrap();
        assert_eq!(active(&root).unwrap(), dir.join(pinned));
        std::fs::remove_dir_all(root).unwrap();
    }
}
