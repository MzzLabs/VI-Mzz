use super::*;
const SETTINGS: &str = "data/1234ABCD/settings.ini";
const SPEC: OutputSpec = OutputSpec::new(1280, 800, 1);
pub(super) fn fixture(root: &Path, source: Option<&Path>, art: PathBuf) -> Result<AppState> {
    fs::create_dir_all(root.join("fake-steam/userdata/42/config"))?;
    fs::create_dir_all(root.join("bin"))?;
    fs::create_dir_all(root.join("data/1234ABCD"))?;
    fs::write(root.join("title.exe"), [])?;
    fs::write(
        root.join("options.ini"),
        b"; preserved\r\nunknown = intact\r\n",
    )?;
    fs::write(
        root.join(SETTINGS),
        b"\xef\xbb\xbf[picture]\r\n; keep me\r\ncustom_flag = 99\r\n",
    )?;
    let l = legacy::load_for(legacy::V06)?;
    if let Some(source) = source {
        let rel = discover::verify(source)?;
        ensure!(legacy::canonical(&rel.version) == legacy::V06);
        for name in l
            .index
            .files
            .keys()
            .chain(std::iter::once(&"bin/version.json".into()))
        {
            if name.starts_with("bin/streamline/") {
                continue;
            }
            let src = core::inside(source, Path::new(name))?;
            let dst = core::inside(root, Path::new(name))?;
            fs::create_dir_all(dst.parent().unwrap())?;
            fs::copy(src, dst)?;
        }
        fs::copy(
            source.join("larp-launcher.exe"),
            root.join("larp-launcher.exe"),
        )?;
    } else {
        fs::write(root.join("larp-launcher.exe"), b"fixture")?;
    }
    let mut app = AppState::open(root, art, true)?;
    if source.is_none() {
        app.version = legacy::V06.to_string();
        app.release = Some(discover::Release {
            exe: root.join("bin/larp.exe"),
            stamp: Default::default(),
            image: None,
            profile_image: None,
            hash: String::new(),
            version: app.version.clone(),
            catalog: l.catalog,
            rules: l.rules,
            paths: l.plan.paths,
            console: "series-x".into(),
            legacy: true,
        });
        app.banner = None;
        app.reload()?;
        app.goto(Page::Setup(1));
    }
    ensure!(
        legacy::canonical(&app.version) == legacy::V06 && app.writable() && app.game.is_some(),
        "Fixture verification failed"
    );
    Ok(app)
}
pub(super) fn click(a: &mut AppState, id: u32) -> Result<Action> {
    let r = a
        .hits
        .iter()
        .find(|h| h.node == id && h.part != Part::Label)
        .with_context(|| format!("Missing hit {id} on {:?}", a.page))?
        .rect;
    let (x, y) = (r.x + r.w * 0.5, r.y + r.h * 0.5);
    ensure!(
        a.hits
            .test(x, y, a.displayed, a.mask)
            .is_some_and(|h| h.node == id),
        "Covered hit {id}"
    );
    a.input(Input::Move(x, y))?;
    a.input(Input::Down(x, y))?;
    a.input(Input::Up(x, y))
}
fn wait(a: &mut AppState) -> Result<Action> {
    while a.task.as_ref().is_some_and(|t| !t.worker.is_finished()) {
        std::thread::sleep(std::time::Duration::from_millis(10))
    }
    a.poll()
}
fn smoke(source: &Path, out: &Path) -> Result<String> {
    let spec = if std::env::var("LARP_SMOKE_SIZE").as_deref() == Ok("1024x680") {
        OutputSpec::new(1024, 680, 1)
    } else {
        SPEC
    };
    let temp = tempfile::tempdir_in(out)?;
    let root = temp.path();
    let art = std::env::var_os("LARP_SMOKE_ART")
        .map(PathBuf::from)
        .unwrap_or(core::state_dir()?.join("art"));
    let dropin = source.join("bin/version.json").is_file();
    let mut a = fixture(root, dropin.then_some(source), art)?;
    if std::env::var_os("LARP_SMOKE_ART").is_some() {
        ensure!(a.art.join("launcher_hero.png").is_file() && a.art.join("logo.png").is_file());
    }
    #[cfg(windows)]
    let mut surface = crate::window::Surface::new(true)?;
    renderer_contracts()?;
    #[allow(unused_mut)]
    let mut draw = |a: &mut AppState, name: &str| -> Result<()> {
        a.paint(spec)?;
        #[cfg(windows)]
        let img = surface.draw(a, !name.is_empty())?;
        #[cfg(not(windows))]
        let img = {
            a.soft_publish();
            (!name.is_empty()).then(|| a.software())
        };
        ensure!(a.hits.stamp() == a.packet.stamp());
        if !name.is_empty() {
            let img = img.context("Missing frame")?;
            ensure!(
                img.rgba.as_chunks::<4>().0.iter().any(|p| p[1] > 200),
                "Blank output"
            );
            larp_ui::soft::write_png(&img, &out.join(format!("{name}.png")))?;
        }
        Ok(())
    };
    draw(&mut a, "01_firerun")?;
    if std::env::var_os("LARP_SMOKE_ART").is_some() {
        ensure!(a.custom_art, "Art decoding failed")
    }
    a.input(Input::Pad(4096))?;
    ensure!(a.page == Page::Setup(2));
    draw(&mut a, "")?;
    click(&mut a, PRESET + 3)?;
    draw(&mut a, "")?;
    click(&mut a, NEXT)?;
    a.first_steam = true;
    draw(&mut a, "08_setup_tools")?;
    a.first_steam = false;
    click(&mut a, DONE)?;
    ensure!(a.page == Page::Home);
    draw(&mut a, "02_home")?;
    ensure!(a.input(Input::Key(13))? == Action::Play);
    click(&mut a, PRESET + 4)?;
    ensure!(config(root, SETTINGS)?["sync_interval"] == "2");
    draw(&mut a, "")?;
    click(&mut a, PRESET + 3)?;
    let game = config(root, SETTINGS)?;
    for (k, v) in &a.legacy.quality["PS5 Pro"].game {
        ensure!(
            game.get(k)
                == if k == "resolution" {
                    Some(&a.legacy.quality["Cinematic"].game["resolution"])
                } else {
                    (v != "default").then_some(v)
                },
            "preset left {k}"
        )
    }
    ensure!(
        game["custom_flag"] == "99"
            && fs::read(root.join(SETTINGS))?
                .starts_with(b"\xef\xbb\xbf[picture]\r\n; keep me\r\n")
    );
    draw(&mut a, "")?;
    click(&mut a, NAV + 1)?;
    draw(&mut a, "")?;
    // DLSS -> Skodar via the painted left arrow.
    click(&mut a, ROW)?;
    ensure!(
        a.guard.edits.contains_key("streamline"),
        "Guard {:?}",
        a.guard.blocked
    );
    draw(&mut a, "03_graphics_conflict")?;
    click(&mut a, FIX)?;
    ensure!(
        a.guard.edits.is_empty()
            && a.guard.blocked.is_empty()
            && a.options["streamline"] == "off"
            && a.undo.is_some()
            && a.flash > a.now()
    );
    draw(&mut a, "04_graphics_fixed")?;
    click(&mut a, UNDO)?;
    ensure!(a.guard.edits.contains_key("streamline"));
    draw(&mut a, "")?;
    click(&mut a, FIX)?;
    draw(&mut a, "")?;
    click(&mut a, ADV)?;
    a.until = 0.;
    a.flash = 0.;
    draw(&mut a, "05_graphics_advanced")?;
    a.input(Input::Search)?;
    a.input(Input::Char('v'))?;
    a.input(Input::Key(27))?;
    draw(&mut a, "")?;
    click(&mut a, NAV + 2)?;
    draw(&mut a, "06_display_hdr")?;
    a.custom = Some("165".into());
    a.focus = ROW + 18;
    draw(&mut a, "09_custom_cap")?;
    a.input(Input::Key(27))?;
    click(&mut a, ROW + 20)?;
    ensure!(a.options["hdr_paper_white"] == "290");
    draw(&mut a, "")?;
    click(&mut a, NAV + 3)?;
    draw(&mut a, "")?;
    click(&mut a, NAV + 4)?;
    draw(&mut a, "07_help_tools")?;
    click(&mut a, STEAM)?;
    wait(&mut a)?;
    ensure!(a.installed, "VDF verification");
    let config_dir = root.join("fake-steam/userdata/42/config");
    let bytes = fs::read(config_dir.join("shortcuts.vdf"))?;
    ensure!(
        steam::VdfDoc::parse(&bytes)?.encode() == bytes && bytes.windows(6).any(|b| b == b"--play")
    );
    let grid = config_dir.join("grid");
    ensure!(fs::read_dir(&grid)?.count() == 5);
    for file in fs::read_dir(&grid)? {
        let file = file?.path();
        let dim = image::image_dimensions(&file)?;
        let (slot, _, _, _) = core::art::SLOTS
            .iter()
            .find(|(_, _, w, h)| (*w, *h) == dim)
            .context("Wrong Steam slot")?;
        if a.art.join(format!("{slot}.png")).is_file() {
            ensure!(
                core::read(&file, 32 << 20)?
                    == core::art::render(&[a.art.clone()], slot, dim.0, dim.1)?
            );
        }
    }
    click(&mut a, REPORT)?;
    let Action::Reveal(zip) = wait(&mut a)? else {
        bail!("Missing ZIP")
    };
    let archive = zip::ZipArchive::new(fs::File::open(&zip)?)?;
    ensure!(
        !archive.is_empty()
            && !root.join("settings-backup/pending.json").exists()
            && !root
                .join("fake-steam/test-state/.launcher-pending.json")
                .exists()
    );
    ensure!(
        config(root, "options.ini")?["unknown"] == "intact"
            && config(root, SETTINGS)?["frame_generator"] == "skodar"
    );
    if dropin {
        discover::verify(root)?;
    }
    #[cfg(windows)]
    let renderer = surface.name();
    #[cfg(not(windows))]
    let renderer = "soft";
    let result = format!(
        "PASS renderer={renderer} release={} verified_dropin={dropin} art={} frames={} presets=cinematic-sync2,ps5-clean conflict=fixed,undo,fixed VDF={} slots=5 ZIP={} entries={} preserved=BOM,CRLF,comments,unknown pending=0 renderer_contracts=ok",
        a.version,
        a.custom_art,
        a.seq,
        bytes.len(),
        zip.metadata()?.len(),
        archive.len()
    );
    drop(archive);
    drop(a);
    let location = root.to_owned();
    temp.close()?;
    ensure!(!location.exists());
    Ok(result)
}
pub fn run(source: &Path, out: &Path) -> Result<()> {
    core::clean(out)?;
    fs::create_dir_all(out)?;
    let result = smoke(source, out);
    let msg = match &result {
        Ok(s) => s.clone(),
        Err(e) => format!("FAIL {e:#}"),
    };
    core::atomic(&out.join("smoke.txt"), msg.as_bytes())?;
    println!("{msg}");
    result.map(|_| ())
}
#[test]
fn click_through() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut a = fixture(dir.path(), None, dir.path().join("art"))?;
    for spec in [
        OutputSpec::new(1024, 680, 1),
        OutputSpec::new(3840, 2160, 2),
        OutputSpec::new(3440, 1440, 3),
    ] {
        a.paint(spec)?;
        a.soft_publish();
        click(&mut a, NEXT)?;
        a.paint(spec)?;
        a.soft_publish();
        click(&mut a, PRESET + 4)?;
        ensure!(a.settings["sync_interval"] == "2");
        click(&mut a, PRESET + 3)?;
        ensure!(!a.settings.contains_key("sync_interval"));
        a.goto(Page::Setup(1))
    }
    Ok(())
}
#[test]
fn fork_read_only() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut a = AppState::open(dir.path(), dir.path().join("art"), true)?;
    a.paint(SPEC)?;
    ensure!(
        !a.packet
            .hits()
            .iter()
            .any(|h| (PRESET..NAV).contains(&h.node))
    );
    ensure!(a.preset(3).is_err() && !dir.path().join("options.ini").exists());
    Ok(())
}
#[test]
fn default_deletes_all_sections() -> Result<()> {
    let mut i = Ini::decode(b"[one]\r\nA=3 ; retained\r\n[two]\r\na=4\r\nb=X\r\n")?;
    i.set_game("a", "default")?;
    ensure!(i.text() == "[one]\r\n; retained\r\n[two]\r\nb=X\r\n");
    Ok(())
}

