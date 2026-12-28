use super::*;
use larp_settings::schema::dormant;

pub(super) struct Entry {
    key: String,
    title: String,
    choices: String,
}

impl Entry {
    pub(super) fn field(&self) -> Field<'_> {
        Field {
            key: &self.key,
            title: &self.title,
            choices: &self.choices,
            game: false,
        }
    }
}

pub(super) fn entries(plan: &legacy::Plan) -> Result<Vec<Entry>> {
    let mut rows = Vec::new();
    for (key, [default, pattern]) in &plan.options {
        if FIELDS.iter().any(|f| f.key == key) || dormant(&key.to_ascii_uppercase(), false) {
            continue;
        }
        let valid = regex::Regex::new(pattern)?;
        let mut values = vec![default.clone()];
        if let Some(body) = pattern
            .strip_prefix("^(")
            .and_then(|s| s.strip_suffix(")$"))
        {
            for item in body.split('|') {
                let literal = item.replace(r"\.", ".");
                if literal
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
                    && valid.is_match(&literal)
                    && !values.contains(&literal)
                {
                    values.push(literal);
                }
            }
        }
        for value in presets(key).split_whitespace() {
            if valid.is_match(value) && !values.iter().any(|v| v == value) {
                values.push(value.into());
            }
        }
        let (title, _) = details(key);
        rows.push(Entry {
            key: key.clone(),
            title: if title.is_empty() {
                key.replace('_', " ")
            } else {
                title.into()
            },
            choices: values.join("|"),
        });
    }
    rows.sort_by_cached_key(|e| e.title.to_lowercase());
    Ok(rows)
}

fn presets(key: &str) -> &'static str {
    match key {
        "stream_budget" | "kept_textures" => "512 1024 2048 3072 4096 6144 8192",
        "card_budget" => "4096 6144 8192 10240 12288 16384 24576 32768",
        "audio_gain" => "0 0.25 0.5 0.75 1 1.25 1.5 2",
        "pipeline_wait" => "1 2 4 8 12 16 32 50",
        "compile_threads" => "1 2 4 6 8 12 16 24 32 48 64",
        "background_fps" => "10 15 20 30 45 60 90 120",
        "pacing_fps" | "frame_cap" | "fg_target" | "fg_min_fps" => {
            "24 30 40 48 60 72 90 100 120 144 165 180 240 300 360"
        }
        "hdr_max_nits" => "300 400 500 600 800 1000 1200 1500 2000 4000",
        "view_distance" => "0.50 0.75 1.25 1.50 2.00 2.50 3.00",
        "lumasharpen" => "0 0.25 0.5 0.75 1 1.5 2 2.5",
        "vibrance" => "-1 -0.5 -0.25 0 0.1 0.25 0.5 1",
        "dlss_nr_intensity" | "dlss_nr_structure" | "dlss_nr_tone" | "dlss_nr_skin" => {
            "0 0.05 0.1 0.2 0.25 0.3 0.5 0.7 0.75 1"
        }
        "nv_power" => "0x1 0x5 0x0",
        "nv_vsync" => "0x60925292 0x08416747 0x47814940 0x18888888",
        "nv_shader_cache" => "0x2800 0x19000 0xffffffff",
        _ => "",
    }
}

