use super::*;
use serde::Deserialize;
use std::collections::BTreeMap;

pub static TASK: Mutex<()> = Mutex::new(());
static LAST_RESTART: Mutex<String> = Mutex::new(String::new());
static ACTIVE_SETTINGS: Mutex<Option<(u32, PathBuf)>> = Mutex::new(None);
static LAUNCH_ERROR: Mutex<Option<String>> = Mutex::new(None);

pub fn last_launch_error() -> Option<String> {
    LAUNCH_ERROR.lock().ok().and_then(|error| error.clone())
}

fn failure_message(exit: &Result<std::process::ExitStatus, std::io::Error>, root: &Path) -> Option<String> {
    match exit {
        Ok(status) if status.success() => None,
        Ok(status) => {
            let log = fs::read_dir(root.join("logs")).ok().into_iter().flatten().flatten()
                .filter(|entry| entry.file_name().to_string_lossy().starts_with("runtime-"))
                .max_by_key(|entry| entry.metadata().and_then(|m| m.modified()).ok())
                .map(|entry| entry.path());
            let Some(log) = log else {
                return Some(format!("Le runtime s’est arrêté avec le code {:?}.", status.code()));
            };
            let text = fs::read_to_string(&log).unwrap_or_default();
            let reason = text.lines().rev().find(|line| {
                line.contains("memory allocation of") || line.contains("allocator refused")
                    || line.contains("Error:") || line.contains("panicked at")
            }).unwrap_or("Le runtime s’est arrêté.");
            Some(format!("{reason} Code de sortie {:?}. Journal : {}", status.code(), log.display()))
        }
        Err(error) => Some(format!("Impossible de suivre le runtime : {error}")),
    }
}
const SWITCHES: [&str; 4] = [
    "VICTORY_DUE_LIST",
    "VICTORY_WATCH_BATCH",
    "VICTORY_COPY_BATCH",
    "VICTORY_SNAPSHOT_LIMIT",
];

pub fn resolve_portable(settings: &mut Settings) {
    if !valid_profile_name(&settings.profile) {
        settings.profile = "stable".into();
    }
    if let Some(root) = portable_root() {
        settings.data_mode = "portable".into();
        if fixed_runtime(&root) {
            settings.runtime_path = root.join("runtime").join("victory.exe").display().to_string();
        }
    }
}

pub fn fixed_runtime(root: &Path) -> bool {
    root.join("runtime.sha256").exists() || root.join("runtime").join("victory.exe").exists()
}

pub(crate) fn valid_profile_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 40
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ' '))
        && name.trim() == name
}

pub fn graphics_profiles() -> Vec<String> {
    let settings = load_settings();
    if crate::larp::selected(&settings) {
        return crate::larp::visible_profile_names(&crate::local_root(), &settings);
    }
    let mut names = vec!["stable".to_owned()];
    if let Ok(entries) = fs::read_dir(data_root(&settings).join("profiles")) {
        let mut custom: Vec<_> = entries.flatten().filter_map(|entry| {
            let path = entry.path();
            let name = path.file_stem()?.to_str()?;
            (path.extension().is_some_and(|ext| ext == "json") && name != "stable" && valid_profile_name(name))
                .then(|| name.to_owned())
        }).collect();
        custom.sort();
        names.extend(custom);
    }
    names
}

fn write_graphics_profile(path: &Path, settings: &Settings) -> Result<(), String> {
    let mut graphics = serde_json::to_value(settings).map_err(|e| e.to_string())?;
    let fields = graphics.as_object_mut().ok_or("Format de profil invalide.")?;
    for key in ["game_dir", "runtime_path", "runtime_sha", "data_mode", "onboarding_done",
        "save_profile_id", "shortcut_path", "monitor", "monitor_device", "vice", "language", "bg_animation", "bg_interval"] {
        fields.remove(key);
    }
    if let Some(menu) = fields.get_mut("f1_profile").and_then(serde_json::Value::as_object_mut) {
        // Only menu fields that express graphics preferences belong in a profile.
        menu.retain(|key, _| key.starts_with("VICTORY_MENU_"));
    }
    atomic_write(path, &serde_json::to_vec_pretty(&graphics).map_err(|e| e.to_string())?)
}

#[derive(Serialize)]
pub struct ShaderPreload {
    modified: u64,
    shaders: u64,
    untranslated: Option<u64>,
    path: PathBuf,
}

#[tauri::command]
pub fn latest_shader_preload() -> Option<ShaderPreload> {
    let settings = load_settings();
    if continued::selected(&settings) {
        let root = crate::local_root();
        let profile = crate::larp::profile_snapshot(&root, &settings).ok()?;
        let folder = root.join("native-preparation");
        let receipt = folder.join("continued-last.json");
        let value: serde_json::Value = serde_json::from_slice(&fs::read(receipt).ok()?).ok()?;
        let path = PathBuf::from(value["log"].as_str()?);
        if !continued::compatible_cache(value["renderer"].as_str()?, &settings.runtime_sha) || value["console"].as_str()? != profile.console
            || value["cache"].as_str()? != profile.cache_dir || !Path::new(&profile.cache_dir).join("shaders").is_dir()
            || !path.canonicalize().ok()?.starts_with(folder.canonicalize().ok()?) { return None; }
        let shaders = value["shaders"].as_u64()?;
        let missing = value["total"].as_u64()?.checked_sub(shaders)?;
        let modified = fs::metadata(&path).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
        return (shaders > 0).then_some(ShaderPreload { modified, shaders, untranslated:Some(missing), path });
    }
    if darner::official(&settings).is_some() {
        let receipt = crate::cache_root(&settings).join("preparation.json");
        if let Ok(bytes) = fs::read(&receipt) {
            if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                let status = &value["status"];
                if status["runtime_sha"].as_str() == Some(&settings.runtime_sha) {
                    if let Some(shaders) = status["shaders_translated"].as_u64() {
                        let path = status["log"].as_str().map(PathBuf::from).unwrap_or_else(|| receipt.clone());
                        let modified = fs::metadata(&receipt).ok()?.modified().ok()?
                            .duration_since(UNIX_EPOCH).ok()?.as_secs();
                        return Some(ShaderPreload {
                            modified,
                            shaders,
                            untranslated: status["shaders_refused"].as_u64(),
                            path,
                        });
                    }
                }
            }
        }
    }
    let root = data_root(&settings);
    let mut dirs = vec![root.join("logs")];
    if let Some(parent) = root.parent() {
        dirs.extend(["VI Mzz Stability 1", "VI Mzz Stability 2", "VI Mzz Stability 2.1"]
            .map(|name| parent.join(name).join("logs")));
    }
    dirs.into_iter().filter_map(|dir| fs::read_dir(dir).ok()).flatten().flatten().filter_map(|entry| {
        let filename = entry.file_name();
        let name = filename.to_str()?;
        if !(name.starts_with("preload-") || name.starts_with("runtime-")) || !name.ends_with(".log") {
            return None;
        }
        let text = fs::read_to_string(entry.path()).ok()?;
        let line = text.lines().rev().find(|line| line.contains(" shaders in the cache"))?;
        let shaders = line.split_whitespace().next()?.parse().ok()?;
        let untranslated = line.split_once(" do not translate").and_then(|(left, _)| left.split_whitespace().last()?.parse().ok());
        let modified = entry.metadata().ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
        Some(ShaderPreload { modified, shaders, untranslated, path: entry.path() })
    }).max_by_key(|log| log.modified)
}

