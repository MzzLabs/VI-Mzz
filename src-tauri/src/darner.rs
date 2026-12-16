use super::*;

// The front end still uses the shared profile fields and its existing F1 keys.
const F1_KEYS: &[&str] = &[
    "MENU_CONSOLE", "MENU_S_RES", "MENU_DLSS", "MENU_FRAMEGEN", "MENU_FPS",
    "MENU_RES", "MENU_FG_TYPE", "DLSS_PRESET", "FULLSCREEN", "RELAY", "CARD_STEPS",
    "THIN", "TEXTURE_NO_WAIT", "JOIN_PARTS", "SUBMIT_FRAMES", "AMBIENT",
    "AMBIENT_SPECULAR", "AMBIENT_AIR", "WATER_LIGHT",
];

pub fn selected(settings: &Settings) -> bool {
    if let Some(family) = crate::runtime_manager::configured_family(Path::new(&settings.runtime_path)) {
        return family == "darner";
    }
    Path::new(&settings.runtime_path)
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("VI Mzz Engine.exe") || name.eq_ignore_ascii_case("darner.exe"))
}

/// The runtime's home. An installed launcher must use the same
/// `%LOCALAPPDATA%\darner` home as a direct shortcut: `DARNER_HOME` is only
/// set for the launcher's own child processes, never for Explorer. A portable
/// or test root keeps its own `darner` folder.
pub fn home(root: &Path) -> PathBuf {
    // The same known folder `app_paths` uses: the environment can be missing
    // or redirected in a service or a test harness, while the data root is
    // still the installed one.
    let local = crate::paths::local_app_data()
        .map(|path| path.into_os_string())
        .or_else(|| std::env::var_os("LOCALAPPDATA"));
    home_from(root, std::env::var_os("DARNER_HOME"), local)
}

fn home_from(
    root: &Path,
    override_home: Option<std::ffi::OsString>,
    local_appdata: Option<std::ffi::OsString>,
) -> PathBuf {
    if let Some(home) = override_home.filter(|value| !value.is_empty()) {
        return PathBuf::from(home);
    }
    if let Some(local) = local_appdata.filter(|value| !value.is_empty()) {
        let local = PathBuf::from(local);
        if is_installed_root(root, &local) {
            return local.join("darner");
        }
    }
    root.join("darner")
}

/// `app_paths().data_root` for the usual installed layout. Comparing the
/// spelling, not canonicalizing, keeps this usable before the folder exists.
fn is_installed_root(root: &Path, local: &Path) -> bool {
    [
        local.join("MzzLabs").join("VI Mzz Launcher"),
        local.join("MzzLabs").join("Mzz"),
        local.join("VI Mzz Launcher"),
        local.join("Mzz"),
    ]
    .iter()
    .any(|candidate| root.to_string_lossy().eq_ignore_ascii_case(&candidate.to_string_lossy()))
}

pub fn menu_path(root: &Path) -> PathBuf {
    home(root).join("darner-settings.txt")
}

/// The Mzz 6 settings are native `DARNER_*` keys. Older launchers also left
/// `VICTORY_*` copies in the same file; those are stale mirrors and must never
/// win over a native key (for example frame generation 3 over an explicit 0).
/// Non-settings keys are kept for diagnostics and callers that need them.
pub fn import(native: HashMap<String, String>) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = native
        .iter()
        .filter(|(key, _)| !key.starts_with("VICTORY_"))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    for key in F1_KEYS {
        if let Some(value) = native.get(&format!("DARNER_{key}")) {
            out.insert(format!("VICTORY_{key}"), value.clone());
        }
    }
    if let Some(rt) = native.get("DARNER_MENU_RT") {
        out.insert("VICTORY_BVH_BUILDER".into(), if rt == "off" { "0" } else { "1" }.into());
    }
    out
}

pub fn menu_text(menu: &HashMap<String, String>) -> String {
    let mut native: HashMap<_, _> = menu.iter().filter(|(key, _)| key.starts_with("DARNER_"))
        .map(|(key, value)| (key.clone(), value.clone())).collect();
    for key in F1_KEYS {
        if let Some(value) = menu.get(&format!("VICTORY_{key}")) {
            native.insert(format!("DARNER_{key}"), value.clone());
        }
    }
    if let Some(rt) = menu.get("VICTORY_BVH_BUILDER") {
        let current = native.get("DARNER_MENU_RT").map(String::as_str);
        let selected = match (rt.as_str(), current) {
            ("1", Some("hardware")) => "hardware",
            ("1", _) => "software",
            _ => "off",
        };
        native.insert("DARNER_MENU_RT".into(), selected.into());
    }
    integration::menu_text(&native)
}