#[cfg_attr(test, test)]
fn renderer_contracts() -> Result<()> {
    use larp_ui::{
        primitives::{PacketError, SLOT_ALL},
        views::{HUD_ALPHA, Scene, SceneState, build},
    };
    use larp_ui_d3d12::{
        constants::ResolveConstants,
        frame::FrameCore,
        ring::{TOTAL_BYTES, signal_after_execute},
    };
    let mut text = TextSystem::new();
    let spec = OutputSpec::new(1920, 1080, 1);
    let mut p = FramePacket::with_capacity();
    build(
        Scene::LauncherGraphics,
        &mut p,
        &mut text,
        spec,
        1,
        &SceneState::default(),
    )
    .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    ensure!(
        p.hits()
            .test(1159., 792., p.stamp(), SLOT_ALL)
            .is_some_and(|h| h.part == Part::StepLeft)
    );
    let mut core = FrameCore::new(spec);
    let mut ring = vec![0; TOTAL_BYTES];
    ensure!(core.begin(&p, 0, u64::MAX, &mut []).is_ok());
    ensure!(
        core.uploaded(p.atlas_generation(), p.atlas_revision() - 1)
            .is_ok()
    );
    ensure!(core.begin(&p, SLOT_ALL, 0, &mut ring) == Ok(None));
    ensure!(
        core.uploaded(p.atlas_generation(), p.atlas_revision())
            .is_ok()
    );
    ensure!(matches!(
        core.begin(&p, SLOT_ALL, 0, &mut ring),
        Ok(Some(_))
    ));
    let mut attempts = 0;
    signal_after_execute(
        || {
            attempts += 1;
            attempts == 2
        },
        || {
            ensure!(core.has_pending());
            Ok::<_, anyhow::Error>(())
        },
        || anyhow::anyhow!("Device lost"),
    )?;
    ensure!(core.commit(1).is_ok() && core.displayed_hits().unwrap().0.stamp() == p.stamp());
    let mut broken = FramePacket::with_capacity();
    broken.reset(spec, 2);
    let mut painter = Painter::new(&mut broken, &mut text);
    painter.begin_slot(SLOT_MIDDLE);
    painter.glass(
        Rect::new(2., 2., 40., 40.),
        vd::GLASS_TINT_SHEET,
        [4.; 4],
        0.,
    );
    ensure!(
        broken
            .push_quad(
                *p.quads()
                    .iter()
                    .find(|q| q.kind() == larp_ui::primitives::Kind::Glass)
                    .context("glass")?
            )
            .is_ok()
    );
    broken.finish();
    ensure!(matches!(
        broken.validate(spec),
        Err(PacketError::GlassOutside { .. })
    ));
    let c = ResolveConstants {
        mode: 0,
        paper_white_nits: 200.,
        origin: [u32::MAX, 1],
        size: [4, 4],
        pad: [0; 2],
    };
    ensure!(!c.fits([[4, 4], [16, 16], [16, 16]]));
    ensure!(
        HUD_ALPHA == 255
            && (vd::TEXT_SECONDARY.relative_luminance() + 0.05)
                / (vd::SURFACE_VOID.relative_luminance() + 0.05)
                >= 4.5
    );
    Ok(())
}
#[test]
fn smoke_exercises_all_destinations() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let out = dir.path().join("frames");
    run(dir.path(), &out)?;
    ensure!(fs::read_dir(&out)?.count() == 10);
    Ok(())
}
#[test]
fn snapshot_removes_created_file_and_protects_edits() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let edit = store::preview(root, "options.ini", |i| i.set("", "vsync", "on"))?.unwrap();
    let id = store::save(root, &[edit])?.unwrap();
    let redo = store::restore(root, &id, true)?.unwrap();
    ensure!(!root.join("options.ini").exists());
    store::restore(root, &redo, true)?;
    fs::write(root.join("options.ini"), b"external=1")?;
    ensure!(store::restore(root, &id, true).is_err());
    Ok(())
}
#[test]
fn auto_and_custom_cap() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut a = fixture(dir.path(), None, dir.path().join("art"))?;
    a.preset(3)?;
    a.hw.refresh = Some(144);
    a.update(FIELDS[17], "auto")?;
    ensure!(launch::vrr_rate(144, &a.settings) == Some(69) && a.options["vsync"] == "off");
    a.update(FIELDS[18], "165")?;
    ensure!(a.settings["frame_rate"] == "165" && a.options["launcher_pacing"] == "manual");
    Ok(())
}

