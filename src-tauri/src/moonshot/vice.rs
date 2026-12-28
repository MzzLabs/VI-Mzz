//! Stable follows the saved LMB controls. Named profiles stay explicit.
//! No profile, cache or save writes during preview.
use super::{verified_edition, Profile, Settings, RC1_DLL, RC2_DLL, VICE23_DLL};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Seek, SeekFrom},
    path::Path,
    process::Command,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Options {
    pub mode: String,
    pub pool: u32,
    pub materials: u32,
    pub workers: u32,
    pub shadow_test: bool,
    pub shadow_medium: bool,
    pub frame_gen: String,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            mode: "adaptive".into(),
            pool: 4250,
            materials: 0,
            workers: 0,
            shadow_test: false,
            shadow_medium: false,
            frame_gen: "native".into(),
        }
    }
}

fn graphic<'a>(doc: &'a toml::Table, key: &str) -> Option<&'a str> {
    doc.get("graphics")?.get(key)?.as_str()
}
fn apply_saved(p: &mut Profile, doc: &toml::Table, options: &Options) {
    // LMB reads lmb.toml. Do not let the former settings.ini reader undo this snapshot.
    p.native_picture_settings = false;
    // The F10 backend can be off while the last enabled multiplier remains saved.
    let fg = match options.frame_gen.as_str() {
        "off" => Some("off"),
        "2x" => Some("2x"),
        _ if graphic(doc, "fg_backend") == Some("off") => Some("off"),
        _ => graphic(doc, "fg_multiplier"),
    };
    if let Some(v @ ("off" | "2x" | "3x" | "4x" | "5x" | "6x")) = fg {
        p.frame_generation = v.into();
    }
    if let Some(v @ ("dlss" | "fsr" | "xess" | "off")) = graphic(doc, "upscaler") {
        p.upscaler = v.into();
    }
    if let Some(v @ ("native" | "ultra-quality" | "quality" | "balanced" | "perf" | "ultra-perf")) =
        graphic(doc, "upscaler_mode")
    {
        p.upscaler_scale = v.replace('-', " ");
    }
    if let Some(v @ ("default" | "j" | "k" | "l" | "m")) = graphic(doc, "dlss_preset") {
        p.dlss_preset = v.to_ascii_uppercase();
    }
    match graphic(doc, "latency_mode") {
        Some("reflex_boost") => p.reflex = "boost".into(),
        Some("reflex") => p.reflex = "on".into(),
        Some("off") => p.reflex = "off".into(),
        _ => {}
    }
    if let Some(display) = doc.get("display") {
        if let Some(v) = display.get("vsync").and_then(|v| v.as_bool()) {
            p.vsync = v;
        }
        if let Some(mode @ ("borderless" | "windowed" | "fullscreen")) =
            display.get("window_mode").and_then(|v| v.as_str())
        {
            p.display_mode = mode.into();
        }
        if let Some(fps @ 0..=360) = display.get("frame_rate").and_then(|v| v.as_integer()) {
            p.frame_rate = fps.to_string();
        }
        if let Some(res) = display.get("resolution").and_then(|v| v.as_str()) {
            if let Some((x, y)) = res.split_once('x') {
                if [x, y]
                    .iter()
                    .all(|v| v.parse::<u32>().is_ok_and(|n| (240..=16384).contains(&n)))
                {
                    p.resolution = res.into();
                }
            }
        }
    }
}

pub(crate) fn sync_stable(settings: &Settings, p: &mut Profile) -> Result<(), String> {
    let path = Path::new(&settings.runtime_path).with_file_name("lmb.toml");
    if !path.is_file() {
        return Ok(());
    } // configure() reports missing files at preflight.
    let doc: toml::Table = toml::from_str(&fs::read_to_string(path).map_err(|e| e.to_string())?)
        .map_err(|e| format!("lmb.toml invalide — {e}"))?;
    apply_saved(p, &doc, &settings.vice);
    Ok(())
}

pub(crate) fn shadow_copy(original: &Path, dest: &Path, medium: bool) -> Result<(), String> {
    let mut doc: toml::Table =
        toml::from_str(&fs::read_to_string(original).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let block = doc
        .entry("raw_block")
        .or_insert_with(|| toml::Value::Table(Default::default()));
    block
        .as_table_mut()
        .ok_or("Bloc de réglages LMB invalide")?
        .insert(
            "rt_local_shadows".into(),
            toml::Value::String(if medium { "medium" } else { "low" }.into()),
        );
    let text = toml::to_string(&doc).map_err(|e| e.to_string())?;
    use std::io::Write;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dest)
        .map_err(|e| e.to_string())?;
    file.write_all(text.as_bytes()).map_err(|e| e.to_string())
}

