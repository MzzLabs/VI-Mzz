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
fn lmb_radio(bin: &Path) -> bool {
    let plugins = bin.join("plugins");
    let Ok(parent) = bin.canonicalize() else { return false };
    if plugins.canonicalize().ok() != Some(parent.join("plugins")) { return false; }
    let radio = plugins.join("vi_radio.asi");
    let off = plugins.join("vi_radio.asi.off");
    (radio.exists() ^ off.exists()) && [radio,off].iter().any(|p|
        p.symlink_metadata().is_ok_and(|m| m.is_file()) &&
        crate::hash_file(p).eq_ignore_ascii_case("f7b9aecec44b5daf5e2e439824b71426e5246b72572b4fa66020b239050c259d"))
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
            return Status {bin:bin.to_owned(),lmb:true,spotify:bin.join("plugins/vi_radio.asi").is_file(),
                vise,available:vise && lmb_radio(bin),running:state.running,protected:false,
                garage:false,pics:false,kerosene:false,chainsaw:false,homestead:false,pets:false,exchange:false};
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
fn change(root: &Path, old: Status, desired: [bool; 9], confirmed: bool) -> Result<(), String> {
    if old.running || !old.available {
        return Err("Ferme le jeu et vérifie le runtime et les fichiers des mods.".into());
    }
    if old.lmb {
        if desired[1..].contains(&true) || !old.bin.starts_with(root.join("runtimes")) || !lmb_radio(&old.bin) {
            return Err("Installation Spotify ou combinaison LMB incompatible.".into());
        }
        if old.spotify != desired[0] {
            let on = old.bin.join("plugins/vi_radio.asi");
            let off = old.bin.join("plugins/vi_radio.asi.off");
            let (src,dst) = if desired[0] {(off,on)} else {(on,off)};
            if dst.symlink_metadata().is_ok() {return Err("Destination Spotify occupée.".into());}
            fs::rename(src,dst).map_err(|e|e.to_string())?;
        }
        return Ok(());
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
) -> Result<Status, String> {
    let _idle = crate::data_library::lock_idle()?;
    let _guard = LOCK.lock().map_err(|e| e.to_string())?;
    change(
        &super::local_root(),
        current(),
        [spotify, garage, pics, kerosene, chainsaw, chainsaw, homestead, pets, exchange],
        confirmed,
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
}
