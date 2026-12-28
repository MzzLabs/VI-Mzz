use super::*;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LaunchGraphics {
    console: String,
    resolution: String,
    dlss_preset: String,
    rt: String,
    vsync: bool,
    hide_pipeline_banner: bool,
}

#[derive(Serialize)]
pub struct GraphicsEditor {
    launch: LaunchGraphics,
    upscalers: Vec<&'static str>,
    upscaler: String,
    scale: String,
}

fn current_native(root: &Path, settings: &Settings) -> Result<Profile, String> {
    let profile = profile_snapshot(root, settings)?;
    if !profile.native_picture_settings
        || Kind::of(Path::new(&settings.runtime_path)) != Kind::Vodka
    {
        return Err("Cet éditeur nécessite un profil VODKA natif.".into());
    }
    Ok(profile)
}

fn named_settings(settings: &Settings, name: String) -> Result<Settings, String> {
    if !crate::integration::valid_profile_name(&name) {
        return Err("Nom de profil invalide.".into());
    }
    let mut selected = settings.clone();
    selected.profile = name;
    Ok(selected)
}

fn native_ini(profile: &Profile) -> PathBuf {
    Path::new(&profile.data_dir).join("7952987A/settings.ini")
}

fn preset_ini(root: &Path, selected: &Settings) -> PathBuf {
    scoped_profile_dir(root, selected)
        .join("vodka-presets")
        .join(format!("{}.ini", selected.profile.to_ascii_lowercase()))
}

pub(super) fn snapshot_saved_picture(root: &Path, settings: &Settings) -> Result<Profile, String> {
    let base = read_profile(root, settings)?
        .unwrap_or_else(|| default_for(Path::new(&settings.runtime_path)));
    let mut profile = selected_named_profile(root, settings, base)?;
    if profile.native_picture_settings {
        if let Some(text) = read_ini(&preset_ini(root, settings))? {
            apply_native_picture(&mut profile, &text);
        }
    }
    Ok(profile)
}

fn option(ini: &str, key: &str) -> Option<String> {
    ini.trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|line| {
            let (name, value) = line.split_once('=')?;
            (name.trim() == key).then(|| {
                value
                    .split([';', '#'])
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_owned()
            })
        })
        .last()
}

pub(super) fn patch_ini(ini: &str, changes: &[(&str, &str)]) -> String {
    let bom = if ini.starts_with('\u{feff}') {
        "\u{feff}"
    } else {
        ""
    };
    let newline = if ini.contains("\r\n") { "\r\n" } else { "\n" };
    let mut written = vec![false; changes.len()];
    let mut out = bom.to_owned();
    for raw in ini.trim_start_matches('\u{feff}').lines() {
        let key = raw.split_once('=').map(|(key, _)| key.trim());
        if let Some(i) = changes.iter().position(|(name, _)| Some(*name) == key) {
            if written[i] {
                continue;
            }
            written[i] = true;
            let (key, value) = changes[i];
            out.push_str(&format!("{key} = {value}"));
            if let Some(comment) = raw.find([';', '#']) {
                out.push(' ');
                out.push_str(&raw[comment..]);
            }
        } else {
            out.push_str(raw);
        }
        out.push_str(newline);
    }
    for (i, (key, value)) in changes.iter().enumerate() {
        if !written[i] {
            out.push_str(&format!("{key} = {value}{newline}"));
        }
    }
    out
}

fn read_ini(path: &Path) -> Result<Option<String>, String> {
    read_picture_file(path)
        .map(|bytes| bytes.map(|value| String::from_utf8(value).expect("validated UTF-8")))
}

fn screen_size_valid(value: &str) -> bool {
    value.split_once('x').is_some_and(|(w, h)| {
        [w, h]
            .into_iter()
            .all(|side| side.parse::<u32>().is_ok_and(|n| (320..=8192).contains(&n)))
    })
}

fn available_upscalers(runtime: &Path) -> Vec<&'static str> {
    let bin = package_root(runtime).join("bin");
    let mut available = vec!["off"];
    if crate::monitors::nvidia_rtx_detected() && bin.join("dlss/nvngx_dlss.dll").is_file() {
        available.push("dlss");
    }
    if bin.join("fsr/amd_fidelityfx_loader_dx12.dll").is_file()
        && bin.join("fsr/amd_fidelityfx_upscaler_dx12.dll").is_file()
    {
        available.push("fsr");
    }
    if bin.join("xess/libxess.dll").is_file() {
        available.push("xess");
    }
    available
}

