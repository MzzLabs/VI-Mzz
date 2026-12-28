use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
#[path = "mods_selection.rs"]
pub mod selection;
pub static LOCK: Mutex<()> = Mutex::new(());
#[cfg(test)]
const BIN: &str = "runtimes/mzz-vodka-090-lite1/bin";
#[cfg(test)]
const STATE: &str = "runtime-state/mzz-vodka-090-lite1";
const FILES: [&str; 9] = [
    "mods/vi_radio.asi",
    "plugins/ViceGarage.asi",
    "plugins/ViceGaragePics.asi",
    "plugins/Kerosene.asi",
    "mods/ppl.dll",
    "../mods/chainsaw.dll",
    "mods/homestead.dll",
    "mods/companion-pets.dll",
    "plugins/LeonidaExchange.asi",
];
#[derive(serde::Serialize)]
pub struct Status {
    #[serde(skip)]
    bin: PathBuf,
    lmb: bool,
    continued: bool,
    kerosene_available: bool,
    local_plugins: Vec<LocalPlugin>,
    spotify: bool,
    garage: bool,
    pics: bool,
    vise: bool,
    kerosene: bool,
    chainsaw: bool,
    homestead: bool,
    pets: bool,
    exchange: bool,
    available: bool,
    running: bool,
    protected: bool,
}
fn layout(root: &Path, exe: &str) -> Option<&'static str> {
    let bin = Path::new(exe).parent()?;
    let id = crate::runtime_manager::lite_id(bin.parent()?.file_name()?.to_str()?)?;
    (bin == root.join("runtimes").join(id).join("bin")).then_some(id)
}
fn selected_id(root: &Path) -> Option<&'static str> {
    let settings = crate::load_settings();
    let id = layout(root, &settings.runtime_path)?;
    let (manifest, _) = crate::runtime_manager::managed_manifest(&crate::app_paths(), Path::new(&settings.runtime_path))?;
    (manifest.build_id == id && manifest.sha256.eq_ignore_ascii_case(&settings.runtime_sha)).then_some(id)
}
#[cfg(test)]
fn inspect(root: &Path, running: bool) -> Status {
    inspect_build(root, crate::runtime_manager::LITE_BUILDS[0], running)
}
fn inspect_build(root: &Path, id: &str, running: bool) -> Status {
    let b = root.join("runtimes").join(id).join("bin");
    let [spotify, garage, pics, kerosene, chainsaw, saw, homestead, pets, exchange] = FILES.map(|p| b.join(p).is_file());
    let loader = b.join("xinput1_4.dll").is_file();
    let vise = [
        "vise_core.dll",
        "ViceHook.dll",
        "plugins/vise-luau.asi",
        "scripts/lib/phone_app.luau",
        "scripts/lib/ui_kit.luau",
    ]
    .iter()
    .all(|p| b.join(p).is_file())
        && (loader || b.join("xinput1_4.dll.off").is_file());
    let protected = root.join("runtime-state").join(id).join("data-garage/7952987A/saves").is_dir();
    let available = FILES
        .iter()
        .all(|p| b.join(p).is_file() ^ b.join(format!("{p}.off")).is_file())
        && vise
        && garage == loader
        && b.join("xinput1_4.dll.off").is_file() == !garage
        && !b.join("bbc_mods.dll").exists()
        && saw == chainsaw
        && (!chainsaw || garage)
        && (!kerosene || garage)
        && (!kerosene || b.join("plugins/Kerosene/items.txt").is_file())
        && (!(pics || exchange) || garage)
        && protected;
    Status {
        bin: b,
        lmb: false,
        continued: false,
        kerosene_available: false,
        local_plugins: vec![],
        spotify,
        garage,
        pics,
        vise,
        kerosene,
        chainsaw,
        homestead,
        pets,
        exchange,
        available,
        running,
        protected,
    }
}
pub fn route(root: &Path, exe: &str, data: &mut String) -> Result<(), String> {
    let Some(id) = layout(root, exe) else { return Ok(()); };
    let b = root.join("runtimes").join(id).join("bin");
    if !b.join(FILES[1]).exists()
        && !b.join("plugins/ViceGarage.asi.off").exists()
        && !b.join(".mzz-garage").exists()
    {
        return Ok(());
    }
    let state = inspect_build(root, id, false);
    if !state.available {
        return Err(
            "Installation ViceGarage incomplète. Lancement bloqué pour protéger les sauvegardes."
                .into(),
        );
    }
    let base = root.join("runtime-state").join(id);
    if let Some(folder) = selection::selected(&base)? {
        // An external folder was independently validated and pinned via Data.
        *data = if Path::new(&folder).is_absolute() { folder } else {base.join(folder).display().to_string()};
        return Ok(());
    }
    let main = base.join("data");
    let copy = base.join("data-garage");
    let resolve = |p: &Path| fs::canonicalize(p.join("7952987A/saves")).map_err(|e| e.to_string());
    if resolve(&main)? == resolve(&copy)? {
        return Err("Sauvegardes non isolées".into());
    }

    if state.kerosene || state.chainsaw {
        let target = base.join(if state.chainsaw {
            "data-chainsaw"
        } else {
            "data-kerosene"
        });
        let saves = resolve(&target)?;
        if saves == resolve(&main)?
            || saves == resolve(&copy)?
            || saves
                == resolve(&base.join(if state.chainsaw {
                    "data-kerosene"
                } else {
                    "data-chainsaw"
                }))?
        {
            return Err("Progressions des menus non isolées".into());
        }
        *data = target.display().to_string();
    } else {
        *data = if state.garage { copy } else { main }.display().to_string();
    }

    Ok(())
}
fn plugin_state(bin: &Path, name: &str, digest: &str) -> Option<bool> {
    let dir = bin.join("plugins");
    if !crate::data_library::plain_dir(&dir) || dir.canonicalize().ok()? != bin.canonicalize().ok()?.join("plugins") {
        return None;
    }
    let on = dir.join(name);
    let off = dir.join(format!("{name}.off"));
    let plain = |p: &Path| -> Option<bool> {
        match p.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(false),
            Ok(m) if m.is_file() => Some(true),
            _ => None,
        }
    };
    let (active, file) = match (plain(&on)?, plain(&off)?) {
        (true, false) => (true, on),
        (false, true) => (false, off),
        _ => return None,
    };
    crate::hash_file(&file).eq_ignore_ascii_case(digest).then_some(active)
}

