#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager};

const SCHEMA_VERSION: u32 = 4;
/// The package version, the one cargo and the installer write.
const PUBLIC_VERSION: &str = env!("CARGO_PKG_VERSION");
const GENERATION: u32 = 1;
const CANDIDATE_VERSION: &str = concat!("VI Mzz Launcher ", env!("CARGO_PKG_VERSION"));
mod integration;
mod darner;
mod paths;
mod launcher_state;
mod logging;
mod archive;
mod game_check;
mod download;
mod update_manager;
mod migration;
mod cache_adopt;
mod cache_library;
mod data_library;
mod community;
mod runtime_manager;
mod profiles;
mod monitors;
mod nvidia_profile;
mod shortcuts;
mod runtime_options;
#[cfg(windows)]
mod game_job;
mod larp;
mod mods_manager;
mod save_reader;
mod save_progress;
mod trophies;
mod mzz_trophies;
mod moonshot;
mod continued;
mod flight_rc2;
mod progress;
mod ultimate;
mod ultimate_runtime;
mod preflight;

static QUITTING: AtomicBool = AtomicBool::new(false);
static SILENT_BOOT: AtomicBool = AtomicBool::new(false);
static PENDING_LAUNCH: AtomicBool = AtomicBool::new(false);
static PENDING_BACKGROUND: AtomicBool = AtomicBool::new(false);
static PENDING_PAGE: Mutex<Option<String>> = Mutex::new(None);
static PENDING_QUIT: AtomicBool = AtomicBool::new(false);
static SPLASH_STEP: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// The game this launcher started. The launcher manages only this process,
/// never a `victory.exe` started by another launcher.
static LAST_GAME_PID: AtomicU32 = AtomicU32::new(0);
static MONITOR_SESSION: Mutex<Option<MonitorSession>> = Mutex::new(None);
#[cfg(windows)]
static NATIVE_GAME_STOP: Mutex<Option<(u32, PathBuf)>> = Mutex::new(None);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    schema_version: u32,
    game_dir: String,
    runtime_path: String,
    runtime_sha: String,
    /// Runtimes kept on disk but parked: they stay listed, cannot be selected
    /// and cannot be launched until they are enabled again.
    #[serde(default)]
    disabled_runtimes: Vec<String>,
    registered_renderers: BTreeMap<String, String>,
    data_mode: String,
    profile: String,
    onboarding_done: bool,
    save_profile_id: String,
    shortcut_path: String,
    console: String,
    dlss: String,
    s_res: String,
    dlss_model: String,
    framegen: String,
    ray_tracing: String,
    fps_cap: String,
    fullscreen: String,
    relay: String,
    card_steps: String,
    thin: String,
    texture_no_wait: String,
    join_parts: String,
    submit_frames: String,
    ambient: String,
    ambient_specular: String,
    ambient_air: String,
    water_light: String,
    /// `VICTORY_HELD_LEVELS`: "0" keeps whole textures (reference), "1" keeps
    /// only the levels the title's views show, "" leaves the runtime default.
    held_levels: String,
    /// Display the game window is moved to at launch (`\\.\DISPLAY1`), empty:
    /// the primary display.
    monitor: String,
    monitor_device: String,
    vice: moonshot::Options,
    /// Interface language, "fr" or "en". Never sent to the game.
    language: String,
    /// Future background slideshow: "0" off, "1" on. One image today.
    bg_animation: String,
    /// Seconds each background stays, when the slideshow is on.
    bg_interval: String,
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    f1_profile: HashMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            game_dir: String::new(),
            runtime_path: String::new(),
            runtime_sha: String::new(),
            disabled_runtimes: Vec::new(),
            registered_renderers: BTreeMap::new(),
            data_mode: "standard".into(),
            profile: "stable".into(),
            onboarding_done: false,
            save_profile_id: String::new(),
            shortcut_path: String::new(),
            console: "series-s".into(),
            dlss: "quality".into(),
            s_res: "720".into(),
            dlss_model: String::new(),
            framegen: "0".into(),
            ray_tracing: "0".into(),
            fps_cap: "1000".into(),
            fullscreen: "1".into(),
            relay: "2".into(),
            card_steps: "2".into(),
            thin: "1".into(),
            texture_no_wait: "1".into(),
            join_parts: "8".into(),
            submit_frames: "1".into(),
            ambient: "0.8".into(),
            ambient_specular: "1".into(),
            ambient_air: "1.5".into(),
            water_light: "0".into(),
            // The reference profile keeps whole textures, as the AB runtime does.
            held_levels: "0".into(),
            monitor: String::new(),
            monitor_device: String::new(),
            vice: moonshot::Options::default(),
            language: "fr".into(),
            bg_animation: "0".into(),
            bg_interval: "30".into(),
            f1_profile: HashMap::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
struct Detection {
    valid: bool,
    path: String,
    exe: String,
    size: u64,
    sha256: String,
    message: String,
}

#[derive(Clone, Debug, Serialize)]
struct PathStatus {
    path: String,
    exists: bool,
    files: u64,
    bytes: u64,
    modified: u64,
    backups: u64,
    #[serde(default)]
    book_merged: bool,
}

#[derive(Clone, Debug, Serialize)]
struct AppState {
    /// Technical package version used by the updater (semver).
    version: String,
    /// Public generation shown in the interface. The two are deliberately
    /// separate: the 1.0.0 public reset must still be newer than 1.0.4 for
    /// the installed updater.
    public_version: String,
    generation: u32,
    settings_conflicts: Vec<&'static str>,
    settings: Settings,
    game: Detection,
    runtime: Detection,
    data_root: String,
    config_path: String,
    profiles: Vec<String>,
    portable_install: bool,
    launcher: launcher_state::HomeState,
    /// Section asked on the command line (`--page=trophies`), consumed once
    /// by the first `load_state` the interface makes.
    pending_page: Option<String>,
    runtime_rt: Option<bool>,
    native_monitor_sync: bool,
}

#[derive(Clone, Debug, Serialize)]
struct LaunchResult {
    pid: u32,
    log: String,
    command: String,
    migrated_save: bool,
    f1_imported: Vec<String>,
    f1_conflicts: Vec<String>,
    runtime_changed: bool,
}

#[derive(Clone, Debug, Serialize)]
struct LaunchPreview {
    command: String,
    args: Vec<String>,
    env: Vec<(String, String)>,
    cwd: String,
    menu_file: String,
    vice_preview: Option<serde_json::Value>,
    f1_imported: Vec<String>,
    f1_conflicts: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PreloadStatus {
    id: u64,
    pid: u32,
    log: String,
    mode: String,
    state: String,
    phase: String,
    current: u64,
    total: u64,
    percent: Option<f64>,
    /// Operation progress is separate from coverage: a completed `--used`
    /// pass can be 100 % of four selected pipelines while covering only 4 of
    /// 60 671 known recipes. This field names the scope of the selection.
    #[serde(default)]
    scope: String,
    message: String,
    tail: Vec<String>,
    exit_code: Option<i32>,
    started_unix: u64,
    elapsed_s: u64,
    child_pids: Vec<u32>,
    runtime_sha: String,
    /// Identity of the cache the preparation ran against (`cache_sha`). Written
    /// by the launcher so a receipt proves what it belongs to; older receipts
    /// deserialize to an empty string.
    #[serde(default)]
    cache_sha: String,
    /// Translator identity the preparation used (`<sha> <version>`), so a
    /// receipt can be refused when the engine's translator changed.
    #[serde(default)]
    translator: String,
    /// Runtime installed when the preparation ran. Historical: it is not the
    /// cache identity and must never be compared to the executable's bytes.
    #[serde(default)]
    installed_runtime_sha: String,
    #[serde(flatten)]
    evidence: PreparationEvidence,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct PreparationEvidence {
    shaders_known: Option<u64>,
    shaders_translated: Option<u64>,
    shaders_refused: Option<u64>,
    pipelines_known: Option<u64>,
    /// Recipe coverage of the pass (`made / known`), separate from operation
    /// progress and library coverage. Older receipts have no such field.
    #[serde(default)]
    coverage_percent: Option<f64>,
    /// Original recipes considered by the warm pass, before host deduplication.
    #[serde(default)]
    recipes_to_warm: Option<u64>,
    /// Driver jobs selected by this pass (`X to make`).
    #[serde(default)]
    pipelines_selected: Option<u64>,
    #[serde(default)]
    pipeline_aliases: Option<u64>,
    #[serde(default)]
    pipelines_reused: Option<u64>,
    #[serde(default)]
    recipes_without_host: Option<u64>,
    library_total: Option<u64>,
    library_ready: Option<u64>,
    eta_s: Option<u64>,
    pipeline_refused: Option<u64>,
    #[serde(default)]
    shader_files_skipped: u64,
    #[serde(default)]
    driver_attempted: Option<u64>,
    #[serde(default)]
    driver_refused: Option<u64>,
    errors: u64,
    cache_present: bool,
    cache_compatible: bool,
    verified: bool,
    /// The library or the recipe book grew after the preparation. The cache is
    /// still the same one; saying so is a fact, not a failure.
    #[serde(default)]
    enriched: bool,
    /// A host pipeline library exists for this cache. Its presence, not a
    /// receipt counter, is what makes the game launchable without a cold
    /// pipeline-compilation storm.
    #[serde(default)]
    library_present: bool,
    #[serde(default)]
    library_bytes: u64,
}

#[derive(Serialize, Deserialize)]
struct PreparationReceipt {
    status: PreloadStatus,
    artifacts: Vec<(PathBuf, u64, u64)>,
    /// Sampled digest of each artifact ([`fingerprint`]): catches a rewrite that
    /// keeps the same size, which sizes alone cannot see. Empty in receipts
    /// written before this field existed.
    #[serde(default)]
    fingerprints: Vec<(PathBuf, String)>,
}

const fn idle_preload_status() -> PreloadStatus {
    PreloadStatus {
        id: 0,
        pid: 0,
        log: String::new(),
        mode: String::new(),
        state: String::new(),
        phase: String::new(),
        current: 0,
        total: 0,
        percent: None,
        scope: String::new(),
        message: String::new(),
        tail: Vec::new(),
        exit_code: None,
        started_unix: 0,
        elapsed_s: 0,
        child_pids: Vec::new(),
        runtime_sha: String::new(),
        cache_sha: String::new(),
        translator: String::new(),
        installed_runtime_sha: String::new(),
        evidence: PreparationEvidence {
            shaders_known: None, shaders_translated: None, shaders_refused: None,
            pipelines_known: None, coverage_percent: None, recipes_to_warm: None, pipelines_selected: None,
            pipeline_aliases: None, pipelines_reused: None, recipes_without_host: None,
            library_total: None, library_ready: None, eta_s: None,
            pipeline_refused: None, shader_files_skipped: 0, driver_attempted: None, driver_refused: None,
            errors: 0, cache_present: false,
            cache_compatible: false, verified: false, enriched: false,
            library_present: false, library_bytes: 0,
        },
    }
}

static PRELOAD_STATUS: Mutex<PreloadStatus> = Mutex::new(idle_preload_status());
static PRELOAD_ID: AtomicU64 = AtomicU64::new(0);
static PRELOAD_CANCEL: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, Serialize)]
struct PreloadPreview {
    command: String,
    args: Vec<String>,
    env: Vec<(String, String)>,
    cwd: String,
    log: String,
    game_running: bool,
    runtime_sha: String,
    mode: String,
    profile: String,
    menu_file: String,
    cache_dir: String,
}

#[derive(Clone, Debug, Serialize)]
struct GameStatus {
    running: bool,
    pid: Option<u32>,
    error: Option<String>,
    edition: ultimate_runtime::Status,
    monitor: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
struct StopResult {
    closed: bool,
    forced: bool,
}

#[derive(Clone, Debug, Serialize)]
struct LegacyProfile {
    profile: String,
    path: String,
    files: u64,
    bytes: u64,
    modified: u64,
}

#[derive(Clone, Debug, Serialize)]
struct LaunchRequest {
    launch: bool,
    background: bool,
}

const LAUNCHER_ICON: &[u8] = include_bytes!("../icons/icon.ico");

#[cfg(windows)]
fn descendant_pids(root: u32) -> Vec<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    let mut pairs: Vec<(u32, u32)> = Vec::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Vec::new();
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                pairs.push((entry.th32ProcessID, entry.th32ParentProcessID));
                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);
    }
    let mut result = Vec::new();
    let mut frontier = vec![root];
    for _ in 0..4 {
        let mut next = Vec::new();
        for parent in frontier {
            for (pid, ppid) in &pairs {
                if *ppid == parent && !result.contains(pid) {
                    result.push(*pid);
                    next.push(*pid);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        frontier = next;
    }
    result
}

#[cfg(not(windows))]
fn descendant_pids(_root: u32) -> Vec<u32> {
    Vec::new()
}

#[tauri::command(async)]
fn game_status() -> GameStatus {
    let pids = own_game_pids();
    let settings = load_settings();
    let monitor = selected_runtime_syncs_monitor(&settings).then(|| settings.monitor.clone());
    GameStatus {
        running: !pids.is_empty(),
        pid: pids.first().copied(),
        error: integration::last_launch_error(),
        edition: ultimate_runtime::status(&local_root(), moonshot::edition_key(&settings), darner::selected(&settings)),
        monitor,
    }
}

#[tauri::command(async)]
fn edition_status() -> ultimate_runtime::Status {
    let settings = load_settings();
    ultimate_runtime::status(&local_root(), moonshot::edition_key(&settings), darner::selected(&settings))
}

#[cfg(windows)]
fn process_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    if pid == 0 {
        return false;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(handle, &mut code);
        CloseHandle(handle);
        ok != 0 && code == 259
    }
}

#[cfg(not(windows))]
fn process_alive(_pid: u32) -> bool {
    false
}

fn own_game_pids() -> Vec<u32> {
    #[cfg(windows)]
    {
        let pids = game_job::processes(&local_root());
        if !pids.is_empty() { return pids; }
    }
    let pid = LAST_GAME_PID.load(Ordering::SeqCst);
    if process_alive(pid) { vec![pid] } else { Vec::new() }
}

#[cfg(windows)]
fn post_close_to_windows(pids: &[u32]) -> usize {
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, SC_CLOSE, WM_SYSCOMMAND,
    };

    struct CloseContext {
        pids: Vec<u32>,
        sent: usize,
    }

    unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let context = &mut *(lparam as *mut CloseContext);
        if IsWindowVisible(hwnd) != 0 {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if context.pids.contains(&pid) {
                PostMessageW(hwnd, WM_SYSCOMMAND, SC_CLOSE as usize, 0);
                context.sent += 1;
            }
        }
        1
    }

    let mut context = CloseContext { pids: pids.to_vec(), sent: 0 };
    unsafe {
        EnumWindows(Some(callback), &mut context as *mut _ as LPARAM);
    }
    context.sent
}

#[cfg(windows)]
fn request_game_close(pids: &[u32]) {
    let stop = NATIVE_GAME_STOP.lock().unwrap_or_else(|error| error.into_inner());
    if let Some((pid, path)) = &*stop {
        if pids.contains(pid) && (path.is_file() || atomic_write(path, b"stop\n").is_ok()) {
            return;
        }
    }
    drop(stop);
    post_close_to_windows(pids);
}

#[cfg(windows)]
fn terminate_game_processes(pids: &[u32]) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    for pid in pids {
        unsafe {
            let handle = OpenProcess(PROCESS_TERMINATE, 0, *pid);
            if !handle.is_null() {
                TerminateProcess(handle, 1);
                CloseHandle(handle);
            }
        }
    }
}

#[tauri::command]
fn stop_game(force: bool) -> Result<StopResult, String> {
    #[cfg(windows)]
    {
        let pids = own_game_pids();
        if pids.is_empty() {
            return Ok(StopResult { closed: true, forced: false });
        }
        if force {
            terminate_game_processes(&pids);
            std::thread::sleep(std::time::Duration::from_millis(800));
            return Ok(StopResult { closed: own_game_pids().is_empty(), forced: true });
        }
        request_game_close(&pids);
        for _ in 0..32 {
            std::thread::sleep(std::time::Duration::from_millis(250));
            if own_game_pids().is_empty() {
                return Ok(StopResult { closed: true, forced: false });
            }
        }
        Ok(StopResult { closed: false, forced: false })
    }
    #[cfg(not(windows))]
    {
        let _ = force;
        Err("Arrêt du jeu non pris en charge sur cette plateforme.".into())
    }
}

#[cfg(windows)]
fn apply_game_icon(pids: &[u32], large: isize, small: isize) {
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible, SendMessageW, SetWindowTextW, ICON_BIG, ICON_SMALL, WM_SETICON,
    };

    struct IconContext {
        pids: Vec<u32>,
        large: isize,
        small: isize,
        title: Vec<u16>,
    }

    unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let context = &*(lparam as *const IconContext);
        if IsWindowVisible(hwnd) != 0 {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if context.pids.contains(&pid) {
                shortcuts::set_window_identity(hwnd, true);
                SetWindowTextW(hwnd, context.title.as_ptr());
                SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, context.large);
                SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, context.small);
            }
        }
        1
    }

    let mut title: Vec<u16> = "Grand Theft Auto VI".encode_utf16().collect();
    title.push(0);
    let context = IconContext { pids: pids.to_vec(), large, small, title };
    unsafe {
        EnumWindows(Some(callback), &context as *const _ as LPARAM);
    }
}

#[cfg(windows)]
fn watch_game_window_icon(icon_source: &Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ExtractIconExW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        LoadImageW, HICON, IMAGE_ICON, LR_DEFAULTSIZE, LR_LOADFROMFILE,
    };

    let icon_source = icon_source.to_path_buf();
    std::thread::spawn(move || {
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
        let wide: Vec<u16> = icon_source.as_os_str().encode_wide().chain(Some(0)).collect();
        // The game's own executable carries a generic document icon, not the
        // cover. When a .ico asset is given, load that exact image; an
        // executable is still read with ExtractIconExW.
        let is_ico = icon_source
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("ico"));
        let (large, small) = if is_ico {
            let handle = unsafe {
                LoadImageW(std::ptr::null_mut(), wide.as_ptr(), IMAGE_ICON, 0, 0, LR_LOADFROMFILE | LR_DEFAULTSIZE)
            };
            if handle.is_null() {
                return;
            }
            (handle as HICON, handle as HICON)
        } else {
            let mut large: HICON = std::ptr::null_mut();
            let mut small: HICON = std::ptr::null_mut();
            let count = unsafe { ExtractIconExW(wide.as_ptr(), 0, &mut large, &mut small, 1) };
            if count == 0 || large.is_null() {
                return;
            }
            (large, small)
        };
        let apartment = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // Only the game this launcher started: never rename or re-icon a
        // `victory.exe` that another launcher owns.
        for _ in 0..1800 {
            let pids = own_game_pids();
            if pids.is_empty() {
                break;
            }
            apply_game_icon(&pids, large as isize, small as isize);
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        if apartment.is_ok() { unsafe { CoUninitialize() } }
    });
}

fn runtime_monitor_path(settings: &Settings, profile: &larp::Profile) -> Option<PathBuf> {
    // Continued selects the display before creating its swapchain, via LARP_DISPLAY.
    if continued::selected(settings) { return None; }
    let (manifest, _) = runtime_manager::managed_manifest(&app_paths(), Path::new(&settings.runtime_path))?;
    (!manifest.native_monitor_sync
        && (manifest.cache_namespace == "native-mzz-vodka072-vsh5" || manifest.native_live_display))
        .then(|| Path::new(&profile.data_dir).join("7952987A/mzz-interface.ini"))
}

// Mzz Vodka profiles carry a copied interface.ini. The display belongs to the
// launcher, including the explicit automatic choice, not to the save slot.
fn launcher_display(settings: &Settings) -> bool {
    continued::selected(settings) || runtime_manager::managed_manifest(&app_paths(), Path::new(&settings.runtime_path))
        .is_some_and(|(manifest, _)| runtime_manager::lite_id(&manifest.build_id).is_some())
}

fn checked_display(id: &str, connected: impl FnOnce(&str) -> Option<String>) -> Result<String, String> {
    if id.is_empty() { return Ok(String::new()); }
    connected(id).ok_or_else(|| "Écran sélectionné indisponible. Rebranche-le ou choisis un autre écran dans les paramètres.".to_owned())
}

#[test]
fn explicit_display_never_falls_back_to_primary() {
    assert_eq!(checked_display("DISPLAY1", |id| Some(id.to_owned())).unwrap(), "DISPLAY1");
    assert!(checked_display("DISPLAY1", |_| None).is_err());
    assert_eq!(checked_display("", |_| None).unwrap(), "");
}

fn moonshot_display(settings: &Settings) -> String {
    monitors::resolve(&settings.monitor, &settings.monitor_device, &monitors::list())
}
fn runtime_monitor_override(settings: &Settings, profile: &larp::Profile) -> Option<String> {
    if launcher_display(settings) { return None; }
    let text = fs::read_to_string(runtime_monitor_path(settings, profile)?).ok()?;
    let id = text.lines().find_map(|line| line.strip_prefix("monitor="))?;
    monitors::list().into_iter().find(|monitor| monitor.id.eq_ignore_ascii_case(id)).map(|monitor| monitor.id)
}

struct MonitorSession {
    pid: u32,
    started: SystemTime,
    path: PathBuf,
}

fn selected_runtime_syncs_monitor(settings: &Settings) -> bool {
    runtime_manager::managed_manifest(&app_paths(), Path::new(&settings.runtime_path))
        .is_some_and(|(manifest, _)| manifest.native_monitor_sync)
}

fn monitor_preference(value: &str) -> Option<String> {
    monitors::list().into_iter()
        .find(|monitor| monitor.id.eq_ignore_ascii_case(value))
        .map(|monitor| monitor.id)
}

fn monitor_environment(value: &str) -> String {
    monitor_preference(value).unwrap_or_else(|| "auto".into())
}

fn read_session_monitor(path: &Path, started: SystemTime) -> Option<String> {
    let file = fs::File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if metadata.modified().ok()? < started || metadata.len() > 64 {
        return None;
    }
    let mut value = String::new();
    file.take(65).read_to_string(&mut value).ok()?;
    (value.len() <= 64).then(|| value.trim().to_owned())
}

fn sync_session_monitor(pid: u32, launched: &Settings) -> Result<Option<String>, String> {
    let mut session = MONITOR_SESSION.lock().map_err(|error| error.to_string())?;
    if session.as_ref().map(|session| session.pid) != Some(pid) {
        return Ok(None);
    }
    let session = session.take().expect("matching monitor session");
    let Some(value) = read_session_monitor(&session.path, session.started) else {
        return Ok(None);
    };
    let monitor = if value.eq_ignore_ascii_case("auto") {
        String::new()
    } else if let Some(id) = monitor_preference(&value) {
        id
    } else {
        return Ok(None);
    };
    let mut settings = load_settings();
    if settings.runtime_path != launched.runtime_path
        || !settings.runtime_sha.eq_ignore_ascii_case(&launched.runtime_sha)
        || settings.monitor != launched.monitor
    {
        return Ok(None);
    }
    if settings.monitor != monitor {
        settings.monitor = monitor.clone();
        save_settings_file(&settings)?;
    }
    Ok(Some(monitor))
}

#[test]
fn session_monitor_rejects_stale_and_oversized_files() {
    let path = std::env::temp_dir().join(format!(
        "mzz-monitor-test-{}.txt", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
    ));
    fs::write(&path, "auto\r\n").unwrap();
    let written = fs::metadata(&path).unwrap().modified().unwrap();
    assert_eq!(read_session_monitor(&path, written).as_deref(), Some("auto"));
    assert_eq!(read_session_monitor(&path, written + Duration::from_secs(1)), None);
    fs::write(&path, "x".repeat(65)).unwrap();
    assert_eq!(read_session_monitor(&path, written), None);
    fs::remove_file(path).unwrap();
}

fn app_paths() -> paths::AppPaths {
    paths::AppPaths::from_current_exe()
}

fn legacy_local_roots() -> Vec<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let mut roots = Vec::new();
    if let Some(base) = base {
        roots.push(base.join("Mzz"));
        roots.push(base.join("VI Mzz Launcher"));
    }
    roots
}

fn portable_root() -> Option<PathBuf> {
    let paths = app_paths();
    paths.portable.then_some(paths.install_dir)
}

fn local_root() -> PathBuf {
    app_paths().data_root
}

fn migrate_data_root() {
    // 1.0 never copies a user profile at startup: migration is an explicit,
    // previewed and reversible action (`migration_preview` / `migration_apply`).
    // Only the data directory itself is prepared here.
    if portable_root().is_none() {
        let _ = fs::create_dir_all(local_root());
    }
}

fn settings_path() -> PathBuf {
    app_paths().settings_path()
}

fn data_root(settings: &Settings) -> PathBuf {
    let paths = app_paths();
    if let Some((manifest, package)) = runtime_manager::managed_manifest(&paths, Path::new(&settings.runtime_path)) {
        if manifest.launch_family == "darner" {
            return paths.data_root.join("runtime-state").join(package.file_name().unwrap_or_default());
        }
    }
    if let Some(root) = portable_root() {
        if !darner::selected(settings) && !integration::fixed_runtime(&root) {
            if let Some(runtime) = prepared_runtime(&root, settings) {
                return runtime.path.parent().expect("validated prepared runtime parent").to_path_buf();
            }
        }
        return root;
    }
    if let Some(root) = std::env::var_os("MZZ_TEST_DATA_ROOT").filter(|v| !v.is_empty()) {
        return PathBuf::from(root);
    }
    if let Some(root) = option_env!("MZZ_DEV_DATA_ROOT") {
        return PathBuf::from(root);
    }
    if settings.data_mode == "portable" {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."))
    } else {
        local_root()
    }
}

/// The save/profile tree a run writes to. The C1 experiment uses a copy of
/// the C0 profile (`data-c1`), so the original `data` stays untouched.
///
/// A Larp/VODKA runtime writes into the `data_dir` of its own profile, which
/// is not always under the launcher root (`runtime-state\<sha>\data` for a
/// managed package). Backup, restore and progress must read that tree, not
/// the historical `data` folder left by Darner.
fn save_data_dir(settings: &Settings) -> PathBuf {
    if continued::selected(settings) {
        let root = local_root();
        return continued::active(&root)
            .unwrap_or_else(|_| continued::base(&root).join("missing-selection"));
    }
    if progress::managed(&local_root(),settings) {
        return progress::active(&local_root()).unwrap_or_else(|_| progress::base(&local_root()).join("missing-selection"));
    }
    if larp::selected(settings) {
        if let Ok(profile) = larp::profile_snapshot(&local_root(), settings) {
            if !profile.data_dir.trim().is_empty() {
                return PathBuf::from(profile.data_dir);
            }
        }
    }
    let root = data_root(settings);
    root.join("data")
}

fn is_managed_runtime(settings: &Settings) -> bool {
    Path::new(&settings.runtime_path).starts_with(app_paths().runtimes_dir)
}

fn managed_runtime_manifest(settings: &Settings) -> Option<serde_json::Value> {
    if !is_managed_runtime(settings) {
        return None;
    }
    let exe = Path::new(&settings.runtime_path);
    if let Some((manifest, _)) = runtime_manager::managed_manifest(&app_paths(), exe) {
        return serde_json::to_value(manifest).ok();
    }
    let manifest = exe.parent()?.join("VI Mzz Engine.json");
    serde_json::from_slice(&fs::read(manifest).ok()?).ok()
}

/// The renderer installed permanently beside the game executable. Its
/// manifest carries the same `translator`/`cache_sha` contract as a managed
/// runtime, but its path never changes between updates.
fn stable_runtime_manifest(settings: &Settings) -> Option<serde_json::Value> {
    let exe = Path::new(&settings.runtime_path);
    if !exe.file_name().is_some_and(|name| name.eq_ignore_ascii_case("VI Mzz Engine.exe")) {
        return None;
    }
    let parent = exe.parent()?;
    let game = Path::new(&settings.game_dir);
    if !parent.as_os_str().eq_ignore_ascii_case(game.as_os_str()) {
        return None;
    }
    serde_json::from_slice(&fs::read(parent.join("VI Mzz Engine.json")).ok()?).ok()
}

fn is_stable_runtime(settings: &Settings) -> bool {
    stable_runtime_manifest(settings).is_some()
}

/// Installs the selected runtime as the permanent renderer beside the game
/// executable. The versioned store remains the download/staging area; the
/// active path never changes again. Only our managed files are replaced, the
/// previous ones are copied to `runtime-rollbacks/<stamp>/`.
fn deploy_stable_runtime(settings: &Settings, source_exe: &Path) -> Result<PathBuf, String> {
    let game = detect_game(&settings.game_dir);
    if !game.valid { return Err(game.message); }
    let game_dir = Path::new(&settings.game_dir);
    let source_dir = source_exe.parent().ok_or("Dossier du runtime source introuvable.")?;
    let source_manifest = source_dir.join("VI Mzz Engine.json");
    let manifest: serde_json::Value = serde_json::from_slice(
        &fs::read(&source_manifest).map_err(|e| format!("Manifeste du runtime source illisible : {e}"))?
    ).map_err(|e| format!("Manifeste du runtime source invalide : {e}"))?;
    let expected_sha = manifest.get("sha256").and_then(|v| v.as_str()).unwrap_or_default().to_lowercase();
    let actual_sha = hash_file(source_exe);
    if expected_sha.len() != 64 || actual_sha != expected_sha {
        return Err("Le runtime source ne correspond pas à son manifeste (SHA-256).".into());
    }
    let target_exe = game_dir.join("VI Mzz Engine.exe");
    let target_manifest = game_dir.join("VI Mzz Engine.json");
    let target_deps = game_dir.join("VI Mzz Engine.deps");
    let source_deps = source_dir.join("VI Mzz Engine.deps");
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos();
    let rollback = data_root(settings).join("runtime-rollbacks").join(format!("{stamp}"));
    let already_there = source_exe == target_exe && target_manifest.is_file();
    if !already_there {
        if target_exe.is_file() {
            fs::create_dir_all(&rollback).map_err(|e| e.to_string())?;
            let _ = fs::copy(&target_exe, rollback.join("VI Mzz Engine.exe"));
            if target_manifest.is_file() { let _ = fs::copy(&target_manifest, rollback.join("VI Mzz Engine.json")); }
            if target_deps.is_dir() { let _ = copy_tree(&target_deps, &rollback.join("VI Mzz Engine.deps")); }
        }
        let stage = game_dir.join(format!(".VI Mzz Engine.exe.{stamp}.new"));
        fs::copy(source_exe, &stage).map_err(|e| format!("Copie du renderer stable impossible : {e}"))?;
        if hash_file(&stage) != actual_sha {
            let _ = fs::remove_file(&stage);
            return Err("Le renderer stable copié ne correspond pas au SHA-256 attendu.".into());
        }
        if target_exe.is_file() { fs::remove_file(&target_exe).map_err(|e| e.to_string())?; }
        fs::rename(&stage, &target_exe).map_err(|e| format!("Activation du renderer stable impossible : {e}"))?;
        if source_deps.is_dir() {
            if !target_deps.is_dir() {
                let deps_stage = game_dir.join(format!(".VI Mzz Engine.deps.{stamp}.new"));
                copy_tree(&source_deps, &deps_stage)?;
                fs::rename(&deps_stage, &target_deps).map_err(|e| format!("Activation des dépendances impossible : {e}"))?;
            } else {
                // Merge, never purge: an unknown DLL stays where it is.
                copy_tree(&source_deps, &target_deps)?;
            }
        }
        fs::copy(&source_manifest, &target_manifest).map_err(|e| e.to_string())?;
    }
    // Direct launch reads this file from its working directory. The cache and
    // saves are the launcher's, not a second copy.
    let cache = cache_root(settings);
    let data = save_data_dir(settings);
    let toml_path = game_dir.join("darner.toml");
    let basic = |path: &Path| format!("{:?}", path.display());
    let text = format!(
        "[paths]
game_dir = {}
cache_dir = {}
data_dir = {}
",
        basic(game_dir), basic(&cache.join("cache")), basic(&data)
    );
    atomic_write(&toml_path, text.as_bytes()).map_err(|e| e.to_string())?;
    // The direct renderer reads and writes %LOCALAPPDATA%\darner natively;
    // the launcher now points its own DARNER_HOME there too. Bring the old
    // launcher-owned menu across without ever overwriting a direct F1 value.
    ensure_shared_menu(settings, &stamp.to_string())?;
    let mut updated = settings.clone();
    updated.runtime_path = target_exe.display().to_string();
    updated.runtime_sha = actual_sha;
    updated.profile = "stable".into();
    save_settings_file(&updated)?;
    let _ = create_desktop_shortcut();
    Ok(target_exe)
}