#[test]
fn label_is_focus_only_and_stale_frame_is_rejected() -> Result<()> {
    let d = tempfile::tempdir()?;
    let root = d.path();
    let mut a = fixture(root, None, root.join("art"))?;
    a.goto(Page::Graphics);
    a.paint(SPEC)?;
    a.soft_publish();
    let r = a
        .hits
        .iter()
        .find(|h| h.node == ROW && h.part == Part::Label)
        .unwrap()
        .rect;
    let (x, y) = (r.x + r.w / 2., r.y + r.h / 2.);
    let bytes = fs::read(root.join(SETTINGS))?;
    let stamp = root.join(SETTINGS).metadata()?.modified()?;
    let v = a.value(FIELDS[0]).to_owned();
    a.input(Input::Down(x, y))?;
    a.input(Input::Up(x, y))?;
    ensure!(a.focus == ROW && a.value(FIELDS[0]) == v && a.pending.is_none());
    ensure!(
        fs::read(root.join(SETTINGS))? == bytes
            && root.join(SETTINGS).metadata()?.modified()? == stamp
            && store::snapshots(root)?.is_empty()
    );
    a.focus = SIMPLE;
    a.hits.restamp(Default::default());
    a.input(Input::Move(x, y))?;
    ensure!(a.focus == SIMPLE);
    Ok(())
}
#[test]
fn setup_browse_search_and_controller() -> Result<()> {
    let d = tempfile::tempdir()?;
    let root = d.path();
    let mut a = fixture(root, None, root.join("art"))?;
    a.input(Input::Search)?;
    ensure!(a.page == Page::Setup(1) && a.activate(BACK, 1, None)? == Action::Quit);
    let other = tempfile::tempdir()?;
    let exe = other.path().join("title.exe");
    fs::write(&exe, [])?;
    fs::write(
        other.path().join("MicrosoftGame.config"),
        "<TitleId>deadc0de</TitleId>",
    )?;
    a.choose(exe)?;
    ensure!(discover::game(root, &[]) == a.game);
    ensure!(a.settings_path == "data/DEADC0DE/settings.ini" && a.settings.is_empty());
    a.activate(BACK, 1, None)?;
    ensure!(a.page == Page::Home && a.input(Input::Pad(8192))? == Action::None);
    a.input(Input::Pad(512))?;
    a.input(Input::Search)?;
    a.input(Input::Char('v'))?;
    a.input(Input::Key(13))?;
    ensure!(a.search.as_deref() == Some("v") && a.focus == ROW + 3);
    a.input(Input::Pad(512))?;
    ensure!(a.page == Page::Display);
    a.activate(ROW + 18, -1, None)?;
    a.input(Input::Pad(8))?;
    a.input(Input::Pad(4096))?;
    ensure!(a.settings["frame_rate"] == "65");
    a.input(Input::Pad(256))?;
    ensure!(a.page == Page::Graphics);
    Ok(())
}
#[test]
fn probe_optional_tools_and_cancel() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut a = fixture(d.path(), None, d.path().join("art"))?;
    a.probe = Some(std::thread::spawn(|| bail!("Driver unavailable")));
    ensure!(!a.busy());
    a.goto(Page::Setup(3));
    ensure!(a.activate(PLAY, 1, None)? == Action::Play);
    while !a.probe.as_ref().unwrap().is_finished() {
        std::thread::yield_now()
    }
    a.poll()?;
    ensure!(a.heap_status.contains("Driver unavailable") && !a.close_steam);
    a.activate(CONSENT, 1, None)?;
    ensure!(a.close_steam);
    a.steam.clear();
    a.first_steam = true;
    a.activate(PLAY, 1, None)?;
    ensure!(a.message.contains("Help & Tools") && !a.first_steam && !a.close_steam);
    a.start("Steam", |_| bail!("Offline"))?;
    a.after = Some(PLAY);
    wait(&mut a)?;
    ensure!(a.message.contains("Offline") && a.activate(PLAY, 1, None)? == Action::Play);
    a.closing();
    ensure!(a.cancel.load(Ordering::Relaxed));
    Ok(())
}
#[test]
fn pacing_roundtrip_without_preset() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut a = fixture(d.path(), None, d.path().join("art"))?;
    a.hw.refresh = Some(144);
    a.update(FIELDS[3], "on")?;
    a.update(FIELDS[18], "157")?;
    ensure!(!a.different(FIELDS[3]));
    a.update(FIELDS[17], "auto")?;
    a.flush()?;
    a.update(FIELDS[17], "fixed")?;
    ensure!(a.options["vsync"] == "on");
    a.update(FIELDS[17], "uncapped")?;
    a.flush()?;
    a.update(FIELDS[17], "manual")?;
    a.flush()?;
    ensure!(config(d.path(), SETTINGS)?["frame_rate"] == "157");
    Ok(())
}
#[test]
fn guard_warp_and_deletions() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut a = fixture(d.path(), None, d.path().join("art"))?;
    a.update(FIELDS[7], "on")?;
    a.update(FIELDS[4], "boost")?;
    a.flush()?;
    ensure!(!a.guard.edits.contains_key("streamline"));
    a.guard.edits.insert("reflex".into(), String::new());
    a.guard.edits.insert("frame_warp".into(), String::new());
    a.activate(FIX, 1, None)?;
    ensure!(
        !a.options.contains_key("frame_warp")
            && !a.settings.contains_key("reflex")
            && a.guard.edits.is_empty()
    );
    Ok(())
}
#[test]
fn coalesced_writes_flush_before_undo_play_and_close() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut a = fixture(d.path(), None, d.path().join("art"))?;
    a.goto(Page::Graphics);
    a.paint(SPEC)?;
    a.soft_publish();
    for _ in 0..3 {
        click(&mut a, ROW + 4)?;
    }
    ensure!(store::snapshots(d.path())?.is_empty());
    a.pending.as_mut().unwrap().due = Instant::now();
    a.poll()?;
    ensure!(store::snapshots(d.path())?.len() == 1);
    let before = config(d.path(), SETTINGS)?;
    a.update(FIELDS[4], "boost")?;
    a.activate(UNDO, 1, None)?;
    ensure!(config(d.path(), SETTINGS)? == before);
    a.update(FIELDS[4], "boost")?;
    ensure!(a.preflight().is_err() && config(d.path(), SETTINGS)?["reflex"] == "boost");
    a.update(FIELDS[4], "default")?;
    a.flush()?;
    a.closing();
    ensure!(!config(d.path(), SETTINGS)?.contains_key("reflex"));
    Ok(())
}