#[tauri::command]
pub fn select_graphics_profile(name: String, create: bool) -> Result<AppState, String> {
    let _guard = TASK.lock().map_err(|e| e.to_string())?;
    if any_game_running() || preload_status().state == "running" {
        return Err("Attendez la fin du jeu ou du préchargement avant de changer de profil.".into());
    }
    if !valid_profile_name(&name) {
        return Err("Utilisez de 1 à 40 lettres ASCII, chiffres, espaces, tirets ou underscores.".into());
    }
    let current = load_settings();
    if crate::larp::selected(&current) {
        let root = crate::local_root();
        if create {
            crate::larp::create_named_profile(&root, &current, &name)?;
        }
        let mut next = current.clone();
        next.profile = name;
        crate::larp::profile_snapshot(&root, &next)?;
        let picture_backup = crate::larp::switch_native_picture(&root, &current, &next)?;
        if let Err(error) = save_settings_file(&next) {
            if let Some((path, previous)) = picture_backup {
                atomic_write(&path, &previous).map_err(|rollback| format!("{error} · Restauration du preset : {rollback}"))?;
            }
            return Err(error);
        }
        return Ok(load_state());
    }
    let root = data_root(&current);
    let profiles = root.join("profiles");
    let dest = profiles.join(format!("{name}.json"));
    if create && (name.eq_ignore_ascii_case("stable") || dest.exists()) {
        return Err("Ce profil existe déjà.".into());
    }
    if name == current.profile && !create {
        return Ok(load_state());
    }
    let mut snapshot = current.clone();
    let current_menu = parse_f1(&current);
    snapshot.f1_profile = current_menu.clone();
    apply_f1(&mut snapshot, &current_menu);
    let current_file = profiles.join(format!("{}.json", current.profile));
    let mut next = if create {
        snapshot.clone()
    } else {
        let raw = fs::read_to_string(&dest).map_err(|e| format!("Profil {name} : {e}"))?;
        serde_json::from_str::<Settings>(&raw).map_err(|e| e.to_string())?
    };
    next.profile = name;
    next.game_dir = current.game_dir.clone();
    next.runtime_path = current.runtime_path;
    next.runtime_sha = current.runtime_sha;
    next.save_profile_id = current.save_profile_id;
    next.shortcut_path = current.shortcut_path;
    next.data_mode = current.data_mode;
    next.onboarding_done = current.onboarding_done;
    next.monitor = current.monitor;
    next.monitor_device = current.monitor_device;
    next.vice = current.vice;
    next.language = current.language;
    next.bg_animation = current.bg_animation;
    next.bg_interval = current.bg_interval;
    next.schema_version = SCHEMA_VERSION;
    next.f1_profile.retain(|key, _| key.starts_with("VICTORY_MENU_"));
    let menu = render_menu(&root, &next);
    write_graphics_profile(&current_file, &snapshot)?;
    if create {
        write_graphics_profile(&dest, &next)?;
    }
    write_f1(&next, &menu)?;
    save_f1_snapshot(&next, &menu);
    next.f1_profile.clear();
    save_settings_file(&next)?;
    Ok(load_state())
}

pub fn check_runtime_pin(runtime: &Detection, pin: &str, portable: Option<&Path>) -> Result<(), String> {
    if !runtime.valid {
        return Err(runtime.message.clone());
    }
    // A candidate package declares its runtime in runtime.sha256; a portable
    // install without that manifest falls back to the pin recorded in settings.
    let declared = portable
        .filter(|root| fixed_runtime(root))
        .map(|root| root.join("runtime.sha256"))
        .filter(|manifest| manifest.is_file())
        .map(|manifest| fs::read_to_string(&manifest).map_err(|error| format!("Empreinte du runtime : {error}")))
        .transpose()?
        .unwrap_or_else(|| pin.to_string());
    if declared.trim().is_empty() {
        return Err("Sélectionnez le runtime dans Runtimes pour enregistrer son empreinte.".into());
    }
    if runtime.sha256.is_empty() || !runtime.sha256.eq_ignore_ascii_case(declared.trim()) {
        return Err("L’empreinte du runtime diffère de l’empreinte enregistrée.".into());
    }
    Ok(())
}

pub fn verified(mut settings: Settings) -> Result<Settings, String> {
    let registered = load_settings();
    resolve_portable(&mut settings);
    if settings.runtime_path != registered.runtime_path {
        return Err("Sélectionnez et enregistrez le runtime avant de l’utiliser.".into());
    }
    validate_prepared_runtime(&registered)?;
    let runtime = detect_runtime(&settings.runtime_path);
    check_runtime_pin(&runtime, &registered.runtime_sha, portable_root().as_deref())?;
    settings.runtime_sha = runtime.sha256;
    Ok(settings)
}

pub fn apply_stable_switches(menu: &mut HashMap<String, String>) {
    for key in SWITCHES {
        menu.insert(key.into(), "0".into());
    }
}

pub fn menu_text(menu: &HashMap<String, String>) -> String {
    let mut text = String::from("# VI Mzz / F1\n");
    for (key, value) in menu.iter().collect::<BTreeMap<_, _>>() {
        text.push_str(&format!("{key}={value}\n"));
    }
    text
}

#[derive(Serialize)]
pub struct RuntimePreflight {
    exe: String,
    sha256: String,
    profile: String,
    home: String,
    data: String,
    resolved: BTreeMap<String, String>,
}

