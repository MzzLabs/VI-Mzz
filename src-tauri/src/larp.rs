//! The Larp-based runtime (Mzz 7): one profile, one launch contract.
//!
//! The executable the launcher starts is named after the game
//! (`Grand Theft Auto VI.exe`), so the task manager, the NVIDIA profile and
//! every shortcut keep one stable identity across runtime updates. It is a
//! byte-identical copy of `larp.exe`: renaming it changes neither its hash
//! nor the pipeline cache identity. `larp.exe` stays accepted for the
//! preload scripts and for a rollback copy. Everything the launch needs
//! is stored in the matching runtime profile, then read as the
//! single source of truth. The values below are the ones the current cache
//! was built with: the two hold caps take part in the pipeline cache
//! identity, so changing them re-keys every compiled pipeline.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Settings;

pub(crate) mod editor;

pub(crate) const MZZ_VODKA_REV1_SHA: &str = "3f6ab90f8cfccb669357052816d496cfc86dae23052b71c4feec0f441a285299";

/// The executable names the launcher recognises as a Larp-based runtime.
/// The first is the game-facing, stable one; `larp.exe` remains accepted so
/// the preload scripts and a rollback copy keep working; `vodka.exe` is the
/// name VODKA ships, kept beside the renamed copy for its own commands.
pub const RUNTIME_NAMES: [&str; 6] = ["Grand Theft Auto VI.exe", "larp.exe", "vodka.exe", "vodka-continued.exe", "MiniXS.exe", "MiniVI.exe"];

/// Which compatibility layer a runtime folder holds. VODKA is a fork of larp:
/// same `run` contract, same `LARP_*` names, same `data`/`cache` layout, but
/// it owns switches the Mzz build never had and drops the Mzz-only ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Larp,
    Vodka,
}

impl Kind {
    /// The layer a runtime folder holds, read from what its publisher ships:
    /// VODKA always carries `vodka-launcher.exe` and its runtime downloader,
    /// LarpCity carries neither. No version resource exists in either binary.
    pub fn of(runtime: &Path) -> Self {
        let dir = runtime.parent().unwrap_or(Path::new("."));
        let vodka = crate::runtime_manager::configured_family(runtime).as_deref() == Some("vodka")
            || dir.join("vodka-launcher.exe").is_file()
            || dir.join("scripts").join("get-runtimes.ps1").is_file();
        if vodka { Kind::Vodka } else { Kind::Larp }
    }
}

/// Whether `name` is one of [`RUNTIME_NAMES`].
pub fn is_runtime_name(name: &str) -> bool {
    RUNTIME_NAMES.iter().any(|known| name.eq_ignore_ascii_case(known))
}

/// The profile the launcher launches with.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub runtime: String,
    pub cache_dir: String,
    pub data_dir: String,
    pub console: String,
    pub resolution: String,
    pub display_mode: String,
    pub upscaler: String,
    pub upscaler_scale: String,
    pub dlss_preset: String,
    pub frame_generation: String,
    pub frame_rate: String,
    pub reflex: String,
    pub dualsense_triggers: bool,
    pub skip_intro: bool,
    pub perf_overlay: String,
    pub preload_threads: String,
    /// `LARP_HOLD_MAX_S`: the longest the title is kept at its menu. Mzz only.
    pub hold_max_s: String,
    /// `LARP_PHASE_WAIT_MAX_S`: the longest its render phases wait. Mzz only.
    pub phase_wait_max_s: String,
    // VODKA only: the Larp runtime ignores these and never sees them.
    /// `LARP_RT`: `hardware` or `off`.
    pub rt: String,
    /// `LARP_SUBRENDER_WORKERS`: render threads.
    pub subrender_workers: String,
    /// `LARP_PIPELINE_WORKERS`: pipelines compiled at once. VODKA caps the
    /// default at 6 on 24 GB (about 0.5 GB of driver memory each); the
    /// override is explicit, so the profile decides.
    pub pipeline_workers: String,
    /// `LARP_IN_WORLD_PIPELINE_WORKERS`: how many pipelines compile at once
    /// once the title is in the world. VODKA caps it at 2 on 6C/12T.
    pub in_world_pipeline_workers: String,
    /// `LARP_NV_COMPILER_PRIO`: priority of the driver's compiler threads
    /// in world, -15 to 0 (0 is normal; VODKA defaults to below normal).
    pub nv_compiler_prio: String,
    /// `LARP_LAZY_PIPELINES`: `1` compiles pipelines as the title asks for them.
    pub lazy_pipelines: String,
    /// `LARP_DSTORAGE_CACHE_GB`: ceiling of the decompressed-asset cache.
    pub dstorage_cache_gb: String,
    /// `LARP_VSYNC` (`true`) or `LARP_NO_TEARING` (`false`).
    pub vsync: bool,
    pub hide_pipeline_banner: bool,
    pub ds_haptics: bool,
    /// `LARP_OVERLAY_THEME`: empty leaves the runtime's own.
    pub overlay_theme: String,
    /// `LARP_MFG_UNLOCKER`: native DLSS Frame Generation on RTX 20/30/40.
    pub mfg_unlocker: bool,
    /// Optional DLSS INT8 preset. Empty selects the standard NVIDIA DLL.
    pub dlss_int8: String,
    /// `LARP_PROMOTE_BINDINGS`: direct shader bindings. Off by default for
    /// the Mzz Stable while the NVIDIA block artifacts are open upstream.
    pub promote_bindings: bool,
    pub thin_early_priority: bool,
    /// Optional retained texture mip budget in MiB. Zero leaves VODKA on Auto.
    pub kept_mips_mb: u16,
    /// Allow VODKA to yield translation work under streaming pressure.
    pub thin_stream_yield: bool,
    pub native_picture_settings: bool,
    #[serde(default)]
    pub stream_score: bool,
    #[serde(default)]
    pub adaptive_cpu: bool,
    #[serde(default)]
    pub stream_soft: bool,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: "Stable".into(),
            runtime: String::new(),
            cache_dir: String::new(),
            data_dir: String::new(),
            console: "series-s".into(),
            resolution: "1920x1080".into(),
            display_mode: "borderless".into(),
            upscaler: "dlss".into(),
            upscaler_scale: "quality".into(),
            dlss_preset: "K".into(),
            frame_generation: "off".into(),
            frame_rate: "60".into(),
            reflex: "boost".into(),
            dualsense_triggers: true,
            skip_intro: true,
            perf_overlay: "medium".into(),
            preload_threads: "10".into(),
            hold_max_s: "180".into(),
            phase_wait_max_s: "180".into(),
            rt: "hardware".into(),
            subrender_workers: "8".into(),
            pipeline_workers: "10".into(),
            in_world_pipeline_workers: "6".into(),
            nv_compiler_prio: "0".into(),
            lazy_pipelines: "1".into(),
            dstorage_cache_gb: "4".into(),
            vsync: false,
            hide_pipeline_banner: true,
            ds_haptics: true,
            overlay_theme: String::new(),
            mfg_unlocker: false,
            dlss_int8: String::new(),
            promote_bindings: false,
            thin_early_priority: false,
            kept_mips_mb: 0,
            thin_stream_yield: false,
            native_picture_settings: false,
            stream_score: false,
            adaptive_cpu: false,
            stream_soft: false,
        }
    }
}

/// Whether the selected runtime is the Larp-based one.
pub fn selected(settings: &Settings) -> bool {
    if let Some(family) = crate::runtime_manager::configured_family(Path::new(&settings.runtime_path)) {
        return matches!(family.as_str(), "larp" | "vodka");
    }
    Path::new(&settings.runtime_path)
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(is_runtime_name)
}

pub fn profile_path(root: &Path) -> PathBuf {
    root.join("profiles").join("stable.json")
}

/// The package root of a `bin/larp.exe` layout: the folder holding `bin`,
/// `cache`, `data` and the models.
fn package_root(runtime: &Path) -> PathBuf {
    let bin = runtime.parent().unwrap_or(Path::new("."));
    match bin.file_name().and_then(|name| name.to_str()) {
        Some(name) if name.eq_ignore_ascii_case("bin") => {
            bin.parent().unwrap_or(bin).to_path_buf()
        }
        _ => bin.to_path_buf(),
    }
}

fn native_cache_dir(data_root: &Path, fallback: &Path, namespace: &str) -> PathBuf {
    // Managed package metadata is still user-supplied. Keep it a single, safe
    // path component. The namespace locates storage; it certifies no entries.
    let safe = namespace.len() <= 80
        && namespace.starts_with("native-")
        && namespace.len() > "native-".len()
        && namespace.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
    if safe {
        data_root.join("runtime-cache-namespaces").join(namespace)
    } else {
        fallback.join("cache")
    }
}