fn cache_root(settings: &Settings) -> PathBuf {
    let root = data_root(settings);
    if portable_root().as_ref().is_some_and(|portable| &root != portable || integration::fixed_runtime(portable)) {
        return root;
    }
    // Cache identity is the translator's prepared identity, never the bytes of
    // the executable: renaming or moving VI Mzz Engine.exe must not invalidate
    // a compatible cache. The receipt is the source of truth; the manifest
    // beside the installed engine is the fallback.
    let official = darner::official(settings);
    let beside = Path::new(&settings.game_dir).join("preload-inputs.json");
    let managed = runtime_manager::configured_family(Path::new(&settings.runtime_path)).is_some();
    let hash = official.as_ref().and_then(|runtime| runtime.cache_sha.clone())
        .or_else(|| {
            if managed { return None; }
            let value = serde_json::from_slice::<serde_json::Value>(&fs::read(&beside).ok()?).ok()?;
            value.get("cache_sha")?.as_str().map(str::to_owned)
        })
        .or_else(|| managed_runtime_manifest(settings)?.get("cache_sha")?.as_str().map(str::to_owned))
        .or_else(|| stable_runtime_manifest(settings)?.get("cache_sha")?.as_str().map(str::to_owned));
    let key = hash.as_deref()
        .filter(|hash| hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .map(|hash| hash.to_ascii_lowercase())
        .unwrap_or_else(|| "unselected".into());
    root.join("runtime-caches").join(key)
}

/// Pre-flight: refuse to start a stable engine against a cache prepared for a
/// different translator, or with a missing/empty pipeline library.
fn ensure_cache_compatible(settings: &Settings) -> Result<(), String> {
    if !darner::selected(settings) || settings.profile != "stable" { return Ok(()); }
    // A managed runtime carries its own cache identity; the legacy preflight
    // below reads preload-inputs.json from the game folder, which does not
    // exist for that layout. Existence/identity is enforced by the runtime
    // store and by cache_root().
    if is_managed_runtime(settings) || is_stable_runtime(settings) { return Ok(()); }
    let cache = cache_root(settings).join("cache");
    let manifest = Path::new(&settings.game_dir).join("preload-inputs.json");
    let expected = serde_json::from_slice::<serde_json::Value>(&fs::read(&manifest).ok().ok_or("Manifeste du moteur absent.")?)
        .map_err(|e| e.to_string())?;
    let translator = expected.get("translator").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let adapters = cache.join("pipelines").join("adapters");
    let adapter = fs::read_dir(&adapters).ok().and_then(|mut it| it.next()).and_then(|e| e.ok()).map(|e| e.path())
        .ok_or("Bibliothèque de pipelines absente : lance une préparation.")?;
    let marker = fs::read_to_string(adapter.join("host-pipelines.translator")).unwrap_or_default();
    if translator.is_empty() || marker.trim() != translator {
        return Err(format!(
            "Cache incompatible : traducteur attendu {}, cache {}. La préparation doit être refaite pour ce profil.",
            if translator.is_empty() { "inconnu" } else { &translator }, marker.trim()
        ));
    }
    let library = adapter.join("host-pipelines.bin");
    if fs::metadata(&library).map(|m| m.len()).unwrap_or(0) < 1_000_000 {
        return Err("Bibliothèque de pipelines vide ou inaccessible : lance une préparation.".into());
    }
    for name in ["known-shaders.bin", "known-pipelines.bin"] {
        if fs::metadata(cache.join("pipelines").join(name)).map(|m| m.len()).unwrap_or(0) == 0 {
            return Err(format!("Index {name} absent ou vide : la préparation est incomplète."));
        }
    }
    let receipt = serde_json::from_slice::<serde_json::Value>(&fs::read(cache_root(settings).join("preparation.json")).ok()
        .ok_or("Reçu de préparation absent : lance une préparation.")?).map_err(|e| e.to_string())?;
    let status = receipt.get("status").ok_or("Reçu de préparation invalide.")?;
    if status.get("state").and_then(|v| v.as_str()) != Some("done")
        || !status.get("cache_compatible").and_then(|v| v.as_bool()).unwrap_or(false)
        || status.get("library_ready").and_then(|v| v.as_u64()).unwrap_or(0) == 0 {
        return Err("Préparation incomplète ou incompatible : vérifie les compteurs avant de jouer.".into());
    }
    Ok(())
}

fn hash_file(path: &Path) -> String {
    fs::read(path).map(|b| hex::encode(Sha256::digest(&b))).unwrap_or_default()
}

fn find_game_exe(dir: &Path, depth: u32) -> Option<PathBuf> {
    if depth > 3 {
        return None;
    }
    let direct = dir.join("game_scarlett_master.exe");
    if direct.is_file() {
        return Some(direct);
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_game_exe(&path, depth + 1) {
                return Some(found);
            }
        }
    }
    None
}

fn detect_game(path: &str) -> Detection {
    let input = PathBuf::from(path);
    let dir = if input.is_file() { input.parent().unwrap_or(&input).to_path_buf() } else { input };
    match find_game_exe(&dir, 0) {
        Some(exe) => {
            let size = fs::metadata(&exe).map(|m| m.len()).unwrap_or(0);
            Detection {
                valid: size > 100_000_000,
                path: exe.parent().unwrap_or(&dir).display().to_string(),
                exe: exe.display().to_string(),
                size,
                sha256: hash_file(&exe),
                message: if size > 100_000_000 {
                    "Installation GTA VI détectée.".into()
                } else {
                    "Fichier trouvé mais taille inattendue.".into()
                },
            }
        }
        None => Detection {
            valid: false,
            path: path.into(),
            exe: String::new(),
            size: 0,
            sha256: String::new(),
            message: "game_scarlett_master.exe introuvable (recherche récursive effectuée).".into(),
        },
    }
}

fn read_json_object(path: &Path) -> Option<serde_json::Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn detect_runtime(path: &str) -> Detection {
    let exe = PathBuf::from(path);
    if !exe.is_file() {
        return Detection { valid: false, path: path.into(), exe: path.into(), size: 0, sha256: String::new(), message: "VI Mzz Engine.exe introuvable.".into() };
    }
    let size = fs::metadata(&exe).map(|m| m.len()).unwrap_or(0);
    Detection {
        valid: size > 1_000_000,
        path: path.into(),
        exe: exe.display().to_string(),
        size,
        sha256: hash_file(&exe),
        message: if size > 1_000_000 { "Runtime VI Mzz Engine détecté.".into() } else { "Fichier runtime trop petit.".into() },
    }
}

fn parse_menu_file(path: &Path) -> HashMap<String, String> {
    let mut out = HashMap::new();
    if let Ok(text) = fs::read_to_string(path) {
        for line in text.lines() {
            if let Some((key, value)) = line.split_once('=') {
                out.insert(key.trim().to_string(), value.trim().to_string());
            }
        }
    }
    out
}

fn f1_path(settings: &Settings) -> PathBuf {
    if darner::selected(settings) {
        return darner::menu_path(&data_root(settings));
    }
    data_root(settings).join("victory-settings.txt")
}

fn parse_f1(settings: &Settings) -> HashMap<String, String> {
    let path = f1_path(settings);
    let menu = parse_menu_file(&path);
    if darner::selected(settings) { darner::import(menu) } else { menu }
}

/// What the launcher last wrote to victory-settings.txt. A value that differs
/// from it was changed in the F1 menu since; a value that matches it is not a
/// runtime change and is not imported again.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct F1Snapshot {
    values: HashMap<String, String>,
}

fn f1_snapshot_path(settings: &Settings) -> PathBuf {
    // Launcher metadata, not the runtime's home: it must never be mistaken for
    // a runtime setting and it stays with the profile it describes. Legacy
    // runtimes keep the old root-level file.
    let root = data_root(settings);
    if darner::selected(settings) { root.join("darner").join("f1-sync.json") } else { root.join("f1-sync.json") }
}

fn load_f1_snapshot(settings: &Settings) -> F1Snapshot {
    fs::read_to_string(f1_snapshot_path(settings))
        .ok()
        .and_then(|text| serde_json::from_str::<F1Snapshot>(&text).ok())
        .unwrap_or_default()
}

fn save_f1_snapshot(settings: &Settings, values: &HashMap<String, String>) {
    let snapshot = F1Snapshot { values: values.clone() };
    if let Ok(text) = serde_json::to_string_pretty(&snapshot) {
        let _ = atomic_write(&f1_snapshot_path(settings), text.as_bytes());
    }
}

/// Applies one F1 key to the launcher settings. `false`: the key is not one
/// the launcher exposes (it is left to the runtime).
fn apply_f1_value(settings: &mut Settings, key: &str, value: &str) -> bool {
    match key {
        "VICTORY_MENU_DLSS" => {
            if value.is_empty() { return false; }
            if value == "dlaa" {
                settings.dlss = "dlaa".into();
                if settings.console == "series-s" { settings.s_res = "1080".into(); }
            } else {
                settings.dlss = value.into();
            }
            true
        }
        "VICTORY_MENU_S_RES" => {
            if value.is_empty() { return false; }
            settings.s_res = value.into();
            true
        }
        "VICTORY_MENU_CONSOLE" => {
            if value != "series-s" && value != "series-x" { return false; }
            settings.console = value.into();
            true
        }
        "VICTORY_MENU_FRAMEGEN" => {
            settings.framegen = if value.is_empty() || value == "0" { "0".into() } else { value.into() };
            true
        }
        "VICTORY_MENU_FPS" => {
            if value.parse::<u32>().map(|n| (1..=1000).contains(&n)).unwrap_or(false) {
                settings.fps_cap = value.into();
            }
            true
        }
        "VICTORY_DLSS_PRESET" => {
            if value.is_empty() || matches!(value, "k" | "j" | "m" | "l") {
                settings.dlss_model = value.into();
                true
            } else {
                false
            }
        }
        "VICTORY_BVH_BUILDER" => {
            settings.ray_tracing = if value == "1" { "1".into() } else { "0".into() };
            true
        }
        "VICTORY_RELAY" => {
            if value.is_empty() { return false; }
            settings.relay = value.into();
            true
        }
        "VICTORY_CARD_STEPS" => {
            if value.is_empty() { return false; }
            settings.card_steps = value.into();
            true
        }
        "VICTORY_THIN" => {
            settings.thin = if value == "1" { "1".into() } else { "0".into() };
            true
        }
        "VICTORY_TEXTURE_NO_WAIT" => {
            settings.texture_no_wait = if value == "1" { "1".into() } else { "0".into() };
            true
        }
        "VICTORY_JOIN_PARTS" => {
            if !value.is_empty() && !value.parse::<u32>().is_ok_and(|n| n > 0) { return false; }
            settings.join_parts = value.into();
            true
        }
        "VICTORY_SUBMIT_FRAMES" => {
            settings.submit_frames = if value == "2" { "2".into() } else { "1".into() };
            true
        }
        "VICTORY_AMBIENT" => {
            settings.ambient = value.into();
            true
        }
        "VICTORY_AMBIENT_SPECULAR" => {
            settings.ambient_specular = if value == "1" { "1".into() } else { "0".into() };
            true
        }
        "VICTORY_AMBIENT_AIR" => {
            settings.ambient_air = value.into();
            true
        }
        "VICTORY_WATER_LIGHT" => {
            settings.water_light = if value == "0" { "0".into() } else { "1".into() };
            true
        }
        "VICTORY_FULLSCREEN" => {
            settings.fullscreen = if value == "1" { "1".into() } else { "0".into() };
            true
        }
        _ => false,
    }
}

fn apply_f1(settings: &mut Settings, f1: &HashMap<String, String>) {
    const KEYS: [&str; 18] = [
        "VICTORY_MENU_DLSS", "VICTORY_MENU_S_RES", "VICTORY_MENU_CONSOLE",
        "VICTORY_MENU_FRAMEGEN", "VICTORY_MENU_FPS", "VICTORY_DLSS_PRESET",
        "VICTORY_BVH_BUILDER", "VICTORY_RELAY", "VICTORY_CARD_STEPS",
        "VICTORY_THIN", "VICTORY_TEXTURE_NO_WAIT", "VICTORY_JOIN_PARTS",
        "VICTORY_SUBMIT_FRAMES", "VICTORY_AMBIENT", "VICTORY_AMBIENT_SPECULAR",
        "VICTORY_AMBIENT_AIR", "VICTORY_WATER_LIGHT", "VICTORY_FULLSCREEN",
    ];
    for key in KEYS {
        if let Some(value) = f1.get(key) {
            apply_f1_value(settings, key, value);
        }
    }
}

#[derive(Clone, Debug, Serialize)]
struct F1Diff {
    exists: bool,
    path: String,
    changes: Vec<String>,
    conflicts: Vec<String>,
}

fn diff_line(changes: &mut Vec<String>, label: &str, a: &str, b: &str) {
    if a != b {
        changes.push(format!("{label} : {a} → {b}"));
    }
}

/// Settings written in F1 since the launcher's last write, and the fields the
/// launcher also changed by itself (a real conflict).
fn f1_changes(current: &Settings) -> (Settings, Vec<String>, Vec<String>) {
    let f1 = parse_f1(current);
    // First run of this build: the existing file was written by the old
    // launcher, not by F1. Take it as the baseline instead of importing its
    // stale values over the profile.
    if !f1_snapshot_path(current).is_file() {
        return (current.clone(), Vec::new(), Vec::new());
    }
    let snapshot = load_f1_snapshot(current);
    // Only the keys the runtime changed since the launcher's last write.
    // A key that still holds what the launcher wrote is not an F1 change and
    // must not undo a profile edit made in the launcher.
    let mut changed = HashMap::new();
    for (key, value) in &f1 {
        if snapshot.values.get(key) != Some(value) {
            changed.insert(key.clone(), value.clone());
        }
    }
    let mut next = current.clone();
    apply_f1(&mut next, &changed);
    // Keep every native key F1 changed, not only the 18 typed VICTORY_*
    // fields: controls, Reflex, MFG, preload and the newer memory switches
    // otherwise stayed in darner-settings.txt and never reached the profile.
    next.f1_profile.retain(|key, _| key.starts_with("VICTORY_MENU_"));
    for (key, value) in &changed {
        if key.starts_with("DARNER_") {
            next.f1_profile.insert(key.clone(), value.clone());
        }
    }

    let mut from_snapshot = current.clone();
    apply_f1(&mut from_snapshot, &snapshot.values);

    let mut changes = Vec::new();
    diff_line(&mut changes, "DLSS", &current.dlss, &next.dlss);
    diff_line(&mut changes, "Résolution interne", &current.s_res, &next.s_res);
    diff_line(&mut changes, "Console", &current.console, &next.console);
    diff_line(&mut changes, "Frame Generation", &current.framegen, &next.framegen);
    diff_line(&mut changes, "Limite FPS", &current.fps_cap, &next.fps_cap);
    diff_line(&mut changes, "Modèle DLSS", &current.dlss_model, &next.dlss_model);
    diff_line(&mut changes, "Ray Tracing", &current.ray_tracing, &next.ray_tracing);
    diff_line(&mut changes, "Relay", &current.relay, &next.relay);
    diff_line(&mut changes, "Card Steps", &current.card_steps, &next.card_steps);
    diff_line(&mut changes, "Thin Lists", &current.thin, &next.thin);
    diff_line(&mut changes, "Texture No Wait", &current.texture_no_wait, &next.texture_no_wait);
    diff_line(&mut changes, "Join Parts", &current.join_parts, &next.join_parts);
    diff_line(&mut changes, "Submit Frames", &current.submit_frames, &next.submit_frames);
    diff_line(&mut changes, "Light Estimate", &current.ambient, &next.ambient);
    diff_line(&mut changes, "Reflection Estimate", &current.ambient_specular, &next.ambient_specular);
    diff_line(&mut changes, "Fog Cap", &current.ambient_air, &next.ambient_air);
    diff_line(&mut changes, "Water Light", &current.water_light, &next.water_light);
    diff_line(&mut changes, "Plein écran", &current.fullscreen, &next.fullscreen);

    let mut conflicts = Vec::new();
    let pairs = [
        ("DLSS", current.dlss.clone(), from_snapshot.dlss.clone(), next.dlss.clone()),
        ("Résolution interne", current.s_res.clone(), from_snapshot.s_res.clone(), next.s_res.clone()),
        ("Console", current.console.clone(), from_snapshot.console.clone(), next.console.clone()),
        ("Frame Generation", current.framegen.clone(), from_snapshot.framegen.clone(), next.framegen.clone()),
        ("Limite FPS", current.fps_cap.clone(), from_snapshot.fps_cap.clone(), next.fps_cap.clone()),
        ("Modèle DLSS", current.dlss_model.clone(), from_snapshot.dlss_model.clone(), next.dlss_model.clone()),
        ("Ray Tracing", current.ray_tracing.clone(), from_snapshot.ray_tracing.clone(), next.ray_tracing.clone()),
        ("Relay", current.relay.clone(), from_snapshot.relay.clone(), next.relay.clone()),
        ("Card Steps", current.card_steps.clone(), from_snapshot.card_steps.clone(), next.card_steps.clone()),
        ("Thin Lists", current.thin.clone(), from_snapshot.thin.clone(), next.thin.clone()),
        ("Texture No Wait", current.texture_no_wait.clone(), from_snapshot.texture_no_wait.clone(), next.texture_no_wait.clone()),
        ("Join Parts", current.join_parts.clone(), from_snapshot.join_parts.clone(), next.join_parts.clone()),
        ("Submit Frames", current.submit_frames.clone(), from_snapshot.submit_frames.clone(), next.submit_frames.clone()),
        ("Light Estimate", current.ambient.clone(), from_snapshot.ambient.clone(), next.ambient.clone()),
        ("Reflection Estimate", current.ambient_specular.clone(), from_snapshot.ambient_specular.clone(), next.ambient_specular.clone()),
        ("Fog Cap", current.ambient_air.clone(), from_snapshot.ambient_air.clone(), next.ambient_air.clone()),
        ("Water Light", current.water_light.clone(), from_snapshot.water_light.clone(), next.water_light.clone()),
        ("Plein écran", current.fullscreen.clone(), from_snapshot.fullscreen.clone(), next.fullscreen.clone()),
    ];
    for (label, current_value, snapshot_value, f1_value) in pairs {
        if current_value != snapshot_value && f1_value != snapshot_value && f1_value != current_value {
            conflicts.push(label.to_string());
        }
    }
    (next, changes, conflicts)
}

#[tauri::command]
fn f1_preview(settings: Settings) -> F1Diff {
    let path = f1_path(&settings);
    if !path.is_file() {
        return F1Diff { exists: false, path: path.display().to_string(), changes: Vec::new(), conflicts: Vec::new() };
    }
    let (_, changes, conflicts) = f1_changes(&settings);
    F1Diff { exists: true, path: path.display().to_string(), changes, conflicts }
}

#[tauri::command]
fn import_f1(settings: Settings) -> Result<Settings, String> {
    if !f1_path(&settings).is_file() {
        return Err("Aucun fichier victory-settings.txt (F1) trouvé.".into());
    }
    let (next, _, _) = f1_changes(&settings);
    Ok(next)
}

fn auto_detect_game() -> Option<PathBuf> {
    for root in [
        r"C:\Games\GTA VI",
        r"C:\Games",
        r"D:\Games\GTA VI",
        r"D:\Games",
    ] {
        let base = Path::new(root);
        let Ok(entries) = fs::read_dir(base) else { continue };
        for entry in entries.flatten() {
            let dir = entry.path();
            if dir.is_dir() && dir.join("game_scarlett_master.exe").is_file() {
                return Some(dir);
            }
        }
    }
    None
}

/// v3 shipped with the four performance switches at their slowest values.
/// They were never a deliberate choice of the stable profile: restore the
/// values measured on VIctory .03. A value the user really changed (anything
/// else) is left alone.
fn restore_stable_performance(saved: &mut Settings) {
    if saved.relay == "1" && saved.card_steps == "0" && saved.thin == "0" && saved.texture_no_wait == "0" {
        saved.relay = "2".into();
        saved.card_steps = "2".into();
        saved.thin = "1".into();
        saved.texture_no_wait = "1".into();
    }
    if saved.join_parts == "16" { saved.join_parts = "8".into(); }
    if saved.submit_frames == "2" { saved.submit_frames = "1".into(); }
}

/// A settings file written by PowerShell 5.1 carries a UTF-8 BOM; serde_json
/// refuses it and the launcher would silently fall back to defaults. Strip it
/// before parsing; saves keep writing without one.
fn without_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

fn load_settings() -> Settings {
    let mut settings = Settings::default();
    if let Ok(raw) = fs::read_to_string(settings_path()) {
        let text = without_bom(&raw);
        if let Ok(mut saved) = serde_json::from_str::<Settings>(text) {
            if saved.schema_version < 4 {
                restore_stable_performance(&mut saved);
                saved.onboarding_done = true;
            }
            settings = saved;
        }
    }
    if settings.schema_version < SCHEMA_VERSION {
        settings.onboarding_done = true;
    }
    if settings.game_dir.trim().is_empty() {
        if let Some(found) = auto_detect_game() {
            settings.game_dir = found.display().to_string();
        }
    }
    if !settings.runtime_path.trim().is_empty() && !Path::new(&settings.runtime_path).is_file() {
        settings.runtime_path.clear();
        settings.runtime_sha.clear();
    }
    if settings.runtime_path.trim().is_empty() && !settings.game_dir.trim().is_empty() {
        for name in ["VI Mzz Engine.exe", "darner.exe"] {
            let candidate = Path::new(&settings.game_dir).join(name);
            if candidate.is_file() {
                settings.runtime_path = candidate.display().to_string();
                settings.runtime_sha = hash_file(&candidate);
                break;
            }
        }
    }
    integration::resolve_portable(&mut settings);
    if (moonshot::selected(&settings) || continued::selected(&settings)) && !settings.monitor_device.is_empty() {
        if let Some(id) = monitors::find_device(&settings.monitor_device) {
            settings.monitor = id;
        }
    }
    settings.schema_version = SCHEMA_VERSION;
    settings
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() { fs::create_dir_all(dir).map_err(|e| e.to_string())?; }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    if path.exists() {
        let bak = path.with_extension("bak");
        let _ = fs::copy(path, bak);
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH};
        let from: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
        let to: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let ok = unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) };
        if ok == 0 { return fs::rename(&tmp, path).map_err(|e| e.to_string()); }
    }
    #[cfg(not(windows))]
    { fs::rename(&tmp, path).map_err(|e| e.to_string())?; }
    Ok(())
}

fn write_victory_toml(root: &Path, settings: &Settings) -> Result<(), String> {
    if darner::selected(settings) {
        return Ok(());
    }
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let game = settings.game_dir.replace('\'', "''");
    let text = format!("# Generated by VI Mzz Launcher\n[paths]\ngame_dir = '{game}'\ntest_titles = []\n");
    fs::write(root.join("victory.toml"), text).map_err(|e| e.to_string())
}

fn write_menu_file(root: &Path, settings: &Settings) -> Result<(), String> {
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let menu = render_menu(root, settings);
    write_f1(settings, &menu)?;
    save_f1_snapshot(settings, &menu);
    Ok(())
}

/// One canonical F1 menu for the launcher, the direct shortcut and the
/// launcher-started runtime. Older launchers kept it under their own data
/// root; merge each missing key once, never replace a value the user already
/// changed in the shared home.
fn ensure_shared_menu(settings: &Settings, stamp: &str) -> Result<(), String> {
    let root = data_root(settings);
    let legacy = root.join("darner").join("darner-settings.txt");
    let shared = f1_path(settings);
    if shared == legacy {
        return Ok(());
    }
    if let Some(dir) = shared.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    if shared.is_file() {
        if legacy.is_file() {
            let old = parse_menu_file(&legacy);
            let mut current = parse_menu_file(&shared);
            let mut added = Vec::new();
            for (key, value) in old {
                if !current.contains_key(&key) {
                    added.push((key.clone(), value.clone()));
                    current.insert(key, value);
                }
            }
            if !added.is_empty() {
                let backup = shared.with_file_name(format!("darner-settings.pre-shared-{stamp}.txt"));
                let _ = fs::copy(&shared, backup);
                atomic_write(&shared, darner::menu_text(&current).as_bytes())?;
                // Keep the snapshot's existing values: a direct F1 change must
                // stay detectable. Only the keys this migration added become
                // baseline. On the very first run the whole menu is the baseline.
                if f1_snapshot_path(settings).is_file() {
                    let mut snapshot = load_f1_snapshot(settings);
                    for (key, value) in added {
                        snapshot.values.insert(key, value);
                    }
                    save_f1_snapshot(settings, &snapshot.values);
                } else {
                    save_f1_snapshot(settings, &current);
                }
            }
        }
    } else if legacy.is_file() {
        fs::copy(&legacy, &shared).map_err(|e| e.to_string())?;
        let menu = parse_f1(settings);
        save_f1_snapshot(settings, &menu);
    } else {
        write_menu_file(&root, settings)?;
    }
    Ok(())
}

fn write_f1(settings: &Settings, menu: &HashMap<String, String>) -> Result<(), String> {
    let text = if darner::selected(settings) { darner::menu_text(menu) } else { integration::menu_text(menu) };
    atomic_write(&f1_path(settings), text.as_bytes())
}

fn render_menu(root: &Path, settings: &Settings) -> HashMap<String, String> {
    if darner::selected(settings) {
        return darner::render(root, settings);
    }
    let path = root.join("victory-settings.txt");
    let mut menu = if path.is_file() {
        parse_menu_file(&path)
    } else {
        parse_f1(settings)
    };
    menu.extend(settings.f1_profile.iter().filter(|(key, value)| {
        key.starts_with("VICTORY_")
            && key.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
            && !value.contains(['\r', '\n'])
            && !runtime_options::is_technical(key)
            && !matches!(key.as_str(), "VICTORY_HOME" | "VICTORY_CONFIG" | "VICTORY_CACHE_DIR" |
                "VICTORY_DATA_DIR" | "VICTORY_MENU_FILE" | "VICTORY_MZZ_RESTART_FILE" | "VICTORY_LOG_FILE")
    }).map(|(key, value)| (key.clone(), value.clone())));
    let set = |menu: &mut HashMap<String, String>, key: &str, value: &str| {
        menu.insert(key.to_string(), value.to_string());
    };
    set(&mut menu, "VICTORY_MENU_DLSS", &settings.dlss);
    set(&mut menu, "VICTORY_MENU_S_RES", &settings.s_res);
    set(&mut menu, "VICTORY_MENU_CONSOLE", &settings.console);
    set(&mut menu, "VICTORY_RELAY", &settings.relay);
    set(&mut menu, "VICTORY_CARD_STEPS", &settings.card_steps);
    set(&mut menu, "VICTORY_THIN", if settings.thin == "1" { "1" } else { "" });
    set(&mut menu, "VICTORY_TEXTURE_NO_WAIT", if settings.texture_no_wait == "1" { "1" } else { "" });
    // Experimental profile: only this key changes; `stable` and every other
    // profile write 0, which is the value the .03 SETTINGS block already has.
    set(&mut menu, "VICTORY_TEXTURE_CATCHUP", "0");
    set(&mut menu, "VICTORY_JOIN_PARTS", &settings.join_parts);
    set(&mut menu, "VICTORY_SUBMIT_FRAMES", &settings.submit_frames);
    set(&mut menu, "VICTORY_AMBIENT", if settings.ambient == "0" { "" } else { &settings.ambient });
    set(&mut menu, "VICTORY_AMBIENT_SPECULAR", if settings.ambient_specular == "1" { "1" } else { "" });
    set(&mut menu, "VICTORY_AMBIENT_AIR", if settings.ambient_air == "0" { "" } else { &settings.ambient_air });
    set(&mut menu, "VICTORY_WATER_LIGHT", &settings.water_light);
    integration::apply_stable_switches(&mut menu);
    if let Some(portable) = portable_root() {
        set(&mut menu, "VICTORY_MNK_BINDINGS", &portable.join("bindings.ini").display().to_string());
    }
    set(&mut menu, "VICTORY_FULLSCREEN", if settings.fullscreen == "1" { "1" } else { "" });
    set(&mut menu, "VICTORY_MENU_FRAMEGEN", if settings.framegen == "0" { "0" } else { &settings.framegen });
    set(&mut menu, "VICTORY_MENU_FPS", &settings.fps_cap);
    set(&mut menu, "VICTORY_DLSS_PRESET", &settings.dlss_model);
    set(&mut menu, "VICTORY_BVH_BUILDER", if settings.ray_tracing == "1" { "1" } else { "" });
    if !menu.contains_key("VICTORY_MENU_RES") { set(&mut menu, "VICTORY_MENU_RES", "1080to1440"); }
    if !menu.contains_key("VICTORY_MENU_FG_TYPE") { set(&mut menu, "VICTORY_MENU_FG_TYPE", "auto"); }
    if !menu.contains_key("VICTORY_PANEL") { set(&mut menu, "VICTORY_PANEL", "0"); }
    if !menu.contains_key("VICTORY_FPS_LINE") { set(&mut menu, "VICTORY_FPS_LINE", "1"); }
    if !menu.contains_key("VICTORY_PORT_CONSTANTS") { set(&mut menu, "VICTORY_PORT_CONSTANTS", "1"); }
    // Recorded explicitly (empty = off): without the key, `victory play` asks
    // the MFG Unlocker question on RTX 20/30 cards and waits on stdin. The
    // launcher has no console, so that question would hang before the game.
    if !menu.contains_key("VICTORY_MFG_UNLOCKER") { set(&mut menu, "VICTORY_MFG_UNLOCKER", ""); }
    menu
}

fn save_settings_file(settings: &Settings) -> Result<(), String> {
    let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    atomic_write(&settings_path(), text.as_bytes())
}

fn list_profiles() -> Vec<String> {
    integration::graphics_profiles()
}

fn collect_path_stats(path: &Path, depth: u32, files: &mut u64, bytes: &mut u64, modified: &mut u64) {
    if depth > 8 { return; }
    let Ok(entries) = fs::read_dir(path) else { return };
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            collect_path_stats(&entry.path(), depth + 1, files, bytes, modified);
        } else if meta.is_file() {
            if let Ok(t) = meta.modified().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).map_err(std::io::Error::other)) {
                *modified = (*modified).max(t.as_secs());
            }
            *files += 1;
            *bytes += meta.len();
        }
    }
}

fn path_status(path: &Path, backup_prefix: &str) -> PathStatus {
    path_status_at(path, &data_root(&load_settings()), backup_prefix)
}

fn path_status_at(path: &Path, root: &Path, backup_prefix: &str) -> PathStatus {
    let mut files = 0u64;
    let mut bytes = 0u64;
    let mut modified = 0u64;
    if path.is_dir() {
        collect_path_stats(path, 0, &mut files, &mut bytes, &mut modified);
    }
    let backups = fs::read_dir(root.join("backups")).ok().map(|entries| {
        entries.flatten().filter(|e| e.file_name().to_string_lossy().starts_with(backup_prefix)).count() as u64
    }).unwrap_or(0);
    PathStatus { path: path.display().to_string(), exists: path.is_dir(), files, bytes, modified, backups, book_merged: false }
}

fn copy_dir(source: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(source).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let target = dest.join(entry.file_name());
        if entry.path().is_dir() { copy_dir(&entry.path(), &target)?; }
        else { fs::copy(entry.path(), target).map_err(|e| e.to_string())?; }
    }
    Ok(())
}

fn plain_windows_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    text.strip_prefix(r"\\?\").map(PathBuf::from).unwrap_or_else(|| path.to_path_buf())
}

/// Launch an internal tool without creating a console window on Windows.
fn background_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    command
}

fn copy_tree(source: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let output = background_command("robocopy")
        .arg(plain_windows_path(source))
        .arg(plain_windows_path(dest))
        .arg("/E")
        .arg("/COPY:DAT")
        .arg("/DCOPY:DAT")
        .arg("/XJ")
        .arg("/R:1")
        .arg("/W:1")
        .arg("/NFL")
        .arg("/NDL")
        .arg("/NJH")
        .arg("/NJS")
        .output()
        .map_err(|e| format!("copie des sauvegardes impossible: {e}"))?;
    let code = output.status.code().unwrap_or(99);
    if code < 8 {
        Ok(())
    } else {
        Err(format!(
            "copie des sauvegardes impossible (robocopy {code}): {}",
            String::from_utf8_lossy(&output.stdout).trim()
        ))
    }
}

fn legacy_base() -> Option<PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)?
        .join("victory")
        .join("data");
    if root.is_dir() { Some(root) } else { None }
}

fn collect_manifest_files(root: &Path, current: &Path, out: &mut Vec<(String, u64, String)>) -> Result<(), String> {
    let entries = fs::read_dir(current).map_err(|e| e.to_string())?;
    for entry in entries.flatten() {
        let path = entry.path();
        let meta = entry.metadata().map_err(|e| e.to_string())?;
        if meta.is_dir() {
            collect_manifest_files(root, &path, out)?;
        } else if meta.is_file() {
            let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            out.push((rel, meta.len(), hash_file(&path)));
        }
    }
    Ok(())
}

