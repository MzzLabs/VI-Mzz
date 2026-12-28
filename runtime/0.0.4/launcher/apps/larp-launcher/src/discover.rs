use super::*;
use larp_settings::{Catalog, Conflicts, Manifest, Preset, legacy};
use sha2::{Digest, Sha256};
fn is_runtime_exe(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("larp")
}

fn is_target_exe(p: &Path) -> bool {
    p.is_absolute()
        && clean(p).is_ok()
        && p.is_file()
        && p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
        && p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| !is_runtime_exe(n))
}

fn manifest_text(dir: &Path) -> Option<String> {
    let config = dir.join("MicrosoftGame.config");
    let raw = read(&config, 256 << 10).ok()?;
    let text = String::from_utf8_lossy(&raw);
    static COMMENTS: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"(?s)<!--.*?(?:-->|$)").unwrap());
    Some(COMMENTS.replace_all(&text, "").into_owned())
}

fn manifest_executable(dir: &Path) -> Option<PathBuf> {
    let text = manifest_text(dir)?;
    let re = regex::Regex::new(r#"(?i)<Executable\b[^>]*\bName\s*=\s*"([^"]+\.exe)""#).ok()?;
    for cap in re.captures_iter(&text) {
        let rel = Path::new(cap[1].trim());
        if let Ok(candidate) = inside(dir, rel)
            && is_target_exe(&candidate)
        {
            return Some(candidate);
        }
    }
    None
}

pub fn resolve_executable(path: &Path) -> Option<PathBuf> {
    if !path.is_absolute() || clean(path).is_err() {
        return None;
    }
    if is_target_exe(path) {
        return Some(path.to_path_buf());
    }
    if !path.is_dir() {
        return None;
    }
    if let Some(exe) = manifest_executable(path) {
        return Some(exe);
    }
    let mut found = Vec::new();
    for entry in fs::read_dir(path).ok()?.flatten() {
        let p = entry.path();
        if is_target_exe(&p) {
            found.push(p);
        }
    }
    (found.len() == 1).then(|| found.pop().unwrap())
}
pub fn steam_roots() -> Vec<PathBuf> {
    let mut roots = vec![];
    #[cfg(windows)]
    unsafe {
        use windows::{Win32::System::Registry::*, core::w};
        let mut buf = [0u16; 32768];
        let mut size = std::mem::size_of_val(&buf) as u32;
        if RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Valve\\Steam"),
            w!("SteamPath"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .is_ok()
        {
            roots.push(PathBuf::from(String::from_utf16_lossy(
                &buf[..(size as usize / 2).saturating_sub(1)],
            )))
        }
    }
    #[cfg(not(windows))]
    if let Some(home) = std::env::var_os("HOME") {
        for sub in [
            ".local/share/Steam",
            ".steam/steam",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        ] {
            roots.push(PathBuf::from(&home).join(sub))
        }
    }
    roots.retain(|p| p.is_dir());
    roots
}
fn hints(root: &Path) -> Vec<PathBuf> {
    let mut candidates = vec![];
    for base in [root, root.parent().unwrap_or(root)] {
        if let Ok(b) = read(&base.join("game-dir.txt"), 65536)
            && let Some(line) = b.split(|b| matches!(b, 10 | 13)).next()
            && let Ok(t) = std::str::from_utf8(line)
        {
            let p = PathBuf::from(t.trim_start_matches('\u{feff}').trim().trim_matches('"'));
            if p.is_absolute() {
                candidates.push(p)
            }
        }
    }
    candidates
}

pub fn game(root: &Path, _steam: &[PathBuf]) -> Option<PathBuf> {
    let mut candidates = hints(root);
    candidates.push(root.into());
    candidates.into_iter().find_map(|p| resolve_executable(&p))
}

pub(crate) fn valid_title_id(id: &str) -> bool {
    id.len() == 8 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn title_id(root: &Path, game_dir: Option<&Path>) -> String {
    let hint = game_dir
        .map(Path::to_owned)
        .or_else(|| hints(root).into_iter().find(|p| p.exists()));
    let path = hint.as_deref().unwrap_or(root);
    let dir = if path.is_file() {
        path.parent().unwrap_or(root)
    } else {
        path
    };
    if let Some(text) = manifest_text(dir)
        && let Some(id) = regex::Regex::new(r"(?i)<TitleId>\s*([0-9a-f]{8})\s*</TitleId>")
            .unwrap()
            .captures(&text)
    {
        return id[1].to_ascii_uppercase();
    }
    inside(root, Path::new("data"))
        .ok()
        .and_then(|data| fs::read_dir(data).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            (valid_title_id(&name) && entry.file_type().ok()?.is_dir()).then_some(name)
        })
        .min()
        .map(|id| id.to_ascii_uppercase())
        .unwrap_or_else(|| "00000000".into())
}

pub fn settings_rel(title_id: &str) -> String {
    format!("data/{title_id}/settings.ini")
}

pub fn profile_applied_rel(title_id: &str) -> String {
    format!("data/{title_id}/profile-applied.txt")
}

pub fn saves_rel(title_id: &str) -> String {
    format!("data/{title_id}/saves/0009000000000001")
}

pub fn scid(title_id: &str) -> String {
    format!(
        "00000000-0000-0000-0000-{:0>12}",
        title_id.to_ascii_lowercase()
    )
}

pub fn sha(p: &Path) -> Result<String> {
    clean(p)?;
    ensure!(p.is_file());
    let mut f = fs::File::open(p)?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h)?;
    Ok(format!("{:x}", h.finalize()))
}
#[derive(Debug, Default, serde::Serialize, serde::Deserialize, Clone)]
pub struct Hardware {
    #[serde(default)]
    pub ram_mib: u64,
    pub gpu: Option<String>,
    pub vendor: Option<u32>,
    pub dedicated_mib: Option<usize>,
    pub monitor: Option<String>,
    pub refresh: Option<u32>,
    pub resolution: Option<String>,
}
fn memory_mib() -> u64 {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    sys.total_memory() >> 20
}
#[cfg(windows)]
pub fn hardware() -> Hardware {
    use windows::Win32::Graphics::{Dxgi::*, Gdi::*};
    fn name(w: &[u16]) -> String {
        String::from_utf16_lossy(&w[..w.iter().position(|x| *x == 0).unwrap_or(w.len())])
    }
    let mut hw = Hardware {
        ram_mib: memory_mib(),
        ..Default::default()
    };
    unsafe {
        if let Ok(f) = CreateDXGIFactory1::<IDXGIFactory6>() {
            if let Ok(a) = f.EnumAdapterByGpuPreference::<IDXGIAdapter1>(
                0,
                DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
            ) && let Ok(d) = a.GetDesc1()
                && d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0
            {
                hw.gpu = Some(name(&d.Description));
                hw.vendor = Some(d.VendorId);
                hw.dedicated_mib = Some(d.DedicatedVideoMemory >> 20)
            }
            for i in 0..16 {
                let Ok(a) = f.EnumAdapters1(i) else { break };
                for j in 0..16 {
                    let Ok(o) = a.EnumOutputs(j) else { break };
                    if let Ok(d) = o.GetDesc()
                        && d.AttachedToDesktop.as_bool()
                        && d.DesktopCoordinates.left == 0
                        && d.DesktopCoordinates.top == 0
                    {
                        hw.monitor = Some(name(&d.DeviceName));
                        let mut mode = DEVMODEW {
                            dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                            ..Default::default()
                        };
                        if EnumDisplaySettingsW(
                            windows::core::PCWSTR(d.DeviceName.as_ptr()),
                            ENUM_CURRENT_SETTINGS,
                            &mut mode,
                        )
                        .as_bool()
                            && mode.dmDisplayFrequency > 1
                        {
                            hw.resolution =
                                Some(format!("{}x{}", mode.dmPelsWidth, mode.dmPelsHeight));
                            hw.refresh = Some(mode.dmDisplayFrequency)
                        }
                        return hw;
                    }
                }
            }
        }
    }
    hw
}
#[cfg(not(windows))]
pub fn hardware() -> Hardware {
    let mut h = Hardware {
        ram_mib: memory_mib(),
        ..Default::default()
    };
    for i in 0..16 {
        let d = PathBuf::from(format!("/sys/class/drm/card{i}/device"));
        if let Ok(s) = fs::read_to_string(d.join("vendor")) {
            let mib = fs::read_to_string(d.join("mem_info_vram_total"))
                .ok()
                .and_then(|v| v.trim().parse::<usize>().ok())
                .map(|b| b >> 20);
            if h.vendor.is_none() || mib > h.dedicated_mib {
                h.vendor = u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok();
                h.dedicated_mib = mib;
                h.gpu = fs::read_to_string(d.join("product_name"))
                    .ok()
                    .map(|s| s.trim().to_owned())
            }
        }
    }
    if let Ok(nodes) = fs::read_dir("/sys/class/drm") {
        for n in nodes.flatten() {
            if fs::read_to_string(n.path().join("status")).is_ok_and(|v| v.trim() == "connected") {
                h.monitor = Some(n.file_name().to_string_lossy().into_owned());
                break;
            }
        }
    }
    h
}
#[derive(Debug, PartialEq)]
struct MetadataStamp {
    id: (u64, u64),
    size: u64,
    modified: std::time::SystemTime,
}
fn stamp(path: &Path) -> Result<Option<MetadataStamp>> {
    clean(path)?;
    if !path.try_exists()? {
        return Ok(None);
    }
    let md = path.metadata()?;
    #[cfg(unix)]
    let id = {
        use std::os::unix::fs::MetadataExt;
        (md.dev(), md.ino())
    };
    #[cfg(windows)]
    let id = {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::{Foundation::HANDLE, Storage::FileSystem::*};
        let f = fs::File::open(path)?;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        unsafe {
            GetFileInformationByHandle(HANDLE(f.as_raw_handle()), &mut info)?;
        }
        (
            info.dwVolumeSerialNumber as u64,
            ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64,
        )
    };
    Ok(Some(MetadataStamp {
        id,
        size: md.len(),
        modified: md.modified()?,
    }))
}
#[derive(Default)]
pub struct InstallStamp(Vec<(PathBuf, Option<MetadataStamp>)>);
impl InstallStamp {
    fn capture(root: &Path, files: &Map<String>, extra: &[&str]) -> Result<Self> {
        let mut paths = std::collections::BTreeSet::new();
        for name in files
            .keys()
            .map(String::as_str)
            .chain(extra.iter().copied())
        {
            paths.insert(inside(root, Path::new(name))?);
        }
        let mut files = Vec::new();
        for p in paths {
            files.push((p.clone(), stamp(&p)?));
        }
        Ok(Self(files))
    }
    pub fn unchanged(&self) -> Result<bool> {
        for (p, old) in &self.0 {
            if stamp(p)? != *old {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
pub struct Release {
    pub stamp: InstallStamp,
    pub image: Option<fs::File>,
    pub profile_image: Option<fs::File>,
    pub exe: PathBuf,
    pub hash: String,
    pub version: String,
    pub catalog: Catalog,
    pub rules: Conflicts,
    pub paths: Map<String>,
    pub console: String,
    pub legacy: bool,
}
pub enum Inventory {
    Verified(Box<Release>),
    ReadOnly(String),
}
pub fn discover(root: &Path) -> Inventory {
    match verify(root) {
        Ok(v) => Inventory::Verified(Box::new(v)),
        Err(e) => Inventory::ReadOnly(format!("{e:#}")),
    }
}
fn zen() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        let cpu = std::arch::x86_64::__cpuid(1);
        (cpu.eax >> 8) & 15 == 15
            && (cpu.eax >> 20) & 255 == 11
            && std::is_x86_feature_detected!("avx512f")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}
fn prefer_zen(ini: &Map<String>, process: Option<String>, detected: bool) -> bool {
    match ini
        .get("LARP_CPU_VARIANT")
        .cloned()
        .or(process)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "x86-64-v3" | "alderlake" => false,
        "znver5" => true,
        _ => detected,
    }
}
fn optimized(root: &Path) -> Result<bool> {
    Ok(prefer_zen(
        &frontier::env_file(root).context("Cannot read env.ini")?,
        std::env::var("LARP_CPU_VARIANT").ok(),
        zen(),
    ))
}
pub fn verify(root: &Path) -> Result<Release> {
    let mut r = verify_for_launch(root)?;
    r.image.take();
    r.profile_image.take();
    Ok(r)
}
pub(crate) fn verify_for_launch(root: &Path) -> Result<Release> {
    let base = resolved_root(root)?;
    let root = base.as_path();
    inside(root, Path::new("bin"))?;
    let manifest = root.join("launcher-manifest.json");
    if manifest.try_exists()? {
        let key =
            option_env!("LARP_RELEASE_KEY_HEX").context("no production release key configured")?;
        ensure!(larp_settings::hash(key));
        let mut pin = [0u8; 32];
        for (i, k) in pin.iter_mut().enumerate() {
            *k = u8::from_str_radix(&key[2 * i..2 * i + 2], 16)?
        }
        return verify_signed(root, &pin);
    }
    let v: serde_json::Value = parse(
        &read(&root.join("bin/version.json"), 4096).context("Cannot read bin/version.json")?,
    )?;
    let version = v["version"].as_str().context("missing version")?;
    let l = legacy::load_for(version)?;
    let optimized = optimized(root)? && root.join("bin/larp-znver5.exe").is_file();
    let leaf = if optimized {
        "larp-znver5.exe"
    } else {
        "larp.exe"
    };
    let exe = root.join("bin").join(leaf);
    let stamp = InstallStamp::capture(
        root,
        &l.index.files,
        &[
            "launcher-manifest.json",
            "bin/version.json",
            "bin/larp-znver5.exe",
            "env.ini",
        ],
    )?;
    let hash = l.index.files[&format!("bin/{leaf}")].clone();
    let image = Some(pinned(&exe, &hash).with_context(|| format!("Cannot verify bin/{leaf}"))?);
    ensure!(
        legacy::identify(version, leaf, &hash).is_some(),
        "unrecognized executable"
    );
    let mut profile_image = None;
    for (path, expected) in &l.index.files {
        if root.join(path) == exe
            || path.starts_with("bin/streamline/")
            || path.ends_with("-znver5.exe")
        {
            continue;
        }
        if path == "bin/larp.exe" {
            profile_image = Some(pinned(&root.join(path), expected)?);
        } else {
            ensure!(&sha(&root.join(path))? == expected, "changed {path}")
        }
    }
    ensure!(stamp.unchanged()?, "Build changed during verification");
    Ok(Release {
        stamp,
        image,
        profile_image,
        exe,
        hash,
        version: version.into(),
        catalog: l.catalog,
        rules: l.rules,
        paths: l.plan.paths,
        console: "series-x".into(),
        legacy: true,
    })
}
pub fn verify_signed(root: &Path, pin: &[u8; 32]) -> Result<Release> {
    let m = Manifest::signed(
        &read(&root.join("launcher-manifest.json"), 4 << 20)?,
        &read(&root.join("launcher-manifest.json.sig"), 64)?,
        pin,
        &["run-v1"],
    )?;
    ensure!(
        legacy::canonical(&m.release) == legacy::V06,
        legacy::REQUIREMENT
    );
    let stamp = InstallStamp::capture(
        root,
        &m.files,
        &[
            "launcher-manifest.json",
            "launcher-manifest.json.sig",
            "env.ini",
        ],
    )?;
    let variant = if optimized(root)? && m.binaries.contains_key("znver5") {
        "znver5"
    } else {
        "x86-64-v3"
    };
    let b = m.binaries.get(variant).context("unsupported CPU")?;
    ensure!(
        m.files.get(&b.path) == Some(&b.sha256),
        "missing binary pin"
    );
    let image = Some(pinned(&inside(root, Path::new(&b.path))?, &b.sha256)?);
    for (p, h) in &m.files {
        if p != &b.path {
            ensure!(sha(&inside(root, Path::new(p))?)? == *h, "changed {p}")
        }
    }
    let sidecar = |s: &str| read(&inside(root, Path::new(s))?, 4 << 20);
    let catalog: Catalog = parse(&sidecar(&m.catalog.schema)?)?;
    let rules: Conflicts = parse(&sidecar(&m.catalog.conflicts)?)?;
    ensure!(catalog.release == m.release && catalog.commit == m.commit);
    catalog.validate()?;
    catalog.rules(&rules)?;
    for p in m.catalog.presets {
        catalog.preset(&parse::<Preset>(&sidecar(&p)?)?)?
    }
    ensure!(stamp.unchanged()?, "Build changed during verification");
    let mut paths = legacy::load()?.plan.paths;
    paths.remove("LARP_SCREENSHOTS");
    paths.insert("LARP_DATA_DIR".into(), m.paths.data);
    paths.insert("LARP_CACHE_DIR".into(), m.paths.cache_default);
    Ok(Release {
        stamp,
        image,
        profile_image: None,
        exe: root.join(&b.path),
        hash: b.sha256.clone(),
        version: m.release,
        catalog,
        rules,
        paths,
        console: m.launch.console,
        legacy: false,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn title_manifest_beats_existing_data_and_accepts_exe_hints() -> Result<()> {
        let d = tempfile::tempdir()?;
        let root = d.path().join("install");
        let game = d.path().join("title");
        fs::create_dir_all(root.join("data/1234ABCD"))?;
        fs::create_dir(&game)?;
        let exe = game.join("title.exe");
        fs::write(&exe, [])?;
        let config = game.join("MicrosoftGame.config");
        fs::write(&config, "<Game><TitleId>1a2b3c4d</TitleId></Game>")?;
        assert_eq!(title_id(&root, Some(&game)), "1A2B3C4D");
        fs::write(
            d.path().join("game-dir.txt"),
            exe.to_string_lossy().as_bytes(),
        )?;
        assert_eq!(title_id(&root, None), "1A2B3C4D");
        fs::write(&config, "<TITLEID>  abcd1234\n</titleid>")?;
        fs::write(root.join("game-dir.txt"), game.to_string_lossy().as_bytes())?;
        assert_eq!(title_id(&root, None), "ABCD1234");
        fs::write(config, "<TitleId>123456789</TitleId>")?;
        assert_eq!(title_id(&root, Some(&exe)), "1234ABCD");
        Ok(())
    }

    #[test]
    fn data_fallback_only_considers_eight_hex_directories() -> Result<()> {
        let d = tempfile::tempdir()?;
        let data = d.path().join("data");
        for name in ["cache", "logs", "1234567", "123456789", "GGGGGGGG"] {
            fs::create_dir_all(data.join(name))?;
        }
        fs::write(data.join("00000001"), [])?;
        assert_eq!(title_id(d.path(), None), "00000000");
        fs::create_dir(data.join("deadbeef"))?;
        assert_eq!(title_id(d.path(), None), "DEADBEEF");
        fs::create_dir(data.join("1234abcd"))?;
        assert_eq!(title_id(d.path(), None), "1234ABCD");
        Ok(())
    }

    #[test]
    fn target_selection() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        let dir = r.join("gdk-title");
        let exe = dir.join("title.exe");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&exe, b"x").unwrap();
        fs::write(r.join("game-dir.txt"), exe.to_string_lossy().as_bytes()).unwrap();
        assert_eq!(game(r, &[]), Some(exe.clone()));

        fs::write(dir.join("LarpHelper.exe"), []).unwrap();
        assert_eq!(resolve_executable(&dir), Some(exe.clone()));
        fs::write(dir.join("helper.exe"), b"y").unwrap();
        assert_eq!(resolve_executable(&dir), None);
        fs::write(
            dir.join("MicrosoftGame.config"),
            r#"<Game><ExecutableList><Executable Name="title.exe"/></ExecutableList></Game>"#,
        )
        .unwrap();
        fs::write(r.join("game-dir.txt"), dir.to_string_lossy().as_bytes()).unwrap();
        assert_eq!(game(r, &[]), Some(exe));
    }
    #[test]
    fn old_runtime_is_rejected_before_binary_selection() -> Result<()> {
        let d = tempfile::tempdir()?;
        fs::create_dir(d.path().join("bin"))?;
        fs::write(
            d.path().join("bin/version.json"),
            br#"{"version":"v0.5.3"}"#,
        )?;
        let Inventory::ReadOnly(reason) = discover(d.path()) else {
            panic!("unsupported runtime accepted")
        };
        assert!(
            reason.contains("requires a v0.6.0 runtime install"),
            "{reason}"
        );
        Ok(())
    }
    #[test]
    fn first_line_and_uncommented_manifest_entries_win() -> Result<()> {
        let d = tempfile::tempdir()?;
        let root = d.path();
        let dir = root.join("content");
        fs::create_dir(&dir)?;
        fs::write(dir.join("title.exe"), [])?;
        fs::write(dir.join("helper.exe"), [])?;
        fs::write(
            dir.join("MicrosoftGame.config"),
            r#"<Game><!-- <TitleId>87654321</TitleId>
            <Executable Name="helper.exe"/> --><TitleId>1234abcd</TitleId><Executable Name="title.exe"/></Game>"#,
        )?;
        fs::write(
            root.join("game-dir.txt"),
            format!("\u{feff}\"{}\"\r\nignored", dir.display()),
        )?;
        assert_eq!(title_id(root, None), "1234ABCD");
        assert_eq!(game(root, &[]), Some(dir.join("title.exe")));
        Ok(())
    }
    #[test]
    fn fork_readonly() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        fs::create_dir(r.join("bin")).unwrap();
        fs::write(r.join("bin/version.json"), br#"{"version":"v0.5.1"}"#).unwrap();
        fs::write(r.join("bin/larp.exe"), b"fork").unwrap();
        assert!(matches!(discover(r), Inventory::ReadOnly(_)));
        assert!(!r.join("logs").exists());
    }
}

#[test]
fn cpu_precedence() {
    let mut ini = Map::new();
    assert!(prefer_zen(&ini, None, true));
    assert!(!prefer_zen(&ini, Some("x86-64-v3".into()), true));
    ini.insert("LARP_CPU_VARIANT".into(), "znver5".into());
    assert!(prefer_zen(&ini, Some("x86-64-v3".into()), false));
}