pub(crate) fn is_control(k: &str) -> bool {
    matches!(
        k,
        "MZZ_STREAM"
            | "MZZ_RC2"
            | "MZZ_DISPATCH"
            | "MZZ_ADMISSION"
            | "MZZ_PREDICT"
            | "MZZ_REUSE"
            | "MZZ_POOL24"
            | "MZZ_JOBS"
            | "MZZ_LOOKAHEAD"
            | "MZZ_RETENTION"
            | "MZZ_MATERIAL_BACKOFF"
            | "MZZ_POOL_MAX_MIB"
            | "MZZ_FLIGHT"
            | "MZZ_NATIVE_CAMERA"
            | "MZZ_VIEW_REFRESH"
            | "MZZ_PRESSURE_GUARD"
            | "LARP_NO_LETTERBOX"
    )
}
pub(crate) fn launch_values(cmd: &Command) -> BTreeMap<String, String> {
    cmd.get_envs()
        .filter_map(|(k, v)| Some((k.to_str()?.to_owned(), v?.to_str()?.to_owned())))
        .filter(|(k, _)| {
            is_control(k)
                || matches!(
                    k.as_str(),
                    "LARP_FRAME_GENERATION"
                        | "LARP_THIN_ADAPTIVE_SHED"
                        | "LARP_THIN_TRACE_MS"
                        | "LARP_THIN_EARLY_PRIORITY"
                        | "LARP_DISPLAY"
                        | "LARP_FG_BACKEND"
                        | "LARP_MONITOR"
                        | "LARP_PC_RECORD_MIB"
                        | "LARP_SUBRENDER_WORKERS"
                        | "LARP_UPSCALER_SCALE"
                        | "LARP_DLSS_PRESET"
                        | "LARP_REFLEX"
                        | "LARP_CONFIG"
                )
        })
        .collect()
}

pub(crate) fn policy(
    cmd: &mut Command,
    settings: &Settings,
    m: Option<&crate::runtime_manager::RuntimeManifest>,
) {
    let Some(key) = m.and_then(verified_edition) else {
        return;
    };
    if matches!(key, VICE23_DLL | RC1_DLL | RC2_DLL) {
        cmd.env("MZZ_FLIGHT", "1");
    }
    if !settings.profile.eq_ignore_ascii_case("stable") {
        return;
    }
    let o = &settings.vice;
    if !matches!(o.frame_gen.as_str(), "2x" | "off") {
        // Let LMB resolve its own backend. The previous unconditional Streamline override
        // also won against a saved "off" in F10.
        cmd.env_remove("LARP_FG_BACKEND");
    }
    if matches!(o.workers, 4 | 6 | 8) {
        cmd.env("LARP_SUBRENDER_WORKERS", o.workers.to_string());
    }
    if !matches!(key, VICE23_DLL | RC1_DLL | RC2_DLL) {
        return;
    }
    if matches!(key, RC1_DLL | RC2_DLL) {
        cmd.env("LARP_NO_LETTERBOX", "1");
        if o.mode == "legacy23" {
            cmd.env("MZZ_NATIVE_CAMERA", "0")
                .env("MZZ_VIEW_REFRESH", "0")
                .env("MZZ_PRESSURE_GUARD", "0");
        } else if o.mode == "no_views" || o.mode == "materials" {
            cmd.env("MZZ_VIEW_REFRESH", "0");
        }
    }
    // RC1 control uses the same binary and telemetry. A mode specific to an
    // unavailable runtime never silently enables RC2 on an older DLL.
    if key == RC2_DLL && matches!(o.mode.as_str(), "adaptive" | "no_views" | "dispatcher") {
        cmd.env("MZZ_RC2", "1");
        if o.mode == "dispatcher" {
            cmd.env("MZZ_PREDICT", "0")
                .env("MZZ_REUSE", "0")
                .env("MZZ_POOL24", "0");
        }
    }
    let mode = match o.mode.as_str() {
        "rc1_control" | "dispatcher" if matches!(key, RC1_DLL | RC2_DLL) => "adaptive",
        "legacy23" | "no_views" if matches!(key, RC1_DLL | RC2_DLL) => "adaptive",
        other => other,
    };
    if matches!(mode, "adaptive" | "materials") && matches!(o.materials, 128 | 192 | 256) {
        cmd.env("LARP_PC_RECORD_MIB", o.materials.to_string());
    }
    if !matches!(mode, "adaptive" | "memory" | "materials") {
        return;
    }
    cmd.env("MZZ_STREAM", "1");
    if o.mode != "materials" && matches!(o.pool, 4105 | 4250 | 4500 | 5000) {
        cmd.env("MZZ_POOL_MAX_MIB", o.pool.to_string());
    }
    if o.mode == "memory" {
        cmd.env("MZZ_MATERIAL_BACKOFF", "0");
    }
    if o.mode == "materials" {
        cmd.env("MZZ_JOBS", "0")
            .env("MZZ_LOOKAHEAD", "0")
            .env("MZZ_RETENTION", "0");
    }
}