fn save_manifest(profile_dir: &Path) -> Result<(u64, u64, String), String> {
    let mut files = Vec::new();
    for name in ["saves", "storage"] {
        let path = profile_dir.join(name);
        if path.is_dir() {
            collect_manifest_files(profile_dir, &path, &mut files)?;
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut hasher = Sha256::new();
    let mut bytes = 0u64;
    for (rel, len, hash) in &files {
        hasher.update(rel.as_bytes());
        hasher.update(b"|");
        hasher.update(len.to_string().as_bytes());
        hasher.update(b"|");
        hasher.update(hash.as_bytes());
        hasher.update(b"\n");
        bytes += len;
    }
    Ok((files.len() as u64, bytes, hex::encode(hasher.finalize())))
}

fn is_test_save_clone(profile: &str) -> bool {
    profile.to_ascii_lowercase().contains("-mzz6test")
}

fn scan_legacy_profiles() -> Vec<LegacyProfile> {
    let mut roots: Vec<_> = legacy_base().into_iter().collect();
    let settings = load_settings();
    if let Some(parent) = Path::new(&settings.game_dir).parent() {
        roots.push(parent.join("Mazz VIctory RTX 3060").join("MzzLauncher").join("data"));
        roots.push(parent.join("MzzLauncher").join("data"));
    }
    if let Some(root) = portable_root() {
        if let Some(parent) = root.parent() {
            roots.extend(["VI Mzz Stability 1", "VI Mzz Stability 2", "VI Mzz Stability 2.1"]
                .into_iter().map(|name| parent.join(name)).filter(|candidate| *candidate != root)
                .map(|candidate| candidate.join("data")));
        }
    }
    let mut seen_roots = std::collections::HashSet::new();
    roots.retain(|root| seen_roots.insert(root.canonicalize().unwrap_or_else(|_| root.clone())));
    let mut profiles = Vec::new();
    for base in roots {
    let Ok(entries) = fs::read_dir(base) else { continue };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() || !path.join("saves").is_dir() {
            continue;
        }
        let profile = entry.file_name().to_string_lossy().to_string();
        if profile.starts_with('.') || is_test_save_clone(&profile) {
            continue;
        }
        let mut modified = 0u64;
        let mut files = 0u64;
        let mut bytes = 0u64;
        collect_path_stats(&path.join("saves"), 0, &mut files, &mut bytes, &mut modified);
        if files == 0 { continue; }
        profiles.push(LegacyProfile {
            profile,
            path: path.display().to_string(),
            files,
            bytes,
            modified,
        });
    }
    }
    profiles.sort_by(|a, b| b.modified.cmp(&a.modified));
    let mut seen = std::collections::HashSet::new();
    profiles.retain(|profile| seen.insert(profile.profile.clone()));
    profiles
}

#[tauri::command]
fn detect_legacy_saves() -> Vec<LegacyProfile> {
    scan_legacy_profiles()
}

fn resolve_save_profile(settings: &Settings) -> Option<String> {
    let root = save_data_dir(settings);
    if !settings.save_profile_id.is_empty()
        && path_status(&root.join(&settings.save_profile_id).join("saves"), "saves-").files > 0
    {
        return Some(settings.save_profile_id.clone());
    }
    let mut found: Vec<(u64, String)> = Vec::new();
    if let Ok(entries) = fs::read_dir(&root) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || is_test_save_clone(&name) || !path.is_dir() || !path.join("saves").is_dir() {
                continue;
            }
            let mut modified = 0u64;
            let mut ignored_files = 0u64;
            let mut ignored_bytes = 0u64;
            collect_path_stats(&path.join("saves"), 0, &mut ignored_files, &mut ignored_bytes, &mut modified);
            if ignored_files == 0 { continue; }
            found.push((modified, entry.file_name().to_string_lossy().to_string()));
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.first().map(|(_, profile)| profile.clone())
}

fn import_profile(settings: &Settings, profile: &str) -> Result<String, String> {
    let source = scan_legacy_profiles().into_iter().find(|item| item.profile == profile)
        .map(|item| PathBuf::from(item.path)).ok_or("Aucune sauvegarde détectée pour ce profil.")?;
    if !source.join("saves").is_dir() {
        return Err(format!("Le profil {profile} ne contient pas de sauvegarde."));
    }
    let dest = save_data_dir(settings).join(profile);
    if dest.join("saves").is_dir() {
        return Err(format!("Une sauvegarde Mzz existe déjà pour le profil {profile}."));
    }
    let staging = save_staging_path(&dest, "import")?;
    fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    copy_tree(&source.join("saves"), &staging.join("saves"))?;
    if source.join("storage").is_dir() {
        copy_tree(&source.join("storage"), &staging.join("storage"))?;
    }
    let source_manifest = save_manifest(&source)?;
    let dest_manifest = save_manifest(&staging)?;
    if source_manifest != dest_manifest {
        return Err("La copie de sauvegarde ne correspond pas à l'original. Copie annulée.".into());
    }
    let imported_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let info = serde_json::json!({
        "source": source.display().to_string(),
        "profile": profile,
        "imported_at": imported_at,
        "files": source_manifest.0,
        "bytes": source_manifest.1,
        "manifest": source_manifest.2,
    });
    atomic_write(&staging.join("import.json"), &serde_json::to_vec_pretty(&info).map_err(|e| e.to_string())?)?;
    publish_save_tree(&staging, &dest)?;
    Ok(dest.display().to_string())
}

#[tauri::command]
fn import_legacy_save(profile: String, settings: Settings) -> Result<String, String> {
    let _guard = save_operation_lock()?;
    import_profile(&settings, &profile)
}

fn ensure_legacy_save(settings: &Settings) -> Result<Option<String>, String> {
    if resolve_save_profile(settings).is_some() {
        return Ok(None);
    }
    let profiles = scan_legacy_profiles();
    let chosen = if !settings.save_profile_id.is_empty() {
        profiles.iter().find(|p| p.profile == settings.save_profile_id)
    } else {
        profiles.first()
    };
    let Some(chosen) = chosen else {
        return Ok(None);
    };
    let dest = import_profile(settings, &chosen.profile)?;
    Ok(Some(dest))
}

fn latest_backup_at(root: &Path, prefix: &str) -> Option<PathBuf> {
    let dir = root.join("backups");
    let mut names: Vec<PathBuf> = fs::read_dir(dir).ok()?.flatten().map(|e| e.path())
        .filter(|p| p.file_name().map(|n| n.to_string_lossy().starts_with(prefix)).unwrap_or(false))
        .collect();
    names.sort();
    names.pop()
}

fn open_path(path: &Path) -> Result<(), String> {
    // Explorer treats forward slashes as command switches and opens Documents.
    #[cfg(windows)]
    let path: PathBuf = path.components().collect();
    Command::new("explorer.exe").arg(path).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn restore_factory_profile(name: String) -> Result<(), String> {
    profiles::restore(&app_paths().profiles_dir, &name)
}

#[tauri::command]
fn runtime_inventory() -> Vec<runtime_manager::RuntimeRecord> {
    let settings = load_settings();
    runtime_manager::inventory(&app_paths(), &settings.runtime_path, &settings.runtime_sha)
}

#[tauri::command]
fn runtime_capabilities(settings: Settings) -> Result<runtime_manager::RuntimeCapabilities, String> {
    runtime_manager::capabilities(Path::new(&settings.runtime_path))
        .ok_or("Le manifeste du runtime ne déclare pas ses capacités.".into())
}

#[tauri::command]
fn runtime_install_zip(source: String) -> Result<runtime_manager::RuntimeRecord, String> {
    if any_game_running() { return Err("Ferme le jeu avant d’installer un runtime.".into()); }
    runtime_manager::install_zip(&app_paths(), Path::new(&source))
}

#[tauri::command(async)]
fn runtime_install_url(
    url: String,
    sha256: String,
    signature: String,
    translator: Option<String>,
    cache_sha: Option<String>,
    contract: Option<u32>,
) -> Result<runtime_manager::RuntimeRecord, String> {
    if any_game_running() { return Err("Ferme le jeu avant d’installer un runtime.".into()); }
    let record = runtime_manager::install_url(&app_paths(), &url, &sha256, &signature)?;
    runtime_manager::apply_metadata(&record, translator.as_deref(), cache_sha.as_deref(), contract)
}

#[tauri::command(async)]
fn mzz_runtime_catalog() -> Result<Vec<update_manager::Component>, String> {
    update_manager::runtime_catalog()
}

#[tauri::command]
fn default_runtime_info() -> runtime_manager::DefaultRuntime {
    runtime_manager::default_runtime()
}

#[tauri::command(async)]
fn runtime_install_start() -> Result<runtime_manager::RuntimeInstallStatus, String> {
    if any_game_running() {
        return Err("Ferme le jeu avant d’installer un runtime.".into());
    }
    runtime_manager::start_default_install(&app_paths())
}

#[tauri::command]
fn runtime_install_status() -> runtime_manager::RuntimeInstallStatus {
    runtime_manager::install_snapshot()
}

#[tauri::command]
fn runtime_install_cancel() -> bool {
    runtime_manager::cancel_install()
}

#[tauri::command]
fn pick_runtime_archive() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Choisir un runtime Windows précompilé")
        .add_filter("Runtime Windows", &["zip", "exe"])
        .pick_file()
        .map(|p| p.display().to_string())
}

#[tauri::command(async)]
fn runtime_install_archive(source: String, signature: Option<String>, activate_now: Option<bool>) -> Result<runtime_manager::RuntimeRecord, String> {
    let _guard = data_library::lock_idle()?;
    let record = runtime_manager::install_archive(&app_paths(), Path::new(&source), signature.as_deref(), activate_now.unwrap_or(false))?;
    logging::event("runtime", "info", "runtime_archive_installed", serde_json::json!({
        "source": source, "sha256": record.sha256, "version": record.version, "signed": signature.is_some()
    }));
    Ok(record)
}

/// A runtime already present on the machine and usable without downloading.
/// Only a runtime that declares its manifest and contract is marked
/// `compatible`; an old receipt without a manifest is shown but cannot be
/// auto-adopted.
#[derive(Clone, Debug, Serialize)]
struct RuntimeCandidate {
    path: String,
    name: String,
    version: String,
    sha256: String,
    translator: String,
    cache_sha: String,
    contract: u32,
    source: String,
    managed: bool,
    compatible: bool,
    message: String,
}

fn push_runtime_candidate(out: &mut Vec<RuntimeCandidate>, path: &Path, source: &str, managed: bool) {
    if !path.is_file() { return; }
    let lowered = path.display().to_string().to_ascii_lowercase();
    if out.iter().any(|item| item.path.to_ascii_lowercase() == lowered) { return; }
    let detection = detect_runtime(&path.display().to_string());
    if !detection.valid { return; }
    let caps = runtime_manager::capabilities(path);
    let (version, translator, cache_sha, contract, compatible, message) = match caps {
        Some(caps) => {
            let compatible = caps.contract >= 1 && !caps.translator.trim().is_empty() && !caps.cache_sha.trim().is_empty();
            (caps.version, caps.translator, caps.cache_sha, caps.contract, compatible,
             if compatible { "Runtime compatible : manifeste et contrat vérifiés.".to_string() }
             else { "Manifeste présent, mais contrat ou identité de cache incomplets.".to_string() })
        }
        None => (
            runtime_version(path.parent().unwrap_or(Path::new("."))),
            String::new(),
            String::new(),
            0,
            false,
            "Runtime sans manifeste de contrat : provenance non vérifiée, adoption manuelle seulement.".to_string(),
        ),
    };
    out.push(RuntimeCandidate {
        path: path.display().to_string(),
        name: if source == "managed" { "VI Mzz Engine (géré)".into() } else { "VI Mzz Engine".into() },
        version: if version.trim().is_empty() { "version inconnue".into() } else { version },
        sha256: detection.sha256,
        translator,
        cache_sha,
        contract,
        source: source.into(),
        managed,
        compatible,
        message,
    });
}

fn scan_legacy_launchers(root: &Path, depth: usize, out: &mut Vec<RuntimeCandidate>) {
    if depth == 0 { return; }
    let Ok(entries) = fs::read_dir(root) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() { continue; }
        if path.file_name().is_some_and(|name| name.eq_ignore_ascii_case("MzzLauncher")) {
            if let Ok(receipts) = fs::read_dir(path.join("runtimes")) {
                for receipt in receipts.flatten() {
                    let Ok(bytes) = fs::read(receipt.path()) else { continue };
                    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else { continue };
                    if let Some(runtime_path) = value.get("path").and_then(|v| v.as_str()) {
                        push_runtime_candidate(out, Path::new(runtime_path), "legacy", false);
                    }
                }
            }
        } else {
            scan_legacy_launchers(&path, depth - 1, out);
        }
    }
}

#[tauri::command]
fn runtime_discover() -> Vec<RuntimeCandidate> {
    let paths = app_paths();
    let settings = load_settings();
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(&paths.runtimes_dir) {
        for entry in entries.flatten() {
            let dir = entry.path();
            if dir.is_dir() {
                push_runtime_candidate(&mut out, &dir.join("VI Mzz Engine.exe"), "managed", true);
            }
        }
    }
    let game = Path::new(&settings.game_dir);
    push_runtime_candidate(&mut out, &game.join("VI Mzz Engine.exe"), "game", false);
    push_runtime_candidate(&mut out, &game.join("runtime").join("VI Mzz Engine.exe"), "game", false);
    push_runtime_candidate(&mut out, &game.join("darner").join("VI Mzz Engine.exe"), "game", false);
    if let Some(parent) = game.parent() {
        push_runtime_candidate(&mut out, &parent.join("VI Mzz Engine.exe"), "portable", false);
        scan_legacy_launchers(parent, 2, &mut out);
    }
    out.sort_by(|a, b| b.compatible.cmp(&a.compatible).then_with(|| b.managed.cmp(&a.managed)).then_with(|| a.path.cmp(&b.path)));
    out
}

#[tauri::command]
fn stabilize_runtime() -> Result<AppState, String> {
    if any_game_running() || preload_status().state == "running" {
        return Err("Ferme le jeu et la préparation avant de remplacer le renderer stable.".into());
    }
    let settings = load_settings();
    let source = PathBuf::from(&settings.runtime_path);
    if !source.is_file() { return Err("Runtime source introuvable.".into()); }
    deploy_stable_runtime(&settings, &source)?;
    Ok(app_state(load_settings()))
}

#[tauri::command]
fn runtime_activate_managed(id: String) -> Result<AppState, String> {
    let _guard = data_library::lock_idle()?;
    let paths = app_paths();
    let settings = load_settings();
    let records = runtime_manager::inventory(&paths, &settings.runtime_path, &settings.runtime_sha);
    let record = records.into_iter().find(|record| record.id == id).ok_or("runtime inconnu")?;
    runtime_manager::verify_launch(&paths, Path::new(&record.path), &hash_file(Path::new(&record.path)))?;
    if runtime_manager::configured_family(Path::new(&record.path)).is_some()
        || larp::is_runtime_name(Path::new(&record.path).file_name().and_then(|name| name.to_str()).unwrap_or_default()) {
        runtime_manager::activate_settings(&paths, &record)?;
        runtime_manager::activate(&paths, &record)?;
        return Ok(app_state(load_settings()));
    }
    let mut source = settings;
    source.runtime_path = record.path.clone();
    source.runtime_sha = record.sha256.clone();
    let stable = deploy_stable_runtime(&source, Path::new(&record.path))?;
    runtime_manager::activate(&paths, &record)?;
    logging::event("runtime", "info", "managed_runtime_activated", serde_json::json!({"id": id, "sha256": record.sha256, "stable": stable.display().to_string()}));
    Ok(app_state(load_settings()))
}

#[tauri::command]
fn runtime_rollback_managed() -> Result<AppState, String> {
    let _guard = data_library::lock_idle()?;
    let paths = app_paths();
    let value = runtime_manager::previous(&paths)?;
    let path = value.get("path").and_then(|v| v.as_str()).ok_or("Chemin précédent absent.")?;
    let sha = value.get("sha256").and_then(|v| v.as_str()).ok_or("SHA précédent absent.")?;
    let settings = load_settings();
    let record = runtime_manager::inventory(&paths, &settings.runtime_path, &settings.runtime_sha)
        .into_iter().find(|record| record.path.eq_ignore_ascii_case(path)
            && record.sha256.eq_ignore_ascii_case(sha))
        .ok_or("La version précédente ne figure plus dans la bibliothèque.")?;
    let actual = hash_file(Path::new(&record.path));
    if actual.is_empty() || !actual.eq_ignore_ascii_case(&record.sha256) {
        return Err("Le renderer précédent a changé.".into());
    }
    runtime_manager::verify_launch(&paths, Path::new(&record.path), &actual)?;
    if runtime_manager::configured_family(Path::new(&record.path)).is_some()
        || larp::is_runtime_name(Path::new(&record.path).file_name().and_then(|name| name.to_str()).unwrap_or_default()) {
        runtime_manager::activate_settings(&paths, &record)?;
    } else {
        let mut source = settings;
        source.runtime_path = record.path.clone();
        source.runtime_sha = record.sha256.clone();
        deploy_stable_runtime(&source, Path::new(&record.path))?;
    }
    runtime_manager::activate(&paths, &record)?;
    Ok(app_state(load_settings()))
}

#[tauri::command]
fn migration_preview(source: Option<String>) -> migration::MigrationPreview {
    let paths = app_paths();
    migration::preview(source.as_deref().map(Path::new), &paths.data_root)
}

#[tauri::command]
fn migration_apply(source: String, include_caches: bool) -> Result<migration::MigrationPreview, String> {
    let paths = app_paths();
    let result = migration::apply(Path::new(&source), &paths.data_root, include_caches)?;
    logging::event("launcher", "info", "migration_applied", serde_json::json!({"source": source, "profiles": result.profiles, "saves": result.saves}));
    Ok(result)
}

#[tauri::command]
fn game_validate(path: String) -> game_check::GameValidation {
    game_check::validate(Path::new(&path))
}


#[tauri::command(async)]
fn download_start(url: String, filename: String, expected_sha256: String, kind: String) -> Result<download::DownloadStatus, String> {
    let paths = app_paths();
    let root = match kind.as_str() {
        "update" => paths.updates_dir,
        "download" => paths.downloads_dir,
        _ => return Err("Type de téléchargement inconnu.".into()),
    };
    let status = download::start(url, root.display().to_string(), filename, expected_sha256)?;
    logging::event("downloads", "info", "download_started", serde_json::json!({"kind": kind, "destination": status.destination}));
    Ok(status)
}

#[tauri::command]
fn download_status() -> download::DownloadStatus { download::snapshot() }

#[tauri::command]
fn download_pause() -> Result<download::DownloadStatus, String> { download::pause() }

#[tauri::command]
fn download_cancel() -> Result<download::DownloadStatus, String> { download::cancel() }

#[derive(Clone, Debug, Serialize)]
struct ArtworkState {
    cover: String,
    ultimate: String,
    vintage: String,
    game_icon: String,
    background: String,
    cover_name: String,
    background_name: String,
}

fn artwork_dir() -> PathBuf { app_paths().data_root.join("artwork") }

fn artwork_file(kind: &str) -> Option<PathBuf> {
    let dir = artwork_dir();
    for ext in ["png", "jpg", "jpeg", "webp"] {
        let path = dir.join(format!("{kind}.{ext}"));
        if path.is_file() { return Some(path); }
    }
    None
}

fn artwork_data_url(path: &Path) -> Option<String> {
    use base64::prelude::*;
    let bytes = fs::read(path).ok()?;
    if bytes.is_empty() || bytes.len() > 16 * 1024 * 1024 { return None; }
    let mime = match path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "webp" => "image/webp",
        _ => "image/jpeg",
    };
    Some(format!("data:{mime};base64,{}", BASE64_STANDARD.encode(bytes)))
}

fn artwork_snapshot() -> ArtworkState {
    let cover = artwork_file("cover");
    let background = artwork_file("background");
    let local = |kind| artwork_file(kind).as_deref().and_then(artwork_data_url).unwrap_or_default();
    ArtworkState {
        ultimate: local("ultimate"),
        vintage: local("vintage"),
        game_icon: local("game-icon"),
        cover: cover.as_deref().and_then(artwork_data_url).unwrap_or_default(),
        background: background.as_deref().and_then(artwork_data_url).unwrap_or_default(),
        cover_name: cover.and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default(),
        background_name: background.and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default(),
    }
}

#[tauri::command(async)]
fn artwork_state() -> ArtworkState { artwork_snapshot() }

#[tauri::command]
fn artwork_pick(kind: String) -> Result<ArtworkState, String> {
    if kind != "cover" && kind != "background" {
        return Err("Type d’image inconnu.".into());
    }
    let Some(source) = rfd::FileDialog::new()
        .set_title(if kind == "cover" { "Choisir une jaquette locale" } else { "Choisir un fond local" })
        .add_filter("Image", &["png", "jpg", "jpeg", "webp"])
        .pick_file() else { return Ok(artwork_snapshot()); };
    let ext = source.extension().and_then(|e| e.to_str()).unwrap_or("png").to_ascii_lowercase();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
        return Err("Format d’image non supporté.".into());
    }
    let dir = artwork_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for old in ["png", "jpg", "jpeg", "webp"] {
        let _ = fs::remove_file(dir.join(format!("{kind}.{old}")));
    }
    fs::copy(&source, dir.join(format!("{kind}.{ext}"))).map_err(|e| e.to_string())?;
    logging::event("artwork", "info", "local_artwork_set", serde_json::json!({
        "kind": kind, "source": source.display().to_string()
    }));
    Ok(artwork_snapshot())
}

#[tauri::command]
fn artwork_reset(kind: String) -> Result<ArtworkState, String> {
    if kind != "cover" && kind != "background" {
        return Err("Type d’image inconnu.".into());
    }
    let dir = artwork_dir();
    for ext in ["png", "jpg", "jpeg", "webp"] {
        let _ = fs::remove_file(dir.join(format!("{kind}.{ext}")));
    }
    Ok(artwork_snapshot())
}

#[tauri::command]
fn update_default_url() -> String { update_manager::DEFAULT_UPDATE_URL.trim().to_string() }

#[tauri::command(async)]
fn update_check(url: String) -> update_manager::UpdateCheck {
    let result = update_manager::check_url(&url);
    logging::event("updates", if result.error.is_empty() { "info" } else { "warn" }, "update_checked", serde_json::json!({"available": result.available, "latest": result.latest, "error": result.error}));
    result
}

#[tauri::command]
fn update_verify(path: String, sha256: String, signature: String, public_key: String) -> Result<String, String> {
    update_manager::verify_artifact(Path::new(&path), &sha256, &signature, &public_key)
}

#[tauri::command]
fn open_launcher_release() -> Result<(), String> {
    open_path(Path::new(update_manager::GITHUB_RELEASE_PAGE))
}

#[tauri::command]
fn update_apply_launcher(installer: String, sha256: String, signature: String) -> Result<(), String> {
    if any_game_running() || preload_status().state == "running" {
        return Err("Ferme le jeu ou termine la préparation graphique avant de mettre à jour le launcher.".into());
    }
    update_manager::apply_launcher(&app_paths().updates_dir, Path::new(&installer), &sha256, &signature)
}

#[tauri::command]
fn client_log(level: String, component: String, event: String, context: Option<serde_json::Value>) {
    let level = match level.as_str() { "debug" | "info" | "warn" | "error" => level, _ => "info".into() };
    let component = component.chars().take(48).collect::<String>();
    let event = event.chars().take(96).collect::<String>();
    logging::event(&component, &level, &event, context.unwrap_or_else(|| serde_json::json!({})));
}

#[tauri::command]
fn complete_onboarding(settings: Settings) -> Result<AppState, String> {
    let mut settings = settings;
    settings.onboarding_done = true;
    settings.schema_version = SCHEMA_VERSION;
    if !settings.runtime_path.is_empty() {
        let detection = detect_runtime(&settings.runtime_path);
        settings.runtime_sha = if detection.valid { detection.sha256 } else { String::new() };
    }
    atomic_write(&settings_path(), serde_json::to_vec_pretty(&settings).map_err(|e| e.to_string())?.as_slice())?;
    logging::event("launcher", "info", "onboarding_completed", serde_json::json!({"game": settings.game_dir, "runtime_valid": !settings.runtime_sha.is_empty()}));
    Ok(app_state(settings))
}

#[tauri::command]
fn launcher_status() -> launcher_state::HomeState {
    app_state(load_settings()).launcher
}

/// The `Stable` profile the Larp runtime is launched with: the launcher's
/// single source of truth for the home screen and the launch contract.
#[tauri::command]
fn stable_profile() -> Result<larp::Profile, String> {
    larp::profile(&local_root(), &load_settings())
}

/// The Trophées page: the catalogue, the newest readable save (or `slot`),
/// and the profile's persistent registry. Read-only for the game save.
#[tauri::command(async)]
fn trophies_view(app: tauri::AppHandle, slot: Option<String>) -> Result<trophies::TrophiesView, String> {
    let settings = load_settings();
    let data_dir = trophies_data_dir(&settings);
    if data_dir.is_dir() {
        trophies::watch(app, data_dir.clone());
    }
    Ok(trophies::view(&data_dir, &local_root(), slot.as_deref(), true))
}

fn trophies_data_dir(settings: &Settings) -> PathBuf {
    save_data_dir(settings)
}

#[tauri::command(async)]
fn home_trophies(app: tauri::AppHandle) -> trophies::TrophiesView {
    let data_dir = trophies_data_dir(&load_settings());
    if data_dir.is_dir() {
        trophies::watch(app, data_dir.clone());
    }
    trophies::view(&data_dir, &local_root(), None, false)
}

#[tauri::command(async)]
fn load_state() -> AppState {
    let settings = effective_settings(&load_settings(), false).0;
    let mut state = app_state(settings);
    // `MZZ_PAGE` is the reliable entry point for a shortcut or an installer
    // launch; `--page=` remains for a hand-started process.
    state.pending_page = std::env::var("MZZ_PAGE")
        .ok()
        .and_then(|value| page_name(&value))
        .or_else(|| PENDING_PAGE.lock().ok().and_then(|mut pending| pending.take()));
    state
}

// This handle only belongs to a renderer started by this launcher instance.
static RT_SESSION: Mutex<Option<(u32, String, PathBuf)>> = Mutex::new(None);

fn observed_rt(text: &str) -> Option<bool> {
    text.lines().rev().find_map(|line| {
        if line.contains("host ray tracing: on,") { Some(true) }
        else if line.contains("host ray tracing: off,") { Some(false) }
        else { None }
    })
}

fn live_larp_rt(runtime: &str) -> Option<bool> {
    let (pid, path, log) = RT_SESSION.lock().ok()?.clone()?;
    if pid != LAST_GAME_PID.load(Ordering::SeqCst) || !path.eq_ignore_ascii_case(runtime) || !process_alive(pid) {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(log).ok()?.take(512 * 1024).read_to_end(&mut bytes).ok()?;
    observed_rt(&String::from_utf8_lossy(&bytes))
}

#[test]
fn rt_requires_a_device_verdict() {
    assert_eq!(observed_rt("host ray tracing: the device's ray-tracing tier tier=1.2"), None);
    assert_eq!(observed_rt("host ray tracing: on, the triangles"), Some(true));
    assert_eq!(observed_rt("host ray tracing: on, ok\nhost ray tracing: off, failed"), Some(false));
}

fn effective_runtime_rt(settings: &Settings) -> Option<bool> {
    if larp::selected(settings) {
        let profile = larp::profile_snapshot(&local_root(), settings).ok()?;
        if larp::Kind::of(Path::new(&profile.runtime)) == larp::Kind::Vodka {
            return match profile.rt.as_str() {
                "hardware" => Some(true),
                "off" => Some(false),
                _ => None,
            };
        }
        return live_larp_rt(&settings.runtime_path);
    } else if darner::selected(settings) {
        return match effective_settings(settings, false).0.ray_tracing.as_str() {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        };
    }
    None
}

#[derive(Serialize)]
struct RuntimeUiState {
    path: String,
    profile: String,
    profiles: Vec<String>,
    rt: Option<bool>,
    nvidia_rtx: bool,
    stamp: Option<(u64, u128)>,
}

#[tauri::command(async)]
fn runtime_ui_state() -> RuntimeUiState {
    let settings = load_settings();
    RuntimeUiState {
        profiles: list_profiles(),
        rt: effective_runtime_rt(&settings),
        nvidia_rtx: monitors::nvidia_rtx_detected(),
        stamp: fs::metadata(&settings.runtime_path).ok().and_then(|info| {
            let modified = info.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis();
            Some((info.len(), modified))
        }),
        path: settings.runtime_path,
        profile: settings.profile,
    }
}

fn app_state(mut settings: Settings) -> AppState {
    let runtime_monitor = larp::profile_snapshot(&local_root(), &settings).ok()
        .and_then(|profile| runtime_monitor_override(&settings, &profile));
    if let Some(id) = runtime_monitor {
        settings.monitor = id;
    }
    let portable = portable_root();
    let game = detect_game(&settings.game_dir);
    let mut runtime = detect_runtime(&settings.runtime_path);
    if let Err(message) = integration::check_runtime_pin(&runtime, &settings.runtime_sha, portable.as_deref()) {
        runtime.valid = false;
        runtime.message = message;
    }
    let root = data_root(&settings);
    let cache = cache_root(&settings);
    // Native preparation does not consume Darner receipts.
    let larp = larp::selected(&settings);
    let cache_ready = !larp
        && cache.join("preparation.json").is_file()
        && cache.join("cache").is_dir()
        && (!darner::selected(&settings) || host_pipeline_library(&settings).is_some());
    let cache_verified = !larp && cache_ready && read_preparation_receipt(&cache).is_some_and(|receipt| {
        receipt.status.evidence.verified
            && cache_identity_matches(&receipt, &cache, &settings)
            && artifacts_fit(&receipt.artifacts, &preparation_artifacts(&cache)) == ArtifactFit::Same
            && fingerprints_match(&cache, &receipt.fingerprints, &receipt.artifacts)
    });
    let cache_sha = if larp {
        String::new()
    } else {
        cache.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
    };
    let running = any_game_running();
    let preparing = preload_status().state == "running";
    let mut launcher = launcher_state::compute(
        game.valid,
        runtime.valid,
        cache_ready,
        cache_verified,
        running,
        preparing,
        cache_sha,
        launcher_state::now_iso(),
    );
    if larp && launcher.phase == launcher_state::Phase::CacheMissing {
        launcher.phase = launcher_state::Phase::RuntimeManaged;
        launcher.next_action = launcher.phase.next_action().into();
        launcher.message = "Le runtime gère la préparation des shaders et pipelines.".into();
    }
    let _ = launcher_state::write(&root.join("launcher-state.json"), &launcher);
    let runtime_rt = effective_runtime_rt(&settings);
    AppState {
        version: env!("CARGO_PKG_VERSION").to_string(),
        public_version: PUBLIC_VERSION.to_string(),
        generation: GENERATION,
        game,
        runtime,
        data_root: root.display().to_string(),
        config_path: root.join("victory.toml").display().to_string(),
        profiles: list_profiles(),
        portable_install: portable.is_some(),
        launcher,
        pending_page: None,
        runtime_rt,
        native_monitor_sync: selected_runtime_syncs_monitor(&settings),
        settings,
        settings_conflicts: Vec::new(),
    }
}

fn settings_runtime_pin(old: &Settings, new: &Settings, runtime: &Detection, register: bool) -> Result<String, String> {
    if !register && old.runtime_path == new.runtime_path {
        return Ok(old.runtime_sha.clone());
    }
    if !runtime.valid || runtime.sha256.is_empty() {
        return Err(runtime.message.clone());
    }
    if register && !new.runtime_sha.eq_ignore_ascii_case(&runtime.sha256) {
        return Err("Le runtime a changé depuis sa sélection. Sélectionnez-le à nouveau.".into());
    }
    Ok(runtime.sha256.clone())
}

/// Saves the launcher's own settings for the Larp runtime. The launch values
/// stay in `profiles/stable.json`: only what the launcher owns here — the
/// monitor, the folders, the display name — is written back.
/// Parks a runtime or brings it back. Nothing is deleted: the files stay where
/// they are, the entry stays on the Runtimes page, and only the launch gate
/// changes.
#[tauri::command]
fn set_runtime_disabled(path: String, disabled: bool) -> Result<AppState, String> {
    if any_game_running() {
        return Err("Ferme le jeu avant de changer l’état d’un runtime.".into());
    }
    let mut settings = load_settings();
    settings.disabled_runtimes.retain(|known| !known.eq_ignore_ascii_case(&path));
    if disabled {
        if settings.runtime_path.eq_ignore_ascii_case(&path) {
            return Err("Sélectionne d’abord un autre runtime avant de désactiver celui-ci.".into());
        }
        if !Path::new(&path).is_file() {
            return Err("Runtime introuvable.".into());
        }
        settings.disabled_runtimes.push(path);
    }
    save_settings_file(&settings)?;
    Ok(app_state(load_settings()))
}

fn save_larp_settings(mut settings: Settings, old: Settings) -> Result<AppState, String> {
    if old.disabled_runtimes.iter().any(|path| path.eq_ignore_ascii_case(&settings.runtime_path)) {
        return Err(DISABLED_RUNTIME.into());
    }
    if settings.runtime_path != old.runtime_path && any_game_running() {
        return Err("Attendez la fin du jeu avant de changer de runtime.".into());
    }
    let runtime = detect_runtime(&settings.runtime_path);
    if !runtime.valid {
        return Err(runtime.message);
    }
    settings.runtime_sha = runtime.sha256;
    let old_renderer = larp::selected(&old);
    settings.registered_renderers = old.registered_renderers;
    if old_renderer && !old.runtime_sha.is_empty() {
        settings.registered_renderers.insert(old.runtime_path.clone(), old.runtime_sha.clone());
    }
    settings.registered_renderers.insert(settings.runtime_path.clone(), settings.runtime_sha.clone());
    // The page toggles parked runtimes through `set_runtime_disabled` only, so
    // a form save must never resurrect a runtime the user disabled.
    settings.disabled_runtimes = old.disabled_runtimes;
    settings.profile = if settings.runtime_path.eq_ignore_ascii_case(&old.runtime_path) {
        old.profile
    } else {
        "stable".into()
    };
    settings.schema_version = SCHEMA_VERSION;
    save_settings_file(&settings)?;
    Ok(app_state(settings))
}

#[tauri::command]
fn save_settings(settings: Settings, register_runtime: Option<bool>, edited_fields: Option<Vec<String>>) -> Result<AppState, String> {
    let _guard = integration::TASK.lock().map_err(|e| e.to_string())?;
    let old = load_settings();
    let mut settings = settings;
    // The dedicated monitor picker owns the selection, including while disconnected.
    if (moonshot::selected(&old) || continued::selected(&old)) && settings.runtime_path == old.runtime_path {
        settings.monitor = old.monitor.clone();
        settings.monitor_device = if old.monitor_device.is_empty() {
            monitors::device_for(&old.monitor)
        } else { old.monitor_device.clone() };
    }
    if larp::selected(&settings) {
        return save_larp_settings(settings, old);
    }
    let requested = settings.runtime_path.clone();
    integration::resolve_portable(&mut settings);
    if let Some(runtime) = darner::official(&settings) {
        if Path::new(&settings.runtime_path) != runtime.path {
            return Err("VI Mzz Engine Darner est le runtime officiel de cette installation.".into());
        }
        if any_game_running() || preload_status().state == "running" {
            return Err("Utilisez F1 ou les réglages directs pendant la session Darner.".into());
        }
        settings.profile = "stable".into();
    }
    let register = register_runtime.unwrap_or(false);
    if register && requested != settings.runtime_path {
        return Err("Cette candidate utilise son runtime fixe. Sélectionnez un runtime externe dans le launcher officiel.".into());
    }
    if settings.runtime_path != old.runtime_path && (any_game_running() || preload_status().state == "running") {
        return Err("Attendez la fin du jeu ou du préchargement avant de changer de runtime.".into());
    }
    // A value the launcher did not touch keeps what F1 wrote; only a field
    // the user really changed here wins over the runtime.
    let (from_f1, _, _) = f1_changes(&old);
    let mut conflicts = Vec::new();
    macro_rules! keep_f1 {
        ($field:ident) => {
            let edited = edited_fields.as_ref().map_or(settings.$field != old.$field, |fields| {
                fields.iter().any(|field| field == stringify!($field))
            });
            if !edited {
                settings.$field = from_f1.$field.clone();
            } else if old.$field != from_f1.$field && settings.$field != from_f1.$field {
                conflicts.push(stringify!($field));
            }
        };
    }
    keep_f1!(console);
    keep_f1!(dlss);
    keep_f1!(s_res);
    keep_f1!(dlss_model);
    keep_f1!(framegen);
    keep_f1!(ray_tracing);
    keep_f1!(fps_cap);
    keep_f1!(fullscreen);
    keep_f1!(relay);
    keep_f1!(card_steps);
    keep_f1!(thin);
    keep_f1!(texture_no_wait);
    keep_f1!(join_parts);
    keep_f1!(submit_frames);
    keep_f1!(ambient);
    keep_f1!(ambient_specular);
    keep_f1!(ambient_air);
    keep_f1!(water_light);
    let runtime = detect_runtime(&settings.runtime_path);
    settings.runtime_sha = settings_runtime_pin(&old, &settings, &runtime, register)?;
    validate_prepared_runtime(&settings)?;
    if darner::selected(&settings) && !darner::selected(&old) && !f1_path(&settings).is_file() {
        darner::initialize(&mut settings);
    }
    settings.schema_version = SCHEMA_VERSION;
    let root = data_root(&settings);
    if root != data_root(&old) {
        settings.profile = "stable".into();
    }
    fs::create_dir_all(save_data_dir(&settings)).map_err(|e| e.to_string())?;
    fs::create_dir_all(cache_root(&settings).join("cache")).map_err(|e| e.to_string())?;
    if darner::official(&settings).is_some() {
        let native = parse_f1(&settings);
        apply_f1(&mut settings, &native);
        save_f1_snapshot(&settings, &native);
        settings.f1_profile.clear();
        save_settings_file(&settings)?;
        return Ok(app_state(settings));
    }
    write_victory_toml(&root, &settings)?;
    let mut menu = render_menu(&root, &settings);
    runtime_options::change_runtime(&old, &settings, &mut menu)?;
    write_f1(&settings, &menu)?;
    save_f1_snapshot(&settings, &menu);
    settings.f1_profile.clear();
    save_settings_file(&settings)?;
    let mut state = app_state(settings);
    state.settings_conflicts = conflicts;
    Ok(state)
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct LastSession {
    runtime_path: String,
    runtime_name: String,
    profile: String,
    log: String,
    started_unix: u64,
}

fn last_session_path(root: &Path) -> PathBuf {
    root.join("last-session.json")
}

fn write_last_session(root: &Path, settings: &Settings, log: &Path) {
    let session = LastSession {
        runtime_path: settings.runtime_path.clone(),
        runtime_name: state_runtime_name(settings),
        profile: settings.profile.clone(),
        log: log.display().to_string(),
        started_unix: SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
    };
    if let Ok(bytes) = serde_json::to_vec_pretty(&session) {
        let _ = atomic_write(&last_session_path(root), &bytes);
    }
}

#[derive(Clone, Debug, Serialize)]
struct SessionStats {
    log: String,
    kind: &'static str,
    modified: u64,
    frames: Option<u64>,
    median_ms: Option<f64>,
    p95_ms: Option<f64>,
    p99_ms: Option<f64>,
    longest_ms: Option<f64>,
    over_50: Option<u64>,
    over_100: Option<u64>,
    fps_median: Option<f64>,
    committed_mb: Option<u64>,
    card_used_mb: Option<u64>,
    card_budget_mb: Option<u64>,
    shared_mb: Option<u64>,
    present_attempts: Option<u64>,
    present_refused: Option<u64>,
    runtime_path: String,
    runtime_name: String,
    profile: String,
    launched_unix: u64,
}

fn between<'a>(line: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let rest = line.split_once(start)?.1;
    Some(rest.split_once(end).map(|(value, _)| value).unwrap_or(rest))
}

fn leading_number(value: &str) -> Option<f64> {
    let token = value.trim_start().split_whitespace().next()?;
    token.trim_end_matches(|c: char| !c.is_ascii_digit() && c != '.' && c != '-').parse().ok()
}

fn number_after(line: &str, marker: &str) -> Option<f64> {
    leading_number(line.split_once(marker)?.1)
}

fn last_matching<'a>(text: &'a str, marker: &str) -> Option<&'a str> {
    text.lines().rev().find(|line| line.contains(marker))
}