fn default_for(runtime: &Path) -> Profile {
    let root = package_root(runtime);
    let managed = crate::app_paths();
    let manifest = crate::runtime_manager::managed_manifest(&managed, runtime);
    let (cache, data) = if let Some((manifest, install)) = manifest.filter(|(runtime, _)| {
        runtime.launch_family == "larp" || (runtime.launch_family == "vodka" && !runtime.cache_namespace.is_empty())
    }) {
        let local = managed.data_root.join("runtime-state").join(install.file_name().unwrap_or_default());
        (native_cache_dir(&managed.data_root, &local, &manifest.cache_namespace), local.join("data"))
    } else if root.starts_with(&managed.runtimes_dir) {
        (managed.data_root.join("vodka-caches").join(root.file_name().unwrap_or_default()),
         managed.data_root.join("vodka-data"))
    } else {
        (root.join("cache"), root.join("data"))
    };
    Profile {
        runtime: runtime.display().to_string(),
        cache_dir: cache.display().to_string(),
        data_dir: data.display().to_string(),
        native_picture_settings: crate::runtime_manager::managed_manifest(&managed, runtime)
            .is_some_and(|(manifest, _)| (manifest.launch_family == "vodka" && manifest.native_live_display)
                || (manifest.launch_family == "larp" && manifest.native_larp_session)),
        ..Profile::default()
    }
}

fn scoped_profile_dir(root: &Path, settings: &Settings) -> PathBuf {
    use sha2::{Digest, Sha256};
    let identity = settings.runtime_path.replace('/', "\\").to_lowercase();
    root.join("profiles").join("by-runtime").join(hex::encode(Sha256::digest(identity.as_bytes())))
}

fn read_profile(root: &Path, settings: &Settings) -> Result<Option<Profile>, String> {
    let scoped = scoped_profile_dir(root, settings).join("stable.json");
    let path = if scoped.is_file() { scoped } else { profile_path(root) };
    if !path.is_file() {
        return Ok(None);
    }
    let bytes = fs::read(&path).map_err(|error| format!("profil Stable illisible : {error}"))?;
    let profile: Profile = serde_json::from_slice(&bytes)
        .map_err(|error| format!("profil Stable invalide : {error}"))?;
    let same_runtime = |p: &str| p.replace('/', "\\").eq_ignore_ascii_case(&settings.runtime_path.replace('/', "\\"));
    Ok(same_runtime(&profile.runtime).then_some(profile))
}

fn profile_dirs(root: &Path, settings: &Settings) -> [PathBuf; 3] {
    let runtime = Path::new(&settings.runtime_path);
    let managed = match Kind::of(runtime) {
        Kind::Vodka => "vodka",
        Kind::Larp => "larp",
    };
    [scoped_profile_dir(root, settings), package_root(runtime).join("profiles"), root.join("profiles").join(managed)]
}

fn profile_files<'a>(root: &Path, settings: &'a Settings) -> impl Iterator<Item = (PathBuf, serde_json::Value)> + 'a {
    profile_dirs(root, settings).into_iter().enumerate().flat_map(move |(index, dir)| {
        fs::read_dir(dir).ok().into_iter().flatten().flatten().filter_map(move |entry| {
            let path = entry.path();
            if path.extension().and_then(|part| part.to_str()) != Some("json") {
                return None;
            }
            let value = named_graphics(&path)?;
            if index == 2 && !value.get("runtime").and_then(|part| part.as_str())
                .is_some_and(|runtime| runtime.replace('/', "\\").eq_ignore_ascii_case(&settings.runtime_path.replace('/', "\\")))
            {
                return None;
            }
            Some((path, value))
        })
    })
}

fn selected_named_profile(root: &Path, settings: &Settings, mut base: Profile) -> Result<Profile, String> {
    if crate::continued::selected(settings) {
        base.data_dir = crate::continued::active(root)?.display().to_string();
        base.cache_dir = default_for(Path::new(&settings.runtime_path)).cache_dir;
        base.native_picture_settings = true;
    } else if crate::progress::managed(root, settings) {
        base.data_dir = crate::progress::active(root)?.display().to_string();
        let package = default_for(Path::new(&settings.runtime_path));
        base.cache_dir = package.cache_dir;
    } else {
        crate::mods_manager::route(root, &settings.runtime_path, &mut base.data_dir)?;
    }
    if settings.profile.eq_ignore_ascii_case("stable") {
        if crate::moonshot::selected(settings) {
            crate::moonshot::sync_stable(settings, &mut base)?;
        }
        return Ok(base);
    }
    let name = &settings.profile;
    if !crate::integration::valid_profile_name(name) {
        return Err("Nom de profil invalide.".into());
    }
    let (_, value) = profile_files(root, settings)
        .find(|(path, _)| path.file_stem().and_then(|part| part.to_str()).is_some_and(|stem| stem.eq_ignore_ascii_case(name)))
        .ok_or("Profil introuvable pour ce runtime.")?;
    if let Some(launch) = value.get("launch") {
        if Kind::of(Path::new(&settings.runtime_path)) != Kind::Vodka {
            return Err("Ce profil graphique appartient à un autre runtime.".into());
        }
        // Native VODKA snapshots contain launch options and installation paths.
        // Only supported graphics values are read from the snapshot.
        let launch = launch.as_object().ok_or("Options de lancement invalides.")?;
        for (key, target) in [
            ("console", &mut base.console), ("resolution", &mut base.resolution),
            ("dlssPreset", &mut base.dlss_preset), ("rt", &mut base.rt),
        ] {
            if let Some(value) = launch.get(key).and_then(|value| value.as_str()) {
                *target = value.into();
            }
        }
        for (key, target) in [
            ("skipIntro", &mut base.skip_intro),
            ("hidePipelineBanner", &mut base.hide_pipeline_banner), ("vsync", &mut base.vsync),
            ("dsTriggers", &mut base.dualsense_triggers), ("dsHaptics", &mut base.ds_haptics),
        ] {
            if let Some(value) = launch.get(key).and_then(|value| value.as_bool()) {
                *target = value;
            }
        }
        for (key, target) in [
            ("lazyPipelines", &mut base.lazy_pipelines), ("perfOverlay", &mut base.perf_overlay),
        ] {
            if let Some(value) = launch.get(key).and_then(|value| value.as_bool()) {
                *target = if value { "1" } else { "0" }.into();
            }
        }
        if let Some(value) = launch.get("subrenderWorkers").and_then(|value| value.as_u64()) {
            base.subrender_workers = value.to_string();
        }
    } else {
        let runtime = base.runtime.clone();
        let data = base.data_dir.clone();
        let cache = base.cache_dir.clone();
        let mut merged = serde_json::to_value(&base).map_err(|error| error.to_string())?;
        let fields = merged.as_object_mut().ok_or("Profil Stable invalide.")?;
        fields.extend(value.as_object().ok_or("Profil graphique invalide.")?.clone());
        base = serde_json::from_value(merged).map_err(|error| error.to_string())?;
        base.runtime = runtime;
        base.data_dir = data;
        base.cache_dir = cache;
    }
    if crate::moonshot::selected(settings) {
        // The INI profile editor belongs to the legacy renderer.
        base.native_picture_settings = false;
    }
    if crate::continued::selected(settings) { base.native_picture_settings = true; }
    base.runtime = settings.runtime_path.clone();
    base.name = name.clone();
    Ok(base)
}