#[tauri::command(async)]
pub fn runtime_preflight(settings: Settings) -> Result<RuntimePreflight, String> {
    let settings = verified(settings)?;
    if continued::selected(&settings) {
        // The vendor entrypoint need not run for a command preview.
        let preview = launch_preview(settings.clone())?;
        let resolved: BTreeMap<_,_> = preview.env.into_iter().collect();
        let data = continued::active(&crate::local_root())?;
        if !matches!(resolved.get("LARP_DATA_DIR"), Some(p) if Path::new(p) == data)
            || !preview.args.iter().any(|a| a=="--execute")
            || !data.join("7952987A/settings.ini").is_file() {
            return Err("Profil ou données Vodka Continued incomplets.".into());
        }
        return Ok(RuntimePreflight { exe:settings.runtime_path, sha256:settings.runtime_sha,
            profile:settings.profile,home:preview.cwd,data:data.display().to_string(),resolved });
    }
    if moonshot::selected(&settings) {
        // NativeDirect starts the title even with an unknown argument. Never spawn it here.
        let preview = launch_preview(settings.clone())?;
        let resolved: BTreeMap<_,_> = preview.env.into_iter().collect();
        let data = resolved.get("LARP_DATA_DIR").ok_or("Données Moonshot absentes.")?.clone();
        if !Path::new(&data).join("7952987A/saves").is_dir() || !preview.args.is_empty() {
            return Err("Installation Moonshot incomplète.".into());
        }
        return Ok(RuntimePreflight { exe:settings.runtime_path, sha256:settings.runtime_sha,
            profile:settings.profile,home:preview.cwd,data,resolved });
    }
    let settings = effective_settings(&settings, false).0;
    let root = data_root(&settings);
    let menu = render_menu(&root, &settings);
    let mut cmd = crate::background_command(&settings.runtime_path);
    darner::isolate_env(&mut cmd, &settings);
    cmd.args(play_args(&settings, Path::new("game_scarlett_master.exe")))
        .arg("--mzz-preflight")
        .envs(launch_env(&settings, &root))
        .current_dir(Path::new(&settings.runtime_path).parent().ok_or("Dossier du runtime introuvable.")?)
        .stdin(Stdio::null());
    if darner::selected(&settings) {
        let native = if darner::official(&settings).is_some() {
            fs::read_to_string(f1_path(&settings)).map_err(|error| error.to_string())?
        } else {
            darner::menu_text(&menu)
        };
        cmd.env("DARNER_MZZ_PREFLIGHT_MENU", native);
    } else {
        cmd.env("VICTORY_MZZ_PREFLIGHT_MENU", menu_text(&menu));
    }
    let out = cmd.output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    let parsed = crate::preflight::parse(&out.stdout)?;
    let result = RuntimePreflight {
        exe: parsed.exe,
        sha256: settings.runtime_sha.clone(),
        profile: settings.profile.clone(),
        home: parsed.home,
        data: parsed.data,
        resolved: parsed.resolved,
    };
    fn same_path(a: &Path, b: &Path) -> bool {
        match (fs::canonicalize(a), fs::canonicalize(b)) {
            (Ok(a), Ok(b)) => a == b,
            _ => a == b,
        }
    }
    let expected_home = if darner::selected(&settings) { darner::home(&root) } else { root };
    if !same_path(Path::new(&result.exe), Path::new(&settings.runtime_path))
        || !same_path(Path::new(&result.home), &expected_home)
        || !same_path(Path::new(&result.data), &save_data_dir(&settings))
        || !darner::selected(&settings) && SWITCHES
            .iter()
            .any(|key| result.resolved.get(*key) != menu.get(*key))
    {
        return Err(
            "Le processus de prévol a annoncé un chemin ou des switches inattendus.".into(),
        );
    }
    Ok(result)
}

#[cfg(test)]
fn incomplete_library(active: bool, version: &str, cache: &Path, data: &Path, root: &Path) -> Result<bool, String> {
    check_library(active,version,cache,data,root,false)
}

fn check_library(active: bool, version: &str, cache: &Path, data: &Path, root: &Path, external:bool) -> Result<bool, String> {
    let error = || format!("Bibliothèque ou sauvegardes introuvables pour {version}.");
    if !cache.starts_with(root) || !(data.starts_with(root) || external) {
        return Err(error());
    }
    if cache.is_dir() && data.join("7952987A/saves").is_dir() {
        return Ok(false);
    }
    if active {
        return Err(error());
    }
    Ok(true)
}

fn library_preflight(settings: &Settings) -> Result<serde_json::Value, String> {
    let paths = crate::app_paths();
    let mut launch = settings.clone();
    let records = crate::runtime_manager::inventory(&paths, &settings.runtime_path, &settings.runtime_sha);
    let managed = records.iter().filter(|record| record.managed
        && (record.active || crate::runtime_manager::lite_id(&record.id).is_some() || record.id.starts_with("mzz-00")));
    let mut proven = Vec::new();
    let mut skipped = Vec::new();
    for record in managed {
        let exe = Path::new(&record.path);
        let actual = crate::hash_file(exe);
        let manifest = crate::runtime_manager::verify_launch(&paths, exe, &actual)?
            .ok_or("Enregistrement du runtime absent.")?;
        if !actual.eq_ignore_ascii_case(&record.sha256) {
            return Err("Empreinte du renderer incohérente.".into());
        }
        launch.runtime_path = record.path.clone();
        launch.runtime_sha = actual.clone();
        launch.profile = if record.active { settings.profile.clone() } else { "stable".into() };
        let profile = crate::larp::profile_snapshot(&paths.data_root, &launch)?;
        let cache = Path::new(&profile.cache_dir);
        let data = Path::new(&profile.data_dir);
        let external = record.id=="mzz-vodka-092-lite1"
            && !data.starts_with(&paths.data_root)
            && crate::mods_manager::selection::approved_external(&paths.data_root,data);
        if check_library(record.active, &record.version, cache, data, &paths.data_root,external)? {
            skipped.push(serde_json::json!({
                "version": record.version,
                "renderer": exe,
                "reason": "Runtime de secours sans cache ou sauvegardes disponibles.",
            }));
            continue;
        }
        let mut renderer = crate::larp::renderer_command(&launch, &profile);
        if moonshot::selected(&launch) {
            let game = detect_game(&launch.game_dir);
            if !game.valid { return Err(game.message); }
            moonshot::configure(&mut renderer,exe,Path::new(&game.exe),&profile)?;
            moonshot::policy(&mut renderer, &launch, Some(&manifest));
            renderer.env("LARP_MONITOR", crate::moonshot_display(&launch));
        } else if continued::selected(&launch) {
            continued::packs(&mut renderer, &paths.data_root)?;
        }
        let flags: std::collections::BTreeMap<_,_> = renderer.get_envs()
            .filter_map(|(k,v)|Some((k.to_str()?.to_owned(),v?.to_str()?.to_owned())))
            .filter(|(k,_)| matches!(k.as_str(),
                "MZZ_NATIVE_CAMERA" | "MZZ_VIEW_REFRESH" | "MZZ_PRESSURE_GUARD" | "LARP_NO_LETTERBOX" |
                "MZZ_RC2" | "MZZ_DISPATCH" | "MZZ_ADMISSION" | "MZZ_PREDICT" | "MZZ_REUSE" | "MZZ_POOL24" |
                "MZZ_STREAM" | "MZZ_POOL_MAX_MIB" | "MZZ_FLIGHT" | "MZZ_MATERIAL_BACKOFF" |
                "LARP_PC_RECORD_MIB" | "LARP_FRAME_GENERATION" | "LARP_MONITOR" | "LARP_REFLEX" |
                "LARP_MFG_UNLOCKER" | "LARP_OWNED" | "LARP_SHADER_REPLACE" |
                "LARP_DISPLAY" | "MZZ_TROPHY_OVERLAY" | "MZZ_LITE_POLICIES" | "LARP_STREAM_SCORE" | "LARP_STREAM_SPEED_RULE" |
                "LARP_KEPT_MIPS_MB" | "MZZ_ALLOW_FRAME_GENERATION" | "LARP_UPSCALER" |
                "LARP_UPSCALER_SCALE" | "LARP_DLSS_PRESET" | "LARP_PERF_OVERLAY" |
                "LARP_PROMOTE_BINDINGS" | "LARP_PROMOTED_REPLACEMENTS"))
            .collect();
        proven.push(serde_json::json!({
            "flags": flags,
            "cache_sha": manifest.cache_sha,
            "version": record.version,
            "renderer": exe,
            "sha256": actual,
            "translator": manifest.translator,
            "profile": launch.profile,
            "console": profile.console,
            "resolution": profile.resolution,
            "rt": profile.rt,
            "frame_generation": profile.frame_generation,
            "streaming_requested": crate::larp::streaming_summary(&renderer),
            "cache": cache,
            "saves": data.join("7952987A/saves"),
            "active": record.active,
        }));
    }
    if !proven.iter().any(|entry| entry["active"] == true) {
        return Err("Runtime actif absent de la bibliothèque.".into());
    }
    Ok(serde_json::json!({"runtimes": proven, "skipped": skipped, "monitor": settings.monitor}))
}