#[test]
#[ignore = "requires verified runtime in LARP_V06_ROOT"]
fn verified_edits_preflight_and_errors() -> Result<()> {
    let d = tempfile::tempdir()?;
    let root = d.path();
    let source = PathBuf::from(std::env::var_os("LARP_V06_ROOT").context("v0.6.0 root")?);
    drop(fixture(root, Some(&source), root.join("art"))?);
    fs::write(root.join("options.ini"), "streamline=off\n")?;
    let mut a = AppState::open(root, root.join("art"), false)?;
    ensure!(a.writable() && !a.smoke);
    a.goto(Page::Display);
    a.paint(SPEC)?;
    a.soft_publish();
    let mut times = vec![];
    for _ in 0..10 {
        let t = Instant::now();
        a.activate(ROW + 20, 1, None)?;
        times.push(t.elapsed().as_micros());
    }
    ensure!(store::snapshots(root)?.is_empty());
    a.flush()?;
    println!(
        "verified stepper microseconds {times:?} rechecks={}",
        a.rechecks
    );
    ensure!(a.rechecks == 0 && config(root, "options.ini")?["hdr_paper_white"] == "200");
    a.preflight()?;
    let mock = root.join("mock");
    fs::create_dir(&mock)?;
    let exe = mock.join("larp.exe");
    fs::copy(std::env::current_exe()?, &exe)?;
    let mut child = std::process::Command::new(exe)
        .args(["--exact", "gui::smoke::idle_title_fixture"])
        .env("LARP_IDLE_FIXTURE", "1")
        .stdin(std::process::Stdio::piped())
        .spawn()?;
    std::thread::sleep(std::time::Duration::from_millis(150));
    a.update(FIELDS[3], "on")?;
    assert!(a.flush().is_err());
    assert!(a.save_error.unwrap().contains("close the game"));
    let conflict = a.preflight();
    ensure!(child.wait()?.success());
    ensure!(
        conflict
            .unwrap_err()
            .to_string()
            .contains("game already running")
    );
    let lock = core::lock(root, ".launcher-start.lock")?;
    ensure!(a.preflight().is_err());
    drop(lock);
    fs::write(root.join("env.ini"), "LARP_FG_BACKEND=streamline\n")?;
    fs::write(root.join(SETTINGS), "frame_generator=skodar\n")?;
    let blocked = a.preflight().unwrap_err();
    ensure!(
        blocked.to_string().contains("conflict")
            && a.page == Page::Graphics
            && !a.guard.blocked.is_empty(),
        "{blocked:#}"
    );
    fs::remove_file(root.join("title.exe"))?;
    ensure!(a.preflight().is_err() && a.page == Page::Setup(1));
    fs::write(root.join("options.ini"), [255, 254, 1])?;
    let bad = AppState::open(root, root.join("art"), true)?;
    ensure!(bad.live() && !bad.writable() && bad.banner.unwrap().contains("options.ini"));
    Ok(())
}