pub fn supports_f1_key(key: &str) -> bool {
    key == "VICTORY_BVH_BUILDER" || key.strip_prefix("VICTORY_").is_some_and(|key| F1_KEYS.contains(&key))
}

pub fn initialize(settings: &mut Settings) {
    settings.console = "series-s".into();
    settings.s_res = "720".into();
    settings.dlss = "off".into();
    settings.framegen = "0".into();
    settings.ray_tracing = "0".into();
    settings.texture_no_wait = "0".into();
}

pub fn render(root: &Path, settings: &Settings) -> HashMap<String, String> {
    let mut menu = import(parse_menu_file(&menu_path(root)));
    // Values the launcher imported from F1 and keeps in the profile: apply
    // them over the file, except paths and launcher-owned technical keys.
    for (key, value) in &settings.f1_profile {
        if key.starts_with("DARNER_")
            && !matches!(key.as_str(),
                "DARNER_HOME" | "DARNER_CONFIG" | "DARNER_CACHE_DIR" | "DARNER_DATA_DIR"
                | "DARNER_MENU_FILE" | "DARNER_MZZ_RESTART_FILE" | "DARNER_LOG")
            && !value.contains(['\r', '\n'])
        {
            menu.insert(key.clone(), value.clone());
        }
    }
    if menu.is_empty() {
        menu.extend([
            ("DARNER_MENU_SETTINGS_VERSION", "2"),
            ("DARNER_POOL_SMALL", "auto"),
            ("DARNER_SPARE_BLOCKS", "8"),
            ("DARNER_COMMIT_FLOOR_MB", "4096"),
            ("DARNER_CARD_CPU_FILE", "1"),
            ("DARNER_SCRATCH_CARD", "0"),
            ("DARNER_FIRST_START_PRELOAD", "0"),
            ("DARNER_PRELOAD_EARLY_FIRST", "1"),
            ("DARNER_PRELOAD_JOBS", "2"),
            ("DARNER_PRELOAD_RESUME", "1"),
            ("DARNER_WARM_SHARED", "1"),
            ("DARNER_WARM_LIBRARY_THREADS", "2"),
            ("DARNER_MFG_UNLOCKER", ""),
        ].map(|(key, value)| (key.into(), value.into())));
    }
    let size = match settings.dlss.as_str() {
        "balanced" => "626",
        "performance" => "540",
        "ultraperformance" => "360",
        _ => "720",
    };
    let series_s_size = if settings.dlss == "off" { "720" } else { size };
    let graphics = [
        ("VICTORY_MENU_CONSOLE", settings.console.as_str()),
        ("VICTORY_MENU_S_RES", series_s_size),
        ("VICTORY_MENU_DLSS", settings.dlss.as_str()),
        ("VICTORY_MENU_FRAMEGEN", settings.framegen.as_str()),
        ("VICTORY_MENU_FPS", settings.fps_cap.as_str()),
    ];
    if graphics.iter().any(|(key, value)| menu.get(*key).is_some_and(|old| old != value)) {
        menu.remove("DARNER_MENU_PRESET");
        menu.remove("DARNER_MENU_ULTRA");
    }
    let bindings = root.join("bindings.ini");
    if bindings.is_file() && official(settings).is_none() {
        menu.insert("DARNER_MNK_BINDINGS".into(), bindings.display().to_string());
    }
    for (key, value) in graphics.into_iter().chain([
        ("VICTORY_BVH_BUILDER", settings.ray_tracing.as_str()),
        ("VICTORY_DLSS_PRESET", settings.dlss_model.as_str()),
        ("VICTORY_FULLSCREEN", settings.fullscreen.as_str()),
        ("VICTORY_RELAY", settings.relay.as_str()),
        ("VICTORY_CARD_STEPS", settings.card_steps.as_str()),
        ("VICTORY_THIN", settings.thin.as_str()),
        ("VICTORY_TEXTURE_NO_WAIT", settings.texture_no_wait.as_str()),
        ("VICTORY_JOIN_PARTS", settings.join_parts.as_str()),
        ("VICTORY_SUBMIT_FRAMES", settings.submit_frames.as_str()),
        ("VICTORY_AMBIENT", if settings.ambient == "0" { "" } else { &settings.ambient }),
        ("VICTORY_AMBIENT_SPECULAR", if settings.ambient_specular == "1" { "1" } else { "" }),
        ("VICTORY_AMBIENT_AIR", if settings.ambient_air == "0" { "" } else { &settings.ambient_air }),
        ("VICTORY_WATER_LIGHT", if settings.water_light == "0" { "" } else { &settings.water_light }),
    ]) {
        menu.insert(key.into(), value.into());
    }
    menu
}