fn lmb_radio(bin: &Path) -> bool {
    plugin_state(bin, "vi_radio.asi", "f7b9aecec44b5daf5e2e439824b71426e5246b72572b4fa66020b239050c259d").is_some()
}

fn kerosene_plugin(bin: &Path) -> Option<bool> {
    plugin_state(bin, "Kerosene.asi", "b494e73be65becad41958e3625811750addaa68816007e312dca3c85bfa19b99")
}

fn continued_kerosene(bin: &Path) -> bool {
    let dir = bin.join("plugins/Kerosene");
    let items = dir.join("items.txt");
    kerosene_plugin(bin).is_some()
        && crate::data_library::plain_dir(&dir)
        && items.symlink_metadata().is_ok_and(|m| m.is_file())
        && crate::hash_file(&items)
            .eq_ignore_ascii_case("f4e05266be4321dbe94b9c84ac51340532f8951336819f3ed72cedec638cc356")
}

// Do not replace an existing destination, including broken links. Revert earlier
// renames if a later switch failed. The VISE loader is never part of these moves.
fn switch_plugins(moves: Vec<(PathBuf, PathBuf)>) -> Result<(), String> {
    let rename = |src: &Path, dst: &Path| {
        dst.symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
            && src.symlink_metadata().is_ok_and(|m| m.is_file())
            && fs::rename(src, dst).is_ok()
    };
    let mut done: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (src, dst) in moves {
        if !rename(&src, &dst) {
            let mut failed = false;
            for (s, d) in done.iter().rev() {
                failed |= !rename(d, s);
            }
            return Err(if failed {
                "Retour incomplet, vérifie les mods."
            } else {
                "Fichier de mod verrouillé, absent ou en double."
            }.into());
        }
        done.push((src, dst));
    }
    Ok(())
}

#[derive(serde::Serialize)]
struct LocalPlugin {
    key: String,
    enabled: bool,
    conflict: bool,
}