fn named_graphics(path: &Path) -> Option<serde_json::Value> {
    if std::fs::metadata(path).ok()?.len() > 64 * 1024 {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    let settings = value.get("launch").unwrap_or(&value);
    let valid = settings.get("console").and_then(|value| value.as_str())
        .is_some_and(|console| matches!(console, "series-s" | "series-x"))
        && settings.get("resolution").and_then(|value| value.as_str()).is_some();
    valid.then_some(value)
}

pub fn visible_profile_names(root: &Path, settings: &Settings) -> Vec<String> {
    if crate::moonshot::selected(settings) ||
        read_profile(root, settings).ok().flatten().is_some_and(|profile| profile.native_picture_settings) {
        profile_names(root, settings)
    } else {
        vec!["stable".to_owned()]
    }
}

pub fn profile_names(root: &Path, settings: &Settings) -> Vec<String> {
    let mut names = std::collections::BTreeMap::new();
    for (path, value) in profile_files(root, settings) {
        let Some(name) = path.file_stem().and_then(|part| part.to_str()) else { continue };
        if !name.eq_ignore_ascii_case("stable") && crate::integration::valid_profile_name(name)
            && (value.get("launch").is_none() || Kind::of(Path::new(&settings.runtime_path)) == Kind::Vodka)
        {
            names.entry(name.to_lowercase()).or_insert_with(|| name.to_owned());
        }
    }
    std::iter::once("stable".to_owned()).chain(names.into_values()).collect()
}

pub fn create_named_profile(root: &Path, settings: &Settings, name: &str) -> Result<(), String> {
    let profile = profile_snapshot(root, settings)?;
    create_named_from(root, settings, name, &profile)?;
    if profile.native_picture_settings {
        let path = Path::new(&profile.data_dir).join("7952987A/settings.ini");
        let result = read_picture_file(&path).and_then(|picture| {
            if let Some(picture) = picture {
                let preset = scoped_profile_dir(root, settings).join("vodka-presets")
                    .join(format!("{}.ini", name.to_ascii_lowercase()));
                crate::atomic_write(&preset, &picture)?;
            }
            Ok(())
        });
        if result.is_err() {
            let _ = fs::remove_file(scoped_profile_dir(root, settings).join(format!("{name}.json")));
        }
        result?;
    }
    Ok(())
}

fn create_named_from(root: &Path, settings: &Settings, name: &str, profile: &Profile) -> Result<(), String> {
    if !crate::integration::valid_profile_name(name) || name.eq_ignore_ascii_case("stable")
        || profile_names(root, settings).iter().any(|known| known.eq_ignore_ascii_case(name))
    {
        return Err("Ce profil existe déjà ou son nom est invalide.".into());
    }
    let directory = scoped_profile_dir(root, settings);
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let mut file = fs::OpenOptions::new().write(true).create_new(true)
        .open(directory.join(format!("{name}.json"))).map_err(|error| error.to_string())?;
    serde_json::to_writer_pretty(&mut file, profile).map_err(|error| error.to_string())
}

/// Saves the current F10 choices and restores the selected preset after exit.
pub(crate) fn switch_native_picture(
    root: &Path,
    current: &Settings,
    next: &Settings,
) -> Result<Option<(PathBuf, Vec<u8>)>, String> {
    if !crate::integration::valid_profile_name(&current.profile)
        || !crate::integration::valid_profile_name(&next.profile)
    {
        return Err("Nom de preset VODKA invalide.".into());
    }
    let profile = profile_snapshot(root, current)?;
    if !profile.native_picture_settings || current.profile.eq_ignore_ascii_case(&next.profile) {
        return Ok(None);
    }
    let path = Path::new(&profile.data_dir).join("7952987A").join("settings.ini");
    let Some(previous) = read_picture_file(&path)? else {
        return Ok(None);
    };
    let folder = scoped_profile_dir(root, current).join("vodka-presets");
    let current_file = folder.join(format!("{}.ini", current.profile.to_ascii_lowercase()));
    let next_file = folder.join(format!("{}.ini", next.profile.to_ascii_lowercase()));
    let saved = read_picture_file(&next_file)?;
    crate::atomic_write(&current_file, &previous)?;
    match saved {
        Some(bytes) => {
            if bytes == previous {
                return Ok(None);
            }
            crate::atomic_write(&path, &bytes)?;
            Ok(Some((path, previous)))
        }
        None => {
            let base = read_profile(root, current)?.unwrap_or_else(|| profile.clone());
            let selected = selected_named_profile(root, next, base)?;
            let text = std::str::from_utf8(&previous).expect("validated UTF-8");
            let desired = editor::patch_ini(text, &editor::native_profile_choices(&selected));
            crate::atomic_write(&path, desired.as_bytes())?;
            Ok(Some((path, previous)))
        }
    }
}

fn read_picture_file(path: &Path) -> Result<Option<Vec<u8>>, String> {
    use std::io::Read;
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    let limit = 1024 * 1024;
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes).map_err(|error| error.to_string())?;
    if bytes.len() > limit || std::str::from_utf8(&bytes).is_err() || bytes.contains(&0) {
        return Err("Fichier de réglages VODKA invalide ou trop volumineux.".into());
    }
    Ok(Some(bytes))
}

fn read_native_picture(mut profile: Profile) -> Profile {
    if !profile.native_picture_settings {
        return profile;
    }
    let path = Path::new(&profile.data_dir).join("7952987A").join("settings.ini");
    let Ok(data) = fs::read_to_string(path) else { return profile };
    apply_native_picture(&mut profile, &data);
    profile
}

fn apply_native_picture(profile: &mut Profile, data: &str) {
    for line in data.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if line.starts_with([';', '#', '[']) { continue; }
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.split([';', '#']).next().unwrap_or("").trim();
        if value.is_empty() || value.eq_ignore_ascii_case("default") { continue; }
        if let Some(target) = match key.trim() {
            // Continued treats output size as launch-only. A stale INI must
            // never override the display resolution selected in the editor.
            "resolution" if !Path::new(&profile.runtime).ends_with(crate::continued::EXE) => Some(&mut profile.resolution),
            "frame_generation" => Some(&mut profile.frame_generation),
            "display_mode" => Some(&mut profile.display_mode),
            "upscaler" => Some(&mut profile.upscaler),
            "upscaler_mode" => Some(&mut profile.upscaler_scale),
            "perf_overlay" => Some(&mut profile.perf_overlay),
            "frame_rate" => Some(&mut profile.frame_rate),
            "reflex" => Some(&mut profile.reflex),
            _ => None,
        } {
            *target = value.to_owned();
        }
    }
}

pub fn profile_snapshot(root: &Path, settings: &Settings) -> Result<Profile, String> {
    let base = read_profile(root, settings)?
        .unwrap_or_else(|| default_for(Path::new(&settings.runtime_path)));
    selected_named_profile(root, settings, base).map(read_native_picture)
}

/// The Stable profile, written on first use from the selected runtime.
pub fn profile(root: &Path, settings: &Settings) -> Result<Profile, String> {
    if let Some(profile) = read_profile(root, settings)? {
        return selected_named_profile(root, settings, profile).map(read_native_picture);
    }
    let profile = default_for(Path::new(&settings.runtime_path));
    let selected = selected_named_profile(root, settings, profile.clone())?;
    write(&scoped_profile_dir(root, settings).join("stable.json"), &profile)?;
    Ok(selected)
}


#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SharedProfile {
    schema: u32,
    renderer_sha256: String,
    name: String,
    graphics: SharedGraphics,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SharedGraphics {
    console: String,
    resolution: String,
    display_mode: String,
    upscaler: String,
    upscaler_scale: String,
    dlss_preset: String,
    frame_generation: String,
    frame_rate: String,
    reflex: String,
    rt: String,
    vsync: bool,
}

impl From<Profile> for SharedGraphics {
    fn from(p: Profile) -> Self {
        Self {
            console: p.console, resolution: p.resolution, display_mode: p.display_mode,
            upscaler: p.upscaler, upscaler_scale: p.upscaler_scale, dlss_preset: p.dlss_preset,
            frame_generation: p.frame_generation, frame_rate: p.frame_rate,
            reflex: p.reflex, rt: p.rt, vsync: p.vsync,
        }
    }
}

fn pinned_renderer(settings: &Settings) -> Result<String, String> {
    if !selected(settings) || settings.runtime_sha.len() != 64 {
        return Err("Sélectionne un runtime compatible avant de partager un profil.".into());
    }
    let sha = crate::hash_file(Path::new(&settings.runtime_path));
    if sha.is_empty() || !sha.eq_ignore_ascii_case(&settings.runtime_sha) {
        return Err("L’empreinte du runtime a changé. Vérifie le runtime avant de partager un profil.".into());
    }
    Ok(sha)
}

#[tauri::command(async)]
pub fn export_shared_profile(profile_name: Option<String>) -> Result<bool, String> {
    let mut settings = crate::load_settings();
    let root = crate::local_root();
    let sha = pinned_renderer(&settings)?;
    let active = settings.profile.clone();
    if let Some(name) = profile_name {
        if !crate::integration::valid_profile_name(&name) {
            return Err("Nom de profil invalide.".into());
        }
        settings.profile = name;
    }
    let snapshot = if settings.profile.eq_ignore_ascii_case(&active) {
        profile_snapshot(&root, &settings)?
    } else {
        editor::snapshot_saved_picture(&root, &settings)?
    };
    let name = if settings.profile.eq_ignore_ascii_case("stable") {
        "Stable partage".to_owned()
    } else {
        settings.profile
    };
    let Some(file) = rfd::FileDialog::new().add_filter("Profil VI Mzz", &["json"])
        .set_file_name(format!("{name}.mzz-profile.json")).save_file() else { return Ok(false) };
    let shared = SharedProfile { schema: 1, renderer_sha256: sha, name, graphics: snapshot.into() };
    let bytes = serde_json::to_vec_pretty(&shared).map_err(|error| error.to_string())?;
    fs::write(file, bytes).map_err(|error| error.to_string())?;
    Ok(true)
}

#[tauri::command(async)]
pub fn import_shared_profile() -> Result<Option<String>, String> {
    let Some(file) = rfd::FileDialog::new().add_filter("Profil VI Mzz", &["json"])
        .pick_file() else { return Ok(None) };
    let _guard = crate::data_library::lock_idle()?;
    let settings = crate::load_settings();
    let sha = pinned_renderer(&settings)?;
    use std::io::{Read, Write};
    let mut bytes = Vec::new();
    fs::File::open(file).map_err(|e| e.to_string())?.take(64 * 1024 + 1)
        .read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() > 64 * 1024 { return Err("Profil trop volumineux.".into()); }
    let shared: SharedProfile = serde_json::from_slice(&bytes).map_err(|_| "Format de profil VI Mzz inconnu.")?;
    if shared.schema != 1 || !shared.renderer_sha256.eq_ignore_ascii_case(&sha) {
        return Err("Ce profil correspond à un autre binaire. Sélectionne la version exacte du runtime et réessaie.".into());
    }
    let name = &shared.name;
    let root = crate::local_root();
    if !crate::integration::valid_profile_name(name) || name.eq_ignore_ascii_case("stable") {
        return Err("Nom de profil invalide ou réservé.".into());
    }
    if profile_names(&root, &settings).iter().any(|known| known.eq_ignore_ascii_case(name)) {
        return Err("Un profil du même nom est déjà installé pour ce runtime.".into());
    }
    let fields = serde_json::to_value(shared.graphics).map_err(|e| e.to_string())?;
    let console = fields["console"].as_str().unwrap_or_default();
    let resolution = fields["resolution"].as_str().unwrap_or_default();
    let valid_output = resolution.split_once('x').is_some_and(|(w,h)| {
        [w,h].into_iter().all(|side| side.parse::<u32>().is_ok_and(|n| (320..=8192).contains(&n)))
    });
    if !matches!(console, "series-s" | "series-x") || !valid_output {
        return Err("Plateforme ou résolution du profil invalide.".into());
    }
    if fields.as_object().into_iter().flat_map(|m| m.values()).filter_map(serde_json::Value::as_str)
        .any(|value| value.len() > 32 || value.chars().any(|c| c.is_control())) {
        return Err("Le profil contient une valeur graphique invalide.".into());
    }
    let dir = scoped_profile_dir(&root, &settings);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec_pretty(&fields).map_err(|e| e.to_string())?;
    let mut file = fs::OpenOptions::new().create_new(true).write(true)
        .open(dir.join(format!("{name}.json"))).map_err(|e| e.to_string())?;
    file.write_all(&bytes).map_err(|e| e.to_string())?;
    Ok(Some(shared.name))
}