#[test]
fn idle_title_fixture() {
    if std::env::var_os("LARP_IDLE_FIXTURE").is_some() {
        std::io::stdin().read_line(&mut String::new()).unwrap();
    }
}

#[test]
fn v06_advanced_row_visibility_and_editing() -> Result<()> {
    let d = tempfile::tempdir()?;
    let root = d.path();
    let mut app = fixture(root, None, root.join("art"))?;
    if let Some(source) = std::env::var_os("LARP_V06_ROOT") {
        let source = PathBuf::from(source);
        for file in ["bin/version.json", "bin/larp.exe", "bin/larp-znver5.exe"] {
            fs::copy(source.join(file), root.join(file))?;
        }
        for (arch, tag) in [("znver5", "v0.6"), ("x86-64-v3", "v0.6.0")] {
            fs::write(
                root.join("bin/version.json"),
                serde_json::json!({"version":tag}).to_string(),
            )?;
            fs::write(root.join("env.ini"), format!("LARP_CPU_VARIANT={arch}"))?;
            app = AppState::open(root, root.join("art"), true)?;
            ensure!(app.presets() && app.version == tag);
            assert_eq!(
                app.release.as_ref().unwrap().hash,
                if arch == "znver5" {
                    legacy::V06_ZEN
                } else {
                    legacy::V06_V3
                }
            );
        }
    }
    app.goto(Page::Graphics);
    app.advanced = false;
    assert!(!app.rows().contains(&MFG) && !app.rows().contains(&PREWARM));
    app.advanced = true;
    assert_eq!(
        app.rows(),
        vec![
            RR, 7, XESS, MFG, PREWARM, HEATWAVE, MEMORY, PIPELINES, HUD, 8, 9, 10, 11, 12, 13
        ]
    );
    for (i, value) in [(MEMORY, "on"), (PIPELINES, "drawn"), (HUD, "on")] {
        app.activate(ROW + i as u32, 1, None)?;
        app.flush()?;
        assert_eq!(config(root, "options.ini")?[FIELDS[i].key], value);
    }
    assert_eq!(app.value(FIELDS[PREWARM]), "essential");
    app.activate(ROW + MEMORY as u32, 1, None)?;
    app.flush()?;
    app.focus = ROW + MFG as u32;
    app.paint(SPEC)?;
    app.soft_publish();
    ensure!(
        app.hits
            .iter()
            .any(|hit| hit.node == ROW + MFG as u32 && hit.part == Part::StepRight)
    );
    assert_eq!(app.value(FIELDS[MFG]), "auto");
    for value in ["on", "off", "auto"] {
        app.activate(ROW + MFG as u32, 1, None)?;
        app.flush()?;
        assert_eq!(config(root, "options.ini")?["mfg_unlocker"], value);
    }
    app.search = Some("mfg".into());
    assert_eq!(app.rows(), vec![MFG]);
    app.search = Some("prewarm".into());
    assert_eq!(app.rows(), vec![PREWARM]);
    app.focus = ROW + PREWARM as u32;
    app.paint(SPEC)?;
    app.soft_publish();
    ensure!(
        app.hits
            .iter()
            .any(|hit| hit.node == ROW + PREWARM as u32 && hit.part == Part::StepRight)
    );
    assert_eq!(app.value(FIELDS[PREWARM]), "full");
    for value in ["essential", "full"] {
        app.activate(ROW + PREWARM as u32, 1, None)?;
        app.flush()?;
        let saved = config(root, "options.ini")?;
        assert_eq!(saved["launcher_prewarm_tier"], value);
        let (env, _) = frontier::scoped_env(
            root,
            &app.legacy,
            &saved,
            &Map::new(),
            &Map::new(),
            &frontier::Host::default(),
        )?;
        assert_eq!(env["LARP_PREWARM_TIER"], value);
    }
    Ok(())
}

#[test]
fn heatwave_advanced_only() -> Result<()> {
    let d = tempfile::tempdir()?;
    let root = d.path();
    let mut app = modern(root)?;
    app.advanced = false;
    assert!(!app.rows().contains(&HEATWAVE));
    app.advanced = true;
    assert!(app.rows().contains(&HEATWAVE));
    assert_eq!(app.value(FIELDS[HEATWAVE]), "on");
    app.activate(ROW + HEATWAVE as u32, 1, None)?;
    app.flush()?;
    assert_eq!(config(root, "options.ini")?["launcher_heatwave"], "off");
    Ok(())
}

#[test]
fn modern_mismatched_hash_read_only() -> Result<()> {
    for tag in ["v0.6", "v0.6.0"] {
        let d = tempfile::tempdir()?;
        let root = d.path();
        drop(fixture(root, None, root.join("art"))?);
        fs::write(root.join("bin/larp.exe"), b"wrong")?;
        fs::write(
            root.join("bin/version.json"),
            serde_json::json!({"version":tag}).to_string(),
        )?;
        let app = AppState::open(root, root.join("art"), true)?;
        assert!(app.release.is_none());
        assert!(app.banner.as_deref().unwrap().contains("Cannot verify"));
    }
    Ok(())
}

#[cfg(test)]
fn modern(root: &Path) -> Result<AppState> {
    let mut a = fixture(root, None, root.join("art"))?;
    a.goto(Page::Graphics);
    Ok(a)
}

