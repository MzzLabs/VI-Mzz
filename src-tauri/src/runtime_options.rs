use super::*;
use std::collections::BTreeMap;

const AB: &str = "72bcba914b0ca0856158146c11d280441298ccbe336ef388d57b2a6098619cf1";
const MEMORY: &str = "4b18447b5ca9f867c94d2e136d146d581b42b64a7072201eee2d25591f7dbe35";
const MANIFEST: &str = "victory.capabilities.json";
const TOGGLE: &[&str] = &["0", "1"];
const HOTKEYS: &[&str] = &["F1", "F3", "F5", "F6", "F11"];

type Capability = (&'static str, &'static [&'static str], &'static str);
const DISPLAY: &[Capability] = &[
    ("VICTORY_FPS_LINE", TOGGLE, "1"),
    ("VICTORY_PANEL", TOGGLE, "0"),
];
const MEMORY_OPTIONS: &[Capability] = &[
    ("VICTORY_SEND_BAR", &["0", "balanced", "1"], "0"),
    ("VICTORY_WC_BAR", &["0", "1", "2"], "0"),
    ("VICTORY_WINDOWS_BAR_MB", &[], ""),
    ("VICTORY_MEMORY_REPORT", &["", "0", "1"], ""),
];
/// Switches that change memory, fidelity or CPU cost and that this build
/// actually reads. `VICTORY_MAP_THREADS` and `VICTORY_COPY_BATCH` are not
/// listed: no code reads them.
const TUNING: &[Capability] = &[
    ("VICTORY_POOL_SMALL", TOGGLE, "0"),
    ("VICTORY_TEXTURE_NO_WAIT", TOGGLE, "1"),
    ("VICTORY_CARD_ALL", TOGGLE, "1"),
    ("VICTORY_TEXTURE_SOFT_MB", &[], "3000"),
];
const DARNER_TUNING: &[Capability] = &[
    ("DARNER_POOL_SMALL", &["auto", "0", "1"], "auto"),
    ("DARNER_SPARE_BLOCKS", &[], "8"),
    ("DARNER_SCRATCH_CARD", &["0", "1", "force"], "0"),
    ("DARNER_TILE_HEAP_MB", &[], ""),
    ("DARNER_COMMIT_FLOOR_MB", &[], "4096"),
    ("DARNER_CARD_CPU_FILE", TOGGLE, "1"),
];
const MANIFEST_ONLY: &[Capability] = &[
    ("VICTORY_MZZ_MENU_ENABLED", TOGGLE, "1"),
    ("VICTORY_MZZ_STATS_ENABLED", TOGGLE, "1"),
    ("VICTORY_MZZ_MENU_KEY", HOTKEYS, "F1"),
    ("VICTORY_MZZ_STATS_KEY", HOTKEYS, "F3"),
    ("VICTORY_SEND_BAR_TRACE", TOGGLE, "0"),
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CapabilitiesManifest {
    schema_version: u32,
    sha256: String,
    options: Vec<String>,
}

#[derive(Serialize)]
pub struct RuntimeOption {
    key: &'static str,
    choices: &'static [&'static str],
    value: String,
}

fn known_options() -> impl Iterator<Item = Capability> {
    DISPLAY.iter().chain(MEMORY_OPTIONS).chain(TUNING).chain(MANIFEST_ONLY).copied()
}

fn manifest_options(settings: &Settings) -> Option<Vec<Capability>> {
    let path = Path::new(&settings.runtime_path).with_file_name(MANIFEST);
    let manifest: CapabilitiesManifest = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    if manifest.schema_version != 1 || manifest.sha256.len() != 64
        || !manifest.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return None;
    }
    let mut options = Vec::new();
    for key in manifest.options {
        let option = known_options().find(|(name, _, _)| *name == key)?;
        if options.contains(&option) {
            return None;
        }
        options.push(option);
    }

    let runtime = detect_runtime(&settings.runtime_path);
    integration::check_runtime_pin(&runtime, &settings.runtime_sha, portable_root().as_deref()).ok()?;
    runtime.sha256.eq_ignore_ascii_case(&manifest.sha256).then_some(options)
}

fn capabilities(settings: &Settings) -> Vec<Capability> {
    if darner::selected(settings) {
        return DARNER_TUNING.to_vec();
    }
    manifest_options(settings).unwrap_or_else(|| {
        if settings.runtime_sha.eq_ignore_ascii_case(MEMORY) {
            DISPLAY.iter().chain(MEMORY_OPTIONS).copied().collect()
        } else if settings.runtime_sha.eq_ignore_ascii_case(AB) {
            DISPLAY.to_vec()
        } else {
            Vec::new()
        }
    })
}

fn valid_value(key: &str, choices: &[&str], value: &str) -> bool {
    if choices.is_empty() {
        let range = match key {
            "DARNER_SPARE_BLOCKS" => 2..=64,
            "DARNER_TILE_HEAP_MB" => 1024..=6236,
            _ => 0..=65536,
        };
        (value.is_empty() && !matches!(key, "DARNER_SPARE_BLOCKS" | "DARNER_COMMIT_FLOOR_MB"))
            || value.parse::<u32>().is_ok_and(|amount| range.contains(&amount))
    } else {
        choices.contains(&value)
    }
}