const VODKA_COMPONENTS: &[(&str, &str, &[&str])] = &[
    ("Direct3D 12 Agility", "D3D12", &["D3D12Core.dll", "LICENSE.txt"]),
    ("SDL3", "", &["SDL3.dll", "sdl3-license.txt"]),
    ("DLSS Super Resolution", "dlss", &["nvngx_dlss.dll"]),
    ("Ray Reconstruction", "dlss", &["nvngx_dlssd.dll"]),
    ("Frame Warp", "dlss", &["nvngx_latewarp.dll"]),
    ("Streamline", "streamline", &["sl.interposer.dll", "sl.common.dll", "sl.dlss_g.dll", "sl.reflex.dll", "sl.pcl.dll", "nvngx_dlssg.dll"]),
    ("FSR", "fsr", &["amd_fidelityfx_loader_dx12.dll", "amd_fidelityfx_upscaler_dx12.dll", "amd_fidelityfx_framegeneration_dx12.dll"]),
    ("XeSS", "xess", &["libxess.dll", "libxess_fg.dll", "libxell.dll"]),
    ("MFG Unlocker", "mfg", &["MFGUnlocker.dll"]),
    ("DLSS INT8", "dlss-int8", &[
        "dlssg_sm86.dll", "dlssg_sm86/backend/sm86_backend.dll",
        "dlssg_sm86/kernels/fg_kernels.dll", "dlssg_sm86/runtime/nvngx_dlssg.dll",
        "dlssg_sm86/sr/nvngx_dlss.dll", "dlssg_sm86/sr/sr_kernels.dll",
        "dlssg_sm86/rr/nvngx_dlssd.dll", "dlssg_sm86/rr/rr_kernels.dll",
    ]),
];

#[derive(Serialize)]
pub struct VodkaComponent {
    name: &'static str,
    state: &'static str,
}

#[derive(Serialize)]
pub struct VodkaSetup {
    sha: String,
    native: bool,
    mfg_unlocker: bool,
    dlss_int8: String,
    components: Vec<VodkaComponent>,
}

#[tauri::command(async)]
pub fn vodka_setup() -> Result<VodkaSetup, String> {
    let settings = crate::load_settings();
    let runtime = Path::new(&settings.runtime_path);
    if Kind::of(runtime) != Kind::Vodka {
        return Err("Sélectionne un runtime VODKA.".into());
    }
    let sha = pinned_renderer(&settings)?;
    let managed = crate::runtime_manager::managed_manifest(&crate::app_paths(), runtime);
    let bin = runtime.parent().ok_or("Dossier du renderer introuvable.")?;
    let profile = profile_snapshot(&crate::local_root(), &settings)?;
    let components = VODKA_COMPONENTS.iter().map(|&(name, folder, files)| {
        let paths = files.iter().map(|file| {
            let path = Path::new(folder).join(file);
            let pin = managed.as_ref().and_then(|(manifest, _)| {
                let key = path.to_string_lossy().replace('\\', "/");
                manifest.dependencies.get(&key)
            });
            (bin.join(path), pin)
        }).collect::<Vec<_>>();
        let state = if paths.iter().any(|(path, _)| !path.is_file()) {
            "missing"
        } else if paths.iter().all(|(path, pin)| {
            pin.is_some_and(|pin| crate::hash_file(path).eq_ignore_ascii_case(pin))
        }) {
            "verified"
        } else {
            "unverified"
        };
        VodkaComponent { name, state }
    }).collect();
    Ok(VodkaSetup { sha, native: profile.native_picture_settings,
        mfg_unlocker: profile.mfg_unlocker, dlss_int8: profile.dlss_int8, components })
}

#[tauri::command]
pub fn set_vodka_accelerators(sha: String, mfg_unlocker: bool, dlss_int8: String) -> Result<(), String> {
    let _guard = crate::data_library::lock_idle()?;
    let settings = crate::load_settings();
    let runtime = Path::new(&settings.runtime_path);
    if Kind::of(runtime) != Kind::Vodka || !settings.runtime_sha.eq_ignore_ascii_case(&sha)
        || !pinned_renderer(&settings)?.eq_ignore_ascii_case(&sha)
        || !matches!(dlss_int8.as_str(), "" | "m-int8" | "l-int8")
        || (mfg_unlocker && !dlss_int8.is_empty())
    {
        return Err("Runtime ou combinaison de composants invalide.".into());
    }
    let bin = runtime.parent().ok_or("Dossier du renderer introuvable.")?;
    if (mfg_unlocker && !bin.join("mfg/MFGUnlocker.dll").is_file())
        || (!dlss_int8.is_empty() && !bin.join("dlss-int8/dlssg_sm86.dll").is_file())
    {
        return Err("Le composant sélectionné est absent.".into());
    }
    let root = crate::local_root();
    let mut profile = read_profile(&root, &settings)?.unwrap_or_else(|| default_for(runtime));
    if !profile.native_picture_settings || !settings.profile.eq_ignore_ascii_case("stable") {
        return Err("Sélectionne le profil Stable à réglages VODKA natifs.".into());
    }
    profile.mfg_unlocker = mfg_unlocker;
    profile.dlss_int8 = dlss_int8;
    let bytes = serde_json::to_vec_pretty(&profile).map_err(|error| error.to_string())?;
    crate::atomic_write(&scoped_profile_dir(&root, &settings).join("stable.json"), &bytes)
}

fn write(path: &Path, profile: &Profile) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("dossier des profils : {error}"))?;
    }
    let bytes = serde_json::to_vec_pretty(profile).map_err(|error| error.to_string())?;
    fs::write(path, [bytes.as_slice(), b"\n"].concat())
        .map_err(|error| format!("écriture du profil Stable : {error}"))
}

/// `larp.exe run "<game>" --execute --console <console>`.
pub fn play_args(settings: &Settings, game: &Path, profile: &Profile) -> Vec<String> {
    if crate::continued::selected(settings) { return crate::continued::args(game, profile); }
    if crate::moonshot::selected(settings) { return Vec::new(); }
    let console = if profile.console.is_empty() {
        settings.console.clone()
    } else {
        profile.console.clone()
    };
    let args = vec![
        "run".to_string(),
        game.display().to_string(),
        "--execute".to_string(),
        "--console".to_string(),
        console,
    ];
    args
}