// Only top-level user files in the three plugin directories. Never walk into
// libraries, helpers, stream overrides, the VISE proxy or the game's folder.
fn discover(bin: &Path) -> Vec<LocalPlugin> {
    let mut found = Vec::new();
    if !crate::data_library::plain_dir(bin) {return found;}
    for (folder, suffix) in [("plugins",".asi"), ("scripts",".luau"), ("mods",".dll")] {
        let dir = bin.join(folder);
        if !crate::data_library::plain_dir(&dir) {continue;}
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for item in entries.flatten() {
            if !item.file_type().is_ok_and(|f| f.is_file()) {continue;}
            let Ok(name) = item.file_name().into_string() else {continue};
            let lower = name.to_ascii_lowercase();
            let base = lower.strip_suffix(".off").unwrap_or(&lower);
            if !base.ends_with(suffix) || base.len() <= suffix.len() || base.starts_with('.')
                || !base.bytes().all(|b| b.is_ascii_alphanumeric() || b" ._-()".contains(&b))
                || matches!(base, "vi_radio.asi"|"kerosene.asi"|"vise-mnk.asi"|"vise-luau.asi"|
                     "xinput1_4.dll"|"vise_core.dll"|"vicehook.dll") {continue;}
            let enabled = base.len() == name.len();
            let key = format!("{folder}/{}", &name[..base.len()]);
            let other = if enabled {bin.join(format!("{key}.off"))} else {bin.join(&key)};
            let conflict = !other.symlink_metadata().is_err_and(|e| e.kind()==std::io::ErrorKind::NotFound);
            found.push(LocalPlugin { key, enabled, conflict });
        }
    }
    found.sort_by_key(|e| (e.key.to_ascii_lowercase(), !e.enabled));
    found.dedup_by(|a,b| a.key.eq_ignore_ascii_case(&b.key));
    found
}

pub(crate) fn require_pinned_for_local(root: &Path) -> Result<(), String> {
    let bin = root.join("runtimes").join(crate::continued::ID).join("bin");
    if discover(&bin).iter().any(|entry| entry.enabled) {
        return Err("Garde une copie sélectionnée ou désactive les mods locaux avant le mode automatique.".into());
    }
    Ok(())
}

fn plugin_move(bin: &Path, p: &LocalPlugin, enabled: bool) -> Result<(PathBuf,PathBuf),String> {
    if p.conflict || enabled == p.enabled {
        return Err("État du mod modifié ou en double. Actualise la liste.".into());
    }
    let on = bin.join(&p.key);
    let off = bin.join(format!("{}.off", p.key));
    Ok(if enabled {(off,on)} else {(on,off)})
}

#[tauri::command]
pub fn set_local_plugin(key: String, enabled: bool) -> Result<Status,String> {
    let _idle = crate::data_library::lock_idle()?;
    let _guard = LOCK.lock().map_err(|e| e.to_string())?;
    let old = current();
    if !old.continued || old.running || !old.vise {return Err("Mod indisponible pendant le jeu ou sans VISE.".into());}
    // Resolve the key from our fresh scan. Never use a caller-supplied path.
    let p = old.local_plugins.iter().find(|p| p.key==key).ok_or("Mod introuvable.")?;
    if enabled {
        let dir = crate::continued::base(&crate::local_root());
        if selection::selected(&dir)?.is_none() {
            return Err("Sélectionne une copie de ta partie avant d’activer un mod local.".into());
        }
    }
    switch_plugins(vec![plugin_move(&old.bin,p,enabled)?])?;
    Ok(current())
}