fn parse_session(text: &str, path: &Path) -> SessionStats {
    let frame_line = last_matching(text, "frame times:");
    let frames = frame_line
        .and_then(|line| between(line, "frame times:", " frames"))
        .and_then(|value| value.trim().split_whitespace().next()?.parse().ok());
    let median = frame_line.and_then(|line| between(line, "median ", " ms")).and_then(|value| value.trim().parse().ok());
    let p95 = frame_line.and_then(|line| between(line, "p95 ", ",")).and_then(|value| value.trim().parse().ok());
    let p99 = frame_line.and_then(|line| between(line, "p99 ", ",")).and_then(|value| value.trim().parse().ok());
    let longest = frame_line.and_then(|line| between(line, "longest ", ";")).and_then(|value| value.trim().parse().ok());
    let over_50 = frame_line.and_then(|line| {
        let before = line.split("over 50 ms").next()?;
        before.trim_end_matches(|c: char| c == ' ' || c == ',' || c == ';')
            .split_whitespace().last()?.parse().ok()
    });
    let over_100 = frame_line.and_then(|line| line.split("over 100 ms").next())
        .and_then(|before| before.trim_end_matches(|c: char| c == ' ' || c == ',' || c == ';').split_whitespace().last())
        .and_then(|value| value.parse().ok());
    let memory_line = last_matching(text, "memory now:");
    let committed = memory_line.and_then(|line| number_after(line, "committed ")).map(|v| v as u64);
    let card_used = memory_line.and_then(|line| {
        let rest = line.split("the card's own ").nth(1)?;
        rest.split_whitespace().next()?.parse().ok()
    });
    let card_budget = memory_line.and_then(|line| {
        let rest = line.split("a budget of ").nth(1)?;
        rest.split_whitespace().next()?.parse().ok()
    });
    let shared = memory_line.and_then(|line| {
        let rest = line.split("shared with the card ").nth(1)?;
        rest.split_whitespace().next()?.parse().ok()
    });
    let present_line = last_matching(text, "present budget:");
    let attempts = present_line
        .and_then(|line| line.split("attempts=").nth(1))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|value| value.parse().ok());
    let refused = present_line
        .and_then(|line| line.split("refused_attempts=").nth(1))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|value| value.parse().ok());
    let modified = fs::metadata(path).and_then(|m| m.modified()).ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    SessionStats {
        log: path.display().to_string(),
        kind: session_kind(path),
        modified,
        frames,
        median_ms: median,
        p95_ms: p95,
        p99_ms: p99,
        longest_ms: longest,
        over_50,
        over_100,
        fps_median: median.filter(|value| *value > 0.0).map(|value| 1000.0 / value),
        committed_mb: committed,
        card_used_mb: card_used,
        card_budget_mb: card_budget,
        shared_mb: shared,
        present_attempts: attempts,
        present_refused: refused,
        runtime_path: String::new(),
        runtime_name: String::new(),
        profile: String::new(),
        launched_unix: 0,
    }
}

fn session_kind(path: &Path) -> &'static str {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if name.starts_with("preflight-") { return "preflight"; }
    if name.starts_with("preload-") { return "compilation"; }
    if name.starts_with("technical-") || name.starts_with("bench-") { return "technical"; }
    // Runtime logs do not independently confirm an actual gameplay interval.
    "unclassified"
}

#[tauri::command(async)]
fn session_stats(log_path: Option<String>) -> Option<SessionStats> {
    let settings = load_settings();
    let root = data_root(&settings);
    let logs = root.join("logs");
    let mut entries: Vec<(u64, PathBuf)> = fs::read_dir(&logs).ok()?
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_name()?.to_str()?;
            if !name.ends_with(".log") || (!name.starts_with("runtime-") && session_kind(&path) == "unclassified") {
                return None;
            }
            let modified = entry.metadata().ok()?.modified().ok()?
                .duration_since(UNIX_EPOCH).ok()?.as_secs();
            Some((modified, path))
        })
        .collect();
    entries.sort_by_key(|(modified, _)| *modified);
    let path = match log_path {
        Some(path) => PathBuf::from(path),
        None => entries.last()?.1.clone(),
    };
    if path.extension().is_none_or(|value| !value.eq_ignore_ascii_case("log")) { return None; }
    let text = read_log(path.display().to_string(), Some(4000)).ok()?;
    let mut stats = parse_session(&text, &path);
    let recorded: Option<LastSession> = fs::read(last_session_path(&root)).ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok());
    if let Some(recorded) = recorded.filter(|stored| Path::new(&stored.log) == path.as_path()) {
        stats.runtime_path = recorded.runtime_path;
        stats.runtime_name = recorded.runtime_name;
        stats.profile = recorded.profile;
        stats.launched_unix = recorded.started_unix;
    }
    Some(stats)
}

fn state_runtime_name(settings: &Settings) -> String {
    if let Some((manifest, _)) = runtime_manager::managed_manifest(&app_paths(), Path::new(&settings.runtime_path)) {
        if !manifest.name.is_empty() && !manifest.version.is_empty() {
            return crate::runtime_manager::runtime_label(&manifest.name, &manifest.display_version());
        }
    }
    let dir = Path::new(&settings.runtime_path).parent().unwrap_or(Path::new("."));
    let version = runtime_version(dir);
    if !version.is_empty() {
        return version;
    }
    dir.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Mzz Engine".into())
}

#[derive(Clone, Debug, Serialize)]
struct SaveContainer {
    kind: String,
    hash: String,
    version: String,
    files: u64,
    bytes: u64,
    modified: u64,
}

fn tree_stats(path: &Path) -> (u64, u64, u64) {
    let mut files = 0u64;
    let mut bytes = 0u64;
    let mut modified = 0u64;
    let Ok(entries) = fs::read_dir(path) else { return (0, 0, 0) };
    for entry in entries.flatten() {
        let child = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            let (nested_files, nested_bytes, nested_modified) = tree_stats(&child);
            files += nested_files;
            bytes += nested_bytes;
            modified = modified.max(nested_modified);
        } else {
            files += 1;
            bytes += meta.len();
            modified = modified.max(meta.modified().ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs()).unwrap_or(0));
        }
    }
    (files, bytes, modified)
}

fn collect_containers(dir: &Path, depth: u32, out: &mut Vec<SaveContainer>) {
    if depth > 6 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let is_version = name.strip_prefix('v').is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()));
        if is_version {
            let Some(parent_name) = path.parent().and_then(|parent| parent.file_name()).map(|n| n.to_string_lossy().to_string()) else { continue };
            let Some((kind, hash)) = parent_name.split_once('~') else { continue };
            let (files, bytes, modified) = tree_stats(&path);
            out.push(SaveContainer {
                kind: kind.to_string(),
                hash: hash.to_string(),
                version: name.trim_start_matches('v').to_string(),
                files,
                bytes,
                modified,
            });
            continue;
        }
        collect_containers(&path, depth + 1, out);
    }
}

#[tauri::command]
fn save_containers() -> Vec<SaveContainer> {
    let settings = load_settings();
    let Some(profile) = resolve_save_profile(&settings) else { return Vec::new() };
    let root = save_data_dir(&settings).join(profile).join("saves");
    let mut out = Vec::new();
    collect_containers(&root, 0, &mut out);
    out.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.version.cmp(&b.version)));
    out
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
struct ProgressAchievement {
    id: String,
    title: String,
    description: String,
    unlocked: Option<bool>,
    spoiler: bool,
    unlocked_at: Option<String>,
    progress: Option<f64>,
    tier: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
struct ProgressFile {
    schema_version: u32,
    profile: String,
    overall_progress: Option<f64>,
    story_progress: Option<f64>,
    playtime_s: Option<u64>,
    achievements: Vec<ProgressAchievement>,
}

#[derive(Clone, Debug, Serialize)]
struct ProgressStatus {
    available: bool,
    reason: String,
    source: String,
    save_path: String,
    overall_progress: Option<f64>,
    story_progress: Option<f64>,
    playtime_s: Option<u64>,
    achievements: Vec<ProgressAchievement>,
    containers: Vec<SaveContainer>,
}

#[tauri::command(async)]
fn progress_status() -> ProgressStatus {
    let settings = load_settings();
    let save_path = saves_status().path;
    let containers = save_containers();
    if let Some((file, progress)) = read_progress(&settings) {
        return ProgressStatus {
            available: true,
            reason: String::new(),
            source: file.display().to_string(),
            save_path,
            overall_progress: progress.overall_progress,
            story_progress: progress.story_progress,
            playtime_s: progress.playtime_s,
            achievements: progress.achievements,
            containers,
        };
    }
    ProgressStatus {
        available: false,
        reason: "Aucun fichier progress.json produit par le runtime : la progression scénaristique et les succès restent indisponibles.".into(),
        source: String::new(),
        save_path,
        overall_progress: None,
        story_progress: None,
        playtime_s: None,
        achievements: Vec::new(),
        containers,
    }
}

#[derive(Clone, Debug, Serialize)]
struct LogEntry {
    name: String,
    path: String,
    modified: u64,
    bytes: u64,
}

fn log_roots(settings: &Settings) -> [PathBuf; 2] {
    [data_root(settings).join("logs"), local_root().join("qualification-evidence")]
}

#[tauri::command]
fn list_logs() -> Vec<LogEntry> {
    let [logs, evidence] = log_roots(&load_settings());
    let regular = fs::read_dir(logs).into_iter().flatten().flatten().map(|entry| entry.path());
    let sessions = fs::read_dir(evidence).into_iter().flatten().flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path().join("renderer.log"));
    let mut out: Vec<LogEntry> = regular.chain(sessions).filter_map(|path| {
        if path.extension()?.to_str()? != "log" {
            return None;
        }
        let name = if path.file_name()?.to_str()? == "renderer.log" {
            format!("Renderer · {}", path.parent()?.file_name()?.to_str()?)
        } else {
            path.file_name()?.to_str()?.to_owned()
        };
        let meta = fs::metadata(&path).ok()?;
        Some(LogEntry {
            name,
            path: path.display().to_string(),
            modified: meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs(),
            bytes: meta.len(),
        })
    }).collect();
    out.sort_by_key(|entry| std::cmp::Reverse(entry.modified));
    out
}

#[tauri::command]
fn read_log(path: String, tail: Option<u32>) -> Result<String, String> {
    let path = Path::new(&path).canonicalize().map_err(|e| e.to_string())?;
    if path.extension().and_then(|extension| extension.to_str()) != Some("log")
        || !log_roots(&load_settings()).iter().any(|root| {
            root.canonicalize().is_ok_and(|root| path.starts_with(root))
        })
    {
        return Err("Ce journal n’appartient pas au dossier du launcher.".into());
    }
    let mut file = fs::File::open(&path).map_err(|e| e.to_string())?;
    let length = file.metadata().map_err(|e| e.to_string())?.len();
    let window = 512 * 1024u64;
    let start = length.saturating_sub(window);
    file.seek(SeekFrom::Start(start)).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&bytes);
    let limit = tail.unwrap_or(500).clamp(1, 2000) as usize;
    let mut lines: Vec<&str> = text.lines().rev().take(limit).collect();
    lines.reverse();
    Ok(strip_ansi(&lines.join("\n")))
}

#[tauri::command]
fn open_game_folder(settings: Settings) -> Result<(), String> {
    let game = detect_game(&settings.game_dir);
    if !game.valid {
        return Err(game.message);
    }
    open_path(Path::new(&settings.game_dir))
}

#[tauri::command]
fn list_monitors() -> Vec<monitors::MonitorInfo> {
    monitors::list()
}

#[tauri::command]
fn set_preference(field: String, value: String) -> Result<AppState, String> {
    let _guard = integration::TASK.lock().map_err(|e| e.to_string())?;
    let mut settings = load_settings();
    match field.as_str() {
        "language" => {
            if value != "fr" && value != "en" {
                return Err("Langue inconnue.".into());
            }
            settings.language = value;
        }
        "monitor" => {
            if !value.is_empty() && !monitors::list().iter().any(|monitor| monitor.id == value) {
                return Err("Cet écran n’est plus connecté.".into());
            }
            if selected_runtime_syncs_monitor(&settings) && any_game_running() {
                return Err("Utilise le menu du runtime pour changer d’écran pendant le jeu.".into());
            }
            if let Some(path) = larp::profile_snapshot(&local_root(), &settings).ok()
                .and_then(|profile| runtime_monitor_path(&settings, &profile))
            {
                if any_game_running() {
                    return Err("Utilise F10 → Général pour changer d’écran pendant le jeu.".into());
                }
                let text = match fs::read_to_string(&path) {
                    Ok(text) => text,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
                    Err(error) => return Err(error.to_string()),
                };
                let mut lines: Vec<_> = text.lines().filter(|line| !line.starts_with("monitor=")).map(str::to_owned).collect();
                lines.push(format!("monitor={value}"));
                atomic_write(&path, format!("{}\n", lines.join("\n")).as_bytes())?;
            }
            settings.monitor_device = monitors::device_for(&value);
            settings.monitor = value;
        }
        "bg_animation" => {
            settings.bg_animation = if value == "1" { "1".into() } else { "0".into() };
        }
        "bg_interval" => {
            let seconds: u32 = value.parse().map_err(|_| "Durée invalide.".to_string())?;
            if !(5..=600).contains(&seconds) {
                return Err("La durée doit rester entre 5 et 600 secondes.".into());
            }
            settings.bg_interval = seconds.to_string();
        }
        _ => return Err("Préférence inconnue.".into()),
    }
    save_settings_file(&settings)?;
    Ok(app_state(settings))
}

#[tauri::command]
fn detect_game_cmd(path: String) -> Detection { detect_game(&path) }#[tauri::command]
fn detect_runtime_cmd(path: String) -> Detection { detect_runtime(&path) }

/// One runtime build the launcher may select: its folder name, the executable,
/// the version file when the build ships one, and where it was found.
#[derive(Clone, Debug, Serialize)]
struct RuntimeEntry {
    id: String,
    name: String,
    path: String,
    version: String,
    source: String,
    sha256: String,
    build: Option<String>,
    nvidia_rtx: bool,
}

#[derive(Serialize, Deserialize)]
struct PreparedRuntime {
    name: String,
    version: String,
    path: PathBuf,
    sha256: String,
    #[serde(default)]
    cache_sha: Option<String>,
}

fn read_prepared_runtime(file: &Path) -> Option<PreparedRuntime> {
    let runtime: PreparedRuntime = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    let root = runtime.path.parent()?;
    let keyed = file.file_stem()?.to_str()?;
    if runtime.sha256.len() != 64 || !runtime.sha256.bytes().all(|c| c.is_ascii_hexdigit())
        || !keyed.eq_ignore_ascii_case(&runtime.sha256)
        || !runtime.path.is_absolute()
        || !matches!(runtime.path.file_name()?.to_str()?, "victory.exe" | "darner.exe" | "VI Mzz Engine.exe")
        || !runtime.path.is_file()
        || !root.join("preload-inputs.json").is_file()
        || runtime.cache_sha.as_ref().is_some_and(|sha| sha.len() != 64 || !sha.bytes().all(|c| c.is_ascii_hexdigit()))
    {
        return None;
    }
    Some(runtime)
}

fn prepared_runtime(portable: &Path, settings: &Settings) -> Option<PreparedRuntime> {
    let hash = &settings.runtime_sha;
    if hash.len() != 64 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let file = prepared_receipt(portable, hash);
    let runtime = read_prepared_runtime(&file)?;
    (runtime.path == Path::new(&settings.runtime_path)).then_some(runtime)
}

fn prepared_receipt(portable: &Path, hash: &str) -> PathBuf {
    portable.join("runtimes").join(format!("{hash}.json"))
}

fn validate_prepared_runtime(settings: &Settings) -> Result<(), String> {
    let Some(portable) = portable_root().filter(|root| !integration::fixed_runtime(root)) else { return Ok(()) };
    let by_path = Path::new(&settings.runtime_path).parent().is_some_and(|root| root.join("preload-inputs.json").is_file());
    let hash = &settings.runtime_sha;
    let by_pin = hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit())
        && prepared_receipt(&portable, hash).is_file();
    if (by_path || by_pin) && prepared_runtime(&portable, settings).is_none() {
        return Err("Manifeste absent ou incompatible : les données de ce candidat restent isolées.".into());
    }
    Ok(())
}

fn runtime_version(dir: &Path) -> String {
    for name in ["VERSION.txt", "version.txt"] {
        let Ok(text) = fs::read_to_string(dir.join(name)) else { continue };
        if let Some(line) = text.lines().map(str::trim).find(|line| !line.is_empty()) {
            return line.to_string();
        }
    }
    String::new()
}

/// `VODKA-BUILD-ID:<id>;` as the binary embeds it for its launcher to
/// check; read only for display, never as an identity.
fn runtime_build_id(path: &Path) -> Option<String> {
    const MARKER: &[u8] = b"VODKA-BUILD-ID:";
    if !fs::metadata(path).is_ok_and(|info| info.len() <= 64 * 1024 * 1024) {
        return None;
    }
    let binary = fs::read(path).ok()?;
    binary.split(|byte| *byte == b';').find_map(|part| {
        let start = part.windows(MARKER.len()).position(|window| window == MARKER)?;
        let marker = part.get(start + MARKER.len()..)?;
        (marker.len() <= 64 && !marker.is_empty() && marker.iter().all(|byte|
            byte.is_ascii_alphanumeric() || *byte == b'-'
        )).then(|| String::from_utf8_lossy(marker).into_owned())
    })
}

fn describe_local_runtime(entry: &mut RuntimeEntry) {
    let path = Path::new(&entry.path);
    let Some(dir) = path.parent() else { return };
    let Some(file) = path.file_name().and_then(|part| part.to_str()) else { return };
    if !larp::RUNTIME_NAMES.iter().any(|name| file.eq_ignore_ascii_case(name)) {
        return;
    }
    if let Some(build) = runtime_build_id(path) {
        entry.build = Some(build);
    }
    // A runtime the launcher installed declares its own identity: the
    // compatibility layer its folder carries never renames it, and the
    // revision its manifest names comes with the version.
    let declared = runtime_manager::managed_manifest(&app_paths(), path)
        .map(|(manifest, _)| manifest)
        .filter(|manifest| !manifest.name.is_empty());
    if let Some(manifest) = declared {
        // Both read the whole manifest: taken before `name` moves out.
        let version = manifest.display_version();
        // The build line names this package, not the layer it was compiled
        // against: `-vodka072` never reaches the interface.
        let build = manifest.display_build();
        entry.name = manifest.name;
        if !manifest.version.is_empty() {
            entry.version = version;
        }
        entry.build = Some(build);
        return;
    }
    if file.eq_ignore_ascii_case("vodka.exe") || larp::Kind::of(path) == larp::Kind::Vodka {
        entry.name = "VODKA".into();
        if let Ok(readme) = fs::read_to_string(dir.join("README.md")) {
            entry.nvidia_rtx = readme.contains("NVIDIA GeForce RTX") && readme.contains("tested on NVIDIA only");
        }
        if entry.version.is_empty() {
            entry.version = fs::read_to_string(dir.join("CHANGELOG.md")).ok()
                .and_then(|changelog| {
                    changelog.lines().find_map(|line| {
                        let version = line.strip_prefix("## ")?.split_whitespace().next()?;
                        let parts: Vec<_> = version.split('.').collect();
                        (parts.len() == 3 && parts.iter().all(|part|
                            !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())
                        )).then(|| version.to_owned())
                    })
                }).unwrap_or_default();
        }
        // Display metadata only. Verification remains tied to the stored SHA.
        if fs::metadata(path).is_ok_and(|info| info.len() <= 64 * 1024 * 1024) {
            if let Ok(binary) = fs::read(path) {
                if binary.len() == 27_324_416 {
                    let sha = hex::encode(Sha256::digest(&binary));
                    if sha == larp::MZZ_VODKA_REV1_SHA {
                        entry.name = "Mzz Vodka Fix 0.6.3 rev.1".into();
                        entry.version = "0.6.3".into();
                        entry.sha256 = sha;
                    }
                }
            }
        }
    } else if (file.eq_ignore_ascii_case("larp.exe") || dir.join("larp.exe").is_file())
        && (entry.name.eq_ignore_ascii_case("bin") || entry.name.eq_ignore_ascii_case("larp"))
    {
        entry.name = "LARP".into();
    }
}

fn scan_runtimes(root: &Path, source: &str, out: &mut Vec<RuntimeEntry>) {
    let Ok(entries) = fs::read_dir(root) else { return };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let exe = if source == "candidates" {
            dir.join("runtime").join("victory.exe")
        } else {
            dir.join("victory.exe")
        };
        if !exe.is_file() {
            continue;
        }
        out.push(RuntimeEntry {
            id: dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            name: dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            path: exe.display().to_string(),
            version: runtime_version(&dir),
            source: source.to_string(),
            sha256: String::new(),
            build: None,
            nvidia_rtx: false,
        });
    }
}

/// Runtimes the launcher can offer: the ones under `<data>/runtimes`, the
/// versions sitting beside the installed launcher (`candidates/`), and the one
/// already recorded in the settings even if it lives elsewhere. Read only: no
/// hash is computed here, `detect_runtime` does that when asked.
#[tauri::command(async)]
fn list_runtimes() -> Vec<RuntimeEntry> {
    let settings = load_settings();
    let mut out = Vec::new();
    if let Some(runtime) = darner::official(&settings) {
        out.push(RuntimeEntry {
            id: runtime.sha256.clone(), name: runtime.name, version: runtime.version, path: runtime.path.display().to_string(),
            source: "managed".into(), sha256: runtime.sha256, build: None, nvidia_rtx: false,
        });
    }
    // Managed runtimes live in the versioned store, not in the old portable
    // `runtime/victory.exe` layout. They are the ones the bootstrap installs.
    for record in runtime_manager::inventory(&app_paths(), &settings.runtime_path, &settings.runtime_sha) {
        if record.managed {
            out.push(RuntimeEntry {
                id: record.id,
                name: record.name,
                path: record.path,
                version: record.version,
                source: "managed".into(),
                sha256: record.sha256,
                build: None,
                nvidia_rtx: false,
                });
        }
    }
    let managed = local_root().join("runtimes");
    scan_runtimes(&managed, "managed", &mut out);
    if let Some(portable) = portable_root().filter(|root| !integration::fixed_runtime(root)) {
        let directory = portable.join("runtimes");
        if let Ok(files) = fs::read_dir(directory) {
            for file in files.flatten().map(|entry| entry.path())
                .filter(|file| file.extension().is_some_and(|extension| extension == "json"))
            {
                if let Some(runtime) = read_prepared_runtime(&file) {
                    out.push(RuntimeEntry { id: runtime.sha256.clone(), name: runtime.name, version: runtime.version,
                        path: runtime.path.display().to_string(), source: "managed".into(),
                        sha256: runtime.sha256.clone(), build: None, nvidia_rtx: false });
                }
            }
        }
    }
    if let Some(parent) = portable_root().as_deref().and_then(Path::parent) {
        scan_runtimes(&parent.join("launcher-design").join("candidates"), "candidates", &mut out);
        if parent.file_name().is_some_and(|name| name.eq_ignore_ascii_case("candidates")) {
            scan_runtimes(parent, "candidates", &mut out);
        }
    }
    for (path, sha) in &settings.registered_renderers {
        let file = Path::new(path);
        if !file.is_file() || !larp::is_runtime_name(file.file_name().and_then(|n| n.to_str()).unwrap_or_default()) {
            continue;
        }
        let dir = file.parent().unwrap_or(Path::new("."));
        out.push(RuntimeEntry {
            id: sha.clone(),
            name: dir.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy().into(),
            version: runtime_version(dir),
            path: path.clone(),
            source: "recorded".into(),
            sha256: sha.clone(),
            build: None,
            nvidia_rtx: false,
        });
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|entry| seen.insert(entry.path.to_ascii_lowercase()));
    if !settings.runtime_path.is_empty()
        && !out.iter().any(|entry| Path::new(&entry.path) == Path::new(&settings.runtime_path))
    {
        let path = PathBuf::from(&settings.runtime_path);
        let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let name = if dir.file_name().is_some_and(|name| name.eq_ignore_ascii_case("runtime") || name.eq_ignore_ascii_case("bin")) {
            dir.parent().and_then(Path::file_name).map(|name| name.to_string_lossy().into_owned())
        } else {
            dir.file_name().map(|name| name.to_string_lossy().into_owned())
        }
        .unwrap_or_else(|| "runtime".into());
        out.push(RuntimeEntry {
            id: "current".into(),
            name,
            path: settings.runtime_path.clone(),
            version: runtime_version(&dir),
            source: "recorded".into(),
            sha256: settings.runtime_sha.clone(),
            build: None,
            nvidia_rtx: false,
        });
    }
    // Parked runtimes stay visible: the user disables a runtime instead of
    // deleting it, and must be able to bring it back from the same page.
    for path in &settings.disabled_runtimes {
        let file = PathBuf::from(path);
        if !file.is_file() || out.iter().any(|entry| Path::new(&entry.path) == file) {
            continue;
        }
        let dir = file.parent().unwrap_or(Path::new("."));
        let folder = if dir.file_name().is_some_and(|name| name.eq_ignore_ascii_case("bin")) {
            dir.parent().unwrap_or(dir)
        } else {
            dir
        };
        let name = folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "runtime".into());
        out.push(RuntimeEntry {
            id: format!("disabled-{name}"),
            name,
            path: path.clone(),
            version: runtime_version(dir),
            source: "disabled".into(),
            sha256: String::new(),
            build: None,
            nvidia_rtx: false,
        });
    }
    for entry in &mut out {
        describe_local_runtime(entry);
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

#[tauri::command]
fn pick_game_folder() -> Option<String> {
    rfd::FileDialog::new().set_title("Dossier de GTA VI (game_scarlett_master.exe)").pick_folder().map(|p| p.display().to_string())
}


#[tauri::command]
fn pick_folder() -> Option<String> {
    rfd::FileDialog::new().pick_folder().map(|p| p.display().to_string())
}

/// The engine package the user chooses to install. The launcher copies it into
/// the selected game folder; it is never launched from its source folder.
#[tauri::command]
fn pick_runtime_file() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Choisir VI Mzz Engine.exe")
        .add_filter("VI Mzz Engine.exe", &["exe"])
        .pick_file()
        .map(|p| p.display().to_string())
}



#[tauri::command(async)]
fn cache_status() -> PathStatus {
    let root = cache_root(&load_settings());
    let mut status = path_status_at(&root.join("cache"), &root, "cache-");
    status.book_merged = root.join("book-merge.json").is_file();
    status
}

#[tauri::command(async)]
fn cache_candidates() -> Vec<cache_adopt::CacheCandidate> {
    cache_adopt::candidates(&load_settings())
}

#[tauri::command]
fn adopt_cache(source: String, book_only: Option<bool>) -> Result<PathStatus, String> {
    cache_adopt::adopt(&load_settings(), &source, book_only.unwrap_or(false))
}

