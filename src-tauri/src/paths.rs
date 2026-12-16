//! Canonical paths for the launcher.
//!
//! One place decides where the binaries, settings, profiles, caches, logs,
//! runtimes and downloads live. The portable mode stays only for development
//! and recovery; an installed launcher never writes next to its executable.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct AppPaths {
    pub install_dir: PathBuf,
    pub data_root: PathBuf,
    pub config_dir: PathBuf,
    pub profiles_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub downloads_dir: PathBuf,
    pub updates_dir: PathBuf,
    pub runtimes_dir: PathBuf,
    pub caches_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub game_data_dir: PathBuf,
    pub documents_dir: PathBuf,
    pub machine_root: PathBuf,
    pub portable: bool,
}

impl AppPaths {
    /// Resolve from the running executable. `MZZ_TEST_DATA_ROOT` isolates tests
    /// and dry runs; `portable.txt` is the explicit development/recovery mode.
    pub fn from_current_exe() -> Self {
        let install = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        Self::from_install_dir(&install)
    }

    pub fn from_install_dir(install_dir: &Path) -> Self {
        let portable = install_dir.join("portable.txt").is_file()
            || std::env::var_os("MZZ_PORTABLE").is_some_and(|v| v == "1");
        let data_root = if let Some(root) = std::env::var_os("MZZ_TEST_DATA_ROOT").filter(|v| !v.is_empty()) {
            PathBuf::from(root)
        } else if let Some(root) = option_env!("MZZ_DEV_DATA_ROOT") {
            PathBuf::from(root)
        } else if portable {
            install_dir.to_path_buf()
        } else {
            local_app_data()
                .unwrap_or_else(|| install_dir.to_path_buf())
                .join("MzzLabs")
                .join("VI Mzz Launcher")
        };
        Self::from_parts(install_dir, data_root, portable)
    }

    /// Pure constructor used by tests and by the migration preview.
    pub fn from_parts(install_dir: &Path, data_root: PathBuf, portable: bool) -> Self {
        let config_dir = data_root.clone();
        Self {
            install_dir: install_dir.to_path_buf(),
            profiles_dir: config_dir.join("profiles"),
            logs_dir: data_root.join("logs"),
            downloads_dir: data_root.join("downloads"),
            updates_dir: data_root.join("updates"),
            runtimes_dir: data_root.join("runtimes"),
            caches_dir: data_root.join("runtime-caches"),
            backups_dir: data_root.join("backups"),
            game_data_dir: data_root.join("data"),
            documents_dir: documents_dir().unwrap_or_else(|| data_root.join("exports")),
            machine_root: program_data()
                .unwrap_or_else(|| data_root.clone())
                .join("MzzLabs")
                .join("VI Mzz Launcher"),
            config_dir,
            data_root,
            portable,
        }
    }

    pub fn settings_path(&self) -> PathBuf {
        self.config_dir.join("settings.json")
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for dir in [
            &self.data_root,
            &self.config_dir,
            &self.profiles_dir,
            &self.logs_dir,
            &self.downloads_dir,
            &self.updates_dir,
            &self.runtimes_dir,
            &self.caches_dir,
            &self.backups_dir,
            &self.game_data_dir,
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    pub fn is_under_install(&self, path: &Path) -> bool {
        let Ok(path) = path.canonicalize() else { return false };
        let Ok(root) = self.install_dir.canonicalize() else { return false };
        path.starts_with(root)
    }
}

#[cfg(windows)]
fn known_folder(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::SHGetKnownFolderPath;

    let mut raw: *mut u16 = std::ptr::null_mut();
    let hr = unsafe { SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut raw) };
    if hr < 0 || raw.is_null() {
        return None;
    }
    let len = unsafe { (0..).take_while(|&i| *raw.add(i) != 0).count() };
    let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(raw, len) });
    unsafe { CoTaskMemFree(raw as *mut _) };
    Some(PathBuf::from(text))
}

#[cfg(windows)]
pub fn local_app_data() -> Option<PathBuf> {
    known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_LocalAppData)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
}

#[cfg(windows)]
pub fn program_data() -> Option<PathBuf> {
    known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_ProgramData)
        .or_else(|| std::env::var_os("PROGRAMDATA").map(PathBuf::from))
}

#[cfg(windows)]
pub fn documents_dir() -> Option<PathBuf> {
    known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_Documents)
        .or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Documents")))
}

#[cfg(not(windows))]
pub fn local_app_data() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
}

#[cfg(not(windows))]
pub fn program_data() -> Option<PathBuf> {
    Some(PathBuf::from("/var/lib"))
}

#[cfg(not(windows))]
pub fn documents_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|p| PathBuf::from(p).join("Documents"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_layout_keeps_everything_under_the_exe() {
        let root = PathBuf::from(r"C:\dev\VI Mzz Launcher");
        let paths = AppPaths::from_parts(&root, root.clone(), true);
        assert!(paths.portable);
        assert_eq!(paths.settings_path(), root.join("settings.json"));
        assert_eq!(paths.caches_dir, root.join("runtime-caches"));
        assert_eq!(paths.game_data_dir, root.join("data"));
    }

    #[test]
    fn installed_layout_separates_binaries_from_user_data() {
        let install = PathBuf::from(r"C:\Program Files\MzzLabs\VI Mzz Launcher");
        let data = PathBuf::from(r"C:\Users\mzz\AppData\Local\MzzLabs\VI Mzz Launcher");
        let paths = AppPaths::from_parts(&install, data.clone(), false);
        assert!(!paths.portable);
        assert_eq!(paths.install_dir, install);
        assert_eq!(paths.logs_dir, data.join("logs"));
        assert_eq!(paths.profiles_dir, data.join("profiles"));
        assert!(!paths.portable);
    }
}