pub(super) fn details(key: &str) -> (&'static str, &'static str) {
    match key {
        "aim_vignette" => (
            "Aiming vignette",
            "Darkens the edges of the picture while aiming.",
        ),
        "amd_leave_out" => (
            "Radeon shader exclusions",
            "Skips selected shader replacements to avoid mission crashes on RX 9000 cards.",
        ),
        "antilag2" => (
            "AMD Anti-Lag 2",
            "Reduces input delay on compatible Radeon cards.",
        ),
        "apu_workers" => ("Audio workers", "Uses extra workers to process game audio."),
        "arena_keep" => (
            "Reuse memory blocks",
            "Holds memory for reuse instead of allocating it again.",
        ),
        "audio_buffer" => (
            "Audio buffer",
            "Longer buffers can reduce crackling but delay sound.",
        ),
        "audio_gain" => (
            "Audio level",
            "Multiplies sound volume. Values above 1 can distort loud sounds.",
        ),
        "audio_priority" => (
            "Audio priority",
            "Gives sound processing priority when the CPU is busy.",
        ),
        "audio_reverb" => ("Reverb", "Adds echoes and room reflections to game audio."),
        "background_fps" => (
            "Background frame rate",
            "Caps frames per second while another window is active.",
        ),
        "borderless" => (
            "Window border override",
            "Selects borderless or windowed play when no display mode takes priority.",
        ),
        "byte_views" => (
            "Byte views",
            "Changes how shaders read individual bytes from graphics memory.",
        ),
        "card_budget" => (
            "Graphics card budget",
            "Sets the graphics memory budget in MB. Leave headroom for other apps.",
        ),
        "compile_async" => (
            "Background compilation",
            "Prepares shaders alongside gameplay to reduce pauses.",
        ),
        "compile_threads" => (
            "Compiler threads",
            "Sets how many CPU threads can prepare shaders at once.",
        ),
        "copy_in_place" => (
            "In-place copies",
            "Reuses the same memory when copying graphics data.",
        ),
        "cpu_cores" => (
            "CPU core selection",
            "Chooses whether to favor fast cores or leave core selection to the system or game.",
        ),
        "cpu_qos" => (
            "CPU scheduling",
            "Sets how strongly Windows prioritizes the game.",
        ),
        "cull_first" => (
            "Visibility shaders first",
            "Prepares shaders that decide which objects appear first to reduce flicker.",
        ),
        "d3d12_background" => (
            "DirectX background work",
            "Allows the graphics driver to prepare work in the background.",
        ),
        "dark_edges" => (
            "Dark edges",
            "Controls extra shading at the edges of the screen.",
        ),
        "kbm_controls" => (
            "Mouse and keyboard",
            "Enables mouse and keyboard input for the game.",
        ),
        "decoders" => (
            "Game data decoder",
            "Chooses the fast or older method of unpacking compressed game data.",
        ),
        "defer_discards" => (
            "Delay resource discards",
            "Tests a world loading fix. Shader builds can take over an hour on AMD cards.",
        ),
        "defer_lists" => (
            "Delay command lists",
            "Defers processing batches of drawing commands.",
        ),
        "depth_of_field" => (
            "Depth of field",
            "Blurs objects outside the camera’s focus.",
        ),
        "dlss_nr" => (
            "DLSS neural rendering",
            "Relights the picture after upscaling. Requires the model and DLSS or DLAA. Experimental.",
        ),
        "dlss_nr_automask" => (
            "Automatic character mask",
            "Detects characters so they can use separate detail settings.",
        ),
        "dlss_nr_build" => (
            "Neural rendering build",
            "Selects the standard model or the lower precision version for older cards.",
        ),
        "dlss_nr_intensity" => (
            "Neural rendering strength",
            "Sets how much of the model’s image blends into the original picture.",
        ),
        "dlss_nr_model" => (
            "Neural rendering look",
            "Chooses among three models for the look of surfaces and lighting.",
        ),
        "dlss_nr_network" => (
            "Neural network size",
            "A runs the full network. B uses less GPU time.",
        ),
        "dlss_nr_skin" => (
            "Neural character detail",
            "Sets the detail added to characters detected by the automatic mask.",
        ),
        "dlss_nr_structure" => (
            "Neural surface detail",
            "Controls how much texture and material detail the model adds.",
        ),
        "dlss_nr_tone" => (
            "Neural lighting",
            "Adjusts how much the model changes local brightness and tone.",
        ),
        "dlss_unlocked" => (
            "DLSS Unlocked",
            "Looks for an installed DLSS compatibility add-on. Set a custom folder in options.ini.",
        ),
        "ds_create" => (
            "DualSense Create button",
            "Chooses which game button the Create button sends.",
        ),
        "ds_full_power" => (
            "DualSense trigger power",
            "Allows full strength for adaptive trigger effects.",
        ),
        "ds_haptics_band" => (
            "DualSense feedback band",
            "Controls frequency filtering for vibration effects.",
        ),
        "ds_haptics_gain" => (
            "DualSense vibration gain",
            "Boosts controller vibration in decibels.",
        ),
        "ds_haptics_layers" => (
            "DualSense effect layers",
            "Combines multiple vibration effects on the controller.",
        ),
        "ds_lightbar" => (
            "DualSense light color",
            "Uses the game’s color, turns the light off or picks a fixed color.",
        ),
        "ds_lightbar_idle" => (
            "DualSense startup light",
            "Chooses the light color when the controller starts.",
        ),
        "ds_pad" => (
            "DualSense input",
            "Selects how DualSense controllers provide input.",
        ),
        "ds_police_radio" => (
            "DualSense police radio",
            "Sends police radio audio to the controller speaker.",
        ),
        "ds_ps5_drive" => (
            "DualSense driving effects",
            "Uses PlayStation driving feedback on the controller.",
        ),
        "ds_speaker" => (
            "DualSense speaker",
            "Plays supported sounds through the controller speaker.",
        ),
        "ds_speaker_gain" => (
            "DualSense speaker level",
            "Raises or lowers the speaker volume in decibels.",
        ),
        "ds_speed_limiter" => (
            "DualSense speed limiter",
            "Enables adaptive speed limiter feedback on the triggers.",
        ),
        "ds_touchpad" => (
            "DualSense touchpad",
            "Changes how touchpad presses map to game controls.",
        ),
        "ds_trigger_rumble" => (
            "DualSense trigger feel",
            "Chooses vibration or a firm resistance point.",
        ),
        "ds_trigger_strength" => (
            "DualSense trigger force",
            "Sets the resistance of the adaptive triggers.",
        ),
        "ds_triggers" => (
            "DualSense adaptive triggers",
            "Lets the game change trigger resistance as you play.",
        ),
        "dsp_thread" => (
            "Reverb processing thread",
            "Runs room echoes on their own CPU thread.",
        ),
        "dynamic_depth_bias" => (
            "Dynamic depth adjustment",
            "Adjusts depth while drawing to reduce flicker between nearby surfaces.",
        ),
        "exec_batch" => (
            "Batch graphics commands",
            "Submits graphics commands together to reduce CPU work.",
        ),
        "fg_hudless" => (
            "Frame generation without HUD",
            "Separates menus and the HUD from generated frames to reduce distortion.",
        ),
        "fg_min_fps" => (
            "Minimum base frame rate",
            "Sets the lowest base frame rate for frame generation.",
        ),
        "fg_proxy" => (
            "FSR frame pacing",
            "Uses AMD’s timing for generated frames to reduce ghosting.",
        ),
        "fg_target" => (
            "Generated frame target",
            "Sets a target frame rate with generated frames included.",
        ),
        "first_draw" => (
            "Build shaders in play",
            "Controls which shaders are prepared on first use during play.",
        ),
        "frame_cap" => (
            "Launcher frame cap",
            "Sets a separate frame limit in frames per second.",
        ),
        "fsr_fg_version" => (
            "FSR frame generation version",
            "Chooses which version of AMD frame generation to use.",
        ),
        "gpu_debug" => (
            "GPU diagnostics",
            "Turns on extra graphics debugging. This can slow the game.",
        ),
        "guards" => (
            "Runtime checks",
            "Keeps extra checks enabled while the game runs.",
        ),
        "hair_tile_shadows" => ("Hair shadows", "Includes hair in tiled shadow rendering."),
        "hdr_auto" => (
            "Automatic Windows HDR",
            "Turns on Windows HDR for play and restores the previous setting afterward.",
        ),
        "hdr_max_nits" => (
            "Peak HDR brightness",
            "Sets the brightest highlights in nits. Match the peak brightness of your display.",
        ),
        "hdr_tonemap" => (
            "HDR tone mapping",
            "Chooses how bright highlights and dark areas fit your display.",
        ),
        "heap_first_lane" => (
            "Radeon world loading fix",
            "Tries a shader workaround for crashes entering the world on RX 6000 cards.",
        ),
        "heap_nonuniform" => (
            "Radeon cutscene fix",
            "Adjusts shader lookups to avoid cutscene crashes on RX 6000 cards.",
        ),
        "host_dedupe" => (
            "Remove duplicate work",
            "Avoids repeating identical work on the host CPU.",
        ),
        "input_mix" => (
            "Input mixing",
            "Controls the alternate path for combining input sources.",
        ),
        "intel_mesh_rest" => (
            "Intel Arc mesh compatibility",
            "Changes mesh drawing to work around freezes on Intel Arc.",
        ),
        "interp_f16_fix" => (
            "Half precision correction",
            "Corrects shading errors when blending lower precision values.",
        ),
        "kept_auto_cap" => (
            "Automatic texture limit",
            "Adjusts how much texture data stays in memory.",
        ),
        "kept_textures" => (
            "Retained textures",
            "Sets how many MB of reusable texture data to keep.",
        ),
        "launcher_language" => (
            "Frontier language",
            "Selects the language for the Frontier launcher.",
        ),
        "leave_out" => (
            "Shader exclusions",
            "Skips replacement for shaders you list by their 16-digit hexadecimal IDs.",
        ),
        "lens_flare" => (
            "Lens flare",
            "Shows streaks and reflections around bright lights.",
        ),
        "letterbox" => (
            "Cinematic black bars",
            "Controls the black bars above and below the picture.",
        ),
        "lumasharpen" => (
            "Brightness sharpening",
            "Sharpens edges using brightness differences. High values can add halos.",
        ),
        "memory_saver" => (
            "Memory conservation",
            "Reduces memory use by retaining fewer resources.",
        ),
        "mesh_counts" => (
            "Mesh counts",
            "Switches to exact geometry counts for mesh drawing.",
        ),
        "mesh_warm" => (
            "Prepare meshes early",
            "Prepares mesh drawing work ahead of its first use.",
        ),
        "mixed_input" => (
            "Mouse and controller",
            "On uses the controller and keyboard or mouse together. Off lets an active controller take over.",
        ),
        "mouse_confine" => (
            "Keep cursor in window",
            "Prevents the pointer from leaving the game window.",
        ),
        "movies" => (
            "Startup movies",
            "Chooses which videos play when starting the game.",
        ),
        "no_live_quads" => (
            "World entry compatibility",
            "Changes pixel groups in selected shaders to work around world loading crashes.",
        ),
        "nv_low_latency" => (
            "NVIDIA low latency",
            "Sets the NVIDIA driver’s low latency mode.",
        ),
        "nv_power" => (
            "NVIDIA power mode",
            "Overrides the NVIDIA power profile using a driver value.",
        ),
        "nv_shader_cache" => (
            "NVIDIA shader storage",
            "Overrides the driver setting for storing compiled shaders.",
        ),
        "nv_smooth_motion" => (
            "NVIDIA Smooth Motion",
            "Controls extra frames generated by the NVIDIA driver.",
        ),
        "nv_vsync" => (
            "NVIDIA vertical sync",
            "Sets vertical sync in the NVIDIA driver profile.",
        ),
        "nvapi_cvv" => (
            "NVIDIA memory uploads",
            "Lets the CPU write directly to video memory on supported RTX 20 systems.",
        ),
        "opt_copy_batch" => (
            "Batch copies",
            "Groups graphics memory copies to reduce overhead.",
        ),
        "opt_fast_heap_tables" => (
            "Fast resource tables",
            "Speeds up lookups of graphics resources used by shaders.",
        ),
        "opt_list_reuse" => (
            "Reuse command lists",
            "Reuses lists of drawing commands to limit allocation work.",
        ),
        "opt_release_held" => (
            "Release held resources",
            "Frees graphics resources once they are no longer needed.",
        ),
        "opt_view_mirror" => (
            "Mirror resource views",
            "Keeps a second set of graphics resource views for faster access.",
        ),
        "opt_window_clip" => (
            "Clip to window",
            "Limits drawing work to the visible window area.",
        ),
        "owned_addons" => (
            "Owned add-ons",
            "Lists store product IDs for installed add-ons you own.",
        ),
        "pacing_fps" => (
            "Pacing target",
            "Sets the target number of frames per second for frame pacing.",
        ),
        "pad_hides_cursor" => (
            "Hide cursor on controller",
            "Hides the mouse pointer when using a controller.",
        ),
        "pipeline_wait" => (
            "Pipeline wait time",
            "Waits for graphics work to be ready, either fully or for a set number of milliseconds.",
        ),
        "plane_composite" => (
            "Combine image layers",
            "Combines separate image layers into the final picture.",
        ),
        "precompile" => (
            "Compile before play",
            "Prepares graphics pipelines before play. Startup may take longer.",
        ),
        "reflex2" => (
            "Reflex 2 backend",
            "Chooses the Frame Warp implementation when Frame Warp has no explicit setting.",
        ),
        "rr_rt_blend" => (
            "Ray reconstruction filtering",
            "Auto keeps game filtering. Lower values can reveal noise in reflected light.",
        ),
        "rt_boot_cycle" => (
            "Ray tracing at startup",
            "Cycles the ray tracing mode during startup.",
        ),
        "rt_experimental" => (
            "Experimental ray tracing",
            "Enables experimental lighting changes that may cause visual errors.",
        ),
        "rt_narrow_barriers" => (
            "Ray tracing synchronization",
            "Limits how much other graphics work waits for ray tracing.",
        ),
        "rt_q3_probes" => (
            "Ultra lighting samples",
            "Sets the spacing in pixels between lighting samples. Smaller values cost more GPU time.",
        ),
        "screen_overlay" => (
            "Screen overlay",
            "Shows the game’s overlay effects above the scene.",
        ),
        "shader_loop_limit" => (
            "Shader loop limit",
            "Limits how many times a shader can repeat the same work.",
        ),
        "shader_replace" => (
            "Shader overrides",
            "Hand-fixed shaders in bin/shader-replace. Auto uses them when that folder holds .dxil files; Off translates every shader natively.",
        ),
        "shadow_forms" => (
            "Shadow style",
            "Alt loads custom overrides from bin/shader-replace-alt. If missing, the runtime translates shaders natively.",
        ),
        "stream_budget" => (
            "Streaming budget",
            "Sets the memory available for streaming game assets in MB.",
        ),
        "stream_pool_12g" => (
            "12 GB streaming pool",
            "Controls streaming adjustments for cards with 12 GB of video memory.",
        ),
        "system_checks" => (
            "Startup checks",
            "Runs system checks in Frontier before starting the game.",
        ),
        "threads_auto" => (
            "Automatic worker count",
            "Chooses the number of worker threads based on your processor.",
        ),
        "tiled_shadows" => (
            "Tiled shadows",
            "Chooses which sets of tiled shadows the game draws.",
        ),
        "updates" => (
            "Frontier updates",
            "Selects which Frontier updates to check for at startup.",
        ),
        "vehicle_camera" => (
            "Vehicle camera",
            "Overrides the game’s vehicle camera preference.",
        ),
        "vibrance" => (
            "Color intensity",
            "Raises or lowers the intensity of colors in the picture.",
        ),
        "view_distance" => (
            "View distance",
            "Scales how far away objects are visible. The game’s normal distance is 1.00.",
        ),
        "vignette" => ("Vignette", "Darkens the corners of the picture."),
        "vram_limit" => (
            "Video memory limit",
            "Caps the percentage of video memory the game can use.",
        ),
        "vram_priority" => (
            "Screen image priority",
            "Keeps the current image in video memory ahead of textures when space runs low.",
        ),
        "wave_lanes" => (
            "Shader group size",
            "Chooses how many GPU threads run together in a group.",
        ),
        "xma_pool" => (
            "Audio buffer pool",
            "Reuses buffers for decoded audio to reduce repeated setup work.",
        ),
        _ => ("", "Changes this Frontier setting in options.ini."),
    }
}