pub fn cli_preflight() -> bool {
    let mut args = std::env::args().skip(1);
    let action = args.next();
    if !matches!(
        action.as_deref(),
        Some("--mzz-preflight" | "--mzz-preload-dry-run" | "--mzz-status" | "--mzz-update-check" | "--mzz-verify-bundle" | "--mzz-profile-selftest" | "--mzz-library-preflight" | "--mzz-continued-check")
    ) {
        return false;
    }
    let profile = args.next().unwrap_or_else(|| "stable".into());
    let settings = load_settings();
    let restarting = action.as_deref() == Some("--mzz-preload-dry-run");
    let mode = restarting.then(|| args.next().unwrap_or_else(|| "only".into()));
    let result = if action.as_deref() == Some("--mzz-profile-selftest") {
        profile_selftest().map(|_| serde_json::json!({"profiles_roundtrip": true}))
    } else if action.as_deref() == Some("--mzz-continued-check") {
        continued::report(&settings)
    } else if action.as_deref() == Some("--mzz-library-preflight") {
        library_preflight(&settings)
    } else if action.as_deref() == Some("--mzz-verify-bundle") {
        (|| -> Result<_,String> {
            let folder = Path::new(&profile);
            let manifest = fs::read(folder.join("launcher-stable.json")).map_err(|e| e.to_string())?;
            let signature = fs::read_to_string(folder.join("launcher-stable.json.sig")).map_err(|e| e.to_string())?;
            crate::update_manager::verify_bytes(&manifest, signature.trim(), "")?;
            let entry = crate::update_manager::parse(&manifest)?.launcher;
            let file = folder.join(format!("VI.Mzz.Launcher_{}_x64-setup.exe", entry.version));
            crate::update_manager::verify_artifact(&file, &entry.sha256, &entry.signature, "")?;
            if file.metadata().map_err(|e|e.to_string())?.len() != entry.size { return Err("Taille incorrecte".into()); }
            Ok(serde_json::json!({"verified":true,"version":entry.version,"sha256":entry.sha256}))
        })()
    } else if action.as_deref() == Some("--mzz-update-check") {
        Ok(serde_json::json!(crate::update_manager::check_url(crate::update_manager::DEFAULT_UPDATE_URL.trim())))
    } else if action.as_deref() == Some("--mzz-status") {
        let runtimes: Vec<serde_json::Value> = crate::runtime_manager::inventory(
            &crate::app_paths(),
            &settings.runtime_path,
            &settings.runtime_sha,
        )
        .into_iter()
        .map(|record| serde_json::json!({
            "name": record.name,
            "version": record.version,
            "label": crate::runtime_manager::runtime_label(&record.name, &record.version),
            "path": record.path,
            "sha256": record.sha256,
            "active": record.active,
        }))
        .collect();
        Ok(serde_json::json!({
            "nvidia": crate::nvidia_profile::inspect_selected(&settings).ok(),
            "monitors": crate::monitors::list(),
            "display_target": crate::moonshot_display(&settings),
            "display_device": crate::monitors::device_for(&settings.monitor),
            "progress": crate::save_data_dir(&settings),
            "saves": saves_status(),
            "mods": crate::mods_manager::mods_status().ok(),
            "last_shader_preload": latest_shader_preload(),
            "profiles": graphics_profiles(),
            "active_runtime": crate::state_runtime_name(&settings),
            "selected_profile": settings.profile,
            "runtimes": runtimes,
        }))
    } else if profile != settings.profile {
        Err(format!("Le profil actif est {}.", settings.profile))
    } else if let Some(mode) = mode {
        preload_dry_run(settings, mode).map(|data| serde_json::to_value(data).unwrap())
    } else {
        runtime_preflight(settings).map(|data| serde_json::to_value(data).unwrap())
    };
    let (value, code) = match result {
        Ok(data) => (data, 0),
        Err(error) => (serde_json::json!({ "error": error }), 1),
    };
    let body = serde_json::to_string_pretty(&value).unwrap();
    if let Some(destination) = args.next() {
        if fs::write(destination, &body).is_err() {
            std::process::exit(2);
        }
    } else {
        println!("{body}");
    }
    std::process::exit(code)
}