pub fn env(settings: &Settings, root: &Path) -> Vec<(String, String)> {
    let package = crate::runtime_manager::managed_manifest(&crate::app_paths(), Path::new(&settings.runtime_path));
    let runtime_home = if package.is_some() { root.join("darner") } else { home(root) };
    let mut env = vec![
        ("DARNER_MZZ_MANAGED", "1".into()),
        ("DARNER_HOME", runtime_home.display().to_string()),
        ("DARNER_CACHE_DIR", cache_root(settings).join("cache").display().to_string()),
        ("DARNER_GAME_DIR", settings.game_dir.clone()),
        ("DARNER_DATA_DIR", save_data_dir(settings).display().to_string()),
        ("DARNER_UPDATE_CHECK", "0".into()),
        ("DARNER_KEEP_OLD_SHADERS", "1".into()),
        ("DARNER_PIPELINE_BOOK", "1".into()),
    ];
    if official(settings).is_none() {
        // Five workers is the measured Mzz 6 full-preparation default on this
        // machine class; the fast --used path is negligible. The runtime's own
        // env contract remains the authority for a caller that overrides it.
        env.extend([("DARNER_WARM_SHARED", "1".into()), ("DARNER_WARM_LIBRARY_THREADS", "5".into())]);
    }
    // AMD FidelityFX frame generation: the launcher-owned folder, once its
    // signed loader is installed. The runtime otherwise looks in
    // `<DARNER_HOME>md-fidelityfx`, which is this same folder.
    let fsr = if let Some((_, package_root)) = package {
        let bin = Path::new(&settings.runtime_path).parent().unwrap_or(&package_root);
        let beside_renderer = bin.join("amd-fidelityfx");
        if beside_renderer.join("amd_fidelityfx_loader_dx12.dll").is_file() { beside_renderer }
        else { package_root.join("amd-fidelityfx") }
    } else {
        let installed = Path::new(&settings.game_dir).join("VI Mzz Engine.deps/amd-fidelityfx");
        if installed.join("amd_fidelityfx_loader_dx12.dll").is_file() { installed }
        else { runtime_home.join("amd-fidelityfx") }
    };
    if fsr.join("amd_fidelityfx_loader_dx12.dll").is_file() {
        env.push(("DARNER_FIDELITYFX_DIR", fsr.display().to_string()));
    }
    env.into_iter().map(|(key, value)| (key.into(), value)).collect()
}

pub fn isolate_env(cmd: &mut Command, settings: &Settings) {
    if selected(settings) {
        for (key, _) in std::env::vars_os() {
            if key.to_string_lossy().to_ascii_uppercase().starts_with("DARNER_") {
                cmd.env_remove(key);
            }
        }
    }
}

#[derive(Serialize)]
pub struct MenuRow {
    pub key: String,
    pub label: String,
    pub page: String,
    pub live: bool,
    pub editable: bool,
    pub help: String,
    pub values: Vec<(String, String)>,
}