fn current() -> Status {
    let root = super::local_root();
    let id = selected_id(&root);
    let mut state = inspect_build(
        &root, id.unwrap_or("unmanaged"),
        super::any_game_running() || super::preload_status().state == "running",
    );
    let cfg = crate::load_settings();
    let exe = Path::new(&cfg.runtime_path);
    let known = if crate::moonshot::selected(&cfg) { Some(("mzz-lmb-090", "larp.exe")) }
        else if crate::continued::selected(&cfg) { Some((crate::continued::ID,crate::continued::EXE)) }
        else if cfg.runtime_sha.eq_ignore_ascii_case(crate::ultimate::LMB_081) {
            Some(("mzz-lmb-081","bin/Grand Theft Auto VI.exe"))
        } else { None };
    if let Some((build, renderer)) = known {
        let home = root.join("runtimes").join(build);
        if exe == home.join(renderer) &&
            crate::runtime_manager::managed_manifest(&crate::app_paths(),exe)
                .is_some_and(|(m,_)| m.build_id == build && m.sha256.eq_ignore_ascii_case(&cfg.runtime_sha)) {
            let bin = exe.parent().unwrap();
            let vise = ["xinput1_4.dll","vise_core.dll","ViceHook.dll","vise.ini"]
                .iter().all(|p| bin.join(p).is_file());
            let continued = build == crate::continued::ID;
            let kerosene_available = continued && (kerosene_plugin(bin) == Some(true) || continued_kerosene(bin));
            let local_plugins = if continued { discover(bin) } else { Vec::new() };
            return Status {bin:bin.to_owned(),lmb:true,continued,kerosene_available,local_plugins,
                spotify:bin.join("plugins/vi_radio.asi").is_file(),vise,available:vise && lmb_radio(bin),
                running:state.running,protected:continued,garage:false,pics:false,
                kerosene:continued && bin.join("plugins/Kerosene.asi").is_file(),
                chainsaw:false,homestead:false,pets:false,exchange:false};
        }
    }
    state.available &= id.is_some();
    state
}
#[tauri::command]
pub fn mods_status() -> Result<Status, String> {
    let _guard = LOCK.lock().map_err(|e| e.to_string())?;
    Ok(current())
}
fn limited_combination(old: &Status, desired: &[bool; 9]) -> bool {
    !desired[1] && !desired[2] && !desired[4] && !desired[5] && !desired[6] && !desired[7] && !desired[8]
        && (old.continued || !desired[3])
}

#[cfg(test)]
fn change(root: &Path, old: Status, desired: [bool; 9], confirmed: bool) -> Result<(), String> {
    change_group(root, old, desired, confirmed, false)
}