#[test]
fn rr_quality_visible_and_one_undo_restores_both_settings() -> Result<()> {
    for initial in [None, Some("default"), Some("quality"), Some("performance")] {
        let d = tempfile::tempdir()?;
        let root = d.path();
        let mut a = modern(root)?;
        let original = format!(
            "[picture]\nupscaler = dlss\n{}",
            initial
                .map(|v| format!("rr_mode = {v}\n"))
                .unwrap_or_default()
        );
        fs::write(root.join(SETTINGS), &original)?;
        a.reload()?;
        for advanced in [false, true] {
            a.advanced = advanced;
            assert!(a.rows().contains(&RR));
            a.paint(SPEC)?;
            a.soft_publish();
            assert!(
                a.hits
                    .iter()
                    .any(|h| h.node == ROW + RR as u32 && h.part == Part::StepRight)
            );
        }
        a.advanced = false;
        assert_eq!(a.rows().last(), Some(&RR));
        a.activate(ROW + 5, 1, None)?;
        assert_eq!(a.settings["upscaler"], "dlss-rr");
        let expected = initial.filter(|v| *v != "default").unwrap_or("balanced");
        assert_eq!(a.settings["rr_mode"], expected);
        assert_eq!(fs::read_to_string(root.join(SETTINGS))?, original);
        a.flush()?;
        assert_eq!(config(root, SETTINGS)?["rr_mode"], expected);
        assert_eq!(store::snapshots(root)?.len(), 1);
        a.activate(UNDO, 1, None)?;
        assert_eq!(fs::read_to_string(root.join(SETTINGS))?, original);
        a.activate(ROW + RR as u32, 1, None)?;
        a.flush()?;
        assert!(!config(root, "options.ini")?.contains_key("rr_mode"));
    }
    Ok(())
}

#[test]
fn xess_options_sdk_notice_and_environment() -> Result<()> {
    let d = tempfile::tempdir()?;
    let root = d.path();
    let mut a = modern(root)?;
    assert!(!a.rows().contains(&XESS));
    a.advanced = true;
    assert!(a.rows().contains(&XESS));
    let sdk = root.join("bin/xess");
    fs::create_dir(&sdk)?;
    for ready in [false, true] {
        if ready {
            for name in ["libxell.dll", "libxess_fg.dll"] {
                fs::write(sdk.join(name), [])?
            }
        }
        for value in ["2", "3", "4", "off"] {
            a.activate(ROW + XESS as u32, 1, None)?;
            a.flush()?;
            assert_eq!(a.value(FIELDS[XESS]), value);
            assert_eq!(a.needs_xess(), !ready && value != "off");
            let saved = config(root, "options.ini")?;
            assert_eq!(saved["xess_fg"], value);
            let (vars, _) = frontier::scoped_env(
                root,
                &a.legacy,
                &saved,
                &a.settings,
                &a.env,
                &Default::default(),
            )?;
            if ready && value != "off" {
                assert_eq!(vars["LARP_XESS_FG"], value);
                assert_eq!(Path::new(&vars["LARP_XESS_PATH"]), sdk);
            } else {
                assert!(!vars.contains_key("LARP_XESS_FG") && !vars.contains_key("LARP_XESS_PATH"));
            }
        }
    }
    Ok(())
}

#[test]
fn pointer_snaps_while_keyboard_and_pad_show_focus() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut a = modern(d.path())?;
    a.paint(SPEC)?;
    a.soft_publish();
    for id in [ROW, ROW + RR as u32] {
        let r = a.hits.iter().find(|h| h.node == id).unwrap().rect;
        a.input(Input::Move(r.x + 3., r.y + 3.))?;
        assert_eq!(a.mode, InputMode::Pointer);
        assert!(a.highlighted(id));
        a.paint(SPEC)?;
        assert!(!a.springs.contains_key(&920));
        a.soft_publish();
    }
    a.input(Input::Key(38))?;
    a.paint(SPEC)?;
    assert_eq!(a.mode, InputMode::Keyboard);
    assert!(a.springs.contains_key(&920));
    a.input(Input::Pad(1))?;
    a.paint(SPEC)?;
    assert_eq!(a.mode, InputMode::Gamepad);
    assert!(a.springs.contains_key(&920));
    a.goto(Page::Display);
    assert!(!a.springs.contains_key(&920));
    a.paint(SPEC)?;
    a.soft_publish();
    click(&mut a, ROW + 14)?;
    assert_eq!(a.mode, InputMode::Pointer);
    assert!(!a.springs.contains_key(&920));
    Ok(())
}

#[test]
fn monitor_native_presets_and_game_owned_rr() -> Result<()> {
    let d = tempfile::tempdir()?;
    let root = d.path();
    let mut a = modern(root)?;
    let def = a.legacy.catalog.get("rr_mode")?;
    assert_eq!(def.owner, "game");
    for choice in FIELDS[RR].choices.split('|') {
        assert!(def.domain.accepts(&choice.into()));
    }
    for name in ["Default", "PS5 Pro"] {
        let quality = &a.legacy.quality[name];
        assert_eq!(quality.launcher["resolution"], "monitor");
        assert_eq!(quality.game["resolution"], "default");
    }
    a.preset(3)?;
    assert_eq!(a.options["resolution"], "monitor");
    assert!(!a.settings.contains_key("resolution"));
    let mut host = frontier::Host::default();
    host.gpu.resolution = Some("5120x2160".into());
    let (vars, _) = frontier::scoped_env(root, &a.legacy, &a.options, &a.settings, &a.env, &host)?;
    assert_eq!(vars["LARP_RESOLUTION"], "5120x2160");
    a.update(FIELDS[14], "3840x1600")?;
    a.update(FIELDS[RR], "performance")?;
    a.preset(3)?;
    assert_eq!(a.options["resolution"], "3840x1600");
    assert_eq!(a.settings["rr_mode"], "performance");
    Ok(())
}

#[test]
fn selecting_rr_seeds_balanced() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut a = modern(d.path())?;
    a.update(FIELDS[5], "dlss-rr")?;
    a.flush()?;
    let saved = config(d.path(), SETTINGS)?;
    assert_eq!(saved["upscaler"], "dlss-rr");
    assert_eq!(saved["rr_mode"], "balanced");
    Ok(())
}