fn rotate_portable_cache(root: &Path) -> Result<Option<PathBuf>, String> {
    let root = fs::canonicalize(root).map_err(|e| e.to_string())?;
    let cache = root.join("cache");
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    if fs::canonicalize(&cache).map_err(|e| e.to_string())? != cache {
        return Err("Le cache ne se trouve pas directement dans le dossier portable.".into());
    }
    let first_entry = fs::read_dir(&cache)
        .map_err(|e| e.to_string())?
        .next()
        .transpose()
        .map_err(|e| e.to_string())?;
    if first_entry.is_none() {
        return Ok(None);
    }
    let backups = root.join("backups");
    fs::create_dir_all(&backups).map_err(|e| e.to_string())?;
    if fs::canonicalize(&backups).map_err(|e| e.to_string())? != backups {
        return Err("Les sauvegardes du cache doivent rester dans le dossier portable.".into());
    }
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?;
    let archive = backups.join(format!("cache-{}-{:09}", stamp.as_secs(), stamp.subsec_nanos()));
    fs::rename(&cache, &archive).map_err(|e| format!("Impossible d’archiver le cache : {e}"))?;
    if let Err(error) = fs::create_dir(&cache) {
        if let Err(rollback) = fs::rename(&archive, &cache) {
            return Err(format!("Cache conservé sous {}. Recréation : {error}. Rétablissement : {rollback}.", archive.display()));
        }
        return Err(format!("Cache rétabli après un échec de recréation : {error}"));
    }
    Ok(Some(archive))
}

fn rotate_runtime_cache(settings: &Settings) -> Result<Option<PathBuf>, String> {
    let root = cache_root(settings);
    let boundary = portable_root().ok_or("Le nettoyage est réservé au dossier portable.")?;
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    if !fs::canonicalize(&root).map_err(|e| e.to_string())?
        .starts_with(fs::canonicalize(boundary).map_err(|e| e.to_string())?)
    {
        return Err("Le cache se trouve hors de son dossier autorisé.".into());
    }
    rotate_portable_cache(&root)
}

#[tauri::command]
fn clear_portable_cache() -> Result<Option<String>, String> {
    let _guard = integration::TASK.lock().map_err(|e| e.to_string())?;
    if any_game_running() || preload_status().state == "running" {
        return Err("Fermez le jeu et attendez la fin du préchargement avant de vider le cache.".into());
    }
    rotate_runtime_cache(&load_settings()).map(|archive| archive.map(|path| path.display().to_string()))
}

#[tauri::command]
fn backup_cache() -> Result<String, String> {
    let root = cache_root(&load_settings());
    let src = root.join("cache");
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let dest = root.join("backups").join(format!("cache-{stamp}"));
    copy_dir(&src, &dest)?;
    Ok(dest.display().to_string())
}

#[tauri::command]
fn restore_cache() -> Result<String, String> {
    let root = cache_root(&load_settings());
    let Some(src) = latest_backup_at(&root, "cache-") else { return Err("Aucune sauvegarde de cache.".into()); };
    let dest = root.join("cache");
    copy_dir(&src, &dest)?;
    Ok(src.display().to_string())
}

#[tauri::command]
fn open_cache() -> Result<(), String> {
    let path = cache_root(&load_settings()).join("cache");
    fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    open_path(&path)
}

#[tauri::command(async)]
fn saves_status() -> PathStatus {
    let settings = load_settings();
    let root = save_data_dir(&settings);
    match resolve_save_profile(&settings) {
        Some(profile) => path_status(&root.join(profile).join("saves"), "saves-"),
        None => PathStatus {
            book_merged: false,
            path: root.display().to_string(), exists: false, files: 0, bytes: 0, modified: 0,
            backups: list_save_backups().len() as u64,
        },
    }
}

fn read_progress(settings: &Settings) -> Option<(PathBuf, ProgressFile)> {
    let profile = resolve_save_profile(settings)?;
    let file = save_data_dir(settings).join(&profile).join("progress.json");
    let metadata = fs::symlink_metadata(&file).ok()?;
    if !metadata.file_type().is_file() || metadata.len() > 1024 * 1024 { return None; }
    let bytes = fs::read(&file).ok()?;
    let progress: ProgressFile = serde_json::from_slice(&bytes).ok()?;
    let mut ids = std::collections::HashSet::new();
    let percent = |value: Option<f64>| value.is_none_or(|value| (0.0..=100.0).contains(&value));
    if progress.schema_version != 1 || progress.profile != profile
        || !percent(progress.overall_progress) || !percent(progress.story_progress)
        || progress.achievements.iter().any(|item| item.id.is_empty() || item.title.is_empty()
            || !ids.insert(&item.id) || !percent(item.progress))
        || (progress.overall_progress.is_none() && progress.story_progress.is_none()
            && progress.playtime_s.is_none() && progress.achievements.is_empty())
    {
        return None;
    }
    Some((file, progress))
}

fn save_operation_lock() -> Result<std::sync::MutexGuard<'static, ()>, String> {
    let guard = integration::TASK.lock().map_err(|e| e.to_string())?;
    if any_game_running() || preload_status().state == "running" {
        return Err("save_operation_active".into());
    }
    Ok(guard)
}

fn save_staging_path(target: &Path, label: &str) -> Result<PathBuf, String> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos();
    Ok(target.with_file_name(format!(".mzz-{label}-{stamp}")))
}

fn publish_save_tree(staging: &Path, dest: &Path) -> Result<(), String> {
    let previous = if dest.exists() {
        let archive = save_staging_path(dest, "previous-save")?;
        fs::rename(dest, &archive).map_err(|e| e.to_string())?;
        Some(archive)
    } else { None };
    if let Err(error) = fs::rename(staging, dest) {
        if let Some(archive) = previous {
            fs::rename(&archive, dest)
                .map_err(|rollback| format!("{error} · {} · {rollback}", archive.display()))?;
        }
        return Err(error.to_string());
    }
    Ok(())
}

fn copy_proven_save(source: &Path, staging: &Path) -> Result<(), String> {
    let original = save_manifest(source)?;
    if original.0 == 0 { return Err("Aucun fichier de sauvegarde à copier.".into()); }
    copy_tree(source, staging)?;
    if save_manifest(staging)? != original || save_manifest(source)? != original {
        return Err("Les empreintes de la copie ne correspondent pas à la sauvegarde source.".into());
    }
    Ok(())
}

fn create_save_backup(settings: &Settings, profile: &str) -> Result<String, String> {
    let source = save_data_dir(settings).join(profile);
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos();
    let dest = data_root(settings).join("backups").join(format!("saves-{stamp}"));
    let staging = save_staging_path(&dest, "backup")?;
    copy_proven_save(&source, &staging)?;
    atomic_write(&staging.join("backup-profile.json"), &serde_json::to_vec(profile).map_err(|e| e.to_string())?)?;
    fs::rename(&staging, &dest).map_err(|e| e.to_string())?;
    Ok(dest.display().to_string())
}

#[derive(Serialize)]
struct SaveBackup {
    name: String,
    profile: Option<String>,
    files: u64,
    bytes: u64,
    modified: u64,
    restorable: bool,
}

fn backup_owner(path: &Path) -> Option<String> {
    fs::read(path.join("backup-profile.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok())
}

#[tauri::command]
fn list_save_backups() -> Vec<SaveBackup> {
    let settings = load_settings();
    let active = resolve_save_profile(&settings);
    let mut backups: Vec<_> = fs::read_dir(data_root(&settings).join("backups")).ok()
        .into_iter().flatten().flatten().filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            if !name.starts_with("saves-") || !entry.file_type().ok()?.is_dir() || !entry.path().join("saves").is_dir() {
                return None;
            }
            let (mut files, mut bytes, mut modified) = tree_stats(&entry.path().join("saves"));
            collect_path_stats(&entry.path().join("storage"), 0, &mut files, &mut bytes, &mut modified);
            let profile = backup_owner(&entry.path());
            let restorable = files > 0 && active.is_some() && (profile.is_none() || profile == active);
            Some(SaveBackup { name, profile, files, bytes, modified, restorable })
        }).collect();
    backups.sort_by_key(|item| (std::cmp::Reverse(item.modified), std::cmp::Reverse(item.name.clone())));
    backups
}

#[tauri::command(async)]
fn backup_saves() -> Result<String, String> {
    let _guard = save_operation_lock()?;
    let settings = load_settings();
    let Some(profile) = resolve_save_profile(&settings) else {
        return Err("Aucune sauvegarde Mzz à copier.".into());
    };
    create_save_backup(&settings, &profile)
}

#[tauri::command(async)]
fn restore_saves(backup: String, confirm_legacy: bool) -> Result<String, String> {
    let _guard = save_operation_lock()?;
    let settings = load_settings();
    let Some(profile) = resolve_save_profile(&settings) else {
        return Err("Aucune sauvegarde Mzz à restaurer.".into());
    };
    if !backup.strip_prefix("saves-").is_some_and(|stamp| !stamp.is_empty() && stamp.bytes().all(|b| b.is_ascii_digit())) {
        return Err("Nom de copie de sauvegarde invalide.".into());
    }
    let backups = data_root(&settings).join("backups");
    let src = backups.join(&backup);
    let canonical = backups.canonicalize().map_err(|e| e.to_string())?;
    if src.canonicalize().map_err(|e| e.to_string())? != canonical.join(&backup) {
        return Err("Cette copie de sauvegarde ne se trouve pas dans le dossier des sauvegardes.".into());
    }
    match backup_owner(&src) {
        Some(owner) if owner == profile => (),
        None if confirm_legacy => (),
        _ => return Err("Le profil de la copie de sauvegarde ne correspond pas au profil actif.".into()),
    }
    let dest = save_data_dir(&settings).join(&profile);
    let staging = save_staging_path(&dest, "restore")?;
    // Archive and verify the current state before publishing any restored data.
    create_save_backup(&settings, &profile)?;
    copy_proven_save(&src, &staging)?;
    let marker = staging.join("backup-profile.json");
    if marker.is_file() { fs::remove_file(marker).map_err(|e| e.to_string())?; }
    publish_save_tree(&staging, &dest)?;
    Ok(src.display().to_string())
}

#[tauri::command(async)]
fn export_saves() -> Result<String, String> {
    let _guard = save_operation_lock()?;
    let settings = load_settings();
    let Some(profile) = resolve_save_profile(&settings) else {
        return Err("Aucune sauvegarde à exporter.".into());
    };
    let src = save_data_dir(&settings).join(profile);
    let Some(dest) = rfd::FileDialog::new().pick_folder().map(|p| p.join("GTA-VI-sauvegardes-Mzz")) else { return Err("Export annulé.".into()); };
    copy_tree(&src, &dest)?;
    Ok(dest.display().to_string())
}

#[tauri::command(async)]
fn import_saves() -> Result<String, String> {
    let _guard = save_operation_lock()?;
    let settings = load_settings();
    if resolve_save_profile(&settings).is_some() {
        return Err("Une sauvegarde existe déjà dans Mzz ; rien n'a été écrasé.".into());
    }
    let profiles = scan_legacy_profiles();
    let Some(first) = profiles.first() else {
        return Err("Aucune sauvegarde VIctory existante à importer.".into());
    };
    let dest = import_profile(&settings, &first.profile)?;
    Ok(dest)
}

#[tauri::command]
fn open_saves() -> Result<(), String> {
    let settings = load_settings();
    if larp::selected(&settings) {
        let profile = larp::profile_snapshot(&local_root(), &settings)?;
        let dir = PathBuf::from(profile.data_dir);
        let saves = dir.join("7952987A/saves");
        if data_library::plain_dir(&saves) { return open_path(&saves); }
        if dir.is_dir() { return open_path(&dir); }
        return Err("Aucun dossier de sauvegarde pour ce profil.".into());
    }
    let path = save_data_dir(&settings);
    fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    open_path(&path)
}

#[tauri::command]
fn open_logs() -> Result<(), String> {
    let [logs, sessions] = log_roots(&load_settings());
    let path = if sessions.is_dir() { sessions } else { logs };
    fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    open_path(&path)
}

#[tauri::command]
fn open_config() -> Result<(), String> { open_path(&data_root(&load_settings())) }

#[tauri::command]
fn diagnostic_report(settings: Settings) -> Result<String, String> {
    let root = data_root(&settings);
    let game = detect_game(&settings.game_dir);
    let runtime = detect_runtime(&settings.runtime_path);
    let text = format!(
        "VI Mzz Launcher {}\nschema={}\nprofile={}\ngame={}\nruntime={}\nruntime_sha={}\ndata_root={}\nsettings={}\n",
        CANDIDATE_VERSION, SCHEMA_VERSION, settings.profile, game.exe, runtime.exe, runtime.sha256, root.display(), serde_json::to_string_pretty(&settings).unwrap_or_default()
    );
    let path = root.join("logs").join(format!("diagnostic-{}.txt", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)));
    fs::create_dir_all(root.join("logs")).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

fn any_game_running() -> bool {
    !own_game_pids().is_empty()
}

#[cfg(windows)]
fn stop_game_for_restart() -> Result<(), String> {
    let pids = own_game_pids();
    if pids.is_empty() {
        return Ok(());
    }
    request_game_close(&pids);
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        if own_game_pids().is_empty() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err("Le jeu ne répond pas à la demande de fermeture. Ferme-le manuellement, puis relance l'opération.".into())
}

#[cfg(not(windows))]
fn stop_game_for_restart() -> Result<(), String> {
    Ok(())
}

fn preload_log_path(root: &Path, prefix: &str) -> PathBuf {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    root.join("logs").join(format!("{prefix}-{stamp}.log"))
}

