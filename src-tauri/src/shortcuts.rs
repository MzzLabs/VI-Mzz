//! Native Windows shortcuts.
//!
//! `IShellLinkW` + `IPersistFile` write the two `.lnk` files directly. No
//! PowerShell, no console window, and the result is read back and checked
//! before the launcher reports success. `SHGetKnownFolderPath` resolves the
//! real Desktop folder, including a OneDrive redirection.

use serde::Serialize;
use windows::core::Interface;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

fn same_shortcut_target(actual: &Path, expected: &Path) -> bool {
    if actual.as_os_str().eq_ignore_ascii_case(expected.as_os_str()) {
        return true;
    }
    match (actual.canonicalize(), expected.canonicalize()) {
        (Ok(actual), Ok(expected)) => actual.as_os_str().eq_ignore_ascii_case(expected.as_os_str()),
        _ => false,
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ShortcutResult {
    pub path: String,
    pub launcher_path: String,
    pub icon: String,
    pub launcher_icon: String,
}

fn wide(value: &Path) -> Vec<u16> {
    value.as_os_str().encode_wide().chain(Some(0)).collect()
}

pub(crate) fn desktop_dir() -> Result<PathBuf, String> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{SHGetKnownFolderPath, FOLDERID_Desktop};

    let mut raw: *mut u16 = std::ptr::null_mut();
    let hr = unsafe { SHGetKnownFolderPath(&FOLDERID_Desktop, 0, std::ptr::null_mut(), &mut raw) };
    if hr < 0 || raw.is_null() {
        return Err("Dossier Bureau introuvable.".into());
    }
    let len = unsafe { (0..).take_while(|&i| *raw.add(i) != 0).count() };
    let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(raw, len) });
    unsafe { CoTaskMemFree(raw as *mut _) };
    let path = PathBuf::from(text);
    if !path.is_dir() {
        return Err(format!("Dossier Bureau inaccessible : {}", path.display()));
    }
    Ok(path)
}

fn read_back(link: &windows::Win32::UI::Shell::IShellLinkW) -> Result<(String, String), String> {
    let mut path_buf = [0u16; 1024];
    let mut args_buf = [0u16; 1024];
    unsafe {
        link.GetPath(&mut path_buf, std::ptr::null_mut(), 0)
            .map_err(|e| format!("lecture du raccourci : {e}"))?;
        link.GetArguments(&mut args_buf)
            .map_err(|e| format!("lecture des arguments : {e}"))?;
    }
    let path = String::from_utf16_lossy(&path_buf).trim_end_matches('\0').to_string();
    let args = String::from_utf16_lossy(&args_buf).trim_end_matches('\0').to_string();
    Ok((path, args))
}

/// The target and arguments of an existing `.lnk`, or `None` when it is not
/// a shortcut COM can read. COM must already be initialized.
fn read_shortcut(lnk: &Path) -> Option<(String, String)> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let persist: IPersistFile = link.cast().ok()?;
        let lnk_w = wide(lnk);
        persist.Load(PCWSTR(lnk_w.as_ptr()), STGM_READ).ok()?;
        read_back(&link).ok()
    }
}

/// Whether `path` is a second game shortcut: it targets one of our runtimes,
/// or the launcher with `--launch-game`. The launcher's own shortcut (no
/// argument) and the canonical file are left alone.
fn is_duplicate(path: &Path, target: &str, args: &str, launcher: &Path, canonical: &Path) -> bool {
    if path == canonical {
        return false;
    }
    let launcher_text = launcher.display().to_string();
    if target.eq_ignore_ascii_case(&launcher_text) {
        return args.split_whitespace().any(|arg| arg == "--launch-game");
    }
    let Some(name) = Path::new(target).file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    crate::larp::is_runtime_name(name)
        || name.eq_ignore_ascii_case("VI Mzz Engine.exe")
        || name.eq_ignore_ascii_case("darner.exe")
}