fn change_group(root: &Path, old: Status, desired: [bool; 9], confirmed: bool, disable_local: bool) -> Result<(), String> {
    if old.running || !old.available {
        return Err("Ferme le jeu et vérifie le runtime et les fichiers des mods.".into());
    }
    if old.lmb {
        if !limited_combination(&old, &desired)
            || !old.bin.starts_with(root.join("runtimes"))
            || !lmb_radio(&old.bin)
            || (old.kerosene != desired[3] && kerosene_plugin(&old.bin) != Some(old.kerosene))
        {
            return Err("Installation Spotify ou combinaison incompatible avec le moteur.".into());
        }
        if desired[3] && !old.kerosene {
            if !continued_kerosene(&old.bin) {
                return Err("Installation de Kerosene absente ou incomplète.".into());
            }
            let base = crate::continued::base(root);
            let pinned = selection::selected(&base)?;
            selection::check_kerosene(&base, pinned.as_deref())?;
        }
        let mut files = vec![("plugins/vi_radio.asi", desired[0])];
        if old.continued { files.push(("plugins/Kerosene.asi", desired[3])); }
        let mut moves = Vec::new();
        for (file, want) in files {
            let on = old.bin.join(file);
            if on.is_file() == want { continue; }
            let off = old.bin.join(format!("{file}.off"));
            moves.push(if want { (off, on) } else { (on, off) });
        }
        if disable_local && old.continued {
            for plugin in old.local_plugins.iter().filter(|p| p.enabled) {
                moves.push(plugin_move(&old.bin,plugin,false)?);
            }
        }
        return switch_plugins(moves);
    }
    if old.garage && !desired[1] && !confirmed {
        return Err("Confirme le retour à la partie principale.".into());
    }

    let [_, garage, pics, kero, chainsaw, saw, _, _, exchange] = desired;
    if (pics || kero || exchange) && !garage || chainsaw && !garage || chainsaw != saw {
        return Err("Combinaison incompatible".into());
    }
    let b = old.bin;
    if !b.starts_with(root.join("runtimes")) { return Err("Chemin de mod invalide".into()); }
    let mut done: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut moves = Vec::new();
    let active = b.join("xinput1_4.dll");
    let vise = b.join("xinput1_4.dll.off");

    if old.garage && !garage {
        moves.push((active.clone(), vise.clone()))
    }

    for (file, want) in FILES.into_iter().zip(desired) {
        let on = b.join(file);
        if on.is_file() == want {
            continue;
        }
        let off = b.join(format!("{file}.off"));
        moves.push(if want { (off, on) } else { (on, off) });
    }
    if garage && !old.garage {
        moves.push((vise, active.clone()))
    }

    for (src, dst) in moves {
        if dst.exists() || fs::rename(&src, &dst).is_err() {
            let mut failed = false;
            for (s, d) in done.iter().rev() {
                failed |= fs::rename(d, s).is_err()
            }
            return Err(if failed {
                "Retour incomplet, vérifie les mods."
            } else {
                "Fichier de mod verrouillé ou absent."
            }
            .into());
        }
        done.push((src, dst));
    }
    Ok(())
}
#[tauri::command]
pub fn set_mods(
    spotify: bool,
    garage: bool,
    pics: bool,
    kerosene: bool,
    chainsaw: bool,
    homestead: bool,
    pets: bool,
    exchange: bool,
    confirmed: bool,
    disable_local: Option<bool>,
) -> Result<Status, String> {
    let _idle = crate::data_library::lock_idle()?;
    let _guard = LOCK.lock().map_err(|e| e.to_string())?;
    change_group(
        &super::local_root(),
        current(),
        [spotify, garage, pics, kerosene, chainsaw, chainsaw, homestead, pets, exchange],
        confirmed,
        disable_local.unwrap_or(false),
    )?;
    Ok(current())
}
#[tauri::command]
pub fn mod_homepage(id: String) -> Result<(), String> {
    let repo = match id.as_str() {
        "spotify" => "c4k3ss/GTA-VI-Spotify-Radio",
        "garage" => "vicegarage/vicegarage",
        "pics" => "vicegarage/vicegaragepics",
        "kerosene" => "ACDevkit/Kerosene",
        "chainsaw" => "ppcsahur123-dotcom/Chainsaw",
        "homestead" => "",
        "exchange" => "Geovannisz/leonida-exchange",
        "pets" => "kadiratesdev/gta6-companion-pets",
        "vise" => "letilav0/VISE",
        _ => return Err("Mod inconnu".into()),
    };
    std::process::Command::new("explorer.exe")
        .arg(if repo.is_empty() { "https://git.gtahub.st/seven/homestead".to_string() } else { format!("https://github.com/{repo}") })
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versioned_layout() {
        let root = Path::new("test-root");
        for id in crate::runtime_manager::LITE_BUILDS {
            let bin = root.join("runtimes").join(id).join("bin");
            assert_eq!(layout(root, bin.join("game.exe").to_str().unwrap()), Some(id));
            assert_eq!(layout(root, bin.join("other/game.exe").to_str().unwrap()), None);
        }
        assert_eq!(layout(root, "test-root/runtimes/other/bin/game.exe"), None);
    }
    #[test]
    fn separate_progress() {
        let r = std::env::temp_dir().join(format!("mzz-test-{}", std::process::id()));
        fs::create_dir(&r).unwrap();
        let b = r.join(BIN);
        fs::create_dir_all(&b).unwrap();
        for f in FILES.into_iter().chain([
            "xinput1_4.dll",
            "plugins/Kerosene/items.txt",
            "vise_core.dll",
            "ViceHook.dll",
            "plugins/vise-luau.asi",
            "scripts/lib/phone_app.luau",
            "scripts/lib/ui_kit.luau",
        ]) {
            let p = b.join(f);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, "demo").unwrap()
        }
        for f in &FILES[3..] {
            fs::rename(b.join(f), b.join(format!("{f}.off"))).unwrap()
        }
        let exe = b.join("game.exe").display().to_string();
        let mut data = String::new();
        assert!(route(&r, &exe, &mut data).is_err());
        for dir in ["data", "data-garage", "data-chainsaw", "data-kerosene"] {
            fs::create_dir_all(r.join(STATE).join(dir).join("7952987A/saves")).unwrap()
        }
        route(&r, &exe, &mut data).unwrap();
        assert!(data.ends_with("data-garage"));
        assert!(change(&r, inspect(&r, true), [false; 9], true).is_err());
        assert!(change(&r, inspect(&r, false), [false; 9], false).is_err());
        change(&r, inspect(&r, false), [false; 9], true).unwrap();
        route(&r, &exe, &mut data).unwrap();
        assert!(data.ends_with("data"));
        change(
            &r,
            inspect(&r, false),
            [true, true, true, true, false, false, false, false, false],
            false,
        )
        .unwrap();
        assert!(inspect(&r, false).available);
        route(&r, &exe, &mut data).unwrap();
        assert!(data.ends_with("data-kerosene"));
        assert!(change(
            &r,
            inspect(&r, false),
            [true, true, true, true, true, false, false, false, false],
            true
        )
        .is_err());
        change(&r, inspect(&r, false), [true; 9], true).unwrap();
        route(&r, &exe, &mut data).unwrap();
        assert!(data.ends_with("data-chainsaw"));
        change(
            &r,
            inspect(&r, false),
            [true, true, true, false, false, false, false, false, false],
            true,
        )
        .unwrap();
        route(&r, &exe, &mut data).unwrap();
        assert!(data.ends_with("data-garage"));
        fs::remove_dir_all(r).unwrap()
    }
    #[test]
    fn managed_plugins_are_exclusive_and_rollback_preserves_vise() {
        let root = std::env::temp_dir().join(format!("mzz-switch-{}", std::process::id()));
        let plugins = root.join("plugins");
        fs::create_dir_all(&plugins).unwrap();
        let radio = plugins.join("vi_radio.asi");
        let off = plugins.join("vi_radio.asi.off");
        let other = plugins.join("Kerosene.asi");
        let other_off = plugins.join("Kerosene.asi.off");
        let loader = root.join("xinput1_4.dll");
        fs::write(&loader, "loader").unwrap();
        fs::write(&radio, "radio").unwrap();
        fs::write(&other, "one").unwrap();
        fs::write(&other_off, "two").unwrap();
        let digest = crate::hash_file(&radio);
        assert_eq!(plugin_state(&root, "vi_radio.asi", &digest), Some(true));
        assert_eq!(plugin_state(&root, "vi_radio.asi", "incorrect"), None);
        assert_eq!(plugin_state(&root, "Kerosene.asi", &crate::hash_file(&other)), None);
        assert!(switch_plugins(vec![(radio.clone(), off.clone()), (other.clone(), other_off.clone())]).is_err());
        assert_eq!(fs::read_to_string(other_off).unwrap(), "two");
        assert_eq!(fs::read_to_string(other).unwrap(), "one");
        assert_eq!(plugin_state(&root, "vi_radio.asi", &digest), Some(true));
        switch_plugins(vec![(radio, off)]).unwrap();
        assert_eq!(plugin_state(&root, "vi_radio.asi", &digest), Some(false));
        assert_eq!(fs::read_to_string(loader).unwrap(), "loader");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn local_plugin_discovery_rejects_helpers_and_conflicts() {
        let root = std::env::temp_dir().join(format!("vice-plugins-{}",std::process::id()));
        for name in ["plugins/Kerosene.asi","plugins/vise-mnk.asi.off","plugins/vi_radio.asi.off",
            "plugins/Taxi.asi","scripts/phone.luau.off","scripts/lib/helper.luau",
            "mods/Demo.dll","mods/stream/a.dll","mods/xinput1_4.dll","xinput1_4.dll"] {
            let path=root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "fixture").unwrap();
        }
        let plugins=discover(&root);
        assert_eq!(plugins.len(),3);
        assert_eq!(plugins[1].key,"plugins/Taxi.asi");
        switch_plugins(vec![plugin_move(&root,&plugins[1],false).unwrap()]).unwrap();
        assert!(!discover(&root)[1].enabled);
        fs::write(root.join("plugins/Taxi.asi"),"other").unwrap();
        assert!(discover(&root)[1].conflict);
        assert!(plugin_move(&root,&discover(&root)[1],false).is_err());
        assert_eq!(fs::read(root.join("xinput1_4.dll")).unwrap(), b"fixture");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn continued_limit_allows_only_radio_and_kerosene() {
        let mut status = inspect_build(Path::new("test-root"), "unmanaged", false);
        status.lmb = true;
        status.continued = true;
        assert!(limited_combination(&status, &[true, false, false, true, false, false, false, false, false]));
        assert!(!limited_combination(&status, &[true, true, false, true, false, false, false, false, false]));
        assert!(!limited_combination(&status, &[true, false, true, true, false, false, false, false, false]));
        assert!(!limited_combination(&status, &[true, false, false, true, true, false, false, false, false]));
        status.continued = false;
        assert!(!limited_combination(&status, &[true, false, false, true, false, false, false, false, false]));
        assert!(limited_combination(&status, &[true, false, false, false, false, false, false, false, false]));
    }
}