#[test]
fn center_click_vsync_and_no_tearing_survive_reopen() -> Result<()> {
    let d = tempfile::tempdir()?;
    let root = d.path();
    let mut a = modern(root)?;
    a.reduce = true;
    for i in [3, 9] {
        if i == 9 {
            a.activate(ADV, 1, None)?;
            a.activate(MORE, 1, None)?;
        }
        let id = ROW + i as u32;
        assert_eq!(a.value(FIELDS[i]), "default");
        for expected in ["off", "on"] {
            a.paint(SPEC)?;
            a.soft_publish();
            let label = a
                .hits
                .iter()
                .find(|h| h.node == id && h.part == Part::Label)
                .unwrap()
                .rect;
            let (x, y) = (label.x + 560., label.y + label.h / 2.);
            assert_eq!(
                a.hits.test(x, y, a.displayed, a.mask).unwrap().part,
                Part::StepRight
            );
            a.input(Input::Down(x, y))?;
            a.input(Input::Up(x, y))?;
            assert_eq!(a.value(FIELDS[i]), expected);
        }
    }
    a.flush()?;
    drop(a);
    let raw = fs::read_to_string(root.join("options.ini"))?;
    assert!(raw.contains("vsync = on") && raw.contains("no_tearing = on"));
    let reopened = AppState::open(root, root.join("art"), true)?;
    assert_eq!(reopened.value(FIELDS[3]), "on");
    assert_eq!(reopened.value(FIELDS[9]), "on");
    let (out, _) = frontier::scoped_env(
        root,
        &legacy::load_for(legacy::V06)?,
        &reopened.options,
        &reopened.settings,
        &reopened.env,
        &frontier::Host::default(),
    )?;
    assert_eq!(out["LARP_VSYNC"], "1");
    assert_eq!(out["LARP_NO_TEARING"], "1");
    Ok(())
}

#[test]
fn read_only_save_error_sticks_until_retry() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut a = modern(d.path())?;
    let path = d.path().join("options.ini");
    let orig = path.metadata()?.permissions();
    let mut denied = orig.clone();
    denied.set_readonly(true);
    fs::set_permissions(&path, denied)?;
    a.update(FIELDS[3], "on")?;
    a.pending.as_mut().unwrap().due = Instant::now();
    assert!(a.poll().is_err());
    assert!(a.writable() && a.pending.is_none());
    assert_eq!(a.value(FIELDS[3]), "default");
    a.until = 0.;
    a.paint(SPEC)?;
    assert!(a.save_error.unwrap().contains("options.ini"));
    fs::set_permissions(&path, orig)?;
    a.update(FIELDS[3], "on")?;
    a.flush()?;
    assert!(a.save_error.is_none());
    assert_eq!(config(d.path(), "options.ini")?["vsync"], "on");
    fs::write(&path, "vsync = off")?;
    assert!(
        a.save(
            Map::from([("vsync".into(), "default".into())]),
            Map::new(),
            "Save"
        )
        .is_err()
    );
    assert!(a.save_error.unwrap().contains("outside"));
    assert_eq!(config(d.path(), "options.ini")?["vsync"], "off");
    a.goto(Page::Tools);
    assert!(a.save_error.is_none());
    Ok(())
}

#[test]
fn first_move_after_leave_preserves_keyboard_and_pad() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut a = modern(d.path())?;
    a.paint(SPEC)?;
    a.soft_publish();
    let r = a.hits.iter().find(|h| h.node == ROW).unwrap().rect;
    let (x, y) = (r.x + 5., r.y + 5.);
    for input in [Input::Pad(2), Input::Key(40)] {
        a.clear_pointer(true);
        a.input(input)?;
        let before = (a.mode, a.focus, a.hover);
        a.input(Input::Move(x, y))?;
        assert_eq!(a.pointer, Some((x, y)));
        assert_eq!((a.mode, a.focus, a.hover), before);
        a.input(Input::Move(x + 1., y))?;
        assert_eq!((a.mode, a.focus), (InputMode::Pointer, ROW));
        a.clear_pointer(true);
        a.input(input)?;
        a.input(Input::Down(x, y))?;
        assert_eq!(a.mode, InputMode::Pointer);
        a.input(Input::Up(x, y))?;
    }
    Ok(())
}

#[test]
fn niche_navigation_search_files_and_save() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut a = modern(d.path())?;
    a.reduce = true;
    for spec in [SPEC, OutputSpec::new(1024, 680, 1)] {
        a.goto(Page::Graphics);
        a.activate(SIMPLE, 1, None)?;
        a.paint(spec)?;
        a.soft_publish();
        assert!(!a.hits.iter().any(|h| h.node == NICHE));
        click(&mut a, ADV)?;
        a.paint(spec)?;
        a.soft_publish();
        click(&mut a, MORE)?;
        a.paint(spec)?;
        a.soft_publish();
        click(&mut a, NICHE)?;
        assert_eq!(a.page, Page::Niche);
        let mut count = 0;
        loop {
            a.paint(spec)?;
            a.soft_publish();
            count += a
                .hits
                .iter()
                .filter(|h| h.part == Part::Label && (ROW..RESTORE).contains(&h.node))
                .count();
            if !a.hits.iter().any(|h| h.node == MORE) {
                break;
            }
            click(&mut a, MORE)?;
        }
        assert_eq!(count, a.niche.len());
        click(&mut a, PREV)?;
        a.input(Input::Search)?;
        for ch in "ds_haptics_gain".chars() {
            a.input(Input::Char(ch))?;
        }
        assert_eq!(a.rows().len(), 1);
        a.input(Input::Key(13))?;
        a.paint(spec)?;
        a.soft_publish();
        a.input(Input::Key(39))?;
        let expected = a.options["ds_haptics_gain"].clone();
        click(&mut a, BACK)?;
        assert_eq!(a.page, Page::Graphics);
        assert!(a.advanced && a.offset == 7);
        assert_eq!(
            config(d.path(), "options.ini")?["ds_haptics_gain"],
            expected
        );
        a.goto(Page::Tools);
        a.paint(spec)?;
        a.soft_publish();
        click(&mut a, NICHE)?;
        a.paint(spec)?;
        a.soft_publish();
        for (id, name) in [(OPTIONS_FILE, "options.ini"), (ENV_FILE, "env.ini")] {
            let action = click(&mut a, id)?;
            assert_eq!(action, Action::OpenIni(a.root.join(name)));
            assert!(a.root.join(name).is_file());
        }
        a.input(Input::Search)?;
        for c in "leave_out".chars() {
            a.input(Input::Char(c))?;
        }
        let i = a
            .rows()
            .into_iter()
            .find(|&i| a.row(i).key == "leave_out")
            .unwrap();
        a.activate(ROW + i as u32, 1, None)?;
        a.input(Input::Char('g'))?;
        assert!(a.input(Input::Key(13)).is_err());
        a.input(Input::Key(8))?;
        for c in "abcd0123456789ef".chars() {
            a.input(Input::Char(c))?;
        }
        a.input(Input::Key(13))?;
        a.activate(BACK, 1, None)?;
        assert_eq!(a.page, Page::Tools);
        assert_eq!(
            config(d.path(), "options.ini")?["leave_out"],
            "abcd0123456789ef"
        );
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn open_ini_rejects_links() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut a = modern(d.path())?;
    a.goto(Page::Overrides);
    std::os::unix::fs::symlink(d.path().join("options.ini"), d.path().join("env.ini"))?;
    assert!(a.activate(ENV_FILE, 1, None).is_err());
    Ok(())
}