fn remove_duplicate_game_shortcuts(desktop: &Path, launcher: &Path, canonical: &Path) {
    let Ok(entries) = std::fs::read_dir(desktop) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
        {
            continue;
        }
        if path == canonical {
            continue;
        }
        let Some((target, args)) = read_shortcut(&path) else { continue };
        if is_duplicate(&path, &target, &args, launcher, canonical) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

const LAUNCHER_ID: &str = "com.mzzlabs.vimzzlauncher";
const GAME_ID: &str = "com.mzzlabs.vimzzlauncher.game";
const APP_ID_KEY: windows::Win32::Foundation::PROPERTYKEY = windows::Win32::Foundation::PROPERTYKEY {
    fmtid: windows::core::GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5,
};

pub(crate) fn set_process_identity() {
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    let id: Vec<u16> = LAUNCHER_ID.encode_utf16().chain(Some(0)).collect();
    if let Err(error) = unsafe { SetCurrentProcessExplicitAppUserModelID(windows::core::PCWSTR(id.as_ptr())) } {
        crate::logging::event("shortcuts", "warn", "taskbar_identity_failed", serde_json::json!({"error": error.to_string()}));
    }
}

fn set_identity(store: &windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore, id: &str) -> windows::core::Result<()> {
    use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PROPVARIANT};
    use windows::Win32::System::Variant::VT_LPWSTR;
    use windows::Win32::UI::Shell::SHStrDupW;
    let wide: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
    let mut value = PROPVARIANT::default();
    unsafe {
        let copy = SHStrDupW(windows::core::PCWSTR(wide.as_ptr()))?;
        let data = &mut *value.Anonymous.Anonymous;
        data.vt = VT_LPWSTR;
        data.Anonymous.pwszVal = copy;
        let result = store.SetValue(&APP_ID_KEY, &value);
        let _ = PropVariantClear(&mut value);
        result
    }
}

fn identity_matches(store: &windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore, id: &str) -> bool {
    use windows::Win32::System::Com::{CoTaskMemFree, StructuredStorage::{PropVariantClear, PropVariantToStringAlloc}};
    unsafe {
        let Ok(mut property) = store.GetValue(&APP_ID_KEY) else { return false };
        let same = PropVariantToStringAlloc(&property).is_ok_and(|value| {
            let same = value.to_string().is_ok_and(|text| text == id);
            CoTaskMemFree(Some(value.0.cast()));
            same
        });
        let _ = PropVariantClear(&mut property);
        same
    }
}

pub(crate) fn set_window_identity(hwnd: *mut core::ffi::c_void, game: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
    if let Ok(store) = unsafe { SHGetPropertyStoreForWindow::<IPropertyStore>(HWND(hwnd)) } {
        let id = if game { GAME_ID } else { LAUNCHER_ID };
        if !identity_matches(&store, id) { let _ = set_identity(&store, id); }
    }
}

pub(crate) fn upgrade_desktop_identities() {
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READWRITE};
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    let (Ok(desktop), Ok(exe)) = (desktop_dir(), std::env::current_exe()) else { return };
    let apartment = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    for (name, id) in [("VI Mzz Launcher.lnk", LAUNCHER_ID), ("Grand Theft Auto VI.lnk", GAME_ID)] {
        let path = desktop.join(name);
        let Some((target, args)) = read_shortcut(&path) else { continue };
        if !same_shortcut_target(Path::new(&target), &exe) ||
            (id == GAME_ID && !args.split_whitespace().any(|arg| arg == "--launch-game")) ||
            (id == LAUNCHER_ID && !args.is_empty()) {
            continue;
        }
        let path_w = wide(&path);
        let result = (|| unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let persist: IPersistFile = link.cast()?;
            persist.Load(PCWSTR(path_w.as_ptr()), STGM_READWRITE)?;
            let store: IPropertyStore = link.cast()?;
            if !identity_matches(&store, id) {
                set_identity(&store, id)?;
                store.Commit()?;
                persist.Save(PCWSTR(path_w.as_ptr()), true)?;
            }
            Ok::<_, windows::core::Error>(())
        })();
        if let Err(error) = result {
            crate::logging::event("shortcuts", "warn", "shortcut_identity_failed", serde_json::json!({"shortcut": name, "error": error.to_string()}));
        }
    }
    if apartment.is_ok() { unsafe { CoUninitialize() } }
}