/// The `LARP_*` environment the runtime is launched with. Every value that
/// takes part in the pipeline cache identity comes from the profile and must
/// not be edited without rebuilding the cache.
pub fn env(settings: &Settings, profile: &Profile) -> Vec<(String, String)> {
    let runtime = Path::new(&profile.runtime);
    let package = package_root(runtime);
    let models = |folder: &str| {
        let path = package.join("bin").join(folder);
        if path.join("amd_fidelityfx_loader_dx12.dll").is_file() || path.is_dir() {
            Some(path)
        } else {
            None
        }
    };
    let mut env: Vec<(String, String)> = vec![
        ("LARP_CACHE_DIR".into(), profile.cache_dir.clone()),
        ("LARP_DATA_DIR".into(), profile.data_dir.clone()),
        ("LARP_RESOLUTION".into(), profile.resolution.clone()),
        ("LARP_DISPLAY_MODE".into(), profile.display_mode.clone()),
        ("LARP_UPSCALER".into(), profile.upscaler.clone()),
        ("LARP_UPSCALER_SCALE".into(), profile.upscaler_scale.clone()),
        ("LARP_DLSS_PRESET".into(), profile.dlss_preset.clone()),
        ("LARP_FRAME_GENERATION".into(), profile.frame_generation.clone()),
        ("LARP_FRAME_RATE".into(), profile.frame_rate.clone()),
        ("LARP_REFLEX".into(), profile.reflex.clone()),
        ("LARP_PERF_OVERLAY".into(), profile.perf_overlay.clone()),
    ];
    if profile.native_picture_settings {
        // VODKA ignores resolution in settings.ini. Only the launch environment selects output size.
        if Kind::of(runtime) != Kind::Vodka {
            env.retain(|(key, _)| key != "LARP_RESOLUTION");
        }
        env.retain(|(key, _)| !matches!(key.as_str(),
            "LARP_FRAME_GENERATION" | "LARP_DISPLAY_MODE" | "LARP_UPSCALER"
            | "LARP_UPSCALER_SCALE" | "LARP_FRAME_RATE" | "LARP_REFLEX"));
    }
    if profile.dualsense_triggers {
        env.push(("LARP_DS_TRIGGERS".into(), "1".into()));
    }
    if profile.skip_intro {
        env.push(("LARP_SKIP_INTRO".into(), "1".into()));
    }
    if let Some(path) = models("dlss") {
        env.push(("LARP_DLSS_PATH".into(), path.display().to_string()));
    }
    if let Some(path) = models("fsr") {
        env.push(("LARP_FSR_PATH".into(), path.display().to_string()));
    }
    match Kind::of(runtime) {
        Kind::Larp => {
            // Mzz 7 commits: hold caps and the preload thread count. VODKA has
            // none of them, so they never reach it.
            // Correctif 1: the Mzz build keeps frame generation off even if
            // the title or its settings menu asks for it.
            env.push(("MZZ_LOCK_FRAME_GENERATION".into(), "1".into()));
            env.push(("LARP_PRELOAD_THREADS".into(), profile.preload_threads.clone()));
            if crate::runtime_manager::configured_family(runtime).is_none() {
                env.push(("LARP_HOLD_MAX_S".into(), profile.hold_max_s.clone()));
                env.push(("LARP_PHASE_WAIT_MAX_S".into(), profile.phase_wait_max_s.clone()));
            }
        }
        Kind::Vodka => {
            // Mzz Correctif 2: keep frame generation off, and isolate the
            // promoted replacement shaders that black-block on NVIDIA while
            // leaving translated shader promotion and every other replacement
            // alone (VODKA #2162).
            if !profile.native_picture_settings {
                env.push(("MZZ_LOCK_FRAME_GENERATION".into(), "1".into()));
            } else {
                // F10 can enable FG even if the native INI starts with it off.
                env.push(("MZZ_ALLOW_FRAME_GENERATION".into(), "1".into()));
            }
            env.push(("LARP_PROMOTED_REPLACEMENTS".into(), "0".into()));
            env.push((
                "LARP_PROMOTE_BINDINGS".into(),
                if profile.promote_bindings { "1" } else { "0" }.into(),
            ));
            if settings.runtime_sha.eq_ignore_ascii_case(MZZ_VODKA_REV1_SHA) {
                let enabled = settings.profile == "stable" && profile.thin_early_priority;
                env.push(("LARP_THIN_EARLY_PRIORITY".into(), if enabled { "1" } else { "0" }.into()));
            }
            let bin = package.join("bin");
            let replace = bin.join("shader-replace");
            if replace.is_dir() {
                env.push(("LARP_SHADER_REPLACE".into(), replace.display().to_string()));
            }
            if let Some(path) = models("streamline") {
                env.push(("LARP_STREAMLINE_DIR".into(), path.display().to_string()));
            }
            if let Some(path) = models("xess") {
                env.push(("LARP_XESS_PATH".into(), path.display().to_string()));
            }
            if let Some(path) = models("dlss-int8").filter(|path| {
                matches!(profile.dlss_int8.as_str(), "m-int8" | "l-int8")
                    && path.join("dlssg_sm86.dll").is_file()
            }) {
                env.push(("LARP_DLSS_INT8".into(), profile.dlss_int8.clone()));
                env.push(("LARP_DLSS_INT8_DIR".into(), path.display().to_string()));
                env.push(("LARP_DLSS_INT8_FG".into(), "0".into()));
            }
            if profile.mfg_unlocker {
                let unlocker = bin.join("mfg").join("MFGUnlocker.dll");
                if unlocker.is_file() {
                    env.push(("LARP_MFG_UNLOCKER".into(), unlocker.display().to_string()));
                }
            }
            env.push(("LARP_RT".into(), profile.rt.clone()));
            if !profile.subrender_workers.trim().eq_ignore_ascii_case("auto") {
                env.push(("LARP_SUBRENDER_WORKERS".into(), profile.subrender_workers.clone()));
            }
            env.push(("LARP_PIPELINE_WORKERS".into(), profile.pipeline_workers.clone()));
            if !profile.in_world_pipeline_workers.trim().eq_ignore_ascii_case("auto") {
                env.push((
                    "LARP_IN_WORLD_PIPELINE_WORKERS".into(),
                    profile.in_world_pipeline_workers.clone(),
                ));
            }
            env.push(("LARP_NV_COMPILER_PRIO".into(), profile.nv_compiler_prio.clone()));
            env.push(("LARP_LAZY_PIPELINES".into(), profile.lazy_pipelines.clone()));
            env.push(("LARP_DSTORAGE_CACHE_GB".into(), profile.dstorage_cache_gb.clone()));
            // Process-local only. renderer_command clears inherited LARP_* first.
            if matches!(package.file_name().and_then(|s| s.to_str()), Some("mzz-vodka-091-lite1" | "mzz-vodka-092-lite1")) {
                if settings.runtime_sha.eq_ignore_ascii_case(crate::ultimate::VICE_110) {
                    env.push(("MZZ_TROPHY_DATA".into(), profile.data_dir.clone()));
                    env.push(("MZZ_TROPHY_OVERLAY".into(), "1".into()));
                } else if settings.runtime_sha.eq_ignore_ascii_case(crate::ultimate::VICE_100) {
                    env.push(("MZZ_TROPHY_OVERLAY".into(), "1".into()));
                }
                // 0.9.2 remembers its own window. An explicit Mzz selection wins
                // before swapchain/HDR setup. The launch path checks connectivity.
                if package.file_name().and_then(|s| s.to_str()) == Some("mzz-vodka-092-lite1")
                    && !settings.monitor.is_empty()
                {
                    env.push(("LARP_DISPLAY".into(), settings.monitor.clone()));
                }
                let policies = if profile.adaptive_cpu { "cpu,mips" } else { "mips" };
                env.push(("MZZ_LITE_POLICIES".into(), policies.into()));
                if profile.stream_score {
                    env.push(("LARP_STREAM_SCORE".into(), "1".into()));
                }
                if profile.stream_soft {
                    env.push(("LARP_STREAM_SPEED_RULE".into(), "soft".into()));
                }
            }
            if matches!(profile.kept_mips_mb, 512 | 768) {
                env.push(("LARP_KEPT_MIPS_MB".into(), profile.kept_mips_mb.to_string()));
            }
            if profile.thin_stream_yield {
                env.push(("LARP_THIN_STREAM_YIELD".into(), "1".into()));
            }
            if !profile.overlay_theme.is_empty() {
                env.push(("LARP_OVERLAY_THEME".into(), profile.overlay_theme.clone()));
            }
            if profile.hide_pipeline_banner {
                env.push(("LARP_HIDE_PIPELINE_BANNER".into(), "1".into()));
            }
            if profile.vsync {
                env.push(("LARP_VSYNC".into(), "1".into()));
            } else {
                env.push(("LARP_NO_TEARING".into(), "1".into()));
            }
            env.push(("LARP_DS_HAPTICS".into(), if profile.ds_haptics { "1" } else { "0" }.into()));
        }
    }
    if crate::continued::selected(settings) { crate::continued::environment(settings,profile,&mut env); }
    env
}

/// The `lmb.toml` keys the launcher owns, mirroring the launch environment.
/// Larp More Better reads raw `LARP_*` overrides from the `[overrides]`
/// section of that file.
fn lmb_overrides(profile: &Profile) -> Vec<(&'static str, String)> {
    let mut keys: Vec<(&'static str, String)> = vec![
        ("LARP_RESOLUTION", profile.resolution.clone()),
        ("LARP_DISPLAY_MODE", profile.display_mode.clone()),
        ("LARP_UPSCALER", profile.upscaler.clone()),
        ("LARP_UPSCALER_SCALE", profile.upscaler_scale.clone()),
        ("LARP_DLSS_PRESET", profile.dlss_preset.clone()),
        ("LARP_FRAME_GENERATION", profile.frame_generation.clone()),
        ("LARP_FRAME_RATE", profile.frame_rate.clone()),
        ("LARP_REFLEX", profile.reflex.clone()),
        ("LARP_PERF_OVERLAY", profile.perf_overlay.clone()),
        ("LARP_RT", profile.rt.clone()),
    ];
    if profile.vsync {
        keys.push(("LARP_VSYNC", "1".into()));
    } else {
        keys.push(("LARP_NO_TEARING", "1".into()));
    }
    if profile.mfg_unlocker {
        keys.push(("LARP_MFG_UNLOCKER", "1".into()));
    }
    keys
}