#[tauri::command]
pub fn graphics_editor(name: String) -> Result<GraphicsEditor, String> {
    let settings = crate::load_settings();
    let root = crate::local_root();
    let live = current_native(&root, &settings)?;
    let selected = named_settings(&settings, name)?;
    let base = read_profile(&root, &settings)?.unwrap_or_else(|| live.clone());
    let profile = selected_named_profile(&root, &selected, base)?;
    let ini = if settings.profile.eq_ignore_ascii_case(&selected.profile) {
        read_ini(&native_ini(&live))?
    } else {
        read_ini(&preset_ini(&root, &selected))?
    };
    let resolution = ini
        .as_deref()
        .filter(|_| !crate::continued::selected(&settings))
        .and_then(|ini| option(ini, "resolution"))
        .filter(|value| screen_size_valid(value))
        .unwrap_or(profile.resolution);
    Ok(GraphicsEditor {
        upscaler: ini.as_deref().and_then(|ini| option(ini, "upscaler")).unwrap_or(profile.upscaler),
        scale: ini.as_deref().and_then(|ini| option(ini, "upscaler_mode")).unwrap_or(profile.upscaler_scale),
        launch: LaunchGraphics {
            console: profile.console,
            resolution,
            dlss_preset: profile.dlss_preset,
            rt: profile.rt,
            vsync: profile.vsync,
            hide_pipeline_banner: profile.hide_pipeline_banner,
        },
        upscalers: available_upscalers(Path::new(&settings.runtime_path)),
    })
}

#[tauri::command]
pub fn save_graphics_editor(
    name: String,
    launch: LaunchGraphics,
    preset: Option<String>,
    scale: Option<String>,
    console_preset: Option<String>,
) -> Result<(), String> {
    let _guard = crate::data_library::lock_idle()?;
    let settings = crate::load_settings();
    let root = crate::local_root();
    let live = current_native(&root, &settings)?;
    let selected = named_settings(&settings, name)?;
    let mut profile = selected_named_profile(
        &root,
        &selected,
        read_profile(&root, &settings)?.unwrap_or_else(|| live.clone()),
    )?;
    let dlss = launch.dlss_preset.trim();
    let dlss_valid = dlss.is_empty()
        || dlss.eq_ignore_ascii_case("default")
        || matches!(dlss.to_ascii_uppercase().as_bytes(), [b'A'..=b'O'])
        || dlss.parse::<u32>().is_ok();
    if !screen_size_valid(&launch.resolution)
        || !matches!(launch.console.as_str(), "series-s" | "series-x")
        || !dlss_valid
        || !matches!(launch.rt.as_str(), "off" | "hardware")
    {
        return Err("Vérifiez les options de lancement.".into());
    }
    let mut changes = Vec::new();
    if !crate::continued::selected(&settings) {
        changes.push(("resolution", launch.resolution.as_str()));
    }
    if let Some(preset) = preset.as_deref() {
        if !available_upscalers(Path::new(&settings.runtime_path)).contains(&preset) {
            return Err("Cette mise à l’échelle est indisponible sur ce système.".into());
        }
        changes.push(("upscaler", preset));
        if preset == "off" {
            changes.push(("upscaler_mode", "default"));
        }
    }
    if let Some(scale) = scale.as_deref() {
        if !matches!(scale, "native" | "ultra quality" | "quality" | "balanced" | "performance" | "ultra performance") {
            return Err("Échelle de rendu non prise en charge.".into());
        }
        if preset.as_deref() != Some("off") {
            changes.push(("upscaler_mode", scale));
        }
    } else if preset.as_deref().is_some_and(|preset| preset != "off") {
        changes.push(("upscaler_mode", "quality"));
    }
    let active = settings.profile.eq_ignore_ascii_case(&selected.profile);
    let path = if active {
        native_ini(&live)
    } else {
        preset_ini(&root, &selected)
    };
    let previous = read_picture_file(&path)?;
    // Older named profiles may have a JSON snapshot only. Inherit the active
    // native file and then apply their own stored graphics.
    let mut fallback = read_ini(&native_ini(&live))?.unwrap_or_default();
    if !active && previous.is_none() {
        fallback = patch_ini(&fallback, &native_profile_choices(&profile));
    }
    let text = previous
        .as_deref()
        .map(|bytes| std::str::from_utf8(bytes).expect("validated UTF-8"))
        .unwrap_or(&fallback);
    // Vodka's PS5 Pro preset uses the Series X base with these detail overrides.
    let pro: &[(&str, &str)] = &[
        ("bvh_quality", "ultra"),
        ("rt_directional_shadows", "low"),
        ("rt_lod_light_shadows", "on"),
        ("rt_dynamic_shadows", "on"),
        ("global_illumination_quality", "high"),
        ("reflection_quality", "high"),
        ("mirror_quality", "high"),
        ("directional_shadow_quality", "high"),
        ("local_shadow_quality", "high"),
        ("shadow_soft_shadows", "high"),
        ("directional_screen_space_shadow_quality", "2"),
        ("lighting_quality", "high"),
        ("particle_quality", "high"),
        ("subsurface_scatter_quality", "high"),
        ("tessellation", "high"),
        ("texture_quality", "high"),
        ("volumetrics_quality", "medium"),
        ("water_quality", "high"),
        ("async_compute_enabled", "on"),
        ("damage_models_enabled", "on"),
        ("decal_quality", "high"),
        ("decoration_resolution_shift", "0"),
        ("deepsurface_quality", "high"),
        ("fur_display_quality", "high"),
        ("hair_gpu_memory_budget", "high"),
        ("hair_simulation_quality", "high"),
        ("texture_streaming_quality", "medium"),
        ("ped_max_texture_quality", "high"),
        ("ped_prop_max_texture_quality", "high"),
        ("pom_quality", "high"),
        ("shadow_alpha_shadow_quality", "high"),
        ("shadow_alpha_tinted_shadows", "on"),
        ("shadow_grass_shadows", "high"),
        ("shadow_long_shadows", "on"),
        ("shadow_particle_shadows", "on"),
        ("tree_tessellation_enabled", "off"),
        ("vehicle_max_texture_quality", "ultra"),
        ("vehicle_hd_count", "2"),
        ("volumetrics_lighting_quality", "medium"),
        ("volumetrics_raymarch_resolution_unclamped", "on"),
        ("water_lighting_quality", "high"),
        ("water_simulation_quality", "high"),
        ("water_surface_wave_sim_quality", "high"),
        ("weapon_max_texture_quality", "medium"),
        ("map_msaa", "on"),
        ("vrs_enabled", "on"),
        ("timecycle_quality", "medium"),
    ];
    let desired = match console_preset.as_deref() {
        Some("ps5-pro") if launch.console == "series-x" => patch_ini(text, pro),
        Some("series-s" | "series-x") => {
            // Remove overrides still matching the Pro preset. Preserve manual edits.
            let reset: Vec<_> = pro.iter().filter(|(key, value)| option(text, key).as_deref() == Some(*value))
                .map(|(key, _)| (*key, "default")).collect();
            let from_pro = option(text, "bvh_quality").as_deref() == Some("ultra")
                && option(text, "vehicle_max_texture_quality").as_deref() == Some("ultra");
            if from_pro { patch_ini(text, &reset) } else { text.to_owned() }
        }
        None => text.to_owned(),
        _ => return Err("Préréglage console invalide.".into()),
    };
    let desired = patch_ini(&desired, &changes);
    profile.console = launch.console;
    profile.resolution = launch.resolution;
    profile.dlss_preset = launch.dlss_preset;
    profile.rt = launch.rt;
    profile.vsync = launch.vsync;
    profile.hide_pipeline_banner = launch.hide_pipeline_banner;
    let profile_path = scoped_profile_dir(&root, &selected).join(format!("{}.json", profile.name));
    let profile_path = if selected.profile.eq_ignore_ascii_case("stable") {
        scoped_profile_dir(&root, &selected).join("stable.json")
    } else {
        profile_path
    };
    let bytes = serde_json::to_vec_pretty(&profile).map_err(|error| error.to_string())?;
    crate::atomic_write(&path, desired.as_bytes())?;
    if let Err(error) = crate::atomic_write(&profile_path, &bytes) {
        if let Some(previous) = previous {
            crate::atomic_write(&path, &previous)?;
        } else {
            fs::remove_file(&path).map_err(|failure| format!("{error} · {failure}"))?;
        }
        return Err(error);
    }
    Ok(())
}