#[test]
fn all_plan_choices_pass_preview() -> Result<()> {
    let d = tempfile::tempdir()?;
    let release = legacy::V06;
    let l = legacy::load_for(release)?;
    let rows = entries(&l.plan)?;
    let mut count = 0;
    for (key, [default, pattern]) in &l.plan.options {
        let found = rows.iter().find(|e| &e.key == key);
        if FIELDS.iter().any(|f| f.key == key) || dormant(&key.to_ascii_uppercase(), false) {
            assert!(found.is_none());
            continue;
        }
        let f = found.unwrap_or_else(|| panic!("Missing {key}")).field();
        let (title, help) = details(key);
        assert!(
            !title.is_empty() && !help.is_empty() && !help.contains("LARP_"),
            "{key}"
        );
        let valid = regex::Regex::new(pattern)?;
        assert_eq!(f.choices.split('|').next(), Some(default.as_str()));
        for v in f.choices.split('|') {
            assert!(valid.is_match(v), "{key}={v}");
            let edit = store::preview(d.path(), "options.ini", |i| {
                i.set("", key, v)?;
                assert_eq!(i.values("")[key], v);
                Ok(())
            })?;
            assert!(edit.is_some());
            count += 1;
        }
    }
    println!(
        "{release} · {} niche settings · {count} choices",
        rows.len()
    );
    Ok(())
}