/// Merge the launcher profile into the `[overrides]` section of `lmb.toml`.
/// Every line outside that section, and every unknown key inside it, is kept.
fn merge_lmb_overrides(existing: &str, keys: &[(&str, String)]) -> String {
    let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
    let header = lines.iter().position(|line| line.trim().eq_ignore_ascii_case("[overrides]"));
    let (start, end) = match header {
        Some(index) => {
            let end = lines[index + 1..]
                .iter()
                .position(|line| line.trim_start().starts_with('['))
                .map(|offset| index + 1 + offset)
                .unwrap_or(lines.len());
            (index + 1, end)
        }
        None => {
            if !lines.is_empty() && lines.last().is_some_and(|line| !line.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push("[overrides]".into());
            let end = lines.len();
            (end, end)
        }
    };
    let mut missing: Vec<(&str, String)> = keys.to_vec();
    for line in &mut lines[start..end] {
        let Some((name, _)) = line.split_once('=') else { continue };
        let name = name.trim();
        if let Some(position) = missing.iter().position(|(key, _)| *key == name) {
            let (_, value) = missing.remove(position);
            *line = format!("{name} = \"{}\"", value.replace('"', ""));
        }
    }
    let inserts: Vec<String> = missing
        .iter()
        .map(|(name, value)| format!("{name} = \"{}\"", value.replace('"', "")))
        .collect();
    lines.splice(end..end, inserts);
    let newline = if existing.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = lines.join(newline);
    out.push_str(newline);
    out
}

/// Align the profile with `lmb.toml` before the launch. The file is created by
/// the Larp More Better launcher; when it is absent, the launch environment
/// alone selects the settings.
fn sync_lmb_overrides(runtime: &Path, profile: &Profile) {
    let Some(root) = runtime.parent().and_then(Path::parent) else { return };
    let path = root.join("lmb.toml");
    let Ok(existing) = fs::read_to_string(&path) else { return };
    let updated = merge_lmb_overrides(&existing, &lmb_overrides(profile));
    if updated == existing {
        return;
    }
    let temp = path.with_extension("toml.mzz-stage");
    if fs::write(&temp, updated).is_ok() {
        let _ = fs::rename(&temp, &path);
    }
}

pub fn streaming_summary(command: &std::process::Command) -> String {
    let get = |key: &str| command.get_envs().find(|(k,_)| *k == key)
        .and_then(|(_,v)| v).and_then(|v| v.to_str());
    let mut summary = format!("kept_mips_mb={} thin_stream_yield={}",
        get("LARP_KEPT_MIPS_MB").unwrap_or("auto"),
        get("LARP_THIN_STREAM_YIELD").unwrap_or("default"));
    if let Some(adaptive) = get("LARP_THIN_ADAPTIVE_SHED") {
        summary.push_str(&format!(" adaptive_shed={adaptive}"));
    }
    summary
}

pub fn renderer_command(settings: &Settings, profile: &Profile) -> std::process::Command {
    let exe = Path::new(&settings.runtime_path);
    let mut command = crate::background_command(exe);
    for (name, _) in std::env::vars_os() {
        let upper = name.to_string_lossy().to_ascii_uppercase();
        if upper.starts_with("LARP_") || upper.starts_with("DARNER_") || upper.starts_with("VICTORY_")
            || crate::moonshot::is_control(&upper)
            || upper == "MZZ_ALLOW_FRAME_GENERATION" || upper == "MZZ_MONITOR" || upper == "MZZ_LITE_POLICIES" || upper.starts_with("MZZ_TROPHY_")
        {
            command.env_remove(name);
        }
    }
    command.envs(env(settings, profile));
    if Kind::of(exe) == Kind::Larp && !crate::moonshot::selected(settings) {
        sync_lmb_overrides(exe, profile);
    }
    if crate::runtime_manager::managed_manifest(&crate::app_paths(), exe)
        .is_some_and(|(manifest, _)| manifest.launch_family == "larp" && manifest.native_preload)
    {
        command.env("LARP_PIPELINE_CACHE_DIR", Path::new(&profile.cache_dir).join("pipelines"));
    }
    let workdir = if Kind::of(exe) == Kind::Larp {
        // Larp More Better resolves lmb.toml and its title data from the
        // package root; its own launcher starts there too.
        package_root(exe)
    } else {
        exe.parent().map(Path::to_path_buf).unwrap_or_default()
    };
    command.current_dir(workdir);
    command
}

/// `vodka.exe prepare-shaders "<game dir>" --pipelines`: translates the
/// title's shaders and builds its pipelines ahead of a session. VODKA only;
/// the Larp build has no equivalent command. VODKA also compiles on first
/// launch, so this is the preparation path, not a requirement.
#[allow(dead_code)]
pub fn prepare_args(profile: &Profile, game_dir: &Path) -> Option<(String, Vec<String>)> {
    if Kind::of(Path::new(&profile.runtime)) != Kind::Vodka {
        return None;
    }
    if Path::new(&profile.runtime).ends_with(crate::continued::EXE) {
        return Some((profile.runtime.clone(),crate::continued::prepare(game_dir,profile)));
    }
    let exe = Path::new(&profile.runtime).parent()?.join("vodka.exe");
    if !exe.is_file() {
        return None;
    }
    Some((
        exe.display().to_string(),
        vec![
            "prepare-shaders".into(),
            game_dir.display().to_string(),
            "--pipelines".into(),
        ],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Settings;

    fn settings(runtime: &str) -> Settings {
        Settings { runtime_path: runtime.into(), ..Settings::default() }
    }

    #[test]
    fn lmb_overrides_are_merged_without_losing_other_keys() {
        let existing = "[video]\npreset = \"default\"\n\n[overrides]\nLARP_D16_BIAS = 0\nLARP_FRAME_RATE = \"30\"\n\n[controls]\nSensitivity = 1.0\n";
        let keys = vec![
            ("LARP_FRAME_RATE", "60".to_string()),
            ("LARP_RT", "hardware".to_string()),
        ];
        let merged = merge_lmb_overrides(existing, &keys);
        assert!(merged.contains("LARP_D16_BIAS = 0"));
        assert!(merged.contains("LARP_FRAME_RATE = \"60\""));
        assert!(!merged.contains("\"30\""));
        assert!(merged.contains("LARP_RT = \"hardware\""));
        assert!(merged.contains("[controls]"));
        assert!(merged.contains("Sensitivity = 1.0"));
        assert_eq!(merged.matches("LARP_RT").count(), 1);
    }

    #[test]
    fn native_vodka_profile_uses_graphics_and_keeps_stable_data_paths() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("mzz-vodka-native-{stamp}"));
        let bin = root.join("bin");
        let profiles = root.join("profiles");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(&profiles).unwrap();
        fs::write(bin.join("vodka-launcher.exe"), b"fixture").unwrap();
        fs::write(profiles.join("TV.json"), br#"{
            "paths":{"runtime":"different.exe","data":"wrong","cache":"wrong"},
            "launch":{"console":"series-x","resolution":"2560x1440","rt":"off"}
        }"#).unwrap();
        fs::write(profiles.join("Invalid.json"), br#"{"paths":{}}"#).unwrap();
        let mut settings = settings(&bin.join("vodka.exe").display().to_string());
        settings.profile = "TV".into();
        assert_eq!(profile_names(&root, &settings), ["stable", "TV"]);
        let chosen = profile_snapshot(&root, &settings).unwrap();
        assert_eq!(chosen.console, "series-x");
        assert_eq!(chosen.resolution, "2560x1440");
        assert_eq!(chosen.rt, "off");
        assert_eq!(chosen.runtime, settings.runtime_path);
        assert_eq!(Path::new(&chosen.data_dir), root.join("data"));
        assert_eq!(Path::new(&chosen.cache_dir), root.join("cache"));
        assert!(!profile_path(&root).exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn stable_and_named_profiles_are_isolated_by_renderer() {
        let root = std::env::temp_dir().join(format!("mzz-profile-scopes-{}", std::process::id()));
        let mut first = settings(r"C:\old\bin\Grand Theft Auto VI.exe");
        let mut second = settings(r"C:\new\bin\Grand Theft Auto VI.exe");
        let mut legacy = default_for(Path::new(&first.runtime_path));
        legacy.upscaler_scale = "0.72".into();
        write(&profile_path(&root), &legacy).unwrap();

        assert_eq!(profile_snapshot(&root, &first).unwrap().upscaler_scale, "0.72");
        assert_ne!(profile_snapshot(&root, &second).unwrap().upscaler_scale, "0.72");
        create_named_profile(&root, &first, "TV").unwrap();
        assert_eq!(profile_names(&root, &second), ["stable"]);
        create_named_profile(&root, &second, "TV").unwrap();
        first.profile = "TV".into();
        second.profile = "TV".into();

        let first = profile_snapshot(&root, &first).unwrap();
        let second = profile_snapshot(&root, &second).unwrap();
        assert_eq!(first.upscaler_scale, "0.72");
        assert_ne!(second.upscaler_scale, first.upscaler_scale);
        assert_ne!(second.cache_dir, first.cache_dir);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_runtime_is_recognised_by_its_stable_names() {
        assert!(selected(&settings(r"C:\mzz\bin\Grand Theft Auto VI.exe")));
        assert!(selected(&settings(r"C:\mzz\bin\grand theft auto vi.EXE")));
        assert!(selected(&settings(r"C:\mzz\bin\larp.exe")));
        assert!(selected(&settings(r"C:\mzz\bin\LARP.EXE")));
        assert!(!selected(&settings(r"C:\mzz\VI Mzz Engine.exe")));
    }

    #[test]
    fn the_default_profile_follows_the_bin_layout() {
        let profile = default_for(Path::new(r"C:\mzz-v2\mzz\bin\Grand Theft Auto VI.exe"));
        assert_eq!(profile.cache_dir, r"C:\mzz-v2\mzz\cache");
        assert_eq!(profile.data_dir, r"C:\mzz-v2\mzz\data");
        assert_eq!(profile.runtime, r"C:\mzz-v2\mzz\bin\Grand Theft Auto VI.exe");
        assert_eq!(profile.name, "Stable");
        assert_eq!(profile.console, "series-s");
        assert_eq!(profile.frame_generation, "off");
        assert_eq!(profile.hold_max_s, "180");
        assert_eq!(profile.phase_wait_max_s, "180");
    }

    #[test]
    fn the_arguments_are_the_run_contract() {
        let settings = settings(r"C:\mzz\bin\larp.exe");
        let profile = default_for(Path::new(&settings.runtime_path));
        let args = play_args(&settings, Path::new(r"C:\game\game_scarlett_master.exe"), &profile);
        assert_eq!(args[0], "run");
        assert_eq!(args[2], "--execute");
        assert_eq!(&args[3..], ["--console", "series-s"]);
    }

    #[test]
    fn stable_reads_native_f10_edits_and_leaves_launch_resolution_alone() {
        let root = std::env::temp_dir().join(format!("mzz-native-picture-{}", std::process::id()));
        let slot = root.join("7952987A");
        fs::create_dir_all(&slot).unwrap();
        fs::write(slot.join("settings.ini"),
            "[picture]\nupscaler = dlss\nupscaler_mode = balanced ; comment\n[untested]\nupscaler = fsr\nresolution = 1280x720\n").unwrap();
        let profile = Profile {
            data_dir: root.display().to_string(),
            native_picture_settings: true,
            ..Profile::default()
        };
        let applied = read_native_picture(profile.clone());
        assert_eq!(applied.upscaler, "fsr");
        assert_eq!(applied.upscaler_scale, "balanced");
        assert_eq!(applied.resolution, "1280x720");
        assert_eq!(applied.frame_generation, profile.frame_generation);
        let mut legacy = profile;
        legacy.native_picture_settings = false;
        assert_eq!(read_native_picture(legacy).upscaler, "dlss");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn lite_policies_only_on_supported_builds_per_profile() {
        let root = std::env::temp_dir().join(format!("mzz-policy-{}", std::process::id()));
        for version in ["090", "091", "092", "093"] {
            let bin = root.join(format!("mzz-vodka-{version}-lite1")).join("bin");
            fs::create_dir_all(&bin).unwrap();
            fs::write(bin.join("vodka-launcher.exe"), []).unwrap();
            let exe = bin.join("Grand Theft Auto VI.exe");
            let mut cfg = settings(exe.to_str().unwrap());
            let mut profile = default_for(&exe);
            cfg.monitor.clear();
            assert!(!env(&cfg, &profile).iter().any(|(k,_)| k == "MZZ_TROPHY_OVERLAY"));
            if version == "092" {
                cfg.runtime_sha = crate::ultimate::VICE_110.into();
                assert!(env(&cfg, &profile).iter().any(|(k,v)| k == "MZZ_TROPHY_DATA" && v == &profile.data_dir));
                cfg.runtime_sha = crate::ultimate::VICE_100.into();
                assert!(env(&cfg, &profile).iter().any(|(k,v)| k == "MZZ_TROPHY_OVERLAY" && v == "1"));
            }
            assert!(!env(&cfg, &profile).iter().any(|(k,_)| k == "LARP_DISPLAY"));
            cfg.monitor = r"\\.\DISPLAY2".into();
            for opt in [false, true] {
                profile.adaptive_cpu = opt;
                profile.stream_score = opt;
                profile.stream_soft = opt;
                let vars = env(&cfg, &profile);
                let get = |key: &str| vars.iter().find(|(k,_)| k == key).map(|p| p.1.as_str());
                assert_eq!(get("LARP_DISPLAY"), (version == "092").then_some(cfg.monitor.as_str()));
                assert_eq!(get("MZZ_LITE_POLICIES"), (matches!(version, "091" | "092")).then_some(if opt {"cpu,mips"} else {"mips"}));
                assert_eq!(get("LARP_STREAM_SCORE"), (opt && matches!(version, "091" | "092")).then_some("1"));
                assert_eq!(get("LARP_STREAM_SPEED_RULE"), (opt && matches!(version, "091" | "092")).then_some("soft"));
            }
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn streaming_controls_are_scoped_to_the_vodka_profile() {
        let dir = std::env::temp_dir().join(format!("mzz-stream-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("vodka-launcher.exe"), []).unwrap();
        let runtime = dir.join("Grand Theft Auto VI.exe");
        let settings = settings(runtime.to_str().unwrap());
        let mut profile = default_for(&runtime);
        for (budget, enabled, expected) in [(0, false, None), (512, false, Some("512")),
            (768, true, Some("768")), (65535, false, None), (0, false, None)] {
            profile.kept_mips_mb = budget;
            profile.thin_stream_yield = enabled;
            let p: Profile = serde_json::from_slice(&serde_json::to_vec(&profile).unwrap()).unwrap();
            let command = renderer_command(&settings, &p);
            let get = |key: &str| command.get_envs().find(|(k,_)| *k == key)
                .and_then(|(_,v)| v).and_then(|v| v.to_str());
            assert_eq!(get("LARP_KEPT_MIPS_MB"), expected);
            assert_eq!(get("LARP_THIN_STREAM_YIELD"), enabled.then_some("1"));
        }
        profile.kept_mips_mb = 512;
        for rt in ["hardware", "off"] {
            for enabled in [false, true] {
                profile.rt = rt.into();
                profile.thin_stream_yield = enabled;
                let command = renderer_command(&settings, &profile);
                assert!(command.get_envs().any(|(k, v)| k == "LARP_RT" && v == Some(std::ffi::OsStr::new(rt))));
                assert_eq!(streaming_summary(&command),
                    format!("kept_mips_mb=512 thin_stream_yield={}", if enabled { "1" } else { "default" }));
            }
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn native_picture_leaves_f10_controls_unlocked_for_vodka() {
        let dir = std::env::temp_dir().join(format!("mzz-vodka-native-env-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("vodka-launcher.exe"), []).unwrap();
        let runtime = dir.join("Grand Theft Auto VI.exe");
        let settings = settings(runtime.to_str().unwrap());
        let mut profile = default_for(&runtime);
        profile.native_picture_settings = true;
        let environment = env(&settings, &profile);
        for size in ["1920x1080", "2560x1440"] {
            profile.resolution = size.into();
            let vars = env(&settings, &profile);
            let sizes: Vec<_> = vars.iter().filter(|(k, _)| k == "LARP_RESOLUTION")
                .map(|(_, v)| v.as_str()).collect();
            assert_eq!(sizes, vec![size]);
        }
        for key in ["LARP_FRAME_GENERATION", "LARP_DISPLAY_MODE", "LARP_UPSCALER",
            "LARP_UPSCALER_SCALE", "LARP_FRAME_RATE", "LARP_REFLEX"] {
            assert!(environment.iter().all(|(name, _)| name != key));
        }
        assert!(!environment.iter().any(|(name, value)| {
            name == "MZZ_LOCK_FRAME_GENERATION" && value == "1"
        }));

        assert_eq!(profile.frame_generation, "off");
        assert!(environment.iter().any(|(name, value)| {
            name == "MZZ_ALLOW_FRAME_GENERATION" && value == "1"
        }));
        profile.native_picture_settings = false;
        profile.frame_generation = "2x".into();
        let legacy = env(&settings, &profile);
        assert!(!legacy.iter().any(|(name, _)| name == "MZZ_ALLOW_FRAME_GENERATION"));
        assert!(legacy.iter().any(|(name, value)| {
            name == "MZZ_LOCK_FRAME_GENERATION" && value == "1"
        }));
    }

    #[test]
    fn continued_launch_size_survives_f10_but_live_settings_follow_the_game() {
        let mut profile = Profile {
            runtime: format!("C:/managed/{}",crate::continued::EXE),
            resolution: "1920x1080".into(),
            native_picture_settings: true,
            ..Profile::default()
        };
        apply_native_picture(&mut profile, "[picture]\nresolution = 1280x720\nupscaler_mode = quality\nframe_generation = 2x\nreflex = boost\n");
        assert_eq!(profile.resolution, "1920x1080");
        assert_eq!(profile.frame_generation, "2x");
        assert_eq!(profile.upscaler_scale, "quality");
        assert_eq!(profile.reflex, "boost");
    }

    #[test]
    fn native_picture_presets_save_and_restore_f10_choices() {
        let root = std::env::temp_dir().join(format!("mzz-vodka-presets-{}", std::process::id()));
        let mut current = settings(r"C:\mzz\bin\vodka.exe");
        current.profile = "stable".into();
        let data = root.join("data");
        let title = data.join("7952987A");
        fs::create_dir_all(&title).unwrap();
        let picture = title.join("settings.ini");
        fs::write(&picture, "[picture]\nframe_rate = 60\n").unwrap();
        let profile = Profile {
            runtime: current.runtime_path.clone(),
            data_dir: data.display().to_string(),
            native_picture_settings: true,
            ..Profile::default()
        };
        write(&scoped_profile_dir(&root, &current).join("stable.json"), &profile).unwrap();
        create_named_profile(&root, &current, "Cinema").unwrap();
        assert_eq!(visible_profile_names(&root, &current), ["stable", "Cinema"]);
        let mut next = current.clone();
        next.profile = "Cinema".into();
        assert!(switch_native_picture(&root, &current, &next).unwrap().is_none());
        fs::write(&picture, "[picture]\nframe_rate = 30\n").unwrap();
        assert!(switch_native_picture(&root, &next, &current).unwrap().is_some());
        assert_eq!(fs::read_to_string(&picture).unwrap(), "[picture]\nframe_rate = 60\n");
        assert!(switch_native_picture(&root, &current, &next).unwrap().is_some());
        assert_eq!(fs::read_to_string(&picture).unwrap(), "[picture]\nframe_rate = 30\n");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn every_identity_setting_is_passed() {
        let settings = settings(r"C:\mzz\bin\larp.exe");
        let profile = default_for(Path::new(&settings.runtime_path));
        let env = env(&settings, &profile);
        let get = |key: &str| env.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str());
        assert_eq!(get("LARP_CACHE_DIR"), Some(r"C:\mzz\cache"));
        assert_eq!(get("LARP_DATA_DIR"), Some(r"C:\mzz\data"));
        assert_eq!(get("LARP_RESOLUTION"), Some("1920x1080"));
        assert_eq!(get("LARP_DISPLAY_MODE"), Some("borderless"));
        assert_eq!(get("LARP_UPSCALER"), Some("dlss"));
        assert_eq!(get("LARP_UPSCALER_SCALE"), Some("quality"));
        assert_eq!(get("LARP_DLSS_PRESET"), Some("K"));
        assert_eq!(get("LARP_FRAME_GENERATION"), Some("off"));
        assert_eq!(get("LARP_HOLD_MAX_S"), Some("180"));
        assert_eq!(get("LARP_PHASE_WAIT_MAX_S"), Some("180"));
    }

    #[test]
    fn a_missing_profile_is_written_once_then_read_back() {
        let root = std::env::temp_dir().join(format!("mzz-profile-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let settings = settings(r"C:\mzz\bin\larp.exe");
        let written = profile(&root, &settings).unwrap();
        assert!(scoped_profile_dir(&root, &settings).join("stable.json").is_file());
        let read = profile(&root, &settings).unwrap();
        assert_eq!(written.cache_dir, read.cache_dir);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn vodka_is_recognised_by_its_own_name() {
        assert!(selected(&settings(r"C:\mzz-v2\vodka\bin\vodka.exe")));
        assert!(selected(&settings(r"C:\mzz-v2\vodka\bin\VODKA.EXE")));
    }

    #[test]
    fn the_kind_is_read_from_the_package() {
        let root = std::env::temp_dir().join(format!("mzz-kind-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let exe = root.join("Grand Theft Auto VI.exe");
        fs::write(&exe, b"binary").unwrap();
        assert_eq!(Kind::of(&exe), Kind::Larp);
        fs::write(root.join("vodka-launcher.exe"), b"launcher").unwrap();
        assert_eq!(Kind::of(&exe), Kind::Vodka);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn vodka_gets_its_switches_and_never_the_mzz_ones() {
        let root = std::env::temp_dir().join(format!("mzz-vodka-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("bin").join("shader-replace")).unwrap();
        fs::create_dir_all(root.join("bin").join("streamline")).unwrap();
        fs::write(root.join("bin").join("vodka.exe"), b"binary").unwrap();
        fs::write(root.join("bin").join("vodka-launcher.exe"), b"launcher").unwrap();
        let exe = root.join("bin").join("vodka.exe");
        let profile = default_for(&exe);
        let env = env(&settings(&exe.display().to_string()), &profile);
        let get = |key: &str| env.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str());
        assert_eq!(get("LARP_RT"), Some("hardware"));
        assert_eq!(get("LARP_SUBRENDER_WORKERS"), Some("8"));
        assert_eq!(get("LARP_LAZY_PIPELINES"), Some("1"));
        assert_eq!(get("LARP_IN_WORLD_PIPELINE_WORKERS"), Some("6"));
        let mut adaptive_profile = profile.clone();
        adaptive_profile.subrender_workers = "auto".into();
        adaptive_profile.in_world_pipeline_workers = "auto".into();
        let adaptive_env = self::env(&settings(&exe.display().to_string()), &adaptive_profile);
        assert!(adaptive_env.iter().all(|(name, _)| {
            name != "LARP_SUBRENDER_WORKERS" && name != "LARP_IN_WORLD_PIPELINE_WORKERS"
        }));
        assert_eq!(get("LARP_PIPELINE_WORKERS"), Some("10"));
        assert_eq!(get("LARP_NV_COMPILER_PRIO"), Some("0"));
        assert_eq!(get("LARP_DSTORAGE_CACHE_GB"), Some("4"));
        assert_eq!(get("LARP_HIDE_PIPELINE_BANNER"), Some("1"));
        assert_eq!(get("LARP_NO_TEARING"), Some("1"));
        let replace = root.join("bin").join("shader-replace").display().to_string();
        assert_eq!(get("LARP_SHADER_REPLACE"), Some(replace.as_str()));
        assert!(get("LARP_STREAMLINE_DIR").is_some());
        assert!(get("LARP_HOLD_MAX_S").is_none());
        assert!(get("LARP_PHASE_WAIT_MAX_S").is_none());
        assert!(get("LARP_PRELOAD_THREADS").is_none());
        assert!(get("LARP_MFG_UNLOCKER").is_none());
        let mut rev1 = settings(&exe.display().to_string());
        rev1.profile = "stable".into();
        rev1.runtime_sha = MZZ_VODKA_REV1_SHA.into();
        let launch = |settings: &Settings, profile: &Profile| {
            self::env(settings, profile).into_iter().find(|(key, _)| key == "LARP_THIN_EARLY_PRIORITY").map(|(_, value)| value)
        };
        assert_eq!(launch(&rev1, &profile).as_deref(), Some("0"));
        let enabled = Profile { thin_early_priority: true, ..profile.clone() };
        assert_eq!(launch(&rev1, &enabled).as_deref(), Some("1"));
        rev1.profile = "other".into();
        assert_eq!(launch(&rev1, &enabled).as_deref(), Some("0"));
        rev1.runtime_sha.clear();
        assert_eq!(launch(&rev1, &enabled), None);
        let (prepare, args) = prepare_args(&profile, Path::new(r"C:\game")).unwrap();
        assert!(prepare.ends_with("vodka.exe"));
        assert_eq!(args, vec!["prepare-shaders".to_string(), r"C:\game".to_string(), "--pipelines".to_string()]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_larp_build_has_no_prepare_command() {
        let profile = default_for(Path::new(r"C:\mzz\bin\Grand Theft Auto VI.exe"));
        assert!(prepare_args(&profile, Path::new(r"C:\game")).is_none());
    }

    #[test]
    fn a_profile_written_before_the_new_fields_still_loads() {
        let old = r#"{"name":"Stable","runtime":"C:\\mzz\\bin\\larp.exe","cache_dir":"C:\\mzz\\cache","data_dir":"C:\\mzz\\data","console":"series-s","resolution":"1920x1080","display_mode":"borderless","upscaler":"dlss","upscaler_scale":"quality","dlss_preset":"K","frame_generation":"off","frame_rate":"60","reflex":"boost","dualsense_triggers":true,"skip_intro":true,"perf_overlay":"medium","preload_threads":"10","hold_max_s":"180","phase_wait_max_s":"180"}"#;
        let profile: Profile = serde_json::from_str(old).unwrap();
        assert_eq!(profile.rt, "hardware");
        assert_eq!(profile.subrender_workers, "8");
        assert_eq!(profile.in_world_pipeline_workers, "6");
        assert_eq!(profile.pipeline_workers, "10");
        assert_eq!(profile.nv_compiler_prio, "0");
        assert!(!profile.mfg_unlocker);
        assert!(!profile.vsync);
    }
}

#[cfg(test)]
mod native_storage_tests {
    use super::*;

    #[test]
    fn compatible_runtime_versions_can_keep_the_same_native_cache_directory() {
        let root = Path::new("root");
        let a = root.join("runtime-state").join("renderer-a");
        let b = root.join("runtime-state").join("renderer-b");
        let first = native_cache_dir(root, &a, "native-vodka072-vsh5");
        assert_eq!(native_cache_dir(root, &b, "native-vodka072-vsh5"), first);
        for invalid in ["", "native-", "native-../cache", "native-c:drive", "native-Mzz"] {
            assert_eq!(native_cache_dir(root, &b, invalid), b.join("cache"));
        }
    }
}