pub(super) fn native_profile_choices(profile: &Profile) -> [(&'static str, &str); 7] {
    [
        ("resolution", &profile.resolution),
        ("upscaler", &profile.upscaler),
        ("upscaler_mode", &profile.upscaler_scale),
        ("frame_generation", &profile.frame_generation),
        ("display_mode", &profile.display_mode),
        ("frame_rate", &profile.frame_rate),
        ("reflex", &profile.reflex),
    ]
}

#[tauri::command]
pub fn duplicate_graphics_profile(source: String, name: String) -> Result<(), String> {
    let _guard = crate::data_library::lock_idle()?;
    let settings = crate::load_settings();
    let root = crate::local_root();
    let live = current_native(&root, &settings)?;
    let from = named_settings(&settings, source)?;
    let active = from.profile.eq_ignore_ascii_case(&settings.profile);
    let profile = selected_named_profile(
        &root,
        &from,
        read_profile(&root, &settings)?.unwrap_or_else(|| live.clone()),
    )?;
    let picture = if active {
        read_ini(&native_ini(&live))?
    } else {
        read_ini(&preset_ini(&root, &from))?
    };
    let picture = match picture {
        Some(picture) => picture,
        None => patch_ini(
            &read_ini(&native_ini(&live))?.unwrap_or_default(),
            &native_profile_choices(&profile),
        ),
    };
    create_named_from(&root, &settings, &name, &profile)?;
    let to = named_settings(&settings, name.clone())?;
    let path = preset_ini(&root, &to);
    if let Err(error) = crate::atomic_write(&path, picture.as_bytes()) {
        let _ = fs::remove_file(scoped_profile_dir(&root, &to).join(format!("{name}.json")));
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_only_selected_ini_keys_and_preserves_comments() {
        let source = "\u{feff}# graphics\r\nresolution = 1280x720 # tv\r\nother = value\r\nresolution=1920x1080\r\n";
        assert_eq!(
            patch_ini(source, &[("resolution", "2560x1440"), ("upscaler", "fsr")]),
            "\u{feff}# graphics\r\nresolution = 2560x1440 # tv\r\nother = value\r\nupscaler = fsr\r\n"
        );
    }
}