fn values(side: &HashMap<String, String>, supported: &[Capability]) -> BTreeMap<String, String> {
    supported.iter().map(|&(key, choices, default)| {
        let value = side.get(key)
            .filter(|value| valid_value(key, choices, value))
            .cloned()
            .unwrap_or_else(|| default.into());
        (key.into(), value)
    }).collect()
}

fn spec_path(settings: &Settings) -> PathBuf {
    data_root(settings).join("runtime-options").join(format!("{}.json", settings.runtime_sha.to_ascii_lowercase()))
}

fn store(settings: &Settings, menu: &HashMap<String, String>, supported: &[Capability]) -> Result<(), String> {
    if !supported.is_empty() {
        let bytes = serde_json::to_vec_pretty(&values(menu, supported)).map_err(|e| e.to_string())?;
        atomic_write(&spec_path(settings), &bytes)?;
    }
    Ok(())
}

pub fn change_runtime(old: &Settings, next: &Settings, menu: &mut HashMap<String, String>) -> Result<(), String> {
    if old.runtime_path == next.runtime_path && old.runtime_sha.eq_ignore_ascii_case(&next.runtime_sha)
        && data_root(old) == data_root(next)
    {
        return Ok(());
    }
    store(old, &parse_f1(old), &capabilities(old))?;
    if darner::selected(next) {
        return Ok(());
    }
    let supported = capabilities(next);
    let saved = if supported.is_empty() {
        HashMap::new()
    } else {
        match fs::read(spec_path(next)) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string())?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if data_root(old) == data_root(next) { HashMap::new() } else { parse_f1(next) }
            }
            Err(error) => return Err(error.to_string()),
        }
    };
    menu.retain(|key, _| !is_technical(key));
    menu.extend(values(&saved, &supported).into_iter().filter(|(_, value)| !value.is_empty()));
    Ok(())
}

pub fn is_technical(key: &str) -> bool {
    known_options().any(|(name, _, _)| name == key)
}

pub fn retain_manifest_options(settings: &Settings, menu: &mut HashMap<String, String>) {
    if MANIFEST_ONLY.iter().any(|(key, _, _)| menu.contains_key(*key)) {
        let supported = manifest_options(settings).unwrap_or_default();
        for option @ (key, _, _) in MANIFEST_ONLY {
            if !supported.contains(option) {
                menu.remove(*key);
            }
        }
    }
}

fn options(settings: &Settings, supported: &[Capability]) -> Vec<RuntimeOption> {
    let menu = parse_f1(settings);
    let mut current = values(&menu, supported);
    supported.iter().map(|&(key, choices, _)| RuntimeOption {
        key, choices, value: current.remove(key).expect("value for every runtime option"),
    }).collect()
}

#[tauri::command]
pub fn runtime_options() -> Result<Vec<RuntimeOption>, String> {
    let settings = integration::verified(load_settings())?;
    Ok(options(&settings, &capabilities(&settings)))
}

#[tauri::command]
pub fn set_runtime_options(sha: String, changes: HashMap<String, String>) -> Result<Vec<RuntimeOption>, String> {
    let _guard = integration::TASK.lock().map_err(|e| e.to_string())?;
    if any_game_running() || preload_status().state == "running" {
        return Err("Attendez la fin du jeu ou du préchargement.".into());
    }
    let settings = integration::verified(load_settings())?;
    if !sha.eq_ignore_ascii_case(&settings.runtime_sha) {
        return Err("Le runtime sélectionné a changé.".into());
    }
    let supported = capabilities(&settings);
    for (key, value) in &changes {
        let (_, choices, _) = supported.iter().find(|(name, _, _)| *name == key)
            .ok_or("Option non prise en charge par ce runtime.")?;
        if !valid_value(key, choices, value) {
            return Err(format!("Valeur non prise en charge : {key}."));
        }
    }
    let mut menu = if f1_path(&settings).is_file() { parse_f1(&settings) } else { render_menu(&data_root(&settings), &settings) };
    let mut snapshot = load_f1_snapshot(&settings).values;
    for (key, value) in changes {
        if value.is_empty() {
            menu.remove(&key);
            snapshot.remove(&key);
        } else {
            menu.insert(key.clone(), value.clone());
            snapshot.insert(key, value);
        }
    }
    store(&settings, &menu, &supported)?;
    write_f1(&settings, &menu)?;
    save_f1_snapshot(&settings, &snapshot);
    Ok(options(&settings, &supported))
}

#[cfg(test)]
mod tuning_tests {
    use super::*;

    /// Every exposed switch is one the runtime reads, and its default passes
    /// the same validation as a value typed in the dialog.
    #[test]
    fn tuning_switches_are_known_and_their_defaults_valid() {
        for &(key, choices, default) in TUNING {
            assert!(known_options().any(|(name, _, _)| name == key), "{key} is not known");
            assert!(valid_value(key, choices, default), "{key}: default {default} is refused");
        }
        for &(key, choices, default) in DARNER_TUNING {
            assert!(valid_value(key, choices, default), "{key}: default {default} is refused");
        }
        for dead in ["VICTORY_MAP_THREADS", "VICTORY_COPY_BATCH"] {
            assert!(!known_options().any(|(name, _, _)| name == dead), "{dead} has no reader");
        }
    }
}