fn strip_ansi(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.next() {
                Some('[') => { chars.by_ref().find(|c| ('@'..='~').contains(c)); }
                Some(']' | 'P' | '^' | '_') => {
                    while let Some(next) = chars.next() {
                        if next == '\x07' || (next == '\x1b' && chars.next_if_eq(&'\\').is_some()) { break; }
                    }
                }
                _ => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn first_number(s: &str) -> Option<u64> {
    s.split(|c: char| !c.is_ascii_digit())
        .find(|part| !part.is_empty())
        .and_then(|part| part.parse().ok())
}

fn first_two_numbers(s: &str) -> Option<(u64, u64)> {
    let mut it = s.split(|c: char| !c.is_ascii_digit()).filter(|part| !part.is_empty());
    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
}

fn last_number(s: &str) -> Option<u64> {
    s.split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .next_back()
        .and_then(|part| part.parse().ok())
}

fn preparation_artifacts(root: &Path) -> Vec<(PathBuf, u64, u64)> {
    let pipelines = root.join("cache").join("pipelines");
    let libraries = fs::read_dir(pipelines.join("adapters")).ok().into_iter()
        .flatten().flatten().map(|entry| entry.path().join("host-pipelines.bin"));
    let mut artifacts: Vec<_> = [
        pipelines.join("known-shaders.bin"), pipelines.join("known-pipelines.bin"),
        pipelines.join("warm-bad.txt"),
    ].into_iter().chain(libraries).filter_map(|path| {
        let metadata = fs::metadata(&path).ok()?;
        let changed = metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
        Some((path.strip_prefix(root).ok()?.to_path_buf(), metadata.len(), u64::try_from(changed).ok()?))
    }).collect();
    artifacts.sort();
    artifacts
}

/// Whether the engine only appends to this file. `known-shaders.bin` and
/// `known-pipelines.bin` are append-only by design (`pipeline/known.rs`: a torn
/// end is cut off, nothing is rewritten), and the pipeline library is saved by
/// adding entries; `warm-bad.txt` only grows too.
fn appends_only(path: &Path) -> bool {
    matches!(
        path.file_name().and_then(|name| name.to_str()),
        Some("known-shaders.bin" | "known-pipelines.bin" | "host-pipelines.bin" | "warm-bad.txt")
    )
}

/// How the cache files compare with what a receipt recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArtifactFit {
    Same,
    Grown,
    Mismatch,
}

/// Whether the files on disk can still be served from the recorded preparation.
///
/// Modification times are ignored on purpose: a preparation is a record of work
/// done, not a fingerprint of the bytes, and the runtime rewrites nothing. A
/// file the engine only appends to may be larger; a smaller one is truncated, a
/// path that appeared or vanished belongs to another cache, and a file of a
/// kind that may be rewritten must keep its size. Never guess.
fn artifacts_fit(recorded: &[(PathBuf, u64, u64)], current: &[(PathBuf, u64, u64)]) -> ArtifactFit {
    if recorded.is_empty() {
        return ArtifactFit::Mismatch;
    }
    let now: HashMap<&Path, u64> = current.iter().map(|(path, len, _)| (path.as_path(), *len)).collect();
    if now.len() != recorded.len() {
        return ArtifactFit::Mismatch;
    }
    let mut grown = false;
    for (path, recorded_len, _) in recorded {
        let Some(&len) = now.get(path.as_path()) else {
            return ArtifactFit::Mismatch;
        };
        if len == *recorded_len {
            continue;
        }
        if len < *recorded_len || !appends_only(path) {
            return ArtifactFit::Mismatch;
        }
        grown = true;
    }
    if grown { ArtifactFit::Grown } else { ArtifactFit::Same }
}

/// The translator marker the engine leaves beside its pipeline library.
/// The host pipeline library that lets a start load its pipelines instead of
/// compiling thousands of them in the title's first frames. The file belongs
/// to the adapter (GPU + driver); a stale adapter is not accepted.
fn host_pipeline_library(settings: &Settings) -> Option<(PathBuf, u64)> {
    let root = cache_root(settings);
    let adapters = root.join("cache").join("pipelines").join("adapters");
    let expected = selected_translator(settings);
    for entry in fs::read_dir(&adapters).ok()?.flatten() {
        let path = entry.path();
        let library = path.join("host-pipelines.bin");
        let Ok(metadata) = fs::metadata(&library) else { continue };
        if metadata.len() < 1_000_000 {
            continue;
        }
        let marker = fs::read_to_string(path.join("host-pipelines.translator")).unwrap_or_default();
        if let Some(expected) = expected.as_deref() {
            if marker.trim() != expected.trim() {
                continue;
            }
        }
        return Some((library, metadata.len()));
    }
    None
}

fn selected_translator(settings: &Settings) -> Option<String> {
    managed_runtime_manifest(settings)
        .or_else(|| stable_runtime_manifest(settings))
        .and_then(|manifest| manifest.get("translator").and_then(|value| value.as_str()).map(str::to_owned))
        .or_else(|| translator_beside(Path::new(&settings.game_dir)))
}

fn translator_of_library(root: &Path) -> Option<String> {
    let adapters = root.join("cache").join("pipelines").join("adapters");
    let entry = fs::read_dir(adapters).ok()?.flatten().next()?;
    let marker = fs::read_to_string(entry.path().join("host-pipelines.translator")).ok()?;
    let value = marker.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// The translator the engine beside the selected game folder expects.
fn translator_beside(game_dir: &Path) -> Option<String> {
    let bytes = fs::read(game_dir.join("preload-inputs.json")).ok()?;
    let value = serde_json::from_slice::<serde_json::Value>(&bytes).ok()?;
    let text = value.get("translator")?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn read_preparation_receipt(root: &Path) -> Option<PreparationReceipt> {
    let bytes = fs::read(root.join("preparation.json")).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Whether a receipt belongs to the cache the launcher has selected.
///
/// The cache folder is named after the identity the launcher resolved, and the
/// receipt records the same `cache_sha`: comparing the two is a real check. The
/// previous code ended its test with `root.file_name().is_some()`, always true,
/// so every receipt passed and the identity was never verified.
fn cache_identity_matches(receipt: &PreparationReceipt, root: &Path, settings: &Settings) -> bool {
    let key = root.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    if key.is_empty() || key == "unselected" {
        return false;
    }
    let status = &receipt.status;
    let expected = selected_translator(settings).or_else(|| translator_of_library(root));
    let translator = status.translator.trim();
    if expected.as_ref().is_some_and(|expected| !expected.trim().eq_ignore_ascii_case(translator)) {
        return false;
    }
    let recorded = status.cache_sha.trim();
    if recorded.is_empty() {
        // A receipt from before the identity was recorded: only the translator
        // marker can say whether it belongs to this engine.
        return expected.is_some() && !translator.is_empty();
    }
    key.eq_ignore_ascii_case(recorded)
}

fn unavailable_preparation(cache_present: bool, reason: &str) -> PreloadStatus {
    let mut status = idle_preload_status();
    status.state = "unavailable".into();
    status.message = reason.into();
    status.evidence.cache_present = cache_present;
    status
}

/// Bytes read at each end of a cache file for its fingerprint.
const FINGERPRINT_BYTES: u64 = 64 * 1024;

/// A cheap identity for the first `prefix` bytes of a cache file, and its last
/// 64 KiB when the engine may rewrite it. The prefix is the size the receipt
/// recorded, not the size on disk now: an append-only file that grew must still
/// match the bytes that were there when the receipt was written. Enough to catch
/// a rewrite that keeps the same size, without reading gigabytes.
fn fingerprint_prefix(path: &Path, prefix: u64) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let mut hasher = Sha256::new();
    let head = prefix.min(FINGERPRINT_BYTES).min(len);
    let mut bytes = vec![0u8; head as usize];
    file.read_exact(&mut bytes).ok()?;
    hasher.update(&bytes);
    if !appends_only(path) && len > FINGERPRINT_BYTES {
        file.seek(SeekFrom::End(-(FINGERPRINT_BYTES as i64))).ok()?;
        let mut tail = vec![0u8; FINGERPRINT_BYTES as usize];
        file.read_exact(&mut tail).ok()?;
        hasher.update(&tail);
    }
    Some(hex::encode(hasher.finalize()))
}

/// The fingerprint of a file as a receipt records it.
fn fingerprint(path: &Path) -> Option<String> {
    let len = fs::metadata(path).ok()?.len();
    fingerprint_prefix(path, len)
}

/// Whether every recorded fingerprint still describes the file on disk. A
/// receipt without fingerprints (written before this check) is not refused: the
/// size rules still apply, and the next preparation records them.
fn fingerprints_match(root: &Path, stored: &[(PathBuf, String)], recorded: &[(PathBuf, u64, u64)]) -> bool {
    if stored.is_empty() {
        return true;
    }
    stored.iter().all(|(rel, want)| {
        // The host library is rewritten when the game adds newly used
        // pipelines; its size growth is already checked by artifacts_fit.
        // Fingerprinting its first bytes would invalidate a valid receipt after
        // every game session.
        if rel.to_string_lossy().ends_with("host-pipelines.bin") {
            return true;
        }
        let Some((_, size, _)) = recorded.iter().find(|(path, _, _)| path == rel) else {
            return false;
        };
        fingerprint_prefix(&root.join(rel), *size).is_some_and(|have| have.eq_ignore_ascii_case(want))
    })
}

fn update_preparation_percent(status: &mut PreloadStatus) {
    // This is operation progress, not coverage. A completed --used pass is
    // 100 % of the pipelines it selected, even when the known recipe book is
    // much larger and uses a separate unit.
    status.percent = if status.state == "done" || status.phase == "final" {
        Some(100.0)
    } else if status.total > 1
        && matches!(status.phase.as_str(), "pipelines" | "library")
    {
        Some((100.0 * status.current as f64 / status.total as f64).min(99.9))
    } else {
        None
    };
}

/// A recipe with no host pipeline cannot be stored in the library, so a library
/// one entry short is explained when the driver pass reported that category.
fn darner_library_explained(ready: Option<u64>, total: Option<u64>, without: Option<u64>) -> bool {
    match (ready, total, without) {
        (Some(ready), Some(total), Some(without)) => ready.saturating_add(without) >= total,
        _ => false,
    }
}

fn shader_cache_present(root: &Path) -> bool {
    fs::read_dir(root.join("cache").join("shaders"))
        .ok()
        .is_some_and(|mut entries| entries.next().is_some())
}

fn finish_preparation(status: &mut PreloadStatus, root: &Path, native: bool) {
    let artifacts = preparation_artifacts(root);
    let evidence = &mut status.evidence;
    evidence.cache_present = artifacts.iter().any(|(_, len, _)| *len > 0) || shader_cache_present(root);
    let host_library = artifacts.iter().any(|(path, len, _)| path.ends_with("host-pipelines.bin") && *len > 0);
    evidence.eta_s = None;
    // Darner's library keeps the loading and slow pipelines only; the driver pass
    // covers the others, so a smaller library is not an incompatible cache.
    let library_consistent = evidence.library_ready.is_some_and(|count| count > 0)
        && (native || evidence.library_ready == evidence.library_total);
    evidence.cache_compatible = status.state == "done" && status.exit_code == Some(0)
        && host_library && library_consistent;
    // A recipe with no host pipeline is reported by the driver pass and cannot
    // be stored in the library; the missing entries must fit in that count.
    let coverage_complete = if native {
        status.scope == "all"
            && evidence.pipelines_known.is_some()
            && evidence.recipes_to_warm == evidence.pipelines_known
            && evidence.recipes_without_host == Some(0)
            && evidence.pipelines_selected.is_some()
            && evidence.driver_attempted == evidence.pipelines_selected
            && evidence.driver_refused == Some(0)
            && darner_library_explained(evidence.library_ready, evidence.library_total, evidence.driver_refused)
    } else {
        evidence.pipelines_known == evidence.library_ready
    };
    evidence.verified = evidence.cache_compatible && evidence.errors == 0
        && evidence.shaders_refused == Some(0) && evidence.pipeline_refused == Some(0)
        && evidence.shaders_known == evidence.shaders_translated
        && coverage_complete;
    // A receipt that names the cache it belongs to is what lets the launcher
    // tell "prepared once, enriched since" from "prepared for something else".
    if status.cache_sha.is_empty() {
        status.cache_sha = root.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_owned();
    }
    if status.translator.is_empty() {
        status.translator = translator_of_library(root).unwrap_or_default();
    }
    update_preparation_percent(status);
    if status.mode == "only" {
        let fingerprints: Vec<(PathBuf, String)> = artifacts.iter()
            .filter(|(path, _, _)| !path.to_string_lossy().ends_with("host-pipelines.bin"))
            .filter_map(|(path, _, _)| fingerprint(&root.join(path)).map(|digest| (path.clone(), digest)))
            .collect();
        let receipt = PreparationReceipt { status: status.clone(), artifacts, fingerprints };
        if let Ok(bytes) = serde_json::to_vec(&receipt) {
            if let Err(error) = atomic_write(&root.join("preparation.json"), &bytes) {
                status.tail.push(error);
            }
        }
    }
}

/// Updates the job from one line of the runtime's real output. Returns true
/// when the runtime says the game is starting.
fn update_preload_line(status: &mut PreloadStatus, raw: &str) -> bool {
    let line = strip_ansi(raw).trim().to_string();
    if line.is_empty() {
        return false;
    }
    status.tail.push(line.clone());
    if status.tail.len() > 14 {
        status.tail.remove(0);
    }
    if line.contains(" ERROR ") || line.starts_with("Error:") || line.contains("panicked at") {
        status.evidence.errors += 1;
    }
    if line.as_bytes()[0].is_ascii_digit() && line.contains(" shaders in the cache")
        && status.evidence.shader_files_skipped == 0
    {
        status.phase = "shaders".into();
        if line.contains(" do not translate") {
            if let Some(translated) = first_number(&line) {
                let refused = line.split(" do not translate").next().and_then(last_number);
                if let Some(refused) = refused {
                    status.evidence.shaders_translated = Some(translated);
                    status.evidence.shaders_refused = Some(refused);
                    status.evidence.shaders_known = translated.checked_add(refused);
                }
            }
        }
    }
    if line.contains(" files skipped: finished by an earlier run") {
        status.evidence.shader_files_skipped = first_number(&line).unwrap_or(0);
    }
    if let Some((attempted, result)) = line.split_once(" made in ") {
        if let Some((_, refused)) = result.split_once(" s (") {
            status.evidence.driver_attempted = attempted.parse().ok();
            status.evidence.driver_refused = first_number(refused);
        }
    }
    if line.as_bytes()[0].is_ascii_digit() && line.contains(" pipelines known") {
        status.phase = "pipelines".into();
        status.message = line.clone();
        status.evidence.pipelines_known = first_number(&line);
        status.evidence.recipes_to_warm = line.split_once(" to warm")
            .and_then(|(prefix, _)| last_number(prefix));
        status.evidence.pipelines_selected = line.split_once(" to make")
            .and_then(|(prefix, _)| last_number(prefix));
        status.evidence.pipeline_aliases = line.split_once(" the same as another")
            .and_then(|(prefix, _)| last_number(prefix));
        status.evidence.pipelines_reused = line.split_once(" made before")
            .and_then(|(prefix, _)| last_number(prefix));
        status.evidence.recipes_without_host = line.split_once(" have no host pipeline here)")
            .and_then(|(prefix, _)| last_number(prefix));
        status.evidence.pipeline_refused = line.split_once(" bad;")
            .and_then(|(prefix, _)| prefix.split_whitespace().last()?.parse().ok());
    }
    if line.starts_with("into the pipeline library:") {
        status.phase = "library".into();
        status.current = 0;
        status.total = first_number(&line).unwrap_or(0);
        status.evidence.library_total = first_number(&line);
    }
    if line.as_bytes()[0].is_ascii_digit() && line.contains(" in the pipeline library in ") {
        if let Some((current, total)) = first_two_numbers(&line) {
            status.current = current;
            status.total = total;
            status.evidence.library_ready = Some(current);
            status.evidence.library_total = Some(total);
            status.evidence.eta_s = None;
            status.phase = "final".into();
        }
    } else if status.phase == "library" && line.as_bytes()[0].is_ascii_digit() && line.contains(" in the library, ") {
        if let Some((attempted, total)) = first_two_numbers(&line) {
            status.current = attempted;
            status.total = total;
            status.evidence.eta_s = line.split_once(" in the library, ")
                .and_then(|(_, elapsed)| first_number(elapsed))
                .filter(|&elapsed| elapsed >= 8 && attempted > 0 && attempted < total)
                .map(|elapsed| elapsed.saturating_mul(total - attempted).div_ceil(attempted));
        }
    } else if line.as_bytes()[0].is_ascii_digit() && line.contains(" of ") && line.ends_with(" s")
        && matches!(status.phase.as_str(), "pipelines" | "library") {
        if let Some((current, total)) = first_two_numbers(&line) {
            if total > 1 {
                status.current = current;
                status.total = total;
                if status.phase.is_empty() || status.phase == "starting" {
                    status.phase = "pipelines".into();
                }
            }
        }
    }
    update_preparation_percent(status);
    if line.contains("Starting the game") && (line.starts_with("Shaders preloaded") || line.starts_with("The preload")) {
        status.phase = "game".into();
        status.state = "launched".into();
        status.message = if line.starts_with("Shaders preloaded") {
            "Préchargement terminé, le runtime ouvre le jeu.".into()
        } else {
            format!("Préchargement incomplet. Le runtime poursuit le lancement. {line}")
        };
        return true;
    }
    false
}

fn monitor_preload(mut child: Child, log: PathBuf, mode: String, id: u64, cache: PathBuf, native: bool, restart: Option<(PathBuf, Settings)>) {
    let started = Instant::now();
    let mut offset = 0u64;
    loop {
        let exit = child.try_wait();
        let mut lines: Vec<String> = Vec::new();
        if let Ok(mut file) = fs::File::open(&log) {
            if file.seek(SeekFrom::Start(offset)).is_ok() {
                let mut bytes = Vec::new();
                if file.read_to_end(&mut bytes).is_ok() {
                    let complete = if matches!(exit, Ok(None)) {
                        bytes.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1)
                    } else { bytes.len() };
                    offset += complete as u64;
                    let text = String::from_utf8_lossy(&bytes[..complete]);
                    lines = text.lines().map(str::to_owned).collect();
                }
            }
        }
        let mut launched = false;
        {
            let mut status = PRELOAD_STATUS.lock().unwrap_or_else(|e| e.into_inner());
            if status.id != id {
                return;
            }
            for line in &lines {
                if update_preload_line(&mut status, line) {
                    launched = true;
                }
            }
            status.elapsed_s = started.elapsed().as_secs();
            status.child_pids = descendant_pids(status.pid);
            if mode == "restart" && (launched || status.state == "launched") {
                status.state = "launched".into();
                status.phase = "game".into();
                drop(status);
                if let Some((request, settings)) = restart {
                    integration::watch_game(child, request, log, settings);
                }
                return;
            }
        }
        match exit {
            Ok(Some(exit)) => {
                let mut status = PRELOAD_STATUS.lock().unwrap_or_else(|e| e.into_inner());
                if status.id != id {
                    return;
                }
                status.exit_code = exit.code();
                status.elapsed_s = started.elapsed().as_secs();
                status.child_pids = descendant_pids(status.pid);
                if PRELOAD_CANCEL.load(Ordering::SeqCst) {
                    status.state = "cancelled".into();
                    status.message = "Préchargement annulé.".into();
                } else {
                    status.state = if exit.success() { "done".into() } else { "failed".into() };
                    status.message = if exit.success() {
                        "Préchargement terminé.".into()
                    } else {
                        format!("Préchargement terminé avec le code {:?}.", exit.code())
                    };
                }
                finish_preparation(&mut status, &cache, native);
                return;
            }
            Ok(None) => {}
            Err(e) => {
                let mut status = PRELOAD_STATUS.lock().unwrap_or_else(|e| e.into_inner());
                status.state = "failed".into();
                status.message = format!("Suivi du processus impossible: {e}");
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

fn start_preload_job(settings: Settings, mode: String) -> Result<PreloadStatus, String> {
    let _guard = integration::TASK.lock().map_err(|e| e.to_string())?;
    let settings = integration::verified(settings)?;
    let rebuild = mode == "rebuild";
    // The main button is a full preparation. `used` is an explicit advanced
    // mode; `restart` keeps its own launch path. A rebuild is a destructive,
    // separately confirmed full preparation.
    let scope = if mode == "used" { "used" } else { "all" }.to_string();
    let mode = if mode == "restart" { "restart" } else { "only" }.to_string();
    let capabilities = runtime_manager::capabilities(Path::new(&settings.runtime_path))
        .ok_or("Le manifeste du runtime ne déclare pas ses capacités de préparation.")?;
    if scope == "all" && !capabilities.full_preload {
        return Err("Ce runtime ne déclare pas la préparation complète (contrat < 1).".into());
    }
    if scope == "used" && !capabilities.used_preload {
        return Err("Ce runtime ne déclare pas la préparation rapide (contrat < 1).".into());
    }
    {
        let status = PRELOAD_STATUS.lock().unwrap_or_else(|e| e.into_inner());
        if status.state == "running" {
            return Err("Un préchargement est déjà en cours.".into());
        }
    }
    let game = detect_game(&settings.game_dir);
    if !game.valid { return Err(game.message); }
    let runtime = detect_runtime(&settings.runtime_path);
    if !runtime.valid { return Err(runtime.message); }
    let mut settings = settings;
    if settings.runtime_sha.is_empty() {
        settings.runtime_sha = load_settings().runtime_sha;
    }
    if mode == "only" && any_game_running() {
        return Err("Ferme GTA VI avant de précompiler les shaders seuls.".into());
    }
    if mode == "restart" {
        stop_game_for_restart()?;
    }
    let root = data_root(&settings);
    let cache = cache_root(&settings);
    if rebuild {
        rotate_runtime_cache(&settings)?;
    }
    let logs = root.join("logs");
    fs::create_dir_all(&logs).map_err(|e| e.to_string())?;

    let id = PRELOAD_ID.fetch_add(1, Ordering::SeqCst) + 1;
    PRELOAD_CANCEL.store(false, Ordering::SeqCst);

    let (pid, log_path, args, child, restart) = if mode == "restart" {
        let (result, child, request) = launch_game_inner(settings.clone(), true)?;
        let log = PathBuf::from(&result.log);
        let args = result.command.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        (result.pid, log, args, child, Some((request, settings.clone())))
    } else {
        match fs::remove_file(cache.join("preparation.json")) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
        write_victory_toml(&root, &settings)?;
        if darner::official(&settings).is_none() {
            write_menu_file(&root, &settings)?;
        }
        let log_path = preload_log_path(&root, "preload");
        let log = fs::File::create(&log_path).map_err(|e| e.to_string())?;
        let log_err = log.try_clone().map_err(|e| e.to_string())?;
        let args = preload_only_args(&settings, scope == "all");
        let mut cmd = background_command(&settings.runtime_path);
        darner::isolate_env(&mut cmd, &settings);
        cmd.args(&args);
        for (key, value) in launch_env(&settings, &root) {
            cmd.env(key, value);
        }
        if let Some(dir) = Path::new(&settings.runtime_path).parent() {
            cmd.current_dir(dir);
        }
        cmd.stdout(Stdio::from(log)).stderr(Stdio::from(log_err)).stdin(Stdio::null());
        let child = cmd.spawn().map_err(|e| format!("préchargement: {e}"))?;
        (child.id(), log_path, args, child, None)
    };

    let status = PreloadStatus {
        id,
        pid,
        log: log_path.display().to_string(),
        mode: mode.clone(),
        state: "running".into(),
        phase: if mode == "restart" { "preload".into() } else { "starting".into() },
        current: 0,
        total: 0,
        percent: None,
        scope: scope.clone(),
        message: if mode == "restart" {
            "Arrêt du jeu, préchargement, puis relance.".into()
        } else {
            "Préchargement lancé.".into()
        },
        tail: Vec::new(),
        exit_code: None,
        started_unix: SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        elapsed_s: 0,
        child_pids: descendant_pids(pid),
        runtime_sha: settings.runtime_sha.clone(),
        cache_sha: cache.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_owned(),
        translator: translator_of_library(&cache).unwrap_or_default(),
        installed_runtime_sha: settings.runtime_sha.clone(),
        evidence: PreparationEvidence {
            cache_present: preparation_artifacts(&cache).iter().any(|(_, len, _)| *len > 0),
            ..PreparationEvidence::default()
        },
    };
    *PRELOAD_STATUS.lock().unwrap_or_else(|e| e.into_inner()) = status.clone();
    let monitor_log = log_path.clone();
    let monitor_mode = mode.clone();
    // A declared runtime contract is what enables the native warm-up and
    // library checks. This is independent of the runtime's folder or official
    // portable status.
    let native = capabilities.full_preload;
    std::thread::spawn(move || monitor_preload(child, monitor_log, monitor_mode, id, cache, native, restart));
    let _ = args;
    Ok(status)
}

/// Runs the runtime's own menu-only precompile flow with a fresh data directory.
#[tauri::command(async)]
fn runtime_native_preload() -> Result<String, String> {
    let _guard = data_library::lock_idle()?;
    let settings = integration::verified(load_settings())?;
    let exe = Path::new(&settings.runtime_path);
    let manifest = runtime_manager::verify_launch(&app_paths(), exe, &settings.runtime_sha)?
        .filter(|manifest| (manifest.launch_family == "larp" || continued::selected(&settings)) && manifest.native_preload)
        .ok_or("Ce runtime ne déclare pas de précompilation native de ce type.")?;
    let game = detect_game(&settings.game_dir);
    if !game.valid { return Err(game.message); }
    let root = local_root();
    let mut profile = larp::profile_snapshot(&root, &settings)?;
    let args = if continued::selected(&settings) {
        if !hash_file(exe).eq_ignore_ascii_case(&settings.runtime_sha) {return Err("Binaire Vodka Continued modifié.".into());}
        continued::prepare(Path::new(&settings.game_dir), &profile)
    } else {larp::play_args(&settings, Path::new(&game.exe), &profile)};
    let run = save_staging_path(&root.join("native-preparation"), "preload")?;
    let data = run.join("data");
    let title_dir = data.join("7952987A");
    fs::create_dir_all(&title_dir).map_err(|error| error.to_string())?;
    let original_ini = Path::new(&profile.data_dir).join("7952987A/settings.ini");
    if original_ini.is_file() {
        fs::copy(original_ini, title_dir.join("settings.ini")).map_err(|error| error.to_string())?;
    }
    profile.data_dir = data.display().to_string();
    let log_path = run.join("preload.log");
    let output = fs::File::create(&log_path).map_err(|error| error.to_string())?;
    let err = output.try_clone().map_err(|error| error.to_string())?;
    let mut command = larp::renderer_command(&settings, &profile);
    let pipelines = Path::new(&profile.cache_dir).join("pipelines");
    command.args(&args).env("LARP_LOG", "info");
    if !continued::selected(&settings) {
        command.env("LARP_PRELOAD", "1").env("LARP_PIPELINE_CACHE_DIR", &pipelines);
        if pipelines.join("mzz-preload-observed.txt").is_file() {
            command.env("LARP_PRELOAD_MZZ_LIMIT", "96");
        }
    }
    command.stdin(Stdio::null()).stdout(output).stderr(err);
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    let pid = child.id();
    let status = child.wait().map_err(|error| error.to_string())?;
    let receipt = serde_json::json!({"pid": pid, "renderer": exe, "cache": profile.cache_dir,
        "runtime": manifest.name, "sha256": settings.runtime_sha, "exited": status.code(), "log": log_path});
    atomic_write(&run.join("receipt.json"), &serde_json::to_vec_pretty(&receipt).map_err(|error| error.to_string())?)?;
    if !status.success() {
        return Err(format!("La précompilation s’est arrêtée avec une erreur. Journal : {}", log_path.display()));
    }
    if continued::selected(&settings) {
        let summary = continued::preparation_summary(&log_path)
            .ok_or("La préparation a fini sans bilan de shaders exploitable. Consulte le journal.")?;
        let record = serde_json::json!({"renderer":settings.runtime_sha,"console":profile.console,
            "cache":profile.cache_dir,"log":log_path,"shaders":summary.0,"total":summary.1});
        atomic_write(&root.join("native-preparation/continued-last.json"),
            &serde_json::to_vec_pretty(&record).map_err(|e|e.to_string())?)?;
    }
    Ok(log_path.display().to_string())
}

#[tauri::command]
async fn preload_start(settings: Settings, mode: String) -> Result<PreloadStatus, String> {
    start_preload_job(settings, mode)
}

#[tauri::command]
fn preload_status() -> PreloadStatus {
    PRELOAD_STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[tauri::command(async)]
fn graphics_preparation() -> PreloadStatus {
    let mut status = graphics_preparation_inner();
    let settings = load_settings();
    if let Some((_, bytes)) = host_pipeline_library(&settings) {
        status.evidence.library_present = true;
        status.evidence.library_bytes = bytes;
        status.evidence.cache_present = true;
    }
    status
}

fn graphics_preparation_inner() -> PreloadStatus {
    let settings = load_settings();
    let job = preload_status();
    if job.state == "running" {
        return job;
    }
    let root = cache_root(&settings);
    let artifacts = preparation_artifacts(&root);
    let present = artifacts.iter().any(|(_, len, _)| *len > 0)
        || fs::read_dir(root.join("cache")).ok().is_some_and(|mut entries| entries.next().is_some());
    let Some(receipt) = read_preparation_receipt(&root) else {
        return unavailable_preparation(present, "Aucun reçu de préparation pour ce cache.");
    };
    if !cache_identity_matches(&receipt, &root, &settings) {
        return unavailable_preparation(
            present,
            "Le cache actif a été préparé pour un autre moteur ou un autre traducteur : relance une préparation.",
        );
    }
    // A historical recipe book may have been merged into an existing shader
    // cache after the last receipt. The receipt is older than the merge marker;
    // report the merged book and let the game launch, while a later full
    // preparation can still rebuild the host PSO library.
    let merge_path = root.join("book-merge.json");
    let merge_is_newer = fs::metadata(&merge_path).ok()
        .and_then(|m| m.modified().ok())
        .zip(fs::metadata(root.join("preparation.json")).ok().and_then(|m| m.modified().ok()))
        .is_some_and(|(merge, receipt)| merge > receipt);
    if merge_is_newer {
        let merge = read_json_object(&merge_path).unwrap_or_default();
        let recipes = merge.get("recipes").and_then(|v| v.as_u64());
        let mut status = receipt.status;
        status.state = "done".into();
        status.phase = "final".into();
        status.message = "Recettes historiques fusionnées ; préparation complémentaire recommandée pour les PSO.".into();
        status.evidence.cache_compatible = false;
        status.evidence.verified = false;
        status.evidence.cache_present = true;
        status.evidence.enriched = true;
        status.evidence.pipelines_known = recipes;
        status.evidence.recipes_to_warm = None;
        status.evidence.pipelines_selected = None;
        status.evidence.pipeline_aliases = None;
        status.evidence.pipelines_reused = None;
        status.evidence.recipes_without_host = None;
        status.evidence.pipeline_refused = None;
        status.evidence.driver_attempted = None;
        status.evidence.driver_refused = None;
        update_preparation_percent(&mut status);
        return status;
    }
    if !fingerprints_match(&root, &receipt.fingerprints, &receipt.artifacts) {
        return unavailable_preparation(
            present,
            "Un fichier du cache a été réécrit sans changer de taille : relance une préparation.",
        );
    }
    let fit = artifacts_fit(&receipt.artifacts, &artifacts);
    match fit {
        ArtifactFit::Same | ArtifactFit::Grown => {
            let mut status = receipt.status;
            status.evidence.cache_present = present;
            status.evidence.enriched = fit == ArtifactFit::Grown;
            status.evidence.verified &= fit == ArtifactFit::Same;
            status
        }
        ArtifactFit::Mismatch => unavailable_preparation(
            present,
            "Les fichiers du cache ne correspondent plus au reçu (tronqués, remplacés ou incomplets) : relance une préparation.",
        ),
    }
}

/// The measured shader inventory (`MzzLauncher\inventory\shaders.json`), read
/// only. It never runs the engine, and it says when it no longer describes the
/// installed runtime instead of showing stale numbers as current.
/// What the runtime will really apply for a profile, and why a requested value
/// cannot be: Series S has four scene sizes (720/626/540/360) and DLSS off
/// forces 1280x720. The launcher must never show a resolution the runtime
/// clamps.
#[tauri::command(async)]
fn profile_effective(settings: Settings) -> serde_json::Value {
    let mut warnings: Vec<String> = Vec::new();
    let mut s_res = settings.s_res.clone();
    let mut framegen = settings.framegen.clone();
    if settings.console == "series-s" {
        if !matches!(s_res.as_str(), "720" | "626" | "540" | "360") {
            warnings.push(format!(
                "Résolution interne {s_res}p non supportée en Series S : le runtime applique 720p."
            ));
            s_res = "720".into();
        }
        if settings.dlss == "off" && s_res != "720" {
            warnings.push("DLSS désactivé : Series S revient à 720p interne.".into());
            s_res = "720".into();
        }
        if settings.dlss == "off" && framegen != "0" {
            warnings.push("Frame Generation ignoré quand DLSS est désactivé.".into());
            framegen = "0".into();
        }
    }
    serde_json::json!({
        "requested": {
            "console": settings.console, "s_res": settings.s_res, "dlss": settings.dlss,
            "framegen": settings.framegen
        },
        "effective": {
            "console": settings.console, "s_res": s_res, "dlss": settings.dlss, "framegen": framegen
        },
        "warnings": warnings
    })
}

#[tauri::command(async)]
fn shader_inventory() -> Result<serde_json::Value, String> {
    let settings = load_settings();
    let file = data_root(&settings).join("inventory").join("shaders.json");
    let bytes = fs::read(&file).map_err(|_| "Aucun inventaire mesuré pour ce runtime.".to_string())?;
    let mut value = serde_json::from_slice::<serde_json::Value>(&bytes).map_err(|error| error.to_string())?;
    let installed = read_json_object(&Path::new(&settings.game_dir).join("VI Mzz Engine.json"))
        .and_then(|manifest| manifest.get("sha256").and_then(|v| v.as_str()).map(str::to_owned));
    let measured = value.get("runtime").and_then(|r| r.get("sha256")).and_then(|v| v.as_str()).map(str::to_owned);
    let stale = match (installed, measured) {
        (Some(installed), Some(measured)) => !installed.eq_ignore_ascii_case(&measured),
        _ => true,
    };
    if let Some(object) = value.as_object_mut() {
        object.insert("stale".into(), serde_json::Value::Bool(stale));
        object.insert("source".into(), serde_json::Value::String(file.display().to_string()));
    }
    Ok(value)
}

/// The certification matrix (`MzzLauncher\inventory\certification.json`),
/// written by `.opencode/scripts/mzz_certification.mjs`. Read only: the
/// launcher shows measured values, their denominators and their date, and flags
/// a matrix measured against another runtime instead of presenting it as current.
#[tauri::command(async)]
fn shader_certification() -> Result<serde_json::Value, String> {
    let settings = load_settings();
    let file = data_root(&settings).join("inventory").join("certification.json");
    let bytes = fs::read(&file).map_err(|_| "Aucune certification mesurée pour ce runtime.".to_string())?;
    let mut value = serde_json::from_slice::<serde_json::Value>(&bytes).map_err(|error| error.to_string())?;
    let installed = read_json_object(&Path::new(&settings.game_dir).join("VI Mzz Engine.json"))
        .and_then(|manifest| manifest.get("sha256").and_then(|v| v.as_str()).map(str::to_owned));
    let measured = value.get("runtime_sha").and_then(|v| v.as_str()).map(str::to_owned);
    let stale = match (installed, measured) {
        (Some(installed), Some(measured)) => !installed.eq_ignore_ascii_case(&measured),
        _ => true,
    };
    if let Some(object) = value.as_object_mut() {
        object.insert("stale".into(), serde_json::Value::Bool(stale));
        object.insert("path".into(), serde_json::Value::String(file.display().to_string()));
    }
    Ok(value)
}

#[tauri::command]
async fn preload_cancel() -> Result<(), String> {
    let _guard = integration::TASK.lock().map_err(|e| e.to_string())?;
    let status = PRELOAD_STATUS.lock().unwrap_or_else(|e| e.into_inner());
    if status.state != "running" {
        return Err("Aucun préchargement en cours.".into());
    }
    if status.mode == "restart" && status.phase == "game" {
        return Err("Le jeu est lancé : utilise le bouton ARRÊTER.".into());
    }
    PRELOAD_CANCEL.store(true, Ordering::SeqCst);
    let result = background_command("taskkill")
        .args(["/PID", &status.pid.to_string(), "/T", "/F"])
        .output();
    match result {
        Ok(output) if output.status.success() => Ok(()),
        result => {
            PRELOAD_CANCEL.store(false, Ordering::SeqCst);
            Err(format!("Impossible d’annuler le préchargement : {result:?}"))
        }
    }
}

#[tauri::command]
fn preload_dry_run(settings: Settings, mode: String) -> Result<PreloadPreview, String> {
    let settings = integration::verified(settings)?;
    let game = detect_game(&settings.game_dir);
    if !game.valid { return Err(game.message); }
    let runtime = detect_runtime(&settings.runtime_path);
    if !runtime.valid { return Err(runtime.message); }
    let mode = if mode == "restart" { "restart" } else { "only" }.to_string();
    let root = data_root(&settings);
    let args = if mode == "only" {
        // Dry-run mirrors the main button: a full preparation, never the old
        // official/used shortcut.
        preload_only_args(&settings, true)
    } else {
        let mut args = play_args(&settings, Path::new(&game.exe));
        if !args.iter().any(|a| a == "--preload") {
            args.push("--preload".into());
        }
        args
    };
    let command = display_runtime_command(&settings, &args);
    let log = preload_log_path(&root, if mode == "only" { "preload" } else { "stability" });
    Ok(PreloadPreview {
        command,
        args,
        env: launch_env(&settings, &root),
        cwd: Path::new(&runtime.exe).parent().unwrap_or(Path::new(".")).display().to_string(),
        log: log.display().to_string(),
        game_running: any_game_running(),
        runtime_sha: runtime.sha256,
        mode,
        profile: settings.profile.clone(),
        menu_file: f1_path(&settings).display().to_string(),
        cache_dir: cache_root(&settings).join("cache").display().to_string(),
    })
}

fn preload_only_args(settings: &Settings, full: bool) -> Vec<String> {
    let mut args = vec!["preload".into(), settings.game_dir.clone()];
    if full {
        // Mzz 6 knows every recipe already recorded in its pipeline book. The
        // main preparation must warm all of them, whether the runtime is
        // portable or managed.
        args.extend(["--jobs".into(), "5".into(), "--all".into()]);
    } else if darner::selected(settings) {
        // Explicit advanced fast path only; never the silent default.
        args.extend(["--jobs".into(), "2".into(), "--used".into()]);
    } else if portable_root().as_deref().is_some_and(|root| prepared_runtime(root, settings).is_some()) {
        args.extend(["--jobs".into(), "3".into(), "--used".into()]);
    }
    args
}

#[tauri::command]
fn preload_shaders(settings: Settings) -> Result<PreloadStatus, String> {
    start_preload_job(settings, "only".into())
}

/// The arguments of `victory play`: the runtime's own official entry point.
/// It reads victory-settings.txt, applies the .03 performance defaults, sets
/// the VICTORY_MENU_* variables and makes F1's SAVE AND RESTART work.
fn play_args(settings: &Settings, game: &Path) -> Vec<String> {
    let mut args = vec!["play".to_string(), game.display().to_string()];
    if settings.console == "series-s" {
        args.push("--series-s".into());
    } else {
        args.push("--res".into());
        args.push("1080to1440".into());
    }
    let dlss = match settings.dlss.as_str() {
        "off" | "dlaa" | "quality" | "balanced" | "performance" => settings.dlss.as_str(),
        "ultraperformance" if darner::selected(settings) => "ultraperformance",
        _ => "quality",
    };
    args.push("--dlss".into());
    args.push(dlss.into());
    if settings.framegen != "0" {
        let times = settings.framegen.parse::<u32>().unwrap_or(2).clamp(2, 6);
        args.push("--framegen".into());
        args.push(times.to_string());
    }
    let fps = settings.fps_cap.parse::<u32>().unwrap_or(1000).clamp(1, 1000);
    args.push("--fps".into());
    args.push(fps.to_string());
    // Experimental profile: the runtime's own official preload, then the game.
    args
}

fn quote_arg(value: &str) -> String {
    if value.contains(' ') || value.contains('\t') || value.contains('"') {
        format!("\"{}\"", value.replace('"', "\\\""))
    } else {
        value.to_string()
    }
}

fn display_command(args: &[String]) -> String {
    format!("VI Mzz Engine.exe {}", args.iter().map(|a| quote_arg(a)).collect::<Vec<_>>().join(" "))
}

fn display_runtime_command(settings: &Settings, args: &[String]) -> String {
    if darner::selected(settings) {
        let name = Path::new(&settings.runtime_path).file_name().and_then(|n| n.to_str()).unwrap_or("VI Mzz Engine.exe");
        return format!("{} {}", name, args.iter().map(|arg| quote_arg(arg)).collect::<Vec<_>>().join(" "));
    }
    display_command(args)
}

/// The card's widest wave, when the runtime's adapter cache names an NVIDIA
/// GPU (`hardware-10de-…`). A preload has no D3D12 device of its own and would
/// otherwise translate for 64-lane waves, while the game translates for the
/// card's 32. The cache is written by an earlier run; no card, no guess.
fn host_wave_env(settings: &Settings) -> Option<(&'static str, &'static str)> {
    let adapters = cache_root(settings).join("cache").join("pipelines").join("adapters");
    let nvidia = fs::read_dir(adapters).ok()?.flatten().any(|entry| {
        entry.file_name().to_string_lossy().to_ascii_lowercase().starts_with("hardware-10de-")
    });
    nvidia.then_some(("DARNER_HOST_MAX_WAVE", "32"))
}

/// Only the paths and the NVIDIA folder: everything else is the runtime's
/// job. `play::prepare()` clears every VICTORY_* it does not keep, then
/// applies the .03 defaults and victory-settings.txt.
fn launch_env(settings: &Settings, root: &Path) -> Vec<(String, String)> {
    if darner::selected(settings) {
        let mut env = darner::env(settings, root);
        if let Some((key, value)) = host_wave_env(settings) {
            env.push((key.into(), value.into()));
        }
        if let Some(streamline) = installed_streamline(settings) {
            env.push(("DARNER_STREAMLINE_DIR".into(), streamline.display().to_string()));
        }
        // The window and taskbar must show the executable's game icon, never
        // the cover art from the title's MicrosoftGame.config logos.
        if std::env::var_os("DARNER_ICON").is_none() {
            env.push(("DARNER_ICON".into(), "0".into()));
        }
        return env;
    }
    let mut env = vec![
        ("VICTORY_HOME".to_string(), root.display().to_string()),
        ("VICTORY_CONFIG".to_string(), root.join("victory.toml").display().to_string()),
        ("VICTORY_DATA_DIR".to_string(), save_data_dir(settings).display().to_string()),
        ("VICTORY_CACHE_DIR".to_string(), cache_root(settings).join("cache").display().to_string()),
        ("VICTORY_MENU_FILE".to_string(), root.join("victory-settings.txt").display().to_string()),
    ];
    if let Some(streamline) = installed_streamline(settings) {
        env.push(("VICTORY_STREAMLINE_DIR".to_string(), streamline.display().to_string()));
    }
    match settings.held_levels.as_str() {
        "0" | "1" => env.push(("VICTORY_HELD_LEVELS".to_string(), settings.held_levels.clone())),
        _ => {}
    }
    env
}

fn installed_streamline(settings: &Settings) -> Option<PathBuf> {
    if let Some((_, root)) = runtime_manager::managed_manifest(&app_paths(), Path::new(&settings.runtime_path)) {
        let bin = Path::new(&settings.runtime_path).parent()?;
        return [bin.join("streamline"), bin.join("nvidia-streamline/bin/x64"),
            root.join("nvidia-streamline/bin/x64")].into_iter().find(|dir| dir.join("sl.interposer.dll").is_file());
    }
    let installed = Path::new(&settings.game_dir).join("VI Mzz Engine.deps").join("nvidia-streamline").join("bin").join("x64");
    if installed.is_dir() { return Some(installed); }
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|path| path.join("victory").join("nvidia-sdk").join("Streamline").join("bin").join("x64"))
        .filter(|path| path.is_dir())
}

/// The F1 changes since the launcher's last write. With `persist`, they are
/// written into settings.json so the next launch keeps them.
fn effective_settings(settings: &Settings, persist: bool) -> (Settings, Vec<String>, Vec<String>) {
    let (next, changes, conflicts) = f1_changes(settings);
    if !changes.is_empty() && persist {
        let _ = save_settings_file(&next);
    }
    (next, changes, conflicts)
}

#[tauri::command(async)]
fn launch_preview(settings: Settings) -> Result<LaunchPreview, String> {
    let settings = integration::verified(settings)?;
    let game = detect_game(&settings.game_dir);
    if !game.valid { return Err(game.message); }
    let runtime = detect_runtime(&settings.runtime_path);
    if !runtime.valid { return Err(runtime.message); }
    let mut settings = settings;
    if settings.runtime_sha.is_empty() {
        settings.runtime_sha = load_settings().runtime_sha;
    }
    let root = data_root(&settings);
    if larp::selected(&settings) {
        let profile = larp::profile_snapshot(&local_root(), &settings)?;
        let executable = Path::new(&settings.runtime_path);
        let manifest = runtime_manager::verify_launch(&app_paths(), executable, &runtime.sha256)?;
        let args = larp::play_args(&settings, Path::new(&game.exe), &profile);
        let mut env = if moonshot::selected(&settings) {
            let mut preview = larp::renderer_command(&settings, &profile);
            moonshot::configure(&mut preview, executable, Path::new(&game.exe), &profile)?;
            moonshot::policy(&mut preview, &settings, manifest.as_ref());
            ultimate::configure_moonshot(&mut preview, &local_root(), manifest.as_ref())?;
            preview.env("LARP_MONITOR", moonshot_display(&settings));
            preview.get_envs().filter_map(|(k,v)|Some((k.to_str()?.to_owned(),v?.to_str()?.to_owned()))).collect()
        } else if continued::selected(&settings) {
            let mut preview = larp::renderer_command(&settings, &profile);
            continued::packs(&mut preview, &local_root())?;
            preview.get_envs().filter_map(|(k,v)|Some((k.to_str()?.to_owned(),v?.to_str()?.to_owned()))).collect()
        } else { larp::env(&settings, &profile) };
        let vice_preview = manifest.as_ref().and_then(moonshot::verified_edition).map(|key|
            moonshot::preview(&local_root(), &settings, key, &env));
        if manifest.is_some_and(|entry| entry.native_monitor_sync) {
            env.push(("MZZ_MONITOR".into(), monitor_environment(&settings.monitor)));
        }
        return Ok(LaunchPreview {
            command: format!("{} {}", quote_arg(&settings.runtime_path), args.iter().map(|arg| quote_arg(arg)).collect::<Vec<_>>().join(" ")),
            args,
            env,
            cwd: executable.parent().unwrap_or(Path::new(".")).display().to_string(),
            menu_file: if moonshot::selected(&settings) { executable.with_file_name("lmb.toml") }
                else { Path::new(&profile.data_dir).join("7952987A/settings.ini") }.display().to_string(),
            vice_preview,
            f1_imported: Vec::new(),
            f1_conflicts: Vec::new(),
        });
    }
    let (effective, f1_imported, f1_conflicts) = effective_settings(&settings, false);
    let args = play_args(&effective, Path::new(&game.exe));
    let cwd = Path::new(&runtime.exe).parent().unwrap_or(Path::new(".")).display().to_string();
    Ok(LaunchPreview {
        vice_preview: None,
        command: display_runtime_command(&effective, &args),
        args,
        env: launch_env(&effective, &root),
        cwd,
        menu_file: f1_path(&effective).display().to_string(),
        f1_imported,
        f1_conflicts,
    })
}

/// A runtime the user parked rather than removed. It keeps its files, stays
/// listed, and refuses to launch until it is enabled again.
const DISABLED_RUNTIME: &str =
    "Ce runtime est désactivé : réactive-le depuis la page Runtimes avant de lancer le jeu.";

fn runtime_disabled(settings: &Settings) -> bool {
    !settings.runtime_path.is_empty()
        && settings
            .disabled_runtimes
            .iter()
            .any(|path| path.eq_ignore_ascii_case(&settings.runtime_path))
}

/// Keep the normal renderer environment filter. Only these two experiments
/// can request a session-local recorder, never a caller-supplied output path.
fn configure_007(cmd: &mut Command, mode: &str) {
    let (release, burst) = match mode.trim() {
        "queue" => ("1", "0"),
        "stream" => ("0", "1"),
        "combined" => ("1", "1"),
        _ => ("0", "0"),
    };
    cmd.env("MZZ_RELEASE_FULL_QUEUE", release)
        .env("MZZ_STORAGE_BURST", burst)
        .env("MZZ_TRACE_RESOURCES", "1");
}

#[test]
fn isolated_007_switches() {
    for (mode, release, burst) in [("queue", "1", "0"), ("stream", "0", "1"),
        ("combined\n", "1", "1"), ("other", "0", "0")] {
        let mut cmd = Command::new("unused");
        configure_007(&mut cmd, mode);
        let vars: BTreeMap<_,_> = cmd.get_envs().map(|(k,v)|
            (k.to_str().unwrap(),v.unwrap().to_str().unwrap())).collect();
        assert_eq!(vars["MZZ_RELEASE_FULL_QUEUE"], release);
        assert_eq!(vars["MZZ_STORAGE_BURST"], burst);
        assert_eq!(vars["MZZ_TRACE_RESOURCES"], "1");
    }
}

fn configure_measurement(cmd: &mut Command, split: bool) {
    // Explicitly set these after renderer_command has removed inherited overrides.
    cmd.env("LARP_SENDPREP", if split { "1" } else { "0" })
        .env("LARP_SLOW_SUBMIT_MS", "15")
        .env("LARP_SUBMIT_PHASE_CLOCKS", "1")
        .env("LARP_CARD_CLOCK", "1");
}

#[test]
fn measurement_survives_environment_filtering() {
    for split in [true, false] {
        let mut cmd = Command::new("unused");
        cmd.env_remove("LARP_SLOW_SUBMIT_MS");
        configure_measurement(&mut cmd, split);
        let vars: BTreeMap<_,_> = cmd.get_envs().map(|(k,v)| (k.to_str().unwrap(),v.unwrap().to_str().unwrap())).collect();
        assert_eq!(vars["LARP_SLOW_SUBMIT_MS"], "15");
        assert_eq!(vars["LARP_CARD_CLOCK"], "1");
        assert_eq!(vars["LARP_SUBMIT_PHASE_CLOCKS"], "1");
        assert_eq!(vars["LARP_SENDPREP"], if split { "1" } else { "0" });
    }
}

fn qualification_arm(native: bool, value: &str) -> Option<bool> {
    match (native, value.trim()) {
        (true, "baseline") => Some(false),
        (true, "split") => Some(true),
        _ => None,
    }
}

#[test]
fn qualification_requires_native_runtime_and_known_arm() {
    assert_eq!(qualification_arm(true, "baseline\n"), Some(false));
    assert_eq!(qualification_arm(true, "split"), Some(true));
    assert_eq!(qualification_arm(false, "split"), None);
    assert_eq!(qualification_arm(true, ""), None);
    assert_eq!(qualification_arm(true, "split --extra"), None);
}

/// Launches the Larp-based runtime from the `Stable` profile. Kept apart from
/// the Darner path: no prepared-runtime receipt, no F1 menu file and no cache
/// compatibility gate — the runtime owns its cache and its settings.
fn launch_larp(settings: Settings) -> Result<(LaunchResult, Child, PathBuf), String> {
    let _mod_lock = mods_manager::LOCK.lock().map_err(|e|e.to_string())?;
    if runtime_disabled(&settings) {
        return Err(DISABLED_RUNTIME.into());
    }
    let game = detect_game(&settings.game_dir);
    if !game.valid { return Err(game.message); }
    let runtime = detect_runtime(&settings.runtime_path);
    if !runtime.valid { return Err(runtime.message); }
    let root = local_root();
    let registered = load_settings();
    if registered.runtime_path != settings.runtime_path || registered.runtime_sha.is_empty()
        || !registered.runtime_sha.eq_ignore_ascii_case(&runtime.sha256) {
        return Err("Enregistre le runtime et vérifie son empreinte avant de le lancer.".into());
    }
    let exe = Path::new(&settings.runtime_path);
    let manifest = runtime_manager::verify_launch(&app_paths(), exe, &runtime.sha256)?;
    let identity = manifest.as_ref().map(|entry| crate::runtime_manager::runtime_label(&entry.name, &entry.version))
        .or_else(|| ultimate_runtime::version(&runtime.sha256).map(str::to_owned));
    let profile = larp::profile(&root, &settings)?;
    let logs = root.join("logs");
    fs::create_dir_all(&logs).map_err(|error| error.to_string())?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|error| error.to_string())?.as_nanos();
    let native_session = cfg!(windows) && manifest.as_ref()
        .is_some_and(|entry| entry.launch_family == "larp" && entry.native_larp_session);
    let arm = std::env::var("MZZ_TRIAL_ARM").ok()
        .or_else(|| fs::read_to_string(root.join("qualification-mode.txt")).ok())
        .and_then(|value| qualification_arm(native_session, &value));
    let qualification = arm.is_some() || (std::env::var_os("MZZ_TEST_DATA_ROOT").is_some()
        && std::env::var("MZZ_PORTABLE").as_deref() == Ok("1"));
    let log_path = if qualification {
        let evidence = root.join("qualification-evidence").join(stamp.to_string());
        fs::create_dir_all(&evidence).map_err(|error| error.to_string())?;
        evidence.join("renderer.log")
    } else {
        logs.join(format!("runtime-{stamp}.log"))
    };
    let mut log = fs::File::create(&log_path).map_err(|error| error.to_string())?;
    let edition_key = manifest.as_ref().and_then(moonshot::verified_edition)
        .unwrap_or(runtime.sha256.as_str());
    ultimate_runtime::mark(&mut log, edition_key).map_err(|error| error.to_string())?;
    #[cfg(windows)]
    if manifest.is_some() {
        if let Err(message) = nvidia_profile::sync_managed(exe) {
            use std::io::Write as _;
            let _ = writeln!(log, "NVIDIA: {message}");
        }
    }
    #[cfg(windows)]
    if let Ok(association) = nvidia_profile::inspect_selected(&settings) {
        if association.profile.is_none() {
            use std::io::Write as _;
            let _ = writeln!(
                log,
                "VI Mzz Launcher: no effective NVIDIA profile was reported for this renderer before launch."
            );
        }
    }
    let log_err = log.try_clone().map_err(|error| error.to_string())?;
    let args = larp::play_args(&settings, Path::new(&game.exe), &profile);
    let mut cmd = larp::renderer_command(&settings, &profile);
    let requested_packs = if moonshot::selected(&settings) {
        moonshot::configure(&mut cmd, exe, Path::new(&game.exe), &profile)?;
        moonshot::policy(&mut cmd, &settings, manifest.as_ref());
        if (settings.vice.shadow_test || settings.vice.shadow_medium) && settings.profile.eq_ignore_ascii_case("stable")
            && manifest.as_ref().is_some_and(moonshot::is_compat) {
            let copy = log_path.with_extension("shadows.toml");
            moonshot::shadow_copy(&exe.with_file_name("lmb.toml"), &copy, settings.vice.shadow_medium)?;
            cmd.env("LARP_CONFIG", copy);
        }
        // Native hitch recorder, separate per run. No synchronous debug logging.
        cmd.env("LARP_FLIGHT_RECORDER", log_path.with_extension("flight.csv"));
        ultimate::configure_moonshot(&mut cmd, &root, manifest.as_ref())?
    } else if continued::selected(&settings) {
        Some(continued::packs(&mut cmd, &root)?)
    } else {
        ultimate::configure_lite1(&mut cmd, &root, &runtime.sha256)?;
        None
    };
    if larp::Kind::of(exe) == larp::Kind::Vodka {
        use std::io::Write as _;
        let _ = writeln!(log, "MZZ requested profile={:?} console={} rt={} streaming={}",
            settings.profile, profile.console, profile.rt, larp::streaming_summary(&cmd));
    }
    let native_monitor_sync = manifest.as_ref().is_some_and(|entry| entry.native_monitor_sync);
    let monitor = if moonshot::selected(&settings) {
        moonshot_display(&settings)
    } else if continued::selected(&settings) && !settings.monitor_device.is_empty() {
        let id = monitors::find_device(&settings.monitor_device)
            .ok_or("Écran sélectionné absent. Rebranche-le ou choisis un autre écran.")?;
        cmd.env("LARP_DISPLAY", &id);
        id
    } else if launcher_display(&settings) {
        checked_display(&settings.monitor, monitor_preference)?
    } else if native_monitor_sync {
        let monitor = monitor_environment(&settings.monitor);
        cmd.env("MZZ_MONITOR", &monitor);
        monitor
    } else {
        runtime_monitor_override(&settings, &profile).unwrap_or_else(|| settings.monitor.clone())
    };
    let stop_file = log_path.with_extension("native-stop");
    if native_session {
        if !monitor.is_empty() {
            cmd.env("LARP_MONITOR", &monitor);
        }
        cmd.env("LARP_PGO_STOP_FILE", &stop_file);
    }
    // Keep the inherited filter and record native store replies even when the
    // rest of the renderer is filtered to warnings.
    let inherited_log = std::env::var("RUST_LOG").unwrap_or_default();
    let log_filter = inherited_log.trim();
    let log_filter = if log_filter.is_empty() { "info" } else { log_filter };
    let measured;
    let log_filter = if manifest.as_ref().is_some_and(|entry| entry.build_id == "mzz-dstorage-077") {
        // Request aggregate queue reports, never a trace of every file read.
        cmd.env("LARP_THIN_TRACE_MS", "25");
        measured = format!("{log_filter},larp_hle::modules::dstorage::stats=debug");
        measured.as_str()
    } else {
        log_filter
    };

    if qualification {
        let evidence = log_path.parent().expect("qualification log directory");
        if let Some(split) = arm {
            cmd.env("LARP_FLIGHT_RECORDER", evidence.join("flight.csv"));
            configure_measurement(&mut cmd, split);
            if manifest.as_ref().is_some_and(|entry| entry.build_id == "mzz-007-rc1-lmb063") {
                let mode = fs::read_to_string(root.join("mzz007-mode.txt")).unwrap_or_default();
                configure_007(&mut cmd, &mode);
            }
        }
        cmd.env("MZZ_CRASH_DUMP_DIR", evidence);
        let native = Path::new(&profile.data_dir).join("7952987A").join("settings.ini");
        if native.is_file() {
            fs::copy(&native, evidence.join("settings-before.ini")).map_err(|error| error.to_string())?;
        }
        if std::env::var("MZZ_QUALIFICATION_DRED").as_deref() == Ok("1") {
            cmd.env("LARP_D3D12_DRED", "1");
        }
        let log_filter = if arm.is_some() { "info" } else { log_filter };
        let evidence_filter = if std::env::var("MZZ_QUALIFICATION_TRACE").as_deref() == Ok("1")
            || std::env::var("MZZ_QUALIFICATION_DRED").as_deref() == Ok("1")
        {
            ",larp_gpu::pipeline=debug,larp_gpu::shader_cache=info,larp_hle::modules::dstorage=info"
        } else {
            ""
        };
        cmd.env("LARP_LOG", format!(
            "{log_filter},larp_hle::modules::xstore=info{evidence_filter}"
        ));
        let mut recorded = serde_json::to_value(&profile).map_err(|e| e.to_string())?;
        if native_session && larp::Kind::of(exe) == larp::Kind::Larp {
            recorded["rt"] = serde_json::Value::Null;
            recorded["rt_source"] = "native renderer.log".into();
        }
        let requested = serde_json::json!({
            "profile": recorded,
            "renderer_sha256": runtime.sha256,
            "launcher_version": env!("CARGO_PKG_VERSION"),
            "session_unix_ns": stamp.to_string(),
            "environment": cmd.get_envs().filter_map(|(key, value)| {
                let key = key.to_str()?;
                if !key.starts_with("LARP_") && !key.starts_with("MZZ_") { return None; }
                Some((key.to_owned(), value?.to_string_lossy().into_owned()))
            }).collect::<BTreeMap<_, _>>()
        });
        atomic_write(&evidence.join("launch-settings.json"), &serde_json::to_vec_pretty(&requested)
            .map_err(|error| error.to_string())?).map_err(|error| error.to_string())?;
    } else {
        let extra = if continued::vice(&settings) { ",mzz_stream=info" } else { "" };
        cmd.env("LARP_LOG", format!("{log_filter},larp_hle::modules::xstore=info{extra}"));
    }
    cmd.args(&args);
    cmd.stdout(Stdio::from(log)).stderr(Stdio::from(log_err)).stdin(Stdio::null());
    let vice_telemetry = continued::vice(&settings).then(|| log_path.with_extension("system.csv"));
    let (config_sha256, picture_at_launch) = if continued::selected(&settings) {
        continued::session_picture(Path::new(&profile.data_dir))
    } else {
        moonshot::session_picture(&cmd)
    };
    let monitor_started = SystemTime::now();
    let child = cmd.spawn().map_err(|error| format!("lancement : {error}"))?;
    #[cfg(windows)]
    let child = {
        let mut child = child;
        if let Err(error) = game_job::track(&root, &child) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("Suivi de la session impossible : {error}"));
        }
        child
    };
    let pid = child.id();
    #[cfg(windows)]
    {
        *NATIVE_GAME_STOP.lock().unwrap_or_else(|error| error.into_inner()) =
            native_session.then_some((pid, stop_file));
        *RT_SESSION.lock().unwrap_or_else(|e| e.into_inner()) =
            native_session.then(|| (pid, settings.runtime_path.clone(), log_path.clone()));
    }
    LAST_GAME_PID.store(pid, Ordering::SeqCst);
    if native_monitor_sync {
        *MONITOR_SESSION.lock().unwrap_or_else(|error| error.into_inner()) = Some(MonitorSession {
            pid,
            started: monitor_started,
            path: Path::new(&profile.data_dir).join("mzz-monitor.txt"),
        });
    }
    if continued::selected(&settings) || moonshot::selected(&settings) || runtime.sha256.eq_ignore_ascii_case(ultimate::LMB_081) {
        mzz_trophies::start_lmb(pid, root.clone(), PathBuf::from(&profile.data_dir));
    }
    #[cfg(windows)]
    if let Some(path) = vice_telemetry.as_ref() {
        flight_rc2::hardware::start(pid, path.clone());
    }
    #[cfg(windows)]
    if edition_key == moonshot::RC2_DLL {
        if let Some(path) = cmd.get_envs().find_map(|(key, value)| {
            (key == "LARP_FLIGHT_RECORDER").then_some(value?).map(PathBuf::from)
        }) {
            flight_rc2::hardware::start(pid, path.with_extension("system.csv"));
        }
    }
    ultimate_runtime::start(&root, log_path.clone(), stamp, pid, edition_key, identity.as_deref(), requested_packs);
    let receipt = serde_json::json!({
        "session": stamp.to_string(), "pid": pid, "renderer": exe, "sha256": runtime.sha256,
        "edition_key": edition_key, "requested_packs": requested_packs,
        "runtime": identity, "args": args, "cwd": cmd.get_current_dir(), "requested_profile": &profile,
        "flight_recorder": cmd.get_envs().find_map(|(k, v)| (k == "LARP_FLIGHT_RECORDER").then_some(v?).and_then(|v| v.to_str())),
        "config_sha256": config_sha256, "picture_at_launch": picture_at_launch,
        "system_samples": vice_telemetry,
        "launcher_version": env!("CARGO_PKG_VERSION"),
        "vice_requested": moonshot::selected(&settings).then_some(&settings.vice),
        "vice_environment": moonshot::launch_values(&cmd),
        "cache": profile.cache_dir, "data": profile.data_dir, "monitor_preference": settings.monitor, "monitor_requested": monitor, "log": log_path,
        "nvidia": nvidia_profile::inspect_selected(&settings)
    });
    if let Ok(bytes) = serde_json::to_vec_pretty(&receipt) {
        let _ = atomic_write(&logs.join(format!("runtime-session-{stamp}.json")), &bytes);
    }
    if continued::selected(&settings) || moonshot::selected(&settings) {
        monitors::watch_startup(pid, &monitor, profile.display_mode == "borderless", log_path.with_extension("display.json"));
    } else if !native_session && !native_monitor_sync {
        monitors::place_game_window(pid, &monitor);
    }
    integration::track_state(pid, logs.join(format!("session-{stamp}.state")));
    #[cfg(windows)]
    {
        // The cover asset the shortcut uses, not the generic icon of the
        // title's executable: the taskbar, Alt-Tab and the window must all
        // show the same image.
        let icon = local_game_icon(&settings).unwrap_or_else(|| PathBuf::from(&game.exe));
        watch_game_window_icon(&icon);
    }
    let command = format!("{} {}", profile.runtime, args.join(" "));
    Ok((
        LaunchResult {
            pid,
            log: log_path.display().to_string(),
            command,
            migrated_save: false,
            f1_imported: Vec::new(),
            f1_conflicts: Vec::new(),
            runtime_changed: settings.runtime_sha != runtime.sha256,
        },
        child,
        log_path.with_extension("request"),
    ))
}

#[tauri::command]
fn launch_game_inner(settings: Settings, force_preload: bool) -> Result<(LaunchResult, Child, PathBuf), String> {
    if runtime_disabled(&settings) {
        return Err(DISABLED_RUNTIME.into());
    }
    if larp::selected(&settings) {
        return launch_larp(settings);
    }
    let settings = integration::verified(settings)?;
    let game = detect_game(&settings.game_dir);
    if !game.valid { return Err(game.message); }
    let runtime = detect_runtime(&settings.runtime_path);
    if !runtime.valid { return Err(runtime.message); }
    let mut settings = settings;
    if settings.runtime_sha.is_empty() {
        settings.runtime_sha = load_settings().runtime_sha;
    }
    let exe = Path::new(&settings.runtime_path);
    let manifest = runtime_manager::verify_launch(&app_paths(), exe, &runtime.sha256)?;
    if manifest.is_some() {
        if let Err(message) = nvidia_profile::sync_managed(exe) {
            eprintln!("NVIDIA: {message}");
        }
    }
    let native_darner = manifest.as_ref()
        .is_some_and(|entry| entry.launch_family == "darner" && entry.contract == 0);
    let root = data_root(&settings);
    let data = save_data_dir(&settings);
    let cache = cache_root(&settings).join("cache");
    let logs = root.join("logs");
    for d in [&data, &cache, &logs] { fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    if darner::selected(&settings) && !native_darner && settings.profile == "stable" {
        let managed = is_managed_runtime(&settings);
        if !managed {
            let game = detect_game(&settings.game_dir);
            if game.valid {
                let installed = Path::new(&game.exe).parent().unwrap_or(Path::new(".")).join("VI Mzz Engine.exe");
                if Path::new(&settings.runtime_path) != installed {
                    return Err(format!("Le profil stable lance uniquement l’installation officielle : {}", installed.display()));
                }
            }
        }
        ensure_cache_compatible(&settings)?;
    }
    if darner::selected(&settings) && !native_darner && host_pipeline_library(&settings).is_none() && !force_preload {
        return Err("La bibliothèque de pipelines n’est pas encore construite. Ouvre « Précharger shaders & pipelines », laisse la préparation se terminer, puis lance le jeu.".into());
    }

    let runtime_changed = settings.runtime_sha != runtime.sha256;
    settings.runtime_sha = runtime.sha256.clone();

    let (settings, f1_imported, f1_conflicts) = effective_settings(&settings, true);
    if !native_darner { write_victory_toml(&root, &settings)?; }
    if darner::official(&settings).is_none() {
        write_menu_file(&root, &settings)?;
    }
    let migrated = if native_darner { None } else { ensure_legacy_save(&settings)? };
    if let Some(profile) = resolve_save_profile(&settings) {
        let profile_dir = data.join(&profile);
        if profile_dir.is_dir() {
            create_save_backup(&settings, &profile)?;
        }
    }
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos();
    let log_path = logs.join(format!("runtime-{stamp}.log"));
    let restart = logs.join(format!("restart-{stamp}.request"));
    let log = fs::File::create(&log_path).map_err(|e| e.to_string())?;
    let log_err = log.try_clone().map_err(|e| e.to_string())?;
    let mut args = play_args(&settings, Path::new(&game.exe));
    if force_preload && !args.iter().any(|a| a == "--preload") {
        args.push("--preload".into());
    }
    let mut cmd = background_command(&settings.runtime_path);
    darner::isolate_env(&mut cmd, &settings);
    cmd.args(&args);
    let restart_key = if darner::selected(&settings) { "DARNER_MZZ_RESTART_FILE" } else { "VICTORY_MZZ_RESTART_FILE" };
    cmd.env(restart_key, &restart);
    for (key, value) in launch_env(&settings, &root) {
        cmd.env(key, value);
    }
    if let Some(dir) = Path::new(&settings.runtime_path).parent() {
        cmd.current_dir(dir);
    }
    cmd.stdout(Stdio::from(log)).stderr(Stdio::from(log_err)).stdin(Stdio::null());
    let child = cmd.spawn().map_err(|e| format!("lancement: {e}"))?;
    #[cfg(windows)]
    let child = {
        let mut child = child;
        if let Err(error) = game_job::track(&local_root(), &child) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("Suivi de la session impossible : {error}"));
        }
        child
    };
    let pid = child.id();
    LAST_GAME_PID.store(pid, Ordering::SeqCst);
    if let Some(manifest) = manifest {
        let receipt = serde_json::json!({
            "session": stamp.to_string(), "pid": pid, "renderer": settings.runtime_path,
            "sha256": runtime.sha256, "runtime": crate::runtime_manager::runtime_label(&manifest.name, &manifest.version),
            "args": args, "cwd": Path::new(&settings.runtime_path).parent(),
            "cache": cache, "data": data, "monitor_requested": settings.monitor,
            "log": log_path,
        });
        if let Ok(bytes) = serde_json::to_vec_pretty(&receipt) {
            let _ = atomic_write(&log_path.with_extension("session.json"), &bytes);
        }
    }
    write_last_session(&root, &settings, &log_path);
    monitors::place_game_window(pid, &settings.monitor);
    integration::track_state(pid, restart.with_extension("state"));
    #[cfg(windows)]
    watch_game_window_icon(Path::new(&game.exe));
    Ok((LaunchResult {
        pid,
        log: log_path.display().to_string(),
        command: display_runtime_command(&settings, &args),
        migrated_save: migrated.is_some(),
        f1_imported,
        f1_conflicts,
        runtime_changed,
    }, child, restart))
}

#[tauri::command]
fn launch_game() -> Result<LaunchResult, String> {
    let _guard = integration::TASK.lock().map_err(|e| e.to_string())?;
    // One snapshot after acquiring the launch lock, even on a second-instance shortcut.
    let settings = load_settings();
    if !settings.onboarding_done { return Err("Configurez le jeu dans le launcher.".into()); }
    if any_game_running() || preload_status().state == "running" {
        return Err("Un processus du launcher est déjà actif.".into());
    }
    let (result, child, restart) = launch_game_inner(settings.clone(), false)?;
    let log = PathBuf::from(&result.log);
    std::thread::spawn(move || integration::watch_game(child, restart, log, settings));
    Ok(result)
}

#[cfg(windows)]
fn apply_launcher_window_icon(window: &tauri::WebviewWindow) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, LoadImageW, SendMessageW, SetClassLongPtrW, GCLP_HICON, GCLP_HICONSM,
        ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_LOADFROMFILE, SM_CXICON, SM_CXSMICON, SM_CYICON,
        SM_CYSMICON, WM_SETICON,
    };

    let Ok(hwnd) = window.hwnd() else { return };
    let root = local_root();
    if fs::create_dir_all(&root).is_err() {
        return;
    }
    let path = root.join("launcher-icon.ico");
    if fs::write(&path, LAUNCHER_ICON).is_err() {
        return;
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe {
        let hwnd = hwnd.0 as *mut core::ffi::c_void;
        let big_w = GetSystemMetrics(SM_CXICON);
        let big_h = GetSystemMetrics(SM_CYICON);
        let small_w = GetSystemMetrics(SM_CXSMICON);
        let small_h = GetSystemMetrics(SM_CYSMICON);
        let large = LoadImageW(
            std::ptr::null_mut(),
            wide.as_ptr(),
            IMAGE_ICON,
            big_w,
            big_h,
            LR_LOADFROMFILE,
        );
        let small = LoadImageW(
            std::ptr::null_mut(),
            wide.as_ptr(),
            IMAGE_ICON,
            small_w,
            small_h,
            LR_LOADFROMFILE,
        );
        if !large.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, large as isize);
            SetClassLongPtrW(hwnd, GCLP_HICON, large as isize);
        }
        if !small.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, small as isize);
            SetClassLongPtrW(hwnd, GCLP_HICONSM, small as isize);
        }
    }
}

