//! NVIDIA DRS association for the actual renderer path.
//! ABI adapted from LarpCity apps/larp/src/nvprofile.rs (GPL-3.0-or-later).

use serde::Serialize;
use std::path::Path;

#[derive(Clone, Debug, Serialize)]
pub struct Association {
    pub executable: String,
    pub profile: Option<String>,
    pub common_profile: Option<String>,
    pub registered_application: Option<String>,
    pub specific_path: bool,
    /// An existing profile holding another `Grand Theft Auto VI.exe` path.
    pub suggested_profile: Option<String>,
    /// The application paths that made the suggestion.
    pub suggested_applications: Vec<String>,
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::{ffi::c_void, mem::{size_of, transmute}, ptr::{null_mut}, sync::Mutex};
    use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

    type Handle = *mut c_void;
    type Unicode = [u16; 2048];
    const NOT_FOUND: i32 = -166;
    const END_ENUMERATION: i32 = -7;
    static WRITE: Mutex<()> = Mutex::new(());

    #[repr(C)]
    struct App {
        version: u32,
        predefined: u32,
        name: Unicode,
        friendly: Unicode,
        launcher: Unicode,
    }

    #[repr(C)]
    struct Profile {
        version: u32,
        name: Unicode,
        gpu_support: u32,
        predefined: u32,
        apps: u32,
        settings: u32,
    }

    const _: () = assert!(size_of::<App>() == 12296);
    const _: () = assert!(size_of::<Profile>() == 4116);

    fn wide(text: &str) -> Result<Unicode, String> {
        let mut out = [0; 2048];
        let value: Vec<_> = text.encode_utf16().collect();
        if value.is_empty() || value.len() >= out.len() || value.contains(&0) {
            return Err("Nom DRS invalide.".into());
        }
        out[..value.len()].copy_from_slice(&value);
        Ok(out)
    }

    fn text(value: &Unicode) -> String {
        String::from_utf16_lossy(&value[..value.iter().position(|&word| word == 0).unwrap_or(value.len())])
    }

    fn result(code: i32, action: &str) -> Result<(), String> {
        if code == 0 { Ok(()) } else { Err(format!("DRS {action} ({code}).")) }
    }

    struct Library(HMODULE);
    impl Drop for Library {
        fn drop(&mut self) {
            // SAFETY: this is the reference obtained by LoadLibraryExW.
            unsafe { FreeLibrary(self.0); }
        }
    }

    type Query = unsafe extern "C" fn(u32) -> *mut c_void;
    type SessionCall = unsafe extern "C" fn(Handle) -> i32;

    struct Drs {
        _library: Library,
        query: Query,
        session: Handle,
        destroy: SessionCall,
    }

    impl Drop for Drs {
        fn drop(&mut self) {
            // SAFETY: the session was created by this copy of NVAPI and is still live.
            unsafe { (self.destroy)(self.session); }
        }
    }