// Snapshot only picture settings before spawn. F10 can rewrite this file later.
// No controller bindings, paths, credentials, or arbitrary environment overrides.
pub(crate) fn session_picture(cmd: &Command) -> (Option<String>, Option<Value>) {
    use sha2::{Digest, Sha256};
    let Some(path) = cmd
        .get_envs()
        .find_map(|(k, v)| (k == "LARP_CONFIG").then_some(v).flatten())
    else {
        return (None, None);
    };
    let Ok(bytes) = fs::read(path) else {
        return (None, None);
    };
    let digest = Some(hex::encode(Sha256::digest(&bytes)));
    if bytes.len() > 256 * 1024 {
        return (digest, None);
    }
    let Some(doc) = std::str::from_utf8(&bytes)
        .ok()
        .and_then(|v| toml::from_str::<toml::Table>(v).ok())
    else {
        return (digest, None);
    };
    let mut profile = json!({});
    for section in ["meta", "graphics", "raw_block", "display"] {
        if let Some(fields) = doc.get(section).and_then(|v| v.as_table()) {
            for (k, v) in fields {
                if k.len() <= 64
                    && (v.is_bool()
                        || v.is_float()
                        || v.is_integer()
                        || v.as_str().is_some_and(|s| s.len() <= 64))
                {
                    profile[section][k] = json!(v);
                }
            }
        }
    }
    let fits = serde_json::to_vec_pretty(&profile).is_ok_and(|v| v.len() <= 32768);
    (digest, fits.then_some(profile))
}

fn metric(data: &str, key: &str) -> Option<u64> {
    data.rsplit_once(key)?
        .1
        .split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}