fn save_link(
    target: &Path,
    arguments: &str,
    workdir: &Path,
    icon: &Path,
    description: &str,
    lnk: &Path,
) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    let target_w = wide(target);
    let args_w: Vec<u16> = arguments.encode_utf16().chain(Some(0)).collect();
    let workdir_w = wide(workdir);
    let icon_w = wide(icon);
    let description_w: Vec<u16> = description.encode_utf16().chain(Some(0)).collect();
    let lnk_w = wide(lnk);

    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("création du raccourci : {e}"))?;
        link.SetPath(PCWSTR(target_w.as_ptr()))
            .map_err(|e| format!("cible du raccourci : {e}"))?;
        if !arguments.is_empty() {
            link.SetArguments(PCWSTR(args_w.as_ptr()))
                .map_err(|e| format!("arguments du raccourci : {e}"))?;
        }
        link.SetWorkingDirectory(PCWSTR(workdir_w.as_ptr()))
            .map_err(|e| format!("dossier de travail du raccourci : {e}"))?;
        link.SetIconLocation(PCWSTR(icon_w.as_ptr()), 0)
            .map_err(|e| format!("icône du raccourci : {e}"))?;
        link.SetDescription(PCWSTR(description_w.as_ptr()))
            .map_err(|e| format!("description du raccourci : {e}"))?;
        let store: windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore = link.cast().map_err(|e| e.to_string())?;
        set_identity(&store, if arguments.is_empty() { LAUNCHER_ID } else { GAME_ID }).map_err(|e| e.to_string())?;
        store.Commit().map_err(|e| e.to_string())?;
        let persist: IPersistFile = link.cast().map_err(|e| format!("persistance du raccourci : {e}"))?;
        persist.Save(PCWSTR(lnk_w.as_ptr()), true)
            .map_err(|e| format!("écriture du raccourci : {e}"))?;
    }
    if !lnk.is_file() {
        return Err(format!("Le raccourci n’a pas été créé : {}", lnk.display()));
    }
    Ok(())
}

pub fn create(game_exe: &Path, runtime_exe: &Path, launcher_exe: &Path, game_icon: &Path) -> Result<ShortcutResult, String> {
    let desktop = desktop_dir()?;
    create_in(&desktop, game_exe, runtime_exe, launcher_exe, game_icon)
}