#[test]
fn stationary_mouse_does_not_steal_focus() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut a = modern(d.path())?;
    a.paint(SPEC)?;
    a.soft_publish();
    let r = a.hits.iter().find(|h| h.node == ROW).unwrap().rect;
    let still = Input::Move(r.x + 3., r.y + 3.);
    a.input(still)?;
    for input in [Input::Key(40), Input::Pad(2)] {
        a.input(input)?;
        let previous = (a.mode, a.focus, a.hover);
        assert_ne!(a.mode, InputMode::Pointer);
        a.input(still)?;
        assert_eq!(previous, (a.mode, a.focus, a.hover));
    }
    a.input(Input::Move(r.x + 4., r.y + 3.))?;
    assert_eq!((a.mode, a.focus), (InputMode::Pointer, ROW));
    Ok(())
}

#[test]
fn wheel_up_down_only_navigates() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut a = modern(d.path())?;
    let original = (a.options.clone(), a.settings.clone());
    for page in [Page::Graphics, Page::Display, Page::Controls] {
        a.goto(page);
        a.advanced = true;
        for offset in (0..a.rows().len()).step_by(7) {
            a.offset = offset;
            a.paint(SPEC)?;
            a.soft_publish();
            for i in a.rows().into_iter().skip(offset).take(7) {
                a.focus = ROW + i as u32;
                for key in [38, 40] {
                    a.input(Input::Key(key))?;
                    assert!(a.pending.is_none());
                    assert_eq!((&a.options, &a.settings), (&original.0, &original.1));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn developer_mode_probe_is_read_only() {
    let mode = developer_mode();
    println!("Developer Mode read-only probe {mode:?}");
    assert_eq!(mode, developer_mode());
    #[cfg(not(windows))]
    assert_eq!(mode, None);
}

#[test]
fn developer_link_only_for_known_off_with_active_generation() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut a = modern(d.path())?;
    a.goto(Page::Tools);
    for mode in [None, Some(true), Some(false)] {
        a.developer_mode = mode;
        for fg in ["default", "off", "1x", "2x", "3x", "4x", "5x", "6x"] {
            a.settings.insert("frame_generation".into(), fg.into());
            for xe in ["off", "2", "3", "4"] {
                a.options.insert("xess_fg".into(), xe.into());
                assert_eq!(
                    a.developer_hint(),
                    mode == Some(false) && (xe != "off" || !matches!(fg, "off" | "default" | "1x"))
                );
            }
        }
        a.paint(SPEC)?;
        a.soft_publish();
        assert_eq!(
            a.hits.iter().any(|h| h.node == DEVELOPER),
            mode == Some(false)
        );
    }
    assert_eq!(click(&mut a, DEVELOPER)?, Action::DeveloperMode);
    assert!(!a.busy() && a.guard.blocked.is_empty());
    a.env.insert("LARP_FRAME_GENERATION".into(), "off".into());
    a.env.insert("LARP_XESS_FG".into(), "off".into());
    assert!(!a.developer_hint());
    Ok(())
}

#[test]
fn overlay_style_is_v06_only_and_round_trips() -> Result<()> {
    let d = tempfile::tempdir()?;
    let root = d.path();
    let mut a = modern(root)?;
    a.goto(Page::Controls);
    a.reduce = true;
    let id = ROW + OVERLAY as u32;
    assert_eq!(a.value(FIELDS[OVERLAY]), "quick");
    for (spec, expected) in [(SPEC, "classic"), (OutputSpec::new(1024, 680, 1), "quick")] {
        a.paint(spec)?;
        a.soft_publish();
        let rect = |i: u32| a.hits.iter().find(|h| h.node == i).unwrap().rect;
        assert!(rect(ROW + 22).bottom() < rect(id).y);
        click(&mut a, id)?;
        a.flush()?;
        a.reload()?;
        assert_eq!(a.value(FIELDS[OVERLAY]), expected);
        assert_eq!(config(root, SETTINGS)?["overlay_style"], expected);
        assert_eq!(config(root, SETTINGS)?["custom_flag"], "99");
        assert!(!config(root, "options.ini")?.contains_key("overlay_style"));
    }
    Ok(())
}

#[test]
fn custom_center_preserves_typed_rate() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut a = modern(d.path())?;
    a.goto(Page::Display);
    a.custom = Some("147".into());
    a.paint(SPEC)?;
    a.soft_publish();
    for (part, expected) in [
        (Part::Value, "147"),
        (Part::StepRight, "152"),
        (Part::StepLeft, "147"),
    ] {
        let r = a
            .hits
            .iter()
            .find(|h| h.node == ROW + 18 && h.part == part)
            .unwrap()
            .rect;
        let (x, y) = (r.x + r.w / 2., r.y + r.h / 2.);
        a.input(Input::Down(x, y))?;
        a.input(Input::Up(x, y))?;
        assert_eq!(a.custom.as_deref(), Some(expected));
    }
    Ok(())
}

#[test]
fn setup_persists_resolvable_directories_and_ambiguous_files() -> Result<()> {
    let d = tempfile::tempdir()?;
    let root = d.path();
    let mut app = fixture(root, None, root.join("art"))?;
    let dir = root.join("title");
    fs::create_dir(&dir)?;
    let exe = dir.join("selected.exe");
    fs::write(&exe, [])?;
    for mode in ["single", "ambiguous", "manifest"] {
        if mode == "ambiguous" {
            fs::write(dir.join("helper.exe"), [])?;
        }
        if mode == "manifest" {
            fs::write(
                dir.join("MicrosoftGame.config"),
                r#"<Game><Executable Name="selected.exe"/></Game>"#,
            )?;
        }
        let expected = if mode == "ambiguous" { &exe } else { &dir };
        app.goto(Page::Setup(1));
        app.choose(exe.clone())?;
        let hint = root.join("game-dir.txt");
        assert_eq!(PathBuf::from(fs::read_to_string(&hint)?), *expected);
        fs::remove_file(&hint)?;
        app.activate(NEXT, 1, None)?;
        assert_eq!(PathBuf::from(fs::read_to_string(hint)?), *expected);
        assert_eq!(discover::game(root, &[]), Some(exe.clone()));
    }
    Ok(())
}