fn profile_selftest() -> Result<(), String> {
    let root = portable_root().ok_or("Dossier portable absent")?;
    let temp = fs::canonicalize(std::env::temp_dir()).map_err(|e| e.to_string())?;
    let canonical = fs::canonicalize(root).map_err(|e| e.to_string())?;
    if !canonical.starts_with(temp) {
        return Err("Ce test nécessite une copie temporaire du dossier portable.".into());
    }
    let original = parse_f1(&load_settings());
    select_graphics_profile("Test Graphics".into(), true)?;
    let value = if original.get("VICTORY_MENU_FPS").is_some_and(|v| v == "30") { "60" } else { "30" };
    save_f1_values(HashMap::from([
        ("VICTORY_MENU_FPS".into(), value.into()),
        ("VICTORY_EARLY_DEPTH".into(), "".into()),
    ]))?;
    select_graphics_profile("stable".into(), false)?;
    if parse_f1(&load_settings()) != original { return Err("Le profil stable a changé".into()); }
    select_graphics_profile("Test Graphics".into(), false)?;
    let settings = load_settings();
    let menu = parse_f1(&settings);
    if settings.profile != "Test Graphics" || menu.get("VICTORY_MENU_FPS").map(String::as_str) != Some(value)
        || menu.get("VICTORY_EARLY_DEPTH").map(String::as_str) != Some("")
    {
        return Err("Le profil personnalisé a perdu des valeurs".into());
    }
    let received = runtime_preflight(settings)?;
    if received.resolved.get("VICTORY_MENU_FPS").map(String::as_str) != Some(value) {
        return Err("La valeur du profil n'arrive pas au runtime".into());
    }
    Ok(())
}

#[derive(Deserialize)]
struct F1Row {
    key: String,
    values: Vec<(String, String)>,
}

#[derive(Serialize)]
pub struct F1State {
    saved: HashMap<String, String>,
    received: HashMap<String, String>,
    live: HashMap<String, String>,
    bindings: HashMap<String, String>,
    restart: String,
    pending: bool,
}

pub fn track_state(pid: u32, path: PathBuf) {
    *ACTIVE_SETTINGS.lock().unwrap() = Some((pid, path));
    *LAUNCH_ERROR.lock().unwrap() = None;
}

fn ini_pairs(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| line.split('#').next()?.split_once('='))
        .map(|(key, value)| (key.trim().to_ascii_lowercase(), value.trim().to_owned()))
        .collect()
}

#[tauri::command]
pub fn f1_values() -> F1State {
    let settings = load_settings();
    let mut received = HashMap::new();
    let mut live = HashMap::new();
    let mut pending = false;
    if let Ok(active) = ACTIVE_SETTINGS.lock() {
        if let Some((pid, path)) = active
            .as_ref()
            .filter(|(pid, _)| *pid == LAST_GAME_PID.load(Ordering::SeqCst))
        {
            if process_alive(*pid) {
                pending = path.with_extension("edits").is_file();
                for line in fs::read_to_string(path).unwrap_or_default().lines() {
                    if let [scope, key, value] = line.splitn(3, '\t').collect::<Vec<_>>().as_slice()
                    {
                        if *scope == "LIVE" {
                            &mut live
                        } else {
                            &mut received
                        }
                        .insert((*key).into(), (*value).into());
                    }
                }
            }
        }
    }
    F1State {
        saved: if darner::official(&settings).is_some() {
            parse_menu_file(&f1_path(&settings))
        } else {
            parse_f1(&settings)
        },
        received,
        live,
        bindings: ini_pairs(
            &fs::read_to_string(binding_path(&settings)).unwrap_or_default(),
        ),
        restart: LAST_RESTART
            .lock()
            .map(|message| message.clone())
            .unwrap_or_default(),
        pending,
    }
}