#[cfg(windows)]
#[cfg(windows)]
/// Clip the splash window itself to the same rounded outline as its card, so
/// the desktop shows through the corners without a transparent WebView (which
/// paints white before its page loads on WebView2).
fn round_splash_window(window: &tauri::WebviewWindow) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;
    if let Ok(hwnd) = window.hwnd() {
        let hwnd = hwnd.0 as *mut core::ffi::c_void;
        unsafe {
            let mut rect = RECT { left: 0, top: 0, right: 300, bottom: 300 };
            GetClientRect(hwnd, &mut rect);
            let width = rect.right.max(300);
            let height = rect.bottom.max(300);
            let dpi = GetDpiForWindow(hwnd).max(96);
            let radius = (22 * dpi / 96) as i32;
            let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius * 2, radius * 2);
            if !region.is_null() {
                SetWindowRgn(hwnd, region, 1);
            }
        }
    }
}

fn apply_dark_titlebar(window: &tauri::WebviewWindow) {
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    if let Ok(hwnd) = window.hwnd() {
        let hwnd = hwnd.0 as *mut core::ffi::c_void;
        unsafe {
            let on: i32 = 1;
            DwmSetWindowAttribute(hwnd, 20, &on as *const _ as *const _, 4);
            let corner: i32 = 2;
            DwmSetWindowAttribute(hwnd, 33, &corner as *const _ as *const _, 4);
            let caption: u32 = 0x001B1512;
            DwmSetWindowAttribute(hwnd, 35, &caption as *const _ as *const _, 4);
            let text: u32 = 0x00F8F4F2;
            DwmSetWindowAttribute(hwnd, 36, &text as *const _ as *const _, 4);
            let border: u32 = 0x002A2F3A;
            DwmSetWindowAttribute(hwnd, 34, &border as *const _ as *const _, 4);
        }
    }
}

fn find_game_icon(root: &Path, depth: usize) -> Option<PathBuf> {
    if depth == 0 { return None; }
    let Ok(entries) = fs::read_dir(root) else { return None };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_game_icon(&path, depth - 1) { return Some(found); }
        } else if path.file_name().is_some_and(|name| name.eq_ignore_ascii_case("game-icon.ico")) {
            return Some(path);
        }
    }
    None
}

/// The game icon used by the shortcut. It is never bundled: the launcher
/// reuses a local `game-icon.ico` (data root, game folder, or the old 0.6.x
/// MzzLauncher), then falls back to the game executable's own icon.
fn local_game_icon(settings: &Settings) -> Option<PathBuf> {
    let paths = app_paths();
    for candidate in [
        paths.data_root.join("game-icon.ico"),
        Path::new(&settings.game_dir).join("game-icon.ico"),
        Path::new(&settings.game_dir).join("VI Mzz Engine.ico"),
    ] {
        if candidate.is_file() { return Some(candidate); }
    }
    let parent = Path::new(&settings.game_dir).parent()?;
    find_game_icon(parent, 3)
}

#[tauri::command]
fn create_desktop_shortcut() -> Result<shortcuts::ShortcutResult, String> {
    let settings = load_settings();
    let game = detect_game(&settings.game_dir);
    if !game.valid {
        return Err(game.message);
    }
    let launcher = stable_launcher(&std::env::current_exe().map_err(|e| e.to_string())?);
    let runtime = if larp::selected(&settings) {
        PathBuf::from(&settings.runtime_path)
    } else {
        let runtime = Path::new(&settings.game_dir).join("VI Mzz Engine.exe");
        if !runtime.is_file() || stable_runtime_manifest(&settings).is_none() {
            return Err("Le renderer stable n’est pas installé dans le dossier du jeu : lance d’abord la mise à jour du runtime.".into());
        }
        runtime
    };
    let icon = local_game_icon(&settings).unwrap_or_else(|| PathBuf::from(&game.exe));
    shortcuts::create(Path::new(&game.exe), &runtime, &launcher, &icon)
}

#[tauri::command]
fn take_launch_request() -> LaunchRequest {
    let launch = PENDING_LAUNCH.swap(false, Ordering::SeqCst);
    let background = PENDING_BACKGROUND.swap(false, Ordering::SeqCst);
    LaunchRequest { launch, background }
}

#[tauri::command]
fn take_quit_request() -> bool {
    PENDING_QUIT.swap(false, Ordering::SeqCst)
}

#[tauri::command]
fn quit_app(app: tauri::AppHandle) -> Result<(), String> {
    let _guard = integration::TASK.lock().map_err(|e| e.to_string())?;
    if preload_status().state == "running" {
        return Err("preload_active".into());
    }
    if any_game_running() {
        return Err("game_active".into());
    }
    QUITTING.store(true, Ordering::SeqCst);
    app.exit(0);
    Ok(())
}

/// The entry point a shortcut must keep: when the launcher runs from
/// `<root>\versions\<v>\`, prefer the deployment script's executable at the
/// root. Older installations may still expose their stable entry via `current`.
fn stable_launcher(launcher: &Path) -> PathBuf {
    let Some(version_dir) = launcher.parent() else { return launcher.to_path_buf() };
    let named_versions = version_dir
        .parent()
        .and_then(|p| p.file_name())
        .is_some_and(|name| name.eq_ignore_ascii_case("versions"));
    if !named_versions {
        return launcher.to_path_buf();
    }
    let Some(root) = version_dir.parent().and_then(|p| p.parent()) else { return launcher.to_path_buf() };
    let active = root.join("VI Mzz Launcher.exe");
    if active.is_file() {
        return active;
    }
    let stable = root.join("current").join("VI Mzz Launcher.exe");
    if stable.is_file() { stable } else { launcher.to_path_buf() }
}

#[tauri::command]
fn splash_step(app: tauri::AppHandle, step: String) {
    let step = step.trim().to_string();
    if step.is_empty() { return; }
    if let Ok(mut current) = SPLASH_STEP.lock() { *current = step.clone(); }
    logging::event("startup", "info", "splash_step", serde_json::json!({ "step": step }));
    if let Some(splash) = app.get_webview_window("splash") {
        let quoted = serde_json::to_string(&step).unwrap_or_else(|_| "\"\"".into());
        let _ = splash.eval(&format!("window.setStep && window.setStep({quoted})"));
        let _ = splash.emit("splash-step", step);
    }
}

#[tauri::command]
fn splash_update_view(app: tauri::AppHandle, phase: String, version: String, message: String, percent: Option<f64>) -> Result<bool, String> {
    let Some(splash) = app.get_webview_window("splash") else { return Ok(false); };
    if phase == "offer" {
        splash.set_size(tauri::LogicalSize::new(430.0, 335.0)).map_err(|e| e.to_string())?;
        let _ = splash.center();
        #[cfg(windows)]
        round_splash_window(&splash);
        let _ = splash.set_focus();
    }
    let payload = serde_json::json!({ "phase":phase, "version":version, "message":message, "percent":percent });
    splash.eval(&format!("window.showStartupUpdate?.({payload})")).map_err(|e| e.to_string())?;
    Ok(true)
}

#[tauri::command]
fn splash_update_choice(window: tauri::WebviewWindow, choice: String) -> Result<(), String> {
    if window.label() != "splash" || !matches!(choice.as_str(), "install" | "later") {
        return Err("Action de démarrage invalide.".into());
    }
    window.emit_to("main", "startup-update-choice", choice).map_err(|e| e.to_string())
}

#[tauri::command]
fn splash_current_step() -> String {
    SPLASH_STEP
        .lock()
        .map(|value| if value.is_empty() { "Démarrage…".to_string() } else { value.clone() })
        .unwrap_or_else(|_| "Démarrage…".to_string())
}

#[tauri::command]
fn splash_close(app: tauri::AppHandle) {
    MAIN_UI_READY.store(true, Ordering::SeqCst);
    if !SILENT_BOOT.load(Ordering::SeqCst) {
        show_main(&app);
        logging::event("startup", "info", "main_window_shown", serde_json::json!({}));
    }
}

static MAIN_UI_READY: AtomicBool = AtomicBool::new(false);

fn launch_from_shortcut(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let result = launch_game().map(|_| ());
        if let Err(message) = result {
            if any_game_running() {
                return;
            }
            SILENT_BOOT.store(false, Ordering::SeqCst);
            logging::event("shortcuts", "error", "shortcut_launch_failed", serde_json::json!({"message": message}));
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || show_main(&handle));
            let _ = app.emit("shortcut-launch-error", message);
        }
    });
}