// Only read the last complete rows of this session. A missing measurement is unknown.
fn last_fg(path: &Path) -> Option<String> {
    let mut f = fs::File::open(path).ok()?;
    f.seek(SeekFrom::Start(
        f.metadata().ok()?.len().saturating_sub(8192),
    ))
    .ok()?;
    let mut tail = String::new();
    f.take(8192).read_to_string(&mut tail).ok()?;
    let row = tail.rsplit_once('\n')?.0.lines().next_back()?;
    let cols = row.trim().split(',').collect::<Vec<_>>();
    if cols.len() != 30 {
        return None;
    }
    if cols[0].parse::<u64>().ok()? == 0 || cols[29].parse::<u64>().ok()? != 0 {
        return None;
    }
    let packed = cols[4].parse::<u32>().ok()?;
    if packed & 4 == 0 {
        return Some("off".into());
    }
    let n = 1 + ((packed >> 4) & 15);
    (2..=6).contains(&n).then(|| format!("{n}x"))
}
fn observed(root: &Path, edition: &str) -> Option<Value> {
    // Never open a path reported by an external runtime. Only fixed filenames under our own session root.
    let logs = root.join("logs");
    let id = fs::read_dir(&logs)
        .ok()?
        .flatten()
        .filter_map(|f| {
            f.file_name()
                .to_str()?
                .strip_prefix("runtime-session-")?
                .strip_suffix(".json")?
                .parse::<u128>()
                .ok()
        })
        .max()?;
    let receipt = logs.join(format!("runtime-session-{id}.json"));
    if receipt.metadata().ok()?.len() > 128 * 1024 {
        return None;
    }
    let record: Value = serde_json::from_slice(&fs::read(receipt).ok()?).ok()?;
    if record.get("edition_key")?.as_str()? != edition {
        return None;
    }
    let log = Path::new(record.get("log")?.as_str()?);
    if log
        != root
            .join("qualification-evidence")
            .join(id.to_string())
            .join("renderer.log")
        && log != logs.join(format!("runtime-{id}.log"))
    {
        return None;
    }
    let mut file = fs::File::open(log).ok()?;
    let mut start = Vec::new();
    (&mut file).take(131072).read_to_end(&mut start).ok()?;
    file.seek(SeekFrom::Start(
        file.metadata().ok()?.len().saturating_sub(524288),
    ))
    .ok()?;
    let mut end = Vec::new();
    file.take(524288).read_to_end(&mut end).ok()?;
    let start = String::from_utf8_lossy(&start);
    let end = String::from_utf8_lossy(&end);
    let line = start
        .lines()
        .find(|line| line.contains("MZZvice 2.3 stream pool initialized"))
        .unwrap_or("");
    let pool = metric(line, "pool_mib=").or_else(|| metric(&end, "stream_budget_mib="));
    let reason = [
        "granted",
        "clamp",
        "disabled",
        "headroom_or_limit",
        "ceiling",
        "reduced",
    ]
    .into_iter()
    .find(|v| line.contains(v));
    let workers = metric(&start, "subrender_workers=");
    let fg = start
        .lines()
        .find(|line| line.contains("options set:"))
        .and_then(|line| line.split_once("frame_generation="))
        .and_then(|(_, v)| v.split(',').next())
        .map(str::trim)
        .filter(|s| matches!(*s, "off" | "2x" | "3x" | "4x" | "5x" | "6x"));
    let last = if matches!(edition, RC1_DLL | RC2_DLL) {
        let path = if log.starts_with(&logs) {
            log.with_extension("flight.frames.csv")
        } else {
            log.with_file_name("flight.frames.csv")
        };
        last_fg(&path).or_else(|| {
            if !log.starts_with(&logs) {
                last_fg(&log.with_file_name("renderer.flight.frames.csv"))
            } else {
                None
            }
        })
    } else {
        None
    };
    Some(
        json!({"pool":pool,"base":metric(line,"base_mib="),"asked":metric(line,"requested_mib="),"reason":reason,
       "workers":workers,"fg":fg,"observed_fg":last,"session":id.to_string()}),
    )
}
pub(crate) fn preview(
    root: &Path,
    settings: &Settings,
    edition: &str,
    env: &[(String, String)],
) -> Value {
    let get = |key: &str| env.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
    json!({"engine":crate::ultimate_runtime::version(edition),"adaptive":matches!(edition,VICE23_DLL|RC1_DLL|RC2_DLL),
        "hash":edition,"rc1":edition==RC1_DLL,"rc2":edition==RC2_DLL,"pool":get("MZZ_POOL_MAX_MIB"),"mode":settings.vice.mode,
        "stable":settings.profile.eq_ignore_ascii_case("stable"),"last":observed(root,edition),
        "fg":get("LARP_FRAME_GENERATION"),"scale":get("LARP_UPSCALER_SCALE"),"monitor":get("LARP_MONITOR"),
        "reflex":get("LARP_REFLEX"),"model":get("LARP_DLSS_PRESET"),"workers":get("LARP_SUBRENDER_WORKERS")})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn edition(version: &str, digest: &str) -> crate::runtime_manager::RuntimeManifest {
        let mut m = crate::runtime_manager::RuntimeManifest {
            build_id: "mzz-lmb-090".into(),
            sha256: super::super::SHA.into(),
            version: version.into(),
            ..Default::default()
        };
        m.dependencies
            .insert("larp_runtime.dll".into(), digest.into());
        m
    }
    fn saved() -> toml::Table {
        toml::from_str(
            r#"
        [display]
        resolution="1920x1080"
        frame_rate=60
        [graphics]
        fg_backend="dlss_streamline"
        fg_multiplier="2x"
        dlss_preset="k"
        upscaler_mode="ultra-quality"
        latency_mode="reflex_boost"
        [raw_block]
        rt_local_shadows="medium"
        [overrides]
        LARP_DLSS_RR_PRESET="E"
    "#,
        )
        .unwrap()
    }
    #[test]
    fn stable_respects_f10_and_off() {
        let mut p = Profile::default();
        p.native_picture_settings = true;
        p.frame_generation = "3x".into();
        p.data_dir = "independent".into();
        let mut live = saved();
        apply_saved(&mut p, &live, &Options::default());
        assert_eq!(p.frame_generation, "2x");
        assert!(!p.native_picture_settings);
        assert_eq!(p.upscaler_scale, "ultra quality");
        assert_eq!(p.dlss_preset, "K");
        assert_eq!(p.reflex, "boost");
        assert_eq!(p.data_dir, "independent");
        live.get_mut("graphics").unwrap()["fg_backend"] = toml::Value::String("off".into());
        apply_saved(&mut p, &live, &Options::default());
        assert_eq!(p.frame_generation, "off");
        apply_saved(
            &mut p,
            &live,
            &Options {
                frame_gen: "2x".into(),
                ..Default::default()
            },
        );
        assert_eq!(p.frame_generation, "2x");
    }
    #[test]
    fn rc2_dispatcher_ab_uses_the_same_profile() {
        let mut settings = Settings::default();
        settings.vice.pool = 4250;
        for mode in [
            "adaptive",
            "dispatcher",
            "rc1_control",
            "legacy23",
            "reference",
        ] {
            settings.vice.mode = mode.into();
            let mut cmd = Command::new("not-started");
            policy(&mut cmd, &settings, Some(&edition("2.3 RC2", RC2_DLL)));
            let v = launch_values(&cmd);
            assert_eq!(v["MZZ_FLIGHT"], "1");
            assert_eq!(
                v.contains_key("MZZ_RC2"),
                matches!(mode, "adaptive" | "dispatcher")
            );
            assert_eq!(v.contains_key("MZZ_POOL_MAX_MIB"), mode != "reference");
            for k in ["MZZ_PREDICT", "MZZ_REUSE", "MZZ_POOL24"] {
                assert_eq!(
                    v.get(k).map(String::as_str),
                    (mode == "dispatcher").then_some("0")
                );
            }
        }
    }
    #[test]
    fn rc1_profile_guards_and_fallback() {
        let mut settings = Settings::default();
        for mode in ["adaptive", "legacy23", "no_views", "reference"] {
            settings.vice.mode = mode.into();
            let mut cmd = Command::new("not-started");
            policy(&mut cmd, &settings, Some(&edition("2.3 RC1", RC1_DLL)));
            let env = launch_values(&cmd);
            assert_eq!(env["LARP_NO_LETTERBOX"], "1");
            assert_eq!(env["MZZ_FLIGHT"], "1");
            assert_eq!(env.contains_key("MZZ_STREAM"), mode != "reference");
            assert_eq!(
                env.contains_key("MZZ_VIEW_REFRESH"),
                matches!(mode, "legacy23" | "no_views")
            );
            assert_eq!(env.contains_key("MZZ_PRESSURE_GUARD"), mode == "legacy23");
        }
    }
    #[test]
    fn policy_only_on_verified_23_stable() {
        let mut settings = Settings::default();
        let verified = edition("2.3", VICE23_DLL);
        let mut cmd = Command::new("not-started");
        for old in [
            edition("2.2", super::super::HOTFIX_DLL),
            edition("2.3", super::super::HOTFIX_DLL),
        ] {
            policy(&mut cmd, &settings, Some(&old));
            assert!(launch_values(&cmd).is_empty());
        }
        policy(&mut cmd, &settings, Some(&verified));
        let env = launch_values(&cmd);
        assert_eq!(env["MZZ_POOL_MAX_MIB"], "4250");
        assert_eq!(env["MZZ_STREAM"], "1");
        settings.profile = "cinema".into();
        let mut cmd = Command::new("not-started");
        policy(&mut cmd, &settings, Some(&verified));
        assert!(!launch_values(&cmd).contains_key("MZZ_STREAM"));
    }
    #[test]
    fn modes_leave_unrequested_features_alone() {
        let mut settings = Settings::default();
        for mode in ["reference", "unknown", "materials", "memory", "adaptive"] {
            settings.vice.mode = mode.into();
            settings.vice.pool = 65535;
            settings.vice.workers = 99;
            let mut cmd = Command::new("not-started");
            policy(&mut cmd, &settings, Some(&edition("2.3", VICE23_DLL)));
            let env = launch_values(&cmd);
            assert!(
                !env.contains_key("MZZ_POOL_MAX_MIB")
                    && !env.contains_key("LARP_SUBRENDER_WORKERS")
            );
            assert_eq!(
                env.contains_key("MZZ_STREAM"),
                matches!(mode, "materials" | "memory" | "adaptive")
            );
            assert_eq!(env.contains_key("MZZ_MATERIAL_BACKOFF"), mode == "memory");
            assert_eq!(env.contains_key("MZZ_JOBS"), mode == "materials");
        }
    }
    #[test]
    fn local_shadow_probe_writes_only_a_new_copy() {
        let here = std::env::temp_dir().join(format!(
            "vice-shadow-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&here).unwrap();
        let original = here.join("lmb.toml");
        let probe = here.join("probe.toml");
        let text = toml::to_string(&saved()).unwrap();
        fs::write(&original, &text).unwrap();
        let mut cmd = Command::new("not-started");
        cmd.env("LARP_CONFIG", &original);
        let (hash, snapshot) = session_picture(&cmd);
        assert_eq!(hash.as_ref().map(String::len), Some(64));
        let snapshot = snapshot.unwrap();
        assert_eq!(snapshot["raw_block"]["rt_local_shadows"], "medium");
        assert!(snapshot.get("controls").is_none());
        let medium = here.join("medium.toml");
        shadow_copy(&original, &medium, true).unwrap();
        cmd.env("LARP_CONFIG", &medium);
        assert_eq!(
            session_picture(&cmd).1.unwrap()["raw_block"]["rt_local_shadows"],
            "medium"
        );
        shadow_copy(&original, &probe, false).unwrap();
        assert!(shadow_copy(&original, &probe, false).is_err());
        assert_eq!(fs::read_to_string(&original).unwrap(), text);
        let mut changed: toml::Table =
            toml::from_str(&fs::read_to_string(&probe).unwrap()).unwrap();
        assert_eq!(
            changed["raw_block"]["rt_local_shadows"].as_str(),
            Some("low")
        );
        changed.get_mut("raw_block").unwrap()["rt_local_shadows"] =
            toml::Value::String("medium".into());
        assert_eq!(changed, saved());
        fs::remove_dir_all(&here).unwrap();
    }
    #[test]
    fn measurements_are_scoped_to_the_dll_and_session() {
        let root = std::env::temp_dir().join(format!(
            "vice-observe-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let logs = root.join("logs");
        fs::create_dir_all(&logs).unwrap();
        let path = logs.join("runtime-42.log");
        fs::write(&path,"cpu topology: subrender_workers=8\nsettings 44 options set: frame_generation=3x, reflex=boost\nstream_budget_mib=3977.000\n").unwrap();
        fs::write(
            logs.join("runtime-session-42.json"),
            json!({"edition_key":VICE23_DLL,"log":path}).to_string(),
        )
        .unwrap();
        let v = observed(&root, VICE23_DLL).unwrap();
        assert_eq!(v["fg"], "3x");
        assert_eq!(v["workers"], 8);
        assert_eq!(v["pool"], 3977);
        let trace = logs.join("runtime-42.flight.frames.csv");
        let mut row = vec!["0"; 30];
        row[0] = "42";
        row[4] = "29";
        fs::write(&trace, format!("{}\npartial", row.join(","))).unwrap();
        assert_eq!(last_fg(&trace).as_deref(), Some("2x"));
        fs::write(&trace, "bad\n").unwrap();
        assert!(last_fg(&trace).is_none());
        assert!(observed(&root, super::super::HOTFIX_DLL).is_none());
        let renderer = logs.join("runtime-43.log");
        fs::write(&renderer,"settings 42 options set: frame_generation=2x, reflex=boost\npool_mib=4233 base_mib=3977 requested_mib=4250 reason=\"granted\" MZZvice 2.3 stream pool initialized\n").unwrap();
        fs::write(
            logs.join("runtime-session-43.json"),
            json!({"edition_key":RC1_DLL,"log":renderer}).to_string(),
        )
        .unwrap();
        row[4] = "0";
        fs::write(
            logs.join("runtime-43.flight.frames.csv"),
            format!("{}\n", row.join(",")),
        )
        .unwrap();
        let sample = observed(&root, RC1_DLL).unwrap();
        assert_eq!(sample["pool"], 4233);
        assert_eq!(sample["base"], 3977);
        assert_eq!(sample["asked"], 4250);
        assert_eq!(sample["reason"], "granted");
        assert_eq!(sample["fg"], "2x");
        assert_eq!(sample["observed_fg"], "off");
        assert!(observed(&root, VICE23_DLL).is_none());
        fs::remove_dir_all(&root).unwrap();
    }
}