    impl Drs {
        fn open() -> Result<Self, String> {
            // SAFETY: the null-terminated DLL name is loaded only from System32.
            let module = unsafe { LoadLibraryExW(wide("nvapi64.dll")?.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
            if module.is_null() { return Err("Pilote NVIDIA indisponible.".into()); }
            let library = Library(module);
            // SAFETY: the export is NVIDIA's documented QueryInterface entry point.
            let symbol = unsafe { GetProcAddress(module, c"nvapi_QueryInterface".as_ptr().cast()) }
                .ok_or("NvAPI QueryInterface indisponible.")?;
            let query: Query = unsafe { transmute(symbol) };
            let lookup = |id| {
                // SAFETY: the loaded NVAPI library owns the returned entry point.
                let address = unsafe { query(id) };
                if address.is_null() { Err(format!("Interface DRS {id:#x} indisponible.")) }
                else { Ok(address) }
            };
            // SAFETY: these IDs and signatures are the ones from nvapi_interface.h.
            let init: unsafe extern "C" fn() -> i32 = unsafe { transmute(lookup(0x0150_E828)?) };
            let create: unsafe extern "C" fn(*mut Handle) -> i32 = unsafe { transmute(lookup(0x0694_D52E)?) };
            let destroy: SessionCall = unsafe { transmute(lookup(0xDAD9_CFF8)?) };
            let load: SessionCall = unsafe { transmute(lookup(0x375D_BD6B)?) };
            let mut session = null_mut();
            // SAFETY: initialization has no arguments and session is a valid out parameter.
            result(unsafe { init() }, "initialisation")?;
            result(unsafe { create(&mut session) }, "création de session")?;
            let drs = Self { _library: library, query, session, destroy };
            // SAFETY: session was just created, and drs destroys it on failure.
            result(unsafe { load(session) }, "lecture des profils")?;
            Ok(drs)
        }

        fn api(&self, id: u32) -> Result<*mut c_void, String> {
            // SAFETY: _library keeps QueryInterface and the returned functions alive.
            let address = unsafe { (self.query)(id) };
            if address.is_null() { Err(format!("Interface DRS {id:#x} indisponible.")) }
            else { Ok(address) }
        }

        fn application_record(&self, path: &str) -> Result<Option<(Handle, App)>, String> {
            type Find = unsafe extern "C" fn(Handle, *const u16, *mut Handle, *mut App) -> i32;
            // SAFETY: the ID selects FindApplicationByName; the initialized V1 buffer is writable.
            let find: Find = unsafe { transmute(self.api(0xEEE5_66B2)?) };
            let mut app: App = unsafe { std::mem::zeroed() };
            app.version = size_of::<App>() as u32 | (1 << 16);
            let mut profile = null_mut();
            let status = unsafe { find(self.session, wide(path)?.as_ptr(), &mut profile, &mut app) };
            if status == NOT_FOUND { return Ok(None); }
            result(status, "recherche du chemin complet")?;
            Ok(Some((profile, app)))
        }

        fn application(&self, path: &str) -> Result<Option<(Handle, String)>, String> {
            Ok(self.application_record(path)?.map(|(profile, app)| (profile, text(&app.name))))
        }

        fn profile_name(&self, profile: Handle) -> Result<String, String> {
            type Info = unsafe extern "C" fn(Handle, Handle, *mut Profile) -> i32;
            // SAFETY: profile came from this DRS session, and Info accepts the initialized V1 layout.
            let get: Info = unsafe { transmute(self.api(0x61CD_6FD6)?) };
            let mut info: Profile = unsafe { std::mem::zeroed() };
            info.version = size_of::<Profile>() as u32 | (1 << 16);
            result(unsafe { get(self.session, profile, &mut info) }, "identification du profil")?;
            Ok(text(&info.name))
        }

        /// Existing profiles, in the driver's order. Read-only.
        fn profiles(&self) -> Result<Vec<(Handle, String)>, String> {
            type Enum = unsafe extern "C" fn(Handle, u32, *mut Handle) -> i32;
            // SAFETY: the ID selects NvAPI_DRS_EnumProfiles and the out pointer is valid.
            let enumerate: Enum = unsafe { transmute(self.api(0xBC37_1EE0)?) };
            let mut out = Vec::new();
            for index in 0.. {
                let mut profile = null_mut();
                let status = unsafe { enumerate(self.session, index, &mut profile) };
                if status == END_ENUMERATION { break; }
                result(status, "énumération des profils")?;
                out.push((profile, self.profile_name(profile)?));
            }
            Ok(out)
        }

        /// Applications of one profile, in the driver's order. Read-only.
        fn applications(&self, profile: Handle) -> Result<Vec<String>, String> {
            type Enum = unsafe extern "C" fn(Handle, Handle, u32, *mut u32, *mut App) -> i32;
            // SAFETY: the ID selects NvAPI_DRS_EnumApplications and App is the V1 layout.
            let enumerate: Enum = unsafe { transmute(self.api(0x7FA2_173A)?) };
            let mut out = Vec::new();
            for index in 0.. {
                let mut app: App = unsafe { std::mem::zeroed() };
                app.version = size_of::<App>() as u32 | (1 << 16);
                let mut count = 1;
                let status = unsafe { enumerate(self.session, profile, index, &mut count, &mut app) };
                if status == END_ENUMERATION { break; }
                result(status, "énumération des applications")?;
                if count == 0 { break; }
                out.push(text(&app.name));
            }
            Ok(out)
        }
    }

    /// Find the profile that already holds an application with this file name.
    /// It never creates or writes a profile.
    pub fn discover(filename: &str) -> Result<Vec<(String, String)>, String> {
        let drs = Drs::open()?;
        let mut out = Vec::new();
        for (profile, name) in drs.profiles()? {
            for application in drs.applications(profile)? {
                let base = Path::new(&application)
                    .file_name()
                    .and_then(|part| part.to_str())
                    .unwrap_or_default();
                if base.eq_ignore_ascii_case(filename) {
                    out.push((name.clone(), application));
                }
            }
        }
        Ok(out)
    }

    fn path_string(exe: &Path) -> Result<String, String> {
        let path = exe.canonicalize().map_err(|error| error.to_string())?;
        let path = path.to_str().ok_or("Chemin de renderer non Unicode.")?;
        Ok(path.strip_prefix(r"\\?\").unwrap_or(path).to_owned())
    }

    fn same_path(registered: &str, path: &str) -> bool {
        registered.replace('/', "\\").eq_ignore_ascii_case(path)
    }

    pub fn inspect(exe: &Path) -> Result<Association, String> {
        let executable = path_string(exe)?;
        let drs = Drs::open()?;
        let found = drs.application(&executable)?;
        Ok(Association {
            common_profile: super::common(),
            specific_path: found.as_ref().is_some_and(|(_, name)| same_path(name, &executable)),
            profile: found.as_ref().map(|(profile, _)| drs.profile_name(*profile)).transpose()?,
            registered_application: found.map(|(_, app)| app),
            executable,
            suggested_profile: None,
            suggested_applications: Vec::new(),
        })
    }

    pub fn detach(exe: &Path, expected_profile: &str, expected_application: &str, backup: &Path) -> Result<Association, String> {
        use std::os::windows::ffi::OsStrExt;
        let _guard = WRITE.lock().map_err(|_| "Session DRS indisponible.")?;
        let path = path_string(exe)?;
        let drs = Drs::open()?;
        let Some((profile, app)) = drs.application_record(&path)? else { return inspect(exe) };
        let name = text(&app.name);
        if app.predefined != 0 || !drs.profile_name(profile)?.eq_ignore_ascii_case(expected_profile)
            || !name.eq_ignore_ascii_case(expected_application) {
            return Err("L’association NVIDIA a changé ou elle est prédéfinie.".into());
        }
        let uses_name = !same_path(&name, &path);
        if uses_name && !Path::new(&path).file_name().is_some_and(|value| value.eq_ignore_ascii_case(std::ffi::OsStr::new(&name))) {
            return Err("Le pilote a retourné une autre application.".into());
        }
        type SaveFile = unsafe extern "C" fn(Handle, *const u16) -> i32;
        type Delete = unsafe extern "C" fn(Handle, Handle, *const u16) -> i32;
        // SAFETY: the documented functions use the current session and its application handle.
        let export: SaveFile = unsafe { transmute(drs.api(0x2BE2_5DF8)?) };
        let delete: Delete = unsafe { transmute(drs.api(0x2C69_4BC6)?) };
        let save: SessionCall = unsafe { transmute(drs.api(0xFCBC_7E14)?) };
        let backup: Vec<_> = backup.as_os_str().encode_wide().chain(Some(0)).collect();
        result(unsafe { export(drs.session, backup.as_ptr()) }, "export de sauvegarde DRS")?;
        result(unsafe { delete(drs.session, profile, app.name.as_ptr()) }, "retrait de l’association")?;
        result(unsafe { save(drs.session) }, "enregistrement de l’association")?;
        inspect(exe)
    }

    pub fn associate(exe: &Path, desired: &str) -> Result<Association, String> {
        let _guard = WRITE.lock().map_err(|_| "Session DRS indisponible.")?;
        let selected = if desired.trim().is_empty() {
            let found = discover("Grand Theft Auto VI.exe")?;
            found.first().map(|(profile, _)| profile.clone())
                .ok_or("Aucun profil existant ne contient Grand Theft Auto VI.exe.")?
        } else {
            desired.trim().to_owned()
        };
        let desired = selected.as_str();
        let path = path_string(exe)?;
        let drs = Drs::open()?;
        if let Some((profile, _)) = drs.application(&path)? {
            if drs.profile_name(profile)?.eq_ignore_ascii_case(desired) { return inspect(exe); }
            return Err("Un profil NVIDIA est déjà associé à ce renderer.".into());
        }
        type FindProfile = unsafe extern "C" fn(Handle, *const u16, *mut Handle) -> i32;
        type Global = unsafe extern "C" fn(Handle, *mut Handle) -> i32;
        type AddApp = unsafe extern "C" fn(Handle, Handle, *mut App) -> i32;
        // SAFETY: these are the documented DRS calls for this session and its handles.
        let find: FindProfile = unsafe { transmute(drs.api(0x7E4A_9A0B)?) };
        let get_global: Global = unsafe { transmute(drs.api(0x617B_FF9F)?) };
        let add: AddApp = unsafe { transmute(drs.api(0x4347_A9DE)?) };
        let save: SessionCall = unsafe { transmute(drs.api(0xFCBC_7E14)?) };
        let mut profile = null_mut();
        let mut global = null_mut();
        result(unsafe { find(drs.session, wide(desired)?.as_ptr(), &mut profile) }, "recherche du profil cible")?;
        result(unsafe { get_global(drs.session, &mut global) }, "identification du profil global")?;
        if profile == global { return Err("Choisis un profil NVIDIA d’application.".into()); }
        let mut app: App = unsafe { std::mem::zeroed() };
        app.version = size_of::<App>() as u32 | (1 << 16);
        app.name = wide(&path)?;
        result(unsafe { add(drs.session, profile, &mut app) }, "ajout de l’application")?;
        let Some((registered_profile, registered)) = drs.application(&path)? else {
            return Err("DRS n’a pas reconnu l’association dans la transaction.".into());
        };
        if registered_profile != profile || !same_path(&registered, &path) {
            return Err("Le pilote ne confirme pas une association au chemin complet. Transaction annulée.".into());
        }
        result(unsafe { save(drs.session) }, "enregistrement de l’association")?;
        inspect(exe)
    }
}

#[tauri::command(async)]
pub fn runtime_nvidia_profile() -> Result<Association, String> {
    let settings = crate::load_settings();
    inspect_selected(&settings)
}

fn common_file() -> std::path::PathBuf {
    crate::local_root().join("nvidia-common.txt")
}

fn common() -> Option<String> {
    let name = std::fs::read_to_string(common_file()).ok()?.trim().to_owned();
    (!name.is_empty() && !name.contains(['\n','\r'])).then_some(name)
}

// Only called after validation of the managed renderer and its digest.
// Never replace a different application profile or change driver-wide settings.
pub(crate) fn sync_managed(exe: &Path) -> Result<(), String> {
    #[cfg(windows)]
    if let Some(desired) = common() {
        let current = platform::inspect(exe)?;
        if let Some(actual) = current.profile {
            if actual.eq_ignore_ascii_case(&desired) { return Ok(()); }
            return Err(format!("Association NVIDIA préservée ({actual}), profil commun demandé ({desired})."));
        }
        let linked = platform::associate(exe, &desired)?;
        if !linked.profile.is_some_and(|p| p.eq_ignore_ascii_case(&desired)) {
            return Err("Association NVIDIA non confirmée.".into());
        }
    }
    Ok(())
}

pub fn inspect_selected(settings: &crate::Settings) -> Result<Association, String> {
    #[cfg(windows)]
    {
        let mut association = platform::inspect(Path::new(&settings.runtime_path))?;
        if association.profile.is_none() {
            if let Ok(found) = platform::discover("Grand Theft Auto VI.exe") {
                association.suggested_profile = found.first().map(|(profile, _)| profile.clone());
                association.suggested_applications = found.into_iter().map(|(_, app)| app).collect();
            }
        }
        Ok(association)
    }
    #[cfg(not(windows))]
    { let _ = settings; Err("NVIDIA DRS est disponible sous Windows.".into()) }
}

#[tauri::command(async)]
pub fn runtime_associate_nvidia(profile: String) -> Result<Association, String> {
    let _guard = crate::data_library::lock_idle()?;
    let settings = crate::load_settings();
    let exe = Path::new(&settings.runtime_path);
    let sha = crate::hash_file(exe);
    if sha.is_empty() || !sha.eq_ignore_ascii_case(&settings.runtime_sha)
        || crate::runtime_manager::verify_launch(&crate::app_paths(), exe, &sha)?.is_none() {
        return Err("Sélectionne un runtime importé et vérifié avant d’associer un profil.".into());
    }
    #[cfg(windows)]
    {
        let mut linked = platform::associate(exe, profile.trim())?;
        let name = linked.profile.as_deref().filter(|v| !v.trim().is_empty())
            .ok_or("Association non confirmée par le pilote.")?;
        crate::atomic_write(&common_file(), name.as_bytes())?;
        linked.common_profile = Some(name.to_string());
        Ok(linked)
    }
    #[cfg(not(windows))]
    { let _ = profile; Err("NVIDIA DRS est disponible sous Windows.".into()) }
}

#[cfg(test)]
mod rev2_association_report {
    #[test]
    #[ignore = "requires a Windows NVIDIA test machine and a renderer path"]
    fn report_current_renderer_association() {
        let settings = crate::Settings {
            runtime_path: std::env::var("MZZ_TEST_RENDERER").expect("set MZZ_TEST_RENDERER"),
            ..Default::default()
        };
        let report = match super::inspect_selected(&settings) {
            Ok(a) => format!(
                "NVIDIA executable={} profile={:?} registered={:?} specific_path={}",
                a.executable, a.profile, a.registered_application, a.specific_path
            ),
            Err(e) => format!("NVIDIA inspect error: {e}"),
        };
        println!("{report}");
        let discovered = super::platform::discover("Grand Theft Auto VI.exe").unwrap_or_default();
        println!("{discovered:#?}");
    }
}

#[cfg(windows)]
#[tauri::command(async)]
pub fn runtime_detach_nvidia(profile: String, application: String) -> Result<Association, String> {
    let _guard = crate::data_library::lock_idle()?;
    let settings = crate::load_settings();
    let dir = crate::app_paths().backups_dir.join("nvidia");
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let backup = dir.join(format!("drs-{}.txt", crate::launcher_state::now_iso().replace(':', "-")));
    let mut result = platform::detach(Path::new(&settings.runtime_path), &profile, &application, &backup)?;
    crate::atomic_write(&common_file(), b"")?;
    result.common_profile = None;
    Ok(result)
}

#[cfg(not(windows))]
#[tauri::command(async)]
pub fn runtime_detach_nvidia(profile: String, application: String) -> Result<Association, String> {
    let _ = (profile, application);
    Err("NVIDIA DRS est disponible uniquement sous Windows.".into())
}