fn show_main(app: &tauri::AppHandle) {
    if !MAIN_UI_READY.load(Ordering::SeqCst) {
        return;
    }
    if let Some(splash) = app.get_webview_window("splash") {
        let _ = splash.close();
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// "Mettre en arrière-plan": the window leaves the taskbar but the tray icon
/// and the process stay, and the same window comes back on "Ouvrir".
/// Keep the window inside the real work area of its monitor. The saved size
/// may have been produced on another DPI/monitor; a window taller than the
/// work area is clamped, and an off-screen origin is pulled back in. Runs after
/// the frontend has restored its saved size.
#[cfg(windows)]
fn clamp_window_to_work_area(hwnd: *mut core::ffi::c_void) -> Result<(), String> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER,
    };
    let mut rect: RECT = unsafe { core::mem::zeroed() };
    if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
        return Err("GetWindowRect a échoué.".into());
    }
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let mut info: MONITORINFO = unsafe { core::mem::zeroed() };
    info.cbSize = core::mem::size_of::<MONITORINFO>() as u32;
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return Err("GetMonitorInfoW a échoué.".into());
    }
    let work = info.rcWork;
    let margin = 12;
    let max_w = (work.right - work.left - 2 * margin).max(640);
    let max_h = (work.bottom - work.top - 2 * margin).max(480);
    let mut width = (rect.right - rect.left).min(max_w);
    let mut height = (rect.bottom - rect.top).min(max_h);
    let min_x = work.left + margin;
    let min_y = work.top + margin;
    let max_x = (work.right - width - margin).max(min_x);
    let max_y = (work.bottom - height - margin).max(min_y);
    let x = rect.left.clamp(min_x, max_x);
    let y = rect.top.clamp(min_y, max_y);
    if x != rect.left || y != rect.top || width != rect.right - rect.left || height != rect.bottom - rect.top {
        unsafe {
            SetWindowPos(hwnd, core::ptr::null_mut(), x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
    Ok(())
}

#[cfg(windows)]
#[tauri::command]
fn fit_window(window: tauri::WebviewWindow) -> Result<(), String> {
    let hwnd = window.hwnd().map_err(|e| e.to_string())?;
    clamp_window_to_work_area(hwnd.0 as *mut core::ffi::c_void)
}

/// Restores the last outer origin without touching the size, then clamps the
/// rectangle to the monitor work area. Coordinates are physical pixels.
#[cfg(windows)]
#[tauri::command]
fn move_window(window: tauri::WebviewWindow, x: i32, y: i32) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    };
    let hwnd = window.hwnd().map_err(|e| e.to_string())?;
    let hwnd = hwnd.0 as *mut core::ffi::c_void;
    unsafe {
        SetWindowPos(hwnd, core::ptr::null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
    clamp_window_to_work_area(hwnd)
}

#[cfg(not(windows))]
#[tauri::command]
fn fit_window(_window: tauri::WebviewWindow) -> Result<(), String> { Ok(()) }

#[cfg(not(windows))]
#[tauri::command]
fn move_window(_window: tauri::WebviewWindow, _x: i32, _y: i32) -> Result<(), String> { Ok(()) }

#[tauri::command]
fn hide_main(app: tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}


fn setup_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::TrayIconBuilder;

    let open = MenuItem::with_id(app, "tray-open", "Ouvrir", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "tray-quit", "Quitter complètement", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let mut builder = TrayIconBuilder::with_id("mzz-tray")
        .menu(&menu)
        .tooltip("VI Mzz Launcher")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "tray-open" => show_main(app),
            "tray-quit" => {
                // The same confirmation the close button shows: a launcher that
                // owns a running game must not disappear without an explicit
                // "Quitter complètement".
                show_main(app);
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.emit("mzz-quit-requested", ());
                }
            }
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

#[cfg(test)]
static TEST_ROOT: Mutex<()> = Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_settings_file_written_with_a_bom_still_parses() {
        let text = "\u{feff}{\"schema_version\":4}";
        assert_eq!(without_bom(text), "{\"schema_version\":4}");
        assert!(serde_json::from_str::<Settings>(without_bom(text)).is_ok());
        assert_eq!(without_bom("{}"), "{}");
    }

    #[test]
    fn prepared_runtime_requires_a_matching_path_and_sha() {
        let root = std::env::temp_dir().join(format!("mzz-prepared-runtime-{}", std::process::id()));
        fs::create_dir_all(root.join("runtimes")).unwrap();
        let runtime = root.join("victory.exe");
        fs::write(&runtime, b"fixture").unwrap();
        let marker = root.join("preload-inputs.json");
        fs::write(&marker, b"{}").unwrap();
        let sha = "a".repeat(64);
        let receipt = root.join("runtimes").join(format!("{sha}.json"));
        let body = serde_json::json!({"name":"Candidate", "version":"test", "path":runtime, "sha256":sha});
        fs::write(&receipt, serde_json::to_vec(&body).unwrap()).unwrap();
        let mut settings = Settings { runtime_sha: sha, runtime_path: runtime.display().to_string(), ..Settings::default() };
        assert!(prepared_runtime(&root, &settings).is_some());
        settings.runtime_path = root.join("another").join("victory.exe").display().to_string();
        assert!(prepared_runtime(&root, &settings).is_none());
        settings.runtime_path = runtime.display().to_string();
        settings.runtime_sha = "b".repeat(64);
        assert!(prepared_runtime(&root, &settings).is_none());
        for file in [receipt, marker, runtime] {
            fs::remove_file(file).unwrap();
        }
        fs::remove_dir(root.join("runtimes")).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn replacing_a_registered_runtime_requires_explicit_selection() {
        let old = Settings { runtime_path: "victory.exe".into(), runtime_sha: "a".repeat(64), ..Settings::default() };
        let mut edited = old.clone();
        let runtime = Detection {
            valid: true, path: old.runtime_path.clone(), exe: old.runtime_path.clone(),
            size: 2_000_000, sha256: "b".repeat(64), message: String::new(),
        };
        let pin = settings_runtime_pin(&old, &edited, &runtime, false).unwrap();
        assert_eq!(pin, old.runtime_sha);
        assert!(integration::check_runtime_pin(&runtime, &pin, None).is_err());
        assert!(settings_runtime_pin(&old, &edited, &runtime, true).is_err());
        edited.runtime_sha = runtime.sha256.clone();
        let pin = settings_runtime_pin(&old, &edited, &runtime, true).unwrap();
        assert!(integration::check_runtime_pin(&runtime, &pin, None).is_ok());
        assert!(integration::check_runtime_pin(&runtime, "", None).is_err());
    }
    #[test]
    fn a_portable_tree_without_manifest_falls_back_to_the_recorded_pin() {
        let root = std::env::temp_dir().join(format!("mzz-portable-pin-{}", std::process::id()));
        fs::create_dir_all(root.join("runtime")).unwrap();
        let exe = root.join("runtime").join("victory.exe");
        fs::write(&exe, b"stub").unwrap();
        let runtime = Detection {
            valid: true, path: exe.display().to_string(), exe: exe.display().to_string(),
            size: 2_000_000, sha256: "a".repeat(64), message: String::new(),
        };
        assert!(integration::fixed_runtime(&root));
        assert!(!root.join("runtime.sha256").exists());
        assert!(integration::check_runtime_pin(&runtime, &runtime.sha256, Some(&root)).is_ok());
        assert!(integration::check_runtime_pin(&runtime, &"b".repeat(64), Some(&root)).is_err());
        fs::remove_file(&exe).unwrap();
        fs::remove_dir(root.join("runtime")).unwrap();
        fs::remove_dir(&root).unwrap();
    }
    #[test]
    fn play_arguments_use_the_official_entry_point() {
        let mut settings = Settings::default();
        settings.console = "series-s".into();
        settings.dlss = "quality".into();
        settings.framegen = "0".into();
        settings.fps_cap = "1000".into();
        settings.dlss_model = String::new();
        settings.ray_tracing = "0".into();
        let args = play_args(&settings, Path::new(r"C:\Games\GTA VI\game_scarlett_master.exe"));
        assert_eq!(args[0], "play");
        assert!(args.iter().any(|a| a == "--series-s"));
        assert!(!args.iter().any(|a| a == "run" || a == "--execute" || a == "--console"));
        assert!(display_command(&args).starts_with("VI Mzz Engine.exe play "));
    }

    #[test]
    fn f1_only_imports_changed_keys() {
        let _guard = TEST_ROOT.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("mzz-f1-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        std::env::set_var("MZZ_TEST_DATA_ROOT", &dir);
        let mut settings = Settings::default();
        settings.relay = "2".into();
        settings.thin = "1".into();
        let mut snapshot = HashMap::new();
        snapshot.insert("VICTORY_RELAY".to_string(), "2".to_string());
        snapshot.insert("VICTORY_THIN".to_string(), "1".to_string());
        save_f1_snapshot(&settings, &snapshot);
        fs::write(f1_path(&settings), "VICTORY_RELAY=2\nVICTORY_THIN=\n").unwrap();
        let (next, changes, conflicts) = f1_changes(&settings);
        assert_eq!(next.relay, "2");
        assert_eq!(next.thin, "0");
        assert!(changes.iter().any(|c| c.starts_with("Thin Lists")));
        assert!(conflicts.is_empty());
        std::env::remove_var("MZZ_TEST_DATA_ROOT");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn direct_f1_change_is_not_baselined_by_startup_migration() {
        let _guard = TEST_ROOT.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("mzz-f1-shared-{}", std::process::id()));
        let shared = std::env::temp_dir().join(format!("mzz-f1-home-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&shared);
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(&shared).unwrap();
        std::env::set_var("MZZ_TEST_DATA_ROOT", &dir);
        let previous_home = std::env::var_os("DARNER_HOME");
        std::env::set_var("DARNER_HOME", &shared);
        let mut settings = Settings::default();
        settings.runtime_path = "VI Mzz Engine.exe".into();
        let mut snapshot = HashMap::new();
        snapshot.insert("DARNER_MENU_FPS".to_string(), "1000".to_string());
        save_f1_snapshot(&settings, &snapshot);
        fs::write(f1_path(&settings), "DARNER_MENU_FPS=777
").unwrap();
        ensure_shared_menu(&settings, "test").unwrap();
        assert_eq!(
            load_f1_snapshot(&settings).values.get("DARNER_MENU_FPS").map(String::as_str),
            Some("1000")
        );
        let (next, changes, _) = f1_changes(&settings);
        assert_eq!(next.fps_cap, "777");
        assert!(changes.iter().any(|c| c.starts_with("Limite FPS")));
        match previous_home {
            Some(value) => std::env::set_var("DARNER_HOME", value),
            None => std::env::remove_var("DARNER_HOME"),
        }
        std::env::remove_var("MZZ_TEST_DATA_ROOT");
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&shared);
    }

    #[test]
    fn launcher_and_direct_menu_share_one_file_in_both_directions() {
        let _guard = TEST_ROOT.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("mzz-f1-both-{}", std::process::id()));
        let shared = std::env::temp_dir().join(format!("mzz-f1-both-home-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&shared);
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(&shared).unwrap();
        std::env::set_var("MZZ_TEST_DATA_ROOT", &dir);
        let previous_home = std::env::var_os("DARNER_HOME");
        std::env::set_var("DARNER_HOME", &shared);
        let mut settings = Settings::default();
        settings.runtime_path = "VI Mzz Engine.exe".into();
        let mut menu = HashMap::new();
        menu.insert("DARNER_MENU_FPS".to_string(), "888".to_string());
        write_f1(&settings, &menu).unwrap();
        assert_eq!(f1_path(&settings), shared.join("darner-settings.txt"));
        let runtime_env = darner::env(&settings, &dir);
        assert!(runtime_env.iter().any(|(key, value)| key == "DARNER_HOME" && Path::new(value) == shared));
        assert!(fs::read_to_string(f1_path(&settings)).unwrap().contains("DARNER_MENU_FPS=888"));
        save_f1_snapshot(&settings, &menu);
        fs::write(f1_path(&settings), "DARNER_MENU_FPS=999
").unwrap();
        let (next, changes, _) = f1_changes(&settings);
        assert_eq!(next.fps_cap, "999");
        assert!(changes.iter().any(|c| c.starts_with("Limite FPS")));
        match previous_home {
            Some(value) => std::env::set_var("DARNER_HOME", value),
            None => std::env::remove_var("DARNER_HOME"),
        }
        std::env::remove_var("MZZ_TEST_DATA_ROOT");
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&shared);
    }

    #[test]
    fn progress_fixture_is_validated_read_only_and_rejects_duplicates() {
        let _guard = TEST_ROOT.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("mzz-progress-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let profile = "TESTPROFILE";
        let saves = dir.join("data").join(profile).join("saves");
        fs::create_dir_all(&saves).unwrap();
        fs::write(saves.join("fixture-save"), b"fixture only, not game data").unwrap();
        let settings = Settings { save_profile_id: profile.into(), ..Settings::default() };
        let progress = serde_json::json!({
            "schema_version": 1,
            "profile": profile,
            "overall_progress": 42.5,
            "story_progress": 10.0,
            "playtime_s": 3600,
            "achievements": [{
                "id": "fixture.achievement",
                "title": "Fixture",
                "description": "Synthetic test fixture, not a game achievement.",
                "unlocked": true,
                "spoiler": false,
                "progress": 100.0,
                "tier": "bronze"
            }]
        });
        let file = dir.join("data").join(profile).join("progress.json");
        fs::write(&file, serde_json::to_vec(&progress).unwrap()).unwrap();
        std::env::set_var("MZZ_TEST_DATA_ROOT", &dir);
        let (read, value) = read_progress(&settings).expect("valid fixture");
        assert_eq!(read, file);
        assert_eq!(value.overall_progress, Some(42.5));
        assert_eq!(value.achievements.len(), 1);
        let before = fs::read(&file).unwrap();
        assert_eq!(fs::read(&file).unwrap(), before, "read_progress must not write");
        let mut duplicate = progress.clone();
        duplicate["achievements"] = serde_json::json!([
            {"id":"same","title":"A","description":"","unlocked":false,"spoiler":false},
            {"id":"same","title":"B","description":"","unlocked":false,"spoiler":false}
        ]);
        fs::write(&file, serde_json::to_vec(&duplicate).unwrap()).unwrap();
        assert!(read_progress(&settings).is_none());
        std::env::remove_var("MZZ_TEST_DATA_ROOT");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn robocopy_receives_a_path_without_the_extended_prefix() {
        assert_eq!(plain_windows_path(Path::new(r"\\?\C:\\Games\\GTA VI")), PathBuf::from(r"C:\\Games\\GTA VI"));
        assert_eq!(plain_windows_path(Path::new(r"\\?\C:\\Games\\GTA VI")), PathBuf::from(r"C:\\Games\\GTA VI"));
    }

    #[test]
    fn known_test_save_clones_are_not_offered_as_user_saves() {
        assert!(is_test_save_clone("7952987A-mzz6test"));
        assert!(is_test_save_clone("7952987A-MZZ6TEST"));
        assert!(!is_test_save_clone("7952987A"));
    }

    #[test]
    fn f1_conflict_is_reported_when_both_sides_changed() {
        let _guard = TEST_ROOT.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("mzz-f1-conflict-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        std::env::set_var("MZZ_TEST_DATA_ROOT", &dir);
        let mut settings = Settings::default();
        settings.relay = "0".into();
        let mut snapshot = HashMap::new();
        snapshot.insert("VICTORY_RELAY".to_string(), "2".to_string());
        save_f1_snapshot(&settings, &snapshot);
        fs::write(f1_path(&settings), "VICTORY_RELAY=1\n").unwrap();
        let (_, _, conflicts) = f1_changes(&settings);
        assert!(conflicts.iter().any(|c| c == "Relay"));
        std::env::remove_var("MZZ_TEST_DATA_ROOT");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn launch_env_leaves_settings_to_the_runtime() {
        let settings = Settings::default();
        let env = launch_env(&settings, Path::new(r"C:\data"));
        let keys: Vec<&str> = env.iter().map(|(key, _)| key.as_str()).collect();
        assert!(keys.contains(&"VICTORY_HOME"));
        assert!(keys.contains(&"VICTORY_MENU_FILE"));
        assert!(keys.contains(&"VICTORY_DATA_DIR"));
        assert!(!keys.contains(&"VICTORY_RELAY"));
        assert!(!keys.contains(&"VICTORY_THIN"));
        assert!(!keys.contains(&"VICTORY_MENU_DLSS"));
        assert!(!keys.contains(&"VICTORY_DLSS"));
    }

    #[test]
    fn preload_parser_reads_pipeline_progress() {
        let mut s = idle_preload_status();
        update_preload_line(&mut s, "25789 shaders in the cache, 196 do not translate, 3 s");
        update_preload_line(&mut s, "83630 pipelines known, 944 made before, 0 bad; 2394 to make, 8 processes");
        assert_eq!(s.phase, "pipelines");
        assert!(s.percent.is_none());
        update_preload_line(&mut s, "into the pipeline library: 5807 pipelines (loading and slow ones), 8 threads");
        update_preload_line(&mut s, "500 of 5807 in the library, 25 s");
        assert!(s.evidence.library_ready.is_none());
        assert!(s.percent.is_some_and(|percent| (8.0..9.0).contains(&percent)));
        update_preload_line(&mut s, "5807 of 5807 in the pipeline library in 250 s");
        assert_eq!(s.evidence.shaders_known, Some(25985));
        assert_eq!(s.evidence.pipelines_known, Some(83630));
        assert_eq!(s.evidence.library_ready, Some(5807));
        assert_eq!(s.percent, Some(100.0));
        assert!(!s.evidence.verified);
    }

    #[test]
    fn warm_pass_keeps_recipes_aliases_driver_jobs_and_library_separate() {
        let mut status = idle_preload_status();
        update_preload_line(&mut status, "88927 pipelines known, 88927 to warm, named in 3.1 s (18 have no host pipeline here); 0 made before by what is in them (marks, on RTX), 12174 the same as another, 0 bad; 76753 to make, 5 processes");
        update_preload_line(&mut status, "76753 made in 131 s (18 without a host pipeline)");
        update_preload_line(&mut status, "9407 of 9417 in the pipeline library in 31 s");

        let evidence = status.evidence;
        assert_eq!(evidence.pipelines_known, Some(88927));
        assert_eq!(evidence.recipes_to_warm, Some(88927));
        assert_eq!(evidence.pipeline_aliases, Some(12174));
        assert_eq!(evidence.pipelines_reused, Some(0));
        assert_eq!(evidence.recipes_without_host, Some(18));
        assert_eq!(evidence.pipelines_selected, Some(76753));
        assert_eq!(evidence.driver_attempted, Some(76753));
        assert_eq!(evidence.driver_refused, Some(18));
        assert_eq!(evidence.library_ready, Some(9407));
        assert_eq!(evidence.library_total, Some(9417));
    }

    #[test]
    fn managed_runtime_full_preload_uses_all_not_used() {
        let settings = Settings {
            runtime_path: "C:/Users/Example/AppData/Local/MzzLabs/VI Mzz Launcher/runtimes/265e/VI Mzz Engine.exe".into(),
            ..Settings::default()
        };
        let full = preload_only_args(&settings, true);
        assert!(full.iter().any(|arg| arg == "--all"), "full mode must use --all: {full:?}");
        assert!(!full.iter().any(|arg| arg == "--used"), "full mode must not use --used: {full:?}");
        let used = preload_only_args(&settings, false);
        assert!(used.iter().any(|arg| arg == "--used"));
    }

    #[test]
    fn real_shader_summary_separates_new_from_refused() {
        let mut s = idle_preload_status();
        update_preload_line(&mut s, "25772 shaders in the cache (25772 new, 0 from the cache), 213 do not translate, 345 s");
        assert_eq!(s.evidence.shaders_translated, Some(25772));
        assert_eq!(s.evidence.shaders_refused, Some(213));
        assert_eq!(s.evidence.shaders_known, Some(25985));
    }

    #[test]
    fn a_finished_pass_reads_one_hundred_percent() {
        let mut s = idle_preload_status();
        s.state = "running".into();
        s.phase = "pipelines".into();
        s.current = 1;
        s.total = 2;
        update_preparation_percent(&mut s);
        assert_eq!(s.percent, Some(50.0));
        s.state = "done".into();
        update_preparation_percent(&mut s);
        assert_eq!(s.percent, Some(100.0));
    }

    #[test]
    fn a_darner_library_without_host_pipelines_is_explained() {
        assert!(darner_library_explained(Some(6718), Some(6719), Some(18)));
        assert!(!darner_library_explained(Some(6700), Some(6719), Some(1)));
        assert!(!darner_library_explained(None, Some(6719), Some(18)));
    }

    #[test]
    fn preload_parser_detects_game_start() {
        let mut s = idle_preload_status();
        assert!(update_preload_line(&mut s, "Shaders preloaded in 1.2 min. Starting the game."));
        assert_eq!(s.state, "launched");
        assert_eq!(s.phase, "game");
    }

    #[test]
    fn old_slow_profile_is_restored() {
        let mut s = Settings::default();
        s.relay = "1".into();
        s.card_steps = "0".into();
        s.thin = "0".into();
        s.texture_no_wait = "0".into();
        s.join_parts = "16".into();
        restore_stable_performance(&mut s);
        assert_eq!(
            (s.relay.as_str(), s.card_steps.as_str(), s.thin.as_str(), s.texture_no_wait.as_str(), s.join_parts.as_str()),
            ("2", "2", "1", "1", "8")
        );
    }

    /// A shortcut made from a versioned install must point at `current`, not at
    /// the version directory: updates never break it, and a missing `current`
    /// falls back to the running binary instead of inventing a path.
    #[test]
    fn shortcuts_keep_the_stable_entry_point() {
        let root = std::env::temp_dir().join(format!("mzz-stable-entry-{}", std::process::id()));
        let version = root.join("versions").join("0.3.0");
        std::fs::create_dir_all(&version).unwrap();
        let exe = version.join("VI Mzz Launcher.exe");
        std::fs::write(&exe, b"stub").unwrap();
        assert_eq!(stable_launcher(&exe), exe, "no current yet: the running binary");

        let current = root.join("current");
        std::fs::create_dir_all(&current).unwrap();
        let stable = current.join("VI Mzz Launcher.exe");
        std::fs::write(&stable, b"stub").unwrap();
        assert_eq!(stable_launcher(&exe), stable, "legacy installs can still use current");

        let active = root.join("VI Mzz Launcher.exe");
        std::fs::write(&active, b"stub").unwrap();
        assert_eq!(stable_launcher(&exe), active, "the deployed root takes precedence");

        let elsewhere = root.join("elsewhere").join("VI Mzz Launcher.exe");
        assert_eq!(stable_launcher(&elsewhere), elsewhere, "a plain install is its own entry");
        let _ = std::fs::remove_dir_all(&root);
    }

    fn artifact(path: &str, len: u64) -> (PathBuf, u64, u64) {
        (PathBuf::from(path), len, 0)
    }

    #[test]
    fn append_only_cache_files_may_grow_after_a_preparation() {
        let recorded = vec![
            artifact("cache/pipelines/known-shaders.bin", 198_711_483),
            artifact("cache/pipelines/known-pipelines.bin", 53_376_217),
            artifact("cache/pipelines/adapters/hardware-10de/host-pipelines.bin", 1_115_065_586),
        ];
        let current = vec![
            artifact("cache/pipelines/known-shaders.bin", 198_711_483),
            artifact("cache/pipelines/known-pipelines.bin", 53_376_828),
            artifact("cache/pipelines/adapters/hardware-10de/host-pipelines.bin", 1_147_186_750),
        ];
        assert_eq!(artifacts_fit(&recorded, &current), ArtifactFit::Grown);
        assert_eq!(artifacts_fit(&recorded, &recorded.clone()), ArtifactFit::Same);
    }

    #[test]
    fn a_truncated_cache_file_is_not_the_same_preparation() {
        let recorded = vec![artifact("cache/pipelines/known-pipelines.bin", 53_376_828)];
        let current = vec![artifact("cache/pipelines/known-pipelines.bin", 53_376_217)];
        assert_eq!(artifacts_fit(&recorded, &current), ArtifactFit::Mismatch);
    }

    #[test]
    fn a_cache_file_that_appeared_or_vanished_is_another_cache() {
        let recorded = vec![artifact("cache/pipelines/known-shaders.bin", 10)];
        let extra = vec![
            artifact("cache/pipelines/known-shaders.bin", 10),
            artifact("cache/pipelines/known-pipelines.bin", 20),
        ];
        assert_eq!(artifacts_fit(&recorded, &extra), ArtifactFit::Mismatch);
        assert_eq!(artifacts_fit(&extra, &recorded), ArtifactFit::Mismatch);
        assert_eq!(artifacts_fit(&[], &recorded), ArtifactFit::Mismatch);
    }

    #[test]
    fn a_file_that_may_be_rewritten_must_keep_its_size() {
        let recorded = vec![artifact("cache/pipelines/rebuilt.bin", 100)];
        let grown = vec![artifact("cache/pipelines/rebuilt.bin", 120)];
        assert_eq!(artifacts_fit(&recorded, &grown), ArtifactFit::Mismatch);
    }

    #[test]
    fn cache_identity_compares_the_folder_and_the_receipt() {
        let sha = "a".repeat(64);
        let mut status = idle_preload_status();
        status.cache_sha = sha.clone();
        let receipt = PreparationReceipt { status, artifacts: Vec::new(), fingerprints: Vec::new() };
        let root = PathBuf::from(format!("C:/tmp/runtime-caches/{sha}"));
        let settings = Settings { game_dir: "C:/tmp/game".into(), ..Settings::default() };
        assert!(cache_identity_matches(&receipt, &root, &settings));
        let other = PathBuf::from(format!("C:/tmp/runtime-caches/{}", "b".repeat(64)));
        assert!(!cache_identity_matches(&receipt, &other, &settings));
        assert!(!cache_identity_matches(&receipt, Path::new("C:/tmp/runtime-caches/unselected"), &settings));
    }

    #[test]
    fn a_receipt_without_identity_is_only_trusted_through_its_translator() {
        let temp = std::env::temp_dir().join(format!("mzz-cache-selected-translator-{}", std::process::id()));
        fs::create_dir(&temp).unwrap();
        let settings = Settings {
            game_dir: temp.display().to_string(),
            runtime_path: temp.join("VI Mzz Engine.exe").display().to_string(),
            ..Settings::default()
        };
        let root = temp.join("cache/abc");
        let mut status = idle_preload_status();
        let receipt = PreparationReceipt { status: status.clone(), artifacts: Vec::new(), fingerprints: Vec::new() };
        assert!(!cache_identity_matches(&receipt, &root, &settings));
        status.translator = "e0649994 1".into();
        let receipt = PreparationReceipt { status, artifacts: Vec::new(), fingerprints: Vec::new() };
        assert!(!cache_identity_matches(&receipt, &root, &settings));
        let manifest = temp.join("VI Mzz Engine.json");
        fs::write(&manifest, br#"{"translator":"e0649994 1"}"#).unwrap();
        assert!(cache_identity_matches(&receipt, &root, &settings));
        fs::write(&manifest, br#"{"translator":"different 1"}"#).unwrap();
        assert!(!cache_identity_matches(&receipt, &root, &settings));
        fs::remove_file(manifest).unwrap();
        fs::remove_dir(temp).unwrap();
    }

    #[test]
    fn a_same_size_rewrite_is_caught_by_the_fingerprint() {
        let dir = std::env::temp_dir().join(format!("mzz-fingerprint-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("built.bin");
        fs::write(&file, vec![b'a'; 4096]).unwrap();
        let before = fingerprint(&file).unwrap();
        fs::write(&file, vec![b'b'; 4096]).unwrap();
        let after = fingerprint(&file).unwrap();
        assert_ne!(before, after);
        let stored = vec![(PathBuf::from("built.bin"), before)];
        assert!(!fingerprints_match(&dir, &stored, &[(PathBuf::from("built.bin"), 4096, 0)]), "the recorded digest no longer describes the file");
        let stored = vec![(PathBuf::from("built.bin"), after)];
        assert!(fingerprints_match(&dir, &stored, &[(PathBuf::from("built.bin"), 4096, 0)]));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn host_library_rewrite_does_not_invalidate_a_receipt() {
        let dir = std::env::temp_dir().join(format!("mzz-fingerprint-host-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("host-pipelines.bin");
        fs::write(&file, vec![7u8; 4096]).unwrap();
        let stored = vec![(PathBuf::from("host-pipelines.bin"), "old".to_string())];
        fs::write(&file, vec![9u8; 8192]).unwrap();
        assert!(fingerprints_match(&dir, &stored, &[(PathBuf::from("host-pipelines.bin"), 4096, 0)]));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn appending_to_an_append_only_file_keeps_its_head_fingerprint() {
        let dir = std::env::temp_dir().join(format!("mzz-fingerprint-append-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("known-pipelines.bin");
        fs::write(&file, vec![b'a'; 4096]).unwrap();
        let before = fingerprint_prefix(&file, 4096).unwrap();
        let mut more = fs::read(&file).unwrap();
        more.extend_from_slice(&vec![b'b'; 4096]);
        fs::write(&file, more).unwrap();
        assert_eq!(fingerprint_prefix(&file, 4096).unwrap(), before);
        let stored = vec![(PathBuf::from("known-pipelines.bin"), before)];
        assert!(fingerprints_match(&dir, &stored, &[(PathBuf::from("known-pipelines.bin"), 4096, 0)]));
        let _ = fs::remove_dir_all(&dir);
    }
}

/// Recovery and automation: deploy the runtime selected in settings.json to
/// the permanent game-folder renderer without opening the webview.
fn cli_stabilize_runtime() -> bool {
    if !std::env::args().skip(1).any(|arg| arg == "--mzz-stabilize-runtime") {
        return false;
    }
    match stabilize_runtime() {
        Ok(state) => println!(
            "stable={} profile={} sha256={}",
            state.settings.runtime_path, state.settings.profile, state.settings.runtime_sha
        ),
        Err(error) => {
            eprintln!("stabilize failed: {error}");
            std::process::exit(1);
        }
    }
    true
}

/// The section name a command-line or environment value asks for.
fn page_name(value: &str) -> Option<String> {
    match value.to_ascii_lowercase().as_str() {
        "trophies" | "trophy" | "achievements" | "succes" | "succès" => Some("achievements".into()),
        other if !other.is_empty() => Some(other.to_string()),
        _ => None,
    }
}

/// `--page=trophies` or `--page trophies`: the section the installed
/// launcher opens on. Other names pass through for future pages.
fn page_from_args(args: &[String]) -> Option<String> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let value = if let Some(value) = arg.strip_prefix("--page=") {
            Some(value.to_string())
        } else if let Some(value) = arg.strip_prefix("--section=") {
            Some(value.to_string())
        } else if arg == "--page" || arg == "--section" {
            iter.next().cloned()
        } else {
            None
        };
        if let Some(value) = value {
            return page_name(&value);
        }
    }
    None
}

fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--mzz-trophy-worker")) {
        if let Err(e) = mzz_trophies::run() {
            eprintln!("Mzz Vice trophies offline: {e}");
            std::process::exit(1);
        }
        return;
    }
    #[cfg(windows)]
    shortcuts::set_process_identity();
    if cli_stabilize_runtime() {
        return;
    }
    if integration::cli_preflight() {
        return;
    }
    let args: Vec<String> = std::env::args().collect();
    let launch = args.iter().any(|arg| arg == "--launch-game");
    let silent = launch && args.iter().any(|arg| arg == "--background");
    SILENT_BOOT.store(silent, Ordering::SeqCst);
    PENDING_LAUNCH.store(launch && !silent, Ordering::SeqCst);
    if let Some(page) = page_from_args(&args) {
        // Keep the request in the environment too: `load_state` can be
        // called more than once during startup, and the first call consumes
        // the in-memory pending value.
        std::env::set_var("MZZ_PAGE", &page);
        if let Ok(mut pending) = PENDING_PAGE.lock() {
            *pending = Some(page);
        }
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if argv.iter().any(|arg| arg == "--launch-game") {
                if argv.iter().any(|arg| arg == "--background") {
                    launch_from_shortcut(app.clone());
                    return;
                }
                PENDING_LAUNCH.store(true, Ordering::SeqCst);
            }
            SILENT_BOOT.store(false, Ordering::SeqCst);
            if let Some(page) = page_from_args(&argv) {
                std::env::set_var("MZZ_PAGE", &page);
                if let Ok(mut pending) = PENDING_PAGE.lock() {
                    *pending = Some(page.clone());
                }
                let _ = app.emit("open-section", page);
            }
            show_main(app);
        }))
        .setup(move |app| {
            let paths = app_paths();
            let _ = paths.ensure_dirs();
            let _ = profiles::ensure(&paths.profiles_dir);
            let _ = logging::init(&paths.data_root);
            migrate_data_root();
            let _ = ensure_shared_menu(&load_settings(), "startup");
            if silent {
                launch_from_shortcut(app.handle().clone());
            } else if let Some(config) = app.config().app.windows.iter().find(|window| window.label == "splash") {
                tauri::WebviewWindowBuilder::from_config(app, config)?.build()?;
            }
            if let Some(splash) = app.get_webview_window("splash") {
                #[cfg(windows)]
                round_splash_window(&splash);
                let handle = app.handle().clone();
                splash.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        if !MAIN_UI_READY.load(Ordering::SeqCst) {
                            api.prevent_close();
                            let _ = handle.emit_to("main", "startup-update-choice", "later");
                        }
                    }
                });
            }
            #[cfg(windows)]
            if let Some(window) = app.get_webview_window("main") {
                if let Ok(hwnd) = window.hwnd() {
                    shortcuts::set_window_identity(hwnd.0 as *mut core::ffi::c_void, false);
                }
                std::thread::spawn(shortcuts::upgrade_desktop_identities);
                apply_dark_titlebar(&window);
                apply_launcher_window_icon(&window);
                // Tauri may set its own window icon after setup; reapply the
                // launcher icon a few times so the taskbar keeps LogoMzz.
                let icon_window = window.clone();
                std::thread::spawn(move || {
                    for _ in 0..6 {
                        std::thread::sleep(std::time::Duration::from_millis(500));
                        apply_launcher_window_icon(&icon_window);
                    }
                });
                let close_window = window.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        if !QUITTING.load(Ordering::SeqCst) {
                            // Never close or hide without asking: the frontend
                            // shows the three-choice dialog (background, quit,
                            // cancel) and stays the single place that decides.
                            api.prevent_close();
                            let _ = close_window.emit("mzz-close-requested", ());
                        }
                    }
                });
            }
            #[cfg(windows)]
            {
                // The secondary splash WebView can be created before its Tauri
                // bridge is injected. Push the current real step from Rust; no
                // second WebView API is required for the label.
                let app_handle = app.handle().clone();
                std::thread::spawn(move || {
                    for _ in 0..150 {
                        let Some(splash) = app_handle.get_webview_window("splash") else { break };
                        let current = SPLASH_STEP.lock().map(|value| value.clone()).unwrap_or_default();
                        if !current.is_empty() {
                            let quoted = serde_json::to_string(&current).unwrap_or_else(|_| "\"\"".into());
                            let _ = splash.eval(&format!("window.setStep && window.setStep({quoted})"));
                        }
                        std::thread::sleep(std::time::Duration::from_millis(200));
                    }
                });
            }
            setup_tray(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            mods_manager::selection::play_choices, mods_manager::selection::select_play_save, mods_manager::mods_status, mods_manager::set_local_plugin, mods_manager::set_mods, mods_manager::mod_homepage,
            integration::runtime_preflight, integration::f1_values, integration::save_f1_values, integration::save_bindings,
            integration::select_graphics_profile, integration::latest_shader_preload,
            larp::editor::graphics_editor, larp::editor::save_graphics_editor, larp::editor::duplicate_graphics_profile,
            stable_profile, larp::export_shared_profile, larp::import_shared_profile, trophies_view, home_trophies, ultimate::ultimate_view, ultimate::set_lite1_pack, ultimate::set_ultimate_tracking, ultimate::set_ultimate_acquisition, ultimate::open_ultimate_source, community::community_catalog, community::open_community_source, cache_library::graphics_libraries, cache_library::delete_graphics_library, cache_library::archive_graphics_library, data_library::data_library, data_library::archive_save_slot, data_library::delete_save_slot, data_library::open_save_slot, data_library::open_data_archive, data_library::delete_data_archive, data_library::restore_data_archive, data_library::retire_runtime, load_state, launcher_status, runtime_ui_state, complete_onboarding, client_log, restore_factory_profile, splash_step, splash_current_step, splash_close, splash_update_view, splash_update_choice, runtime_inventory, runtime_capabilities, runtime_install_zip, runtime_install_url, runtime_activate_managed, stabilize_runtime, runtime_rollback_managed, default_runtime_info, runtime_install_start, runtime_install_status, runtime_install_cancel, runtime_install_archive, runtime_native_preload, nvidia_profile::runtime_nvidia_profile, nvidia_profile::runtime_associate_nvidia, nvidia_profile::runtime_detach_nvidia, pick_runtime_archive, runtime_discover, mzz_runtime_catalog, migration_preview, migration_apply, game_validate, download_start, download_status, download_pause, download_cancel, update_default_url, update_check, open_launcher_release, artwork_state, artwork_pick, artwork_reset, update_verify, update_apply_launcher, save_settings, detect_game_cmd, detect_runtime_cmd, list_runtimes,
            pick_game_folder, pick_folder, pick_runtime_file, cache_status, cache_candidates, adopt_cache, backup_cache, clear_portable_cache,
            restore_cache, open_cache, saves_status, backup_saves, restore_saves,
            export_saves, import_saves, open_saves, open_logs, open_config,
            diagnostic_report, preload_shaders, preload_start, preload_status, preload_cancel, preload_dry_run, launch_game, launch_preview, f1_preview, import_f1, game_status, edition_status, stop_game,
            detect_legacy_saves, import_legacy_save, create_desktop_shortcut,
            take_launch_request, take_quit_request, quit_app, hide_main, fit_window, move_window,
            session_stats, save_containers, list_save_backups, progress_status, list_logs, read_log, graphics_preparation, shader_inventory, shader_certification, profile_effective,
            open_game_folder, list_monitors, set_preference,
            runtime_options::runtime_options, runtime_options::set_runtime_options, larp::vodka_setup, larp::set_vodka_accelerators,
            set_runtime_disabled,
            darner::darner_menu_schema
        ])
        .run(tauri::generate_context!())
        .expect("error while running VI Mzz Launcher");
}