#[derive(Deserialize)]
struct Binding {
    key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BindingsSchema {
    bindings: Vec<Binding>,
    named_keys: Vec<String>,
    min: String,
    max: String,
}

#[tauri::command]
pub fn save_bindings(changes: HashMap<String, String>) -> Result<F1State, String> {
    let _guard = TASK.lock().map_err(|e| e.to_string())?;
    let settings = verified(load_settings())?;
    let schema: BindingsSchema =
        serde_json::from_str(include_str!("../../ui/bindings-schema.json"))
            .map_err(|e| e.to_string())?;
    let mut edits = HashMap::new();
    for (key, value) in changes {
        let key = schema
            .bindings
            .iter()
            .find(|item| item.key == key)
            .ok_or("Raccourci inconnu.")?
            .key
            .clone();
        let value = value.trim();
        let valid = if key == "Sensitivity" {
            let min = schema.min.parse::<f64>().map_err(|e| e.to_string())?;
            let max = schema.max.parse::<f64>().map_err(|e| e.to_string())?;
            value.parse::<f64>().is_ok_and(|v| (min..=max).contains(&v))
        } else {
            value
                .split(',')
                .map(|key| key.trim().to_ascii_uppercase())
                .all(|key| {
                    (key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric())
                        || schema.named_keys.contains(&key)
                        || key
                            .strip_prefix("0X")
                            .and_then(|hex| u8::from_str_radix(hex, 16).ok())
                            .is_some_and(|key| (1..255).contains(&key))
                })
        };
        if !valid {
            return Err(format!("Valeur non reconnue pour {key}."));
        }
        edits.insert(key, value.to_owned());
    }
    let path = binding_path(&settings);
    let mut text = String::new();
    for line in fs::read_to_string(&path).unwrap_or_default().lines() {
        let edited = line.split_once('=').is_some_and(|(key, _)| {
            edits
                .keys()
                .any(|name| name.eq_ignore_ascii_case(key.trim()))
        });
        if !edited {
            text.push_str(line);
            text.push('\n');
        }
    }
    for (key, value) in edits {
        text.push_str(&format!("{key} = {value}\n"));
    }
    atomic_write(&path, text.as_bytes())?;
    Ok(f1_values())
}

#[tauri::command]
pub fn save_f1_values(changes: HashMap<String, String>) -> Result<F1State, String> {
    let _guard = TASK.lock().map_err(|e| e.to_string())?;
    let settings = verified(load_settings())?;
    if darner::official(&settings).is_some() {
        if preload_status().state == "running" {
            return Err("Attendez la fin de la préparation.".into());
        }
        let rows = darner::menu_rows(&settings)?;
        let running = any_game_running();
        let mut edits = String::new();
        for (key, value) in &changes {
            let row = rows.iter().find(|row| row.key == *key && row.editable)
                .ok_or("Ce réglage appartient au menu natif ou est géré par le launcher.")?;
            if !row.values.iter().any(|(allowed, _)| allowed == value) {
                return Err(format!("Valeur Darner invalide : {key}."));
            }
            if running && !row.live {
                return Err("Ce réglage se modifie hors jeu depuis le launcher ou dans le menu F1.".into());
            }
            edits.push_str(&format!("{key}={value}\n"));
        }
        if running {
            let session = ACTIVE_SETTINGS.lock().map_err(|e| e.to_string())?;
            let (_, state) = session.as_ref().filter(|(pid, _)| *pid == LAST_GAME_PID.load(Ordering::SeqCst))
                .ok_or("Session Darner non gérée.")?;
            let request = state.with_extension("edits");
            if request.exists() { return Err("Une modification attend déjà le runtime.".into()); }
            atomic_write(&request, edits.as_bytes())?;
        } else {
            darner::set_menu(&settings, &edits)?;
            let mut mirror = settings.clone();
            let values = parse_f1(&settings);
            apply_f1(&mut mirror, &values);
            for (key, value) in &changes {
                if key.starts_with("DARNER_") {
                    mirror.f1_profile.insert(key.clone(), value.clone());
                }
            }
            save_settings_file(&mirror)?;
            save_f1_snapshot(&mirror, &values);
        }
        return Ok(f1_values());
    }
    let rows: Vec<F1Row> =
        serde_json::from_str(include_str!("../../ui/f1-schema.json")).map_err(|e| e.to_string())?;
    if changes.iter().any(|(key, value)| {
        !rows
            .iter()
            .any(|row| row.key == *key && row.values.iter().any(|(v, _)| v == value))
    }) {
        return Err("Un réglage F1 ou sa valeur ne figure pas dans le schéma du runtime.".into());
    }
    let mut settings = settings;
    if darner::selected(&settings) && changes.keys().any(|key| !darner::supports_f1_key(key)) {
        return Err("Ce réglage doit être modifié dans le menu F1 natif de Darner.".into());
    }
    let mut saved = parse_f1(&settings);
    let changed_size = changes.contains_key("VICTORY_MENU_S_RES");
    let changed_dlss = changes.contains_key("VICTORY_MENU_DLSS");
    saved.extend(changes);
    if saved
        .get("VICTORY_MENU_CONSOLE")
        .is_some_and(|mode| mode == "series-s")
    {
        const SIZE_MODE: [(&str, &str); 4] = [
            ("1080", "dlaa"),
            ("720", "quality"),
            ("626", "balanced"),
            ("540", "performance"),
        ];
        let size = saved.get("VICTORY_MENU_S_RES").map(String::as_str);
        let mode = saved.get("VICTORY_MENU_DLSS").map(String::as_str);
        if changed_size && !(size == Some("720") && mode == Some("off")) {
            if let Some((_, mode)) = SIZE_MODE.iter().find(|(height, _)| Some(*height) == size) {
                saved.insert("VICTORY_MENU_DLSS".into(), (*mode).into());
            }
        } else if changed_dlss {
            let height = SIZE_MODE
                .iter()
                .find(|(_, dlss)| Some(*dlss) == mode)
                .map_or("720", |(height, _)| *height);
            saved.insert("VICTORY_MENU_S_RES".into(), height.into());
        }
    }
    apply_f1(&mut settings, &saved);
    save_settings_file(&settings)?;
    write_f1(&settings, &saved)?;
    save_f1_snapshot(&settings, &saved);
    Ok(f1_values())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Restart {
    Play,
    Preload,
    ArchiveCache,
}

fn binding_path(settings: &Settings) -> PathBuf {
    let root = data_root(settings);
    if darner::official(settings).is_some() {
        darner::home(&root).join("bindings.ini")
    } else {
        root.join("bindings.ini")
    }
}

fn take_restart(request: &Path) -> Option<Restart> {
    if request.extension().and_then(|part| part.to_str()) != Some("request") {
        return None;
    }
    let modified = fs::metadata(request).ok()?.modified().ok()?;
    let mode = fs::read_to_string(request).ok()?;
    fs::remove_file(request).ok()?;
    if modified.elapsed().ok()? > Duration::from_secs(30) {
        return None;
    }
    match mode.as_str() {
        "restart" => Some(Restart::Play),
        "preload" => Some(Restart::Preload),
        "archive-cache" => Some(Restart::ArchiveCache),
        _ => None,
    }
}

// Read only after a failed exit. Preserve the order of the exceptions: a
// final breakpoint is not necessarily the cause of the original fault.
fn crash_context(log: &Path) -> Option<serde_json::Value> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = fs::File::open(log).ok()?;
    const LIMIT: u64 = 8 * 1024 * 1024;
    let offset = file.metadata().ok()?.len().saturating_sub(LIMIT);
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut buf = Vec::new();
    file.take(LIMIT).read_to_end(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf);
    let mut recent = std::collections::VecDeque::new();
    let mut errors = Vec::new();
    let mut previous: Option<u32> = None;
    let mut elapsed = 0u32;
    let mut fault_at = None;
    for line in text.lines().skip(usize::from(offset != 0)) {
        // UTC seconds are enough for the five-second aggregates, including midnight.
        if let Some((h, m, s)) = utc_time(line) {
            let time = (h * 60 + m) * 60 + s;
            if let Some(last) = previous {
                elapsed = elapsed.saturating_add((time + 86400 - last) % 86400);
            }
            previous = Some(time);
        }
        let exception = line.contains("larp: unhandled exception ");
        let gpu = line.contains("DXGI_ERROR_DEVICE_REMOVED") || line.contains("DXGI_ERROR_DEVICE_HUNG");
        if (exception || gpu || line.contains("larp: first-chance exception ")) && errors.len() < 12 {
            errors.push(line.chars().take(512).collect::<String>());
        }
        if exception || gpu {
            fault_at.get_or_insert(elapsed);
        }
        if fault_at.is_none() && line.contains("mzz_stream") {
            if recent.len() >= 64 { recent.pop_front(); }
            recent.push_back((elapsed, line.chars().take(2048).collect::<String>()));
        }
    }
    let end = fault_at.unwrap_or(elapsed);
    let samples: Vec<_> = recent.into_iter().filter(|(at,_)| end.saturating_sub(*at) <= 30)
        .map(|(_,sample)| sample).collect();
    Some(serde_json::json!({
        "tail_truncated": offset != 0, "events_in_log_order": errors,
        "stream_intervals_last_30s": samples, "anchor": if fault_at.is_some() {
            "last timestamp before first unhandled exception or device error"
        } else { "last timestamp" }
    }))
}

fn utc_time(line: &str) -> Option<(u32,u32,u32)> {
    let line = line.strip_prefix("\x1b[2m").unwrap_or(line);
    if line.as_bytes().get(10) != Some(&b'T') { return None; }
    let h = line.get(11..13)?.parse().ok()?;
    let m = line.get(14..16)?.parse().ok()?;
    let s = line.get(17..19)?.parse().ok()?;
    (h < 24 && m < 60 && s < 60).then_some((h,m,s))
}

#[test]
fn crash_context_tracks_the_first_fault_across_midnight() {
    let file = std::env::temp_dir().join(format!("mzz-crash-{}.log", std::process::id()));
    fs::write(&file, concat!(
        "2026-12-23T23:59:27Z INFO mzz_stream: stale\n",
        "2026-12-23T23:59:50Z INFO mzz_stream: before\n",
        "2026-12-24T00:00:02Z INFO other\n",
        "larp: unhandled exception 0xc0000005 at title+0x43b750\n",
        "larp: unhandled exception 0x80000003 at title+0x22106e0\n",
        "2026-12-24T00:00:06Z INFO mzz_stream: after\n"
    )).unwrap();
    let result = crash_context(&file).unwrap();
    fs::remove_file(file).unwrap();
    assert!(result["events_in_log_order"][0].as_str().unwrap().contains("0xc0000005"));
    assert_eq!(result["stream_intervals_last_30s"].as_array().unwrap().len(), 1);
    assert!(result["stream_intervals_last_30s"][0].as_str().unwrap().ends_with("before"));
}

fn record_termination(
    log: &Path,
    settings: &Settings,
    pid: u32,
    exit: &std::io::Result<std::process::ExitStatus>,
) -> std::io::Result<()> {
    let abnormal = exit.as_ref().is_ok_and(|status| !status.success());
    let termination = serde_json::json!({
        "context": if abnormal { crash_context(log) } else { None },
        "pid": pid,
        "renderer": settings.runtime_path,
        "sha256": settings.runtime_sha,
        "log": log,
        "exit_code": exit.as_ref().ok().and_then(|status| status.code()),
        "success": exit.as_ref().is_ok_and(|status| status.success()),
        "wait_error": exit.as_ref().err().map(ToString::to_string),
    });
    crate::atomic_write(&log.with_extension("exit.json"), &serde_json::to_vec_pretty(&termination)?)
        .map_err(std::io::Error::other)
}

#[cfg(windows)]
#[test]
fn abnormal_renderer_exit_preserves_qualification_evidence() {
    let root = std::env::temp_dir().join(format!("mzz-exit-evidence-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let log = root.join("renderer.log");
    let file = std::fs::File::create(&log).unwrap();
    let mut child = std::process::Command::new("cmd.exe")
        .args(["/d", "/c", "echo final-trace & exit /b 23"])
        .stdout(std::process::Stdio::from(file))
        .spawn().unwrap();
    let pid = child.id();
    let exit = child.wait();
    record_termination(&log, &Settings::default(), pid, &exit).unwrap();
    let receipt: serde_json::Value = serde_json::from_slice(
        &std::fs::read(log.with_extension("exit.json")).unwrap()).unwrap();
    assert_eq!(receipt["exit_code"], 23);
    assert_eq!(receipt["pid"], pid);
    assert_eq!(take_restart(&log), None);
    assert!(std::fs::read_to_string(&log).unwrap().contains("final-trace"));
    std::fs::remove_file(log.with_extension("exit.json")).unwrap();
    std::fs::remove_file(log).unwrap();
    std::fs::remove_dir(root).unwrap();
}

pub fn watch_game(mut child: Child, mut request: PathBuf, mut log: PathBuf, mut settings: Settings) {
    loop {
        let pid = child.id();
        let exit = child.wait();
        if let Err(error) = record_termination(&log, &settings, pid, &exit) {
            eprintln!("Mzz: could not preserve exit receipt: {error}");
        }
        crate::ultimate_runtime::finish(&crate::local_root(), pid);
        if exit.is_ok() && crate::moonshot::selected(&settings) {
            crate::flight_rc2::after_exit(&log);
        }
        let Ok(_guard) = TASK.lock() else { return };
        if LAST_GAME_PID
            .compare_exchange(pid, 0, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        if exit.is_ok() {
            match crate::sync_session_monitor(pid, &settings) {
                Ok(Some(monitor)) => settings.monitor = monitor,
                Ok(None) => {}
                Err(error) => eprintln!("Mzz: could not synchronize the runtime monitor: {error}"),
            }
        }
        *LAUNCH_ERROR.lock().unwrap() = failure_message(&exit, &data_root(&settings));
        let Some(mode) = take_restart(&request) else {
            return;
        };
        let result = match exit {
            Ok(status) if status.success() && preload_status().state != "running" => (|| {
                if mode == Restart::ArchiveCache {
                    if !darner::selected(&settings) {
                        return Err("Archivage demandé par un runtime incompatible.".into());
                    }
                    integration::verified(settings.clone())?;
                    rotate_runtime_cache(&settings)?;
                }
                let values = parse_f1(&settings);
                apply_f1(&mut settings, &values);
                let _ = save_settings_file(&settings);
                launch_game_inner(settings.clone(), mode == Restart::Preload)
            })(),
            other => Err(format!(
                "Relance refusée après l’arrêt du processus {pid} ({other:?})."
            )),
        };
        match result {
            Ok((result, next_child, next_request)) => {
                *LAST_RESTART.lock().unwrap() = format!("Redémarrage lancé · PID {}", result.pid);
                child = next_child;
                request = next_request;
                log = PathBuf::from(result.log);
            }
            Err(error) => {
                *LAST_RESTART.lock().unwrap() = error;
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn an_aborted_runtime_reports_the_allocation_failure_and_log() {
        use std::os::windows::process::ExitStatusExt;
        let root = std::env::temp_dir().join(format!("vi-mzz-exit-test-{}", std::process::id()));
        fs::create_dir_all(root.join("logs")).unwrap();
        let log = root.join("logs/runtime-test.log");
        fs::write(&log, "memory allocation of 51539607552 bytes failed\n").unwrap();
        let message = failure_message(&Ok(std::process::ExitStatus::from_raw(3)), &root).unwrap();
        assert!(message.contains("51539607552"));
        assert!(message.contains("runtime-test.log"));
        assert!(failure_message(&Ok(std::process::ExitStatus::from_raw(0)), &root).is_none());
        fs::remove_file(log).unwrap();
        fs::remove_dir(root.join("logs")).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn a_profile_name_does_not_select_preloading_or_another_save_tree() {
        let _guard = TEST_ROOT.lock().unwrap_or_else(|e| e.into_inner());
        let mut settings = Settings::default();
        let expected = save_data_dir(&settings);
        for name in ["stable", "preload", "stability", "C1-texture-catchup"] {
            settings.profile = name.into();
            assert_eq!(save_data_dir(&settings), expected);
            assert!(!play_args(&settings, Path::new("test.exe")).iter().any(|arg| arg == "--preload"));
            let menu = render_menu(&std::env::temp_dir().join("vi-mzz-unused-root"), &settings);
            assert_eq!(menu["VICTORY_TEXTURE_CATCHUP"], "0");
        }
    }

    #[test]
    fn clear_cache_archives_only_the_active_portable_cache() {
        let root = std::env::temp_dir().join(format!("vi-mzz-cache-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        assert!(rotate_portable_cache(&root).unwrap().is_none());
        let data = root.join("data");
        fs::create_dir(&data).unwrap();
        fs::write(data.join("save.stub"), b"preserved").unwrap();
        fs::write(root.join("cache/shader.stub"), b"cache").unwrap();
        let archive = rotate_portable_cache(&root).unwrap().unwrap();
        assert_eq!(fs::read(archive.join("shader.stub")).unwrap(), b"cache");
        assert_eq!(fs::read(data.join("save.stub")).unwrap(), b"preserved");
        assert!(rotate_portable_cache(&root).unwrap().is_none());
        fs::remove_file(archive.join("shader.stub")).unwrap();
        fs::remove_dir(archive).unwrap();
        fs::remove_file(data.join("save.stub")).unwrap();
        for dir in ["cache", "data", "backups"] {
            fs::remove_dir(root.join(dir)).unwrap();
        }
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn custom_profile_is_preserved_and_experimental_switches_are_off() {
        let mut settings = Settings::default();
        settings.profile = "Graphismes test".into();
        resolve_portable(&mut settings);
        assert_eq!(settings.profile, "Graphismes test");
        assert!(!valid_profile_name("../outside"));
        let mut menu = SWITCHES.into_iter().map(|key| (key.into(), "1".into())).collect();
        apply_stable_switches(&mut menu);
        assert!(SWITCHES.iter().all(|key| menu[*key] == "0"));
    }

    #[test]
    fn f1_off_values_survive_projection_to_legacy_controls() {
        let mut settings = Settings::default();
        apply_f1(&mut settings, &HashMap::from([
            ("VICTORY_AMBIENT".into(), "".into()),
            ("VICTORY_AMBIENT_AIR".into(), "".into()),
            ("VICTORY_JOIN_PARTS".into(), "".into()),
        ]));
        assert!(settings.ambient.is_empty());
        assert!(settings.ambient_air.is_empty());
        assert!(settings.join_parts.is_empty());
    }

    #[test]
    fn only_a_valid_restart_request_survives_a_child_exit_and_is_consumed_once() {
        let path = std::env::temp_dir().join(format!("vi-mzz-restart-test-{}.request", std::process::id()));
        #[cfg(windows)]
        let child = Command::new("cmd.exe")
            .args(["/d", "/c", "exit", "0"])
            .spawn();
        #[cfg(not(windows))]
        let child = Command::new("true").spawn();
        let mut child = child.unwrap();
        fs::write(&path, "preload").unwrap();
        assert!(child.wait().unwrap().success());
        assert_eq!(take_restart(&path), Some(Restart::Preload));
        assert_eq!(take_restart(&path), None);
        fs::write(&path, "unknown").unwrap();
        assert_eq!(take_restart(&path), None);
    }

    #[test]
    fn saved_graphics_profiles_omit_runtime_and_global_preferences() {
        let dir = std::env::temp_dir().join(format!("vi-mzz-pin-test-{}", std::process::id()));
        let profile = dir.join("stable.json");
        let settings = Settings {
            runtime_path: r"C:\other\victory.exe".into(),
            runtime_sha: "a".repeat(64),
            language: "en".into(),
            f1_profile: HashMap::from([
                ("VICTORY_SEND_BAR".into(), "balanced".into()),
                ("VICTORY_MENU_FG_TYPE".into(), "dlss".into()),
            ]),
            ..Settings::default()
        };
        write_graphics_profile(&profile, &settings).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&profile).unwrap()).unwrap();
        assert!(json.get("runtime_path").is_none());
        assert!(json.get("runtime_sha").is_none());
        assert!(json.get("language").is_none());
        assert!(json["f1_profile"].get("VICTORY_SEND_BAR").is_none());
        assert_eq!(json["f1_profile"]["VICTORY_MENU_FG_TYPE"], "dlss");
        fs::remove_file(profile).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn a_profile_does_not_change_the_runtime_memory_bar() {
        let root = std::env::temp_dir().join(format!("vi-mzz-menu-test-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("victory-settings.txt"),
            "VICTORY_SEND_BAR=balanced\nVICTORY_CARD_ALL=1\nVICTORY_PORT_CONSTANTS=1\n",
        )
        .unwrap();
        let mut reference = Settings::default();
        reference.f1_profile = HashMap::from([("VICTORY_SEND_BAR".to_string(), "0".to_string())]);
        let menu = render_menu(&root, &reference);
        assert_eq!(menu["VICTORY_SEND_BAR"], "balanced");
        assert_eq!(menu["VICTORY_CARD_ALL"], "1");
        assert_eq!(menu["VICTORY_PORT_CONSTANTS"], "1");
        let mut plain = Settings::default();
        plain.f1_profile.clear();
        let menu = render_menu(&root, &plain);
        assert_eq!(menu["VICTORY_SEND_BAR"], "balanced");
        assert_eq!(menu["VICTORY_CARD_ALL"], "1");
        assert!(SWITCHES.iter().all(|key| menu[*key] == "0"));
        fs::remove_file(root.join("victory-settings.txt")).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn library_preflight_skips_only_incomplete_inactive_runtimes() {
        let root = std::env::temp_dir().join(format!("vi-mzz-library-test-{}", std::process::id()));
        let cache = root.join("cache");
        let data = root.join("data");
        fs::create_dir_all(&cache).unwrap();
        fs::create_dir_all(data.join("7952987A/saves")).unwrap();
        assert!(!incomplete_library(true, "1.0", &cache, &data, &root).unwrap());
        fs::remove_dir_all(&cache).unwrap();
        assert!(incomplete_library(false, "0.9.1-lite1", &cache, &data, &root).unwrap());
        assert!(incomplete_library(true, "1.0", &cache, &data, &root).is_err());
        let outside = std::env::temp_dir();
        assert!(incomplete_library(false, "0.9.1-lite1", &outside, &data, &root).is_err());
        fs::remove_dir_all(&root).unwrap();
    }
}