fn menu_command(settings: &Settings, action: &str, input: Option<&str>) -> Result<String, String> {
    use std::io::Write;
    let mut command = crate::background_command(&settings.runtime_path);
    isolate_env(&mut command, settings);
    command.args(["mzz-menu", action]).envs(launch_env(settings, &data_root(settings)))
        .stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .spawn().map_err(|error| error.to_string())?;
    if let Some(input) = input {
        child.stdin.take().ok_or("Entrée du runtime indisponible.")?
            .write_all(input.as_bytes()).map_err(|error| error.to_string())?;
    }
    let result = child.wait_with_output().map_err(|error| error.to_string())?;
    if !result.status.success() {
        return Err(String::from_utf8_lossy(&result.stderr).trim().to_owned());
    }
    String::from_utf8(result.stdout).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn darner_menu_schema() -> Result<Option<Vec<MenuRow>>, String> {
    let settings = load_settings();
    if !selected(&settings) || official(&settings).is_none() {
        return Ok(None);
    }
    Ok(Some(menu_rows(&integration::verified(settings)?)?))
}

pub fn menu_rows(settings: &Settings) -> Result<Vec<MenuRow>, String> {
    let text = menu_command(settings, "schema", None)?;
    let mut rows: Vec<MenuRow> = Vec::new();
    for line in text.lines() {
        match line.split('\t').collect::<Vec<_>>().as_slice() {
            ["ROW", page, key, live, editable, label, help] => rows.push(MenuRow {
                key: (*key).into(), label: (*label).into(), page: (*page).into(),
                live: *live == "true", editable: *editable == "true", help: (*help).into(), values: Vec::new(),
            }),
            ["VALUE", key, value, label] => {
                let row = rows.last_mut().filter(|row| row.key == *key).ok_or("Ordre invalide du registre Darner.")?;
                row.values.push(((*value).into(), (*label).into()));
            }
            _ => return Err("Registre Darner invalide.".into()),
        }
    }
    if rows.is_empty() { return Err("Registre Darner vide.".into()); }
    Ok(rows)
}

pub fn set_menu(settings: &Settings, edits: &str) -> Result<(), String> {
    menu_command(settings, "set", Some(edits)).map(|_| ())
}

pub fn official(settings: &Settings) -> Option<PreparedRuntime> {
    if crate::runtime_manager::configured_family(Path::new(&settings.runtime_path)).is_some() {
        return None;
    }
    let root = portable_root()?;
    let path = root.join("darner-official.json");
    let sha: String = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    if sha.len() != 64 || !sha.bytes().all(|byte| byte.is_ascii_hexdigit()) { return None; }
    read_prepared_runtime(&prepared_receipt(&root, &sha))
        .filter(|runtime| runtime.path.file_name().and_then(|name| name.to_str()).is_some_and(|name| {
            name.eq_ignore_ascii_case("VI Mzz Engine.exe") || name.eq_ignore_ascii_case("darner.exe")
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_and_portable_homes_stay_separate() {
        let local = Path::new(r"C:\Users\test\AppData\Local");
        let installed = local.join("MzzLabs").join("VI Mzz Launcher");
        assert_eq!(home_from(&installed, None, Some(local.as_os_str().to_owned())), local.join("darner"));
        let portable = Path::new(r"D:\VI Mzz");
        assert_eq!(home_from(portable, None, Some(local.as_os_str().to_owned())), portable.join("darner"));
        assert_eq!(home_from(&installed, Some(r"D:\custom".into()), Some(local.as_os_str().to_owned())), Path::new(r"D:\custom"));
    }

    #[test]
    fn darner_stable_uses_native_taa_and_does_not_inherit_victory_switches() {
        let mut settings = Settings { runtime_path: "darner.exe".into(), ..Settings::default() };
        initialize(&mut settings);
        let root = std::env::temp_dir().join(format!("mzz-darner-menu-{}", std::process::id()));
        let text = menu_text(&render(&root, &settings));
        for line in [
            "DARNER_MENU_CONSOLE=series-s", "DARNER_MENU_S_RES=720", "DARNER_MENU_DLSS=off",
            "DARNER_MENU_FRAMEGEN=0", "DARNER_MENU_RT=off", "DARNER_TEXTURE_NO_WAIT=0",
            "DARNER_PRELOAD_EARLY_FIRST=1",
        ] {
            assert!(text.lines().any(|entry| entry == line), "{line}");
        }
        assert!(!text.contains("VICTORY_"));
    }
}


#[cfg(test)]
mod native_import_tests {
    use super::*;

    #[test]
    fn native_darner_keys_win_over_legacy_victory() {
        let mut menu = HashMap::new();
        menu.insert("VICTORY_MENU_FRAMEGEN".to_string(), "3".to_string());
        menu.insert("DARNER_MENU_FRAMEGEN".to_string(), "0".to_string());
        menu.insert("VICTORY_MENU_DLSS".to_string(), "balanced".to_string());
        menu.insert("DARNER_MENU_DLSS".to_string(), "quality".to_string());
        let imported = import(menu);
        assert_eq!(imported.get("VICTORY_MENU_FRAMEGEN").map(String::as_str), Some("0"));
        assert_eq!(imported.get("VICTORY_MENU_DLSS").map(String::as_str), Some("quality"));
    }

    #[test]
    fn absent_native_key_does_not_reuse_a_legacy_victory_value() {
        let mut menu = HashMap::new();
        menu.insert("VICTORY_MENU_FRAMEGEN".to_string(), "3".to_string());
        let imported = import(menu);
        assert!(!imported.contains_key("VICTORY_MENU_FRAMEGEN"));
    }
}