fn create_in(desktop: &Path, game_exe: &Path, runtime_exe: &Path, launcher_exe: &Path, game_icon: &Path) -> Result<ShortcutResult, String> {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

    if !game_exe.is_file() {
        return Err("L’exécutable du jeu est introuvable.".into());
    }
    if !runtime_exe.is_file() {
        return Err("Le renderer stable est introuvable dans le dossier du jeu.".into());
    }
    if !launcher_exe.is_file() {
        return Err("L’exécutable du launcher est introuvable.".into());
    }
    let launcher_dir = launcher_exe.parent().ok_or("Dossier du launcher introuvable.")?;
    let target = launcher_exe;
    let arguments = "--launch-game --background";
    let workdir = launcher_dir;
    let description = "Lancer Grand Theft Auto VI avec le runtime sélectionné";
    let game_lnk = desktop.join("Grand Theft Auto VI.lnk");
    let mut launcher_lnk = desktop.join("VI Mzz Launcher.lnk");

    let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let should_uninitialize = initialized.is_ok()
        || (initialized.0 as u32 != 0x8001_0106); // RPC_E_CHANGED_MODE: COM already initialized

    let result = (|| -> Result<(), String> {
        // A desktop can hold shortcuts written by older versions or by hand.
        // Keep exactly one game entry: overwrite the canonical file and drop
        // the other game shortcuts, never the launcher's own.
        remove_duplicate_game_shortcuts(desktop, launcher_exe, &game_lnk);
        save_link(target, arguments, workdir, game_icon, description, &game_lnk)?;
        if desktop_dir().ok().as_deref() == Some(desktop) {
            if let Some(public) = std::env::var_os("PUBLIC") {
                let shared = PathBuf::from(public).join("Desktop/VI Mzz Launcher.lnk");
                if read_shortcut(&shared).is_some_and(|(path,args)| args.is_empty() && same_shortcut_target(Path::new(&path),launcher_exe)) {
                    launcher_lnk = shared;
                    return Ok(());
                }
            }
        }
        save_link(
            launcher_exe,
            "",
            launcher_dir,
            launcher_exe,
            "VI Mzz Launcher",
            &launcher_lnk,
        )?;
        Ok(())
    })();

    result?;

    // Read both files back: a .lnk on disk is not proof that its target is right.
    let verify_result = (|| -> Result<(), String> { unsafe {
        use windows::core::PCWSTR;
        use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER};
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

        let verify = |lnk: &Path| -> Result<(String, String), String> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("vérification du raccourci : {e}"))?;
            let persist: IPersistFile = link.cast().map_err(|e| e.to_string())?;
            let lnk_w = wide(lnk);
            persist.Load(PCWSTR(lnk_w.as_ptr()), windows::Win32::System::Com::STGM_READ)
                .map_err(|e| format!("ouverture du raccourci : {e}"))?;
            read_back(&link)
        };
        let (game_target, game_args) = verify(&game_lnk)?;
        let (launcher_target, _) = verify(&launcher_lnk)?;
        let expected_target = target.display().to_string();
        if !same_shortcut_target(Path::new(&game_target), target) {
            return Err(format!("Le raccourci du jeu pointe vers « {game_target} » au lieu de « {expected_target} »."));
        }
        if game_args.trim() != arguments.trim() {
            return Err(format!("Le raccourci du jeu a « {game_args} » comme arguments au lieu de « {arguments} »."));
        }
        if !same_shortcut_target(Path::new(&launcher_target), launcher_exe) {
            return Err(format!("Le raccourci du launcher pointe vers « {launcher_target} »."));
        }
        Ok(())
    } })();
    if should_uninitialize {
        unsafe { CoUninitialize() };
    }
    verify_result?;

    Ok(ShortcutResult {
        path: game_lnk.display().to_string(),
        launcher_path: launcher_lnk.display().to_string(),
        icon: game_icon.display().to_string(),
        launcher_icon: launcher_exe.display().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_and_verifies_both_shortcuts() {
        let root = std::env::temp_dir().join(format!("mzz-shortcuts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let desktop = root.join("Desktop");
        std::fs::create_dir_all(&desktop).unwrap();
        let launcher = root.join("vi-mzz-launcher.exe");
        let game = root.join("game_scarlett_master.exe");
        std::fs::write(&launcher, b"stub").unwrap();
        std::fs::write(&game, b"stub").unwrap();
        let runtime = root.join("VI Mzz Engine.exe");
        std::fs::write(&runtime, b"stub").unwrap();
        let result = create_in(&desktop, &game, &runtime, &launcher, &game).unwrap();
        assert!(Path::new(&result.path).is_file());
        assert!(Path::new(&result.launcher_path).is_file());
        use windows::core::PCWSTR;
        use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ};
        use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
            for (file, id) in [(&result.path, GAME_ID), (&result.launcher_path, LAUNCHER_ID)] {
                let shortcut: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                let persist: IPersistFile = shortcut.cast().unwrap();
                let path = wide(Path::new(file));
                persist.Load(PCWSTR(path.as_ptr()), STGM_READ).unwrap();
                let properties: IPropertyStore = shortcut.cast().unwrap();
                assert!(identity_matches(&properties, id));
            }
            CoUninitialize();
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn duplicate_game_shortcuts_are_recognised_but_not_the_launcher_one() {
        let launcher = Path::new(r"C:\Program Files\VI Mzz Launcher\vi-mzz-launcher.exe");
        let canonical = Path::new(r"C:\Users\Example\Desktop\Grand Theft Auto VI.lnk");
        let launcher_text = launcher.display().to_string();
        assert!(is_duplicate(
            Path::new(r"C:\Users\Example\Desktop\Grand Theft Auto VI (2).lnk"),
            &launcher_text,
            "--launch-game",
            launcher,
            canonical
        ));
        assert!(!is_duplicate(
            Path::new(r"C:\Users\Example\Desktop\VI Mzz Launcher.lnk"),
            &launcher_text,
            "",
            launcher,
            canonical
        ));
        assert!(is_duplicate(
            Path::new(r"C:\Users\Example\Desktop\GTA VI.lnk"),
            r"C:\mzz-v2\mzz\bin\Grand Theft Auto VI.exe",
            "",
            launcher,
            canonical
        ));
        assert!(!is_duplicate(canonical, &launcher_text, "--launch-game", launcher, canonical));
    }

    #[test]
    fn the_larp_shortcut_goes_through_the_launcher() {
        let root = std::env::temp_dir().join(format!("mzz-shortcuts-larp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let desktop = root.join("Desktop");
        std::fs::create_dir_all(&desktop).unwrap();
        let launcher = root.join("vi-mzz-launcher.exe");
        let game = root.join("game_scarlett_master.exe");
        std::fs::write(&launcher, b"stub").unwrap();
        std::fs::write(&game, b"stub").unwrap();
        let runtime = root.join("bin").join("larp.exe");
        std::fs::create_dir_all(runtime.parent().unwrap()).unwrap();
        std::fs::write(&runtime, b"stub").unwrap();
        // `create_in` reads both shortcuts back: the target and the arguments
        // are checked there, so a wrong contract fails the test itself.
        let result = create_in(&desktop, &game, &runtime, &launcher, &game).unwrap();
        assert!(Path::new(&result.path).is_file());
        let _ = std::fs::remove_dir_all(&root);
    }
}
