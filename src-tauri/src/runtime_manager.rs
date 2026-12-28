//! Managed runtime store: versioned folders, manifest validation, activation
//! pointers and rollback. The official runtime remains usable in place.

use crate::archive;
use crate::paths::AppPaths;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const VODKA_VERSION: &str = "0.7.1";
const VODKA_SHA: &str = "6a71a72e4ff896dda4811592e2cf4f1107b3929305f9e206e0d177a18bf158ff";
const VODKA_URL: &str = "https://github.com/skuza-oss/vodka/releases/download/v0.7.1/vodka-win64.zip";
const VODKA_RENDERER: &str = "bin/Grand Theft Auto VI.exe";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RuntimeManifest {
    #[serde(default)] pub schema: u32,
    #[serde(default)] pub name: String,
    #[serde(default)] pub version: String,
    /// The revision of this package (`rev.1`, `rev.2`): shown beside the
    /// version, never used as the package's version.
    #[serde(default)] pub correctif: String,
    /// The build the package declares (`mzz-0.0.1-rev2-vodka072`): kept
    /// whole for receipts, shortened by [`RuntimeManifest::display_build`]
    /// for the interface.
    #[serde(default)] pub build_id: String,
    #[serde(default)] pub sha256: String,
    #[serde(default)] pub translator: String,
    #[serde(default)] pub cache_sha: String,
    /// A storage namespace for runtimes that validate their own cache entries.
    #[serde(default, skip_serializing_if = "String::is_empty")] pub cache_namespace: String,
    #[serde(default)] pub contract: u32,
    #[serde(default)] pub launch_family: String,
    #[serde(default)] pub renderer_mode: String,
    #[serde(default)] pub native_preload: bool,
    #[serde(default)] pub native_live_display: bool,
    /// The renderer accepts MZZ_MONITOR and reports a new choice in mzz-monitor.txt.
    #[serde(default)] pub native_monitor_sync: bool,
    /// The renderer accepts LARP_MONITOR and watches LARP_PGO_STOP_FILE.
    #[serde(default)] pub native_larp_session: bool,
    #[serde(default)] pub entrypoint: String,
    #[serde(default)] pub dependencies: std::collections::BTreeMap<String, String>,
}

pub(crate) fn runtime_label(name: &str, version: &str) -> String {
    let name = name.trim();
    let version = version.trim();
    let normalize = |s: &str| s.chars().filter(|c| !matches!(c, ' ' | '-' | '_')).collect::<String>().to_ascii_lowercase();
    let suffix = normalize(version);
    let suffix_matches = name.match_indices(char::is_whitespace)
        .map(|(i, _)| &name[i..])
        .chain(std::iter::once(name))
        .any(|tail| normalize(tail) == suffix);
    if suffix.is_empty() || suffix_matches {
        name.to_owned()
    } else {
        format!("{name} {version}")
    }
}

#[test]
fn runtime_label_keeps_one_exact_version() {
    assert_eq!(runtime_label("Mzz Vice", "1.0"), "Mzz Vice 1.0");
    assert_eq!(runtime_label("Mzz Vice 1.0", "1.0"), "Mzz Vice 1.0");
    assert_eq!(runtime_label("Vodka 0.9.2 Lite 1", "0.9.2-lite1"), "Vodka 0.9.2 Lite 1");
    assert_eq!(runtime_label("Fork 11.0", "1.0"), "Fork 11.0 1.0");
}
impl RuntimeManifest {
    /// The version the interface shows: the package's version, then its
    /// revision when the manifest carries one (`0.0.1 rev.2`).
    pub fn display_version(&self) -> String {
        match self.correctif.trim() {
            "" => self.version.clone(),
            correctif => format!("{} {correctif}", self.version),
        }
    }

    /// The build identifier as the interface shows it: the declared
    /// `build_id` without the upstream layer it was compiled against
    /// (`mzz-0.0.1-rev2-vodka072` reads `0.0.1-rev2`). The raw value stays
    /// on the manifest for receipts.
    pub fn display_build(&self) -> String {
        let raw = self.build_id.trim();
        if raw.is_empty() {
            return self.display_version();
        }
        let mut text = raw.strip_prefix("mzz-").unwrap_or(raw).to_string();
        for marker in ["-vodka", "-larp", "-darner"] {
            if let Some(at) = text.rfind(marker) {
                let tail = &text[at + marker.len()..];
                if !tail.is_empty() && tail.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.') {
                    text.truncate(at);
                }
            }
        }
        if text.is_empty() { self.display_version() } else { text }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct RuntimeRecord {
    pub id: String,
    pub name: String,
    pub version: String,
    pub path: String,
    pub sha256: String,
    pub translator: String,
    pub cache_sha: String,
    pub contract: u32,
    pub active: bool,
    pub managed: bool,
}

/// The preparation capabilities declared by the runtime's own manifest. A
/// managed runtime and a portable runtime with the same contract must receive
/// the same preparation paths; the executable's name or folder is not a
/// capability.
#[derive(Clone, Debug, Serialize)]
pub struct RuntimeCapabilities {
    pub version: String,
    pub translator: String,
    pub cache_sha: String,
    pub contract: u32,
    pub full_preload: bool,
    pub used_preload: bool,
    pub native_preload: bool,
}

pub fn capabilities(exe: &Path) -> Option<RuntimeCapabilities> {
    let dir = exe.parent()?;
    let manifest = read_manifest(dir).or_else(|| {
        let root = dir.parent()?;
        (installed_renderer(root).canonicalize().ok()? == exe.canonicalize().ok()?)
            .then(|| read_manifest(root)).flatten()
    })?;
    Some(RuntimeCapabilities {
        version: manifest.version,
        translator: manifest.translator,
        cache_sha: manifest.cache_sha,
        contract: manifest.contract,
        full_preload: manifest.contract >= 1,
        used_preload: manifest.contract >= 1,
        native_preload: manifest.native_preload && (manifest.launch_family == "larp" || crate::continued::supported(&manifest.sha256)),
    })
}

pub(crate) const LITE_BUILDS: [&str; 3] = ["mzz-vodka-090-lite1", "mzz-vodka-091-lite1", "mzz-vodka-092-lite1"];
pub(crate) fn lite_id(id: &str) -> Option<&'static str> {
    LITE_BUILDS.into_iter().find(|&allowed| allowed == id)
}

fn read_manifest(dir: &Path) -> Option<RuntimeManifest> {
    let bytes = fs::read(dir.join("VI Mzz Engine.json")).ok()?;
    serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes)).ok()
}

fn package_file(root: &Path, relative: &Path) -> Option<PathBuf> {
    if !relative.components().all(|part| matches!(part, std::path::Component::Normal(_))) {
        return None;
    }
    let file = relative.components().fold(root.to_path_buf(), |mut path, part| {
        path.push(part.as_os_str());
        path
    });
    let canonical = file.canonicalize().ok()?;
    (canonical.starts_with(root.canonicalize().ok()?) && file.is_file()).then_some(file)
}

pub fn managed_manifest(paths: &AppPaths, exe: &Path) -> Option<(RuntimeManifest, PathBuf)> {
    let relative = exe.strip_prefix(&paths.runtimes_dir).ok()?;
    let std::path::Component::Normal(name) = relative.components().next()? else { return None };
    let root = paths.runtimes_dir.join(name);
    let renderer = installed_renderer(&root).canonicalize().ok()?;
    (renderer == exe.canonicalize().ok()?).then_some((read_manifest(&root)?, root))
}

pub fn verify_launch(paths: &AppPaths, exe: &Path, sha: &str) -> Result<Option<RuntimeManifest>, String> {
    if !exe.starts_with(&paths.runtimes_dir) {
        return Ok(None);
    }
    let (manifest, root) = managed_manifest(paths, exe).ok_or("Enregistrement du renderer invalide.")?;
    if sha.is_empty() || !manifest.sha256.eq_ignore_ascii_case(sha) {
        return Err("Le renderer ne correspond plus à son manifeste.".into());
    }
    let parent = exe.parent().ok_or("Renderer sans répertoire de travail.")?;
    verify_dependencies(parent, &manifest)?;
    let receipt: serde_json::Value = fs::read(root.join("runtime-install.json")).ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    if let Some(original) = receipt["original_renderer"].as_str() {
        let original = package_file(&root, Path::new(original)).ok_or("Binaire original introuvable.")?;
        if original != exe && crate::hash_file(&original) != sha {
            return Err("L’original et le renderer ne portent plus la même empreinte.".into());
        }
    }
    Ok(Some(manifest))
}

fn verify_dependencies(parent: &Path, manifest: &RuntimeManifest) -> Result<(), String> {
    for (relative, expected) in &manifest.dependencies {
        // The radio is managed by Mzz. Its disabled file must still match the manifest.
        let mut file = package_file(parent, Path::new(relative));
        if (lite_id(&manifest.build_id).is_some() && relative == "mods/vi_radio.asi")
            || (matches!(manifest.build_id.as_str(), "mzz-lmb-090" | crate::continued::ID) && relative == "plugins/vi_radio.asi") {
            let off = package_file(parent, Path::new(&format!("{relative}.off")));
            if file.is_some() && off.is_some() { return Err("Deux versions de Spotify Radio détectées.".into()); }
            file = file.or(off);
        }
        let file = file
            .ok_or_else(|| format!("Dépendance du runtime absente : {relative}"))?;
        if !crate::hash_file(&file).eq_ignore_ascii_case(expected) {
            return Err(format!("Dépendance du runtime modifiée : {relative}"));
        }
    }
    Ok(())
}

pub fn configured_family(runtime: &Path) -> Option<String> {
    let (manifest, _) = managed_manifest(&crate::app_paths(), runtime)?;
    (!manifest.launch_family.is_empty()).then_some(manifest.launch_family)
}


pub fn inventory(paths: &AppPaths, current_path: &str, current_sha: &str) -> Vec<RuntimeRecord> {
    let active = fs::read(paths.runtimes_dir.join("active.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v.get("sha256").and_then(|s| s.as_str()).map(str::to_owned));
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(&paths.runtimes_dir) {
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() || dir.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
                continue;
            }
            let exe = installed_renderer(&dir);
            if !exe.is_file() {
                continue;
            }
            let manifest = read_manifest(&dir).unwrap_or_default();
            let sha = if manifest.sha256.is_empty() { crate::hash_file(&exe) } else { manifest.sha256.clone() };
            let version = manifest.display_version();
            out.push(RuntimeRecord {
                id: dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                name: if manifest.name.is_empty() { "Mzz Engine".into() } else { manifest.name },
                version: if manifest.version.is_empty() { "unknown".into() } else { version },
                path: exe.display().to_string(),
                sha256: sha.clone(),
                translator: manifest.translator,
                cache_sha: manifest.cache_sha,
                contract: manifest.contract,
                active: active.as_deref() == Some(sha.as_str()),
                managed: true,
            });
        }
    }
    // Only a runtime outside the managed folders needs its own entry: the
    // record above already names the installed one.
    let listed = out.iter().any(|record| {
        let known = Path::new(&record.path);
        match (known.canonicalize(), Path::new(current_path).canonicalize()) {
            (Ok(known), Ok(current)) => known == current,
            _ => record.path.eq_ignore_ascii_case(current_path),
        }
    });
    if !current_path.is_empty() && !listed && Path::new(current_path).is_file() {
        out.push(RuntimeRecord {
            id: "current".into(),
            name: "Mzz Engine (sélectionné)".into(),
            version: "en place".into(),
            path: current_path.into(),
            sha256: current_sha.into(),
            translator: String::new(),
            cache_sha: String::new(),
            contract: 0,
            active: true,
            managed: false,
        });
    }
    out.sort_by(|a, b| b.version.cmp(&a.version));
    out
}

fn installed_renderer(dir: &Path) -> PathBuf {
    let relative = fs::read(dir.join("runtime-install.json")).ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|record| record["renderer"].as_str().map(PathBuf::from));
    if let Some(exe) = relative.as_deref().and_then(|path| package_file(dir, path)) {
        return exe;
    }
    if let Some(vodka) = package_file(dir, Path::new(VODKA_RENDERER)).filter(|_| read_manifest(dir).is_some()) {
        return vodka;
    }
    dir.join("VI Mzz Engine.exe")
}

pub fn install_zip(paths: &AppPaths, source: &Path) -> Result<RuntimeRecord, String> {
    if !source.is_file() {
        return Err("archive runtime introuvable".into());
    }
    fs::create_dir_all(&paths.runtimes_dir).map_err(|e| e.to_string())?;
    if !crate::data_library::plain_dir(&paths.runtimes_dir) {
        return Err("Dossier des runtimes redirigé.".into());
    }
    let staging = crate::save_staging_path(&paths.runtimes_dir.join("package"), "import")?;
    let result = (|| {
        let report = if source.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe")) {
            native_release(source, &crate::hash_file(source))?;
            fs::create_dir(&staging).map_err(|error| error.to_string())?;
            let file = source.file_name().ok_or("Exécutable sans nom.")?;
            let bytes = fs::copy(source, staging.join(file)).map_err(|error| error.to_string())?;
            archive::ExtractReport { files: 1, bytes, root: staging.display().to_string() }
        } else {
            archive::extract_safe(source, &staging, &std::sync::atomic::AtomicBool::new(false), |_, _| {})?
        };
        let exe = find_exe(&staging)?;
        let parent = exe.parent().ok_or("Dossier du runtime invalide.")?;
        let declared = read_manifest(parent).or_else(|| read_manifest(&staging));
        let sha = crate::hash_file(&exe);
        let mut manifest = match declared {
            Some(manifest) => {
                if sha.is_empty() || !manifest.sha256.eq_ignore_ascii_case(&sha) {
                    return Err("L’empreinte du binaire doit correspondre au SHA-256 déclaré dans le manifeste.".into());
                }
                manifest
            }
            None => native_release(&exe, &sha)?,
        };
        if manifest.contract > 1 {
            return Err(format!("Contrat runtime non supporté : {}", manifest.contract));
        }
        if manifest.launch_family.is_empty() {
            manifest.launch_family = release_kind(&exe).map(|(_, family)| family.to_owned()).unwrap_or_default();
            if manifest.launch_family.is_empty() && manifest.name.eq_ignore_ascii_case("VI Mzz Engine")
                && manifest.version == "0.0.1" && !manifest.dependencies.is_empty() {
                manifest.launch_family = "larp".into();
            }
        }
        if !matches!(manifest.launch_family.as_str(), "" | "larp" | "vodka" | "darner") {
            return Err("Famille de lancement non supportée.".into());
        }
        if !matches!(manifest.renderer_mode.as_str(), "" | "original" | "verified_copy") {
            return Err("Mode de renderer inconnu.".into());
        }
        let original = exe.strip_prefix(&staging).map_err(|e| e.to_string())?;
        verify_dependencies(parent, &manifest)?;
        let renderer = if manifest.renderer_mode == "verified_copy" && !manifest.launch_family.is_empty() {
            let alias = parent.join("Grand Theft Auto VI.exe");
            if alias != exe {
                if !alias.exists() {
                    fs::copy(&exe, &alias).map_err(|e| e.to_string())?;
                }
                if crate::hash_file(&alias) != sha {
                    return Err("Le nom du renderer est déjà utilisé par un autre binaire.".into());
                }
            }
            alias
        } else {
            exe.clone()
        };
        let relative = renderer.strip_prefix(&staging).map_err(|e| e.to_string())?;
        let target = paths.runtimes_dir.join(&sha);
        if target.exists() {
            if let Some(record) = inventory(paths, "", "").into_iter().find(|row| row.id == sha) {
                if crate::data_library::plain_dir(&target) && crate::hash_file(Path::new(&record.path)) == sha {
                    return Ok(record);
                }
            }
            return Err("Une installation modifiée occupe déjà cet emplacement.".into());
        }
        fs::write(staging.join("VI Mzz Engine.json"), serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let receipt = serde_json::json!({
            "schema": 2, "installed_at": crate::launcher_state::now_iso(), "renderer": relative,
            "original_renderer": original, "archive_sha256": crate::hash_file(source),
            "files": report.files, "bytes": report.bytes
        });
        fs::write(staging.join("runtime-install.json"), serde_json::to_vec_pretty(&receipt).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let final_exe = target.join(relative);
        fs::rename(&staging, &target).map_err(|e| format!("Publication runtime : {e}"))?;
        let version = manifest.display_version();
        Ok(RuntimeRecord {
            id: sha.clone(), name: manifest.name, version, sha256: sha,
            path: final_exe.display().to_string(), translator: manifest.translator,
            cache_sha: manifest.cache_sha, contract: manifest.contract, active: false, managed: true,
        })
    })();
    if staging.exists() && crate::data_library::plain_dir(&staging) {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

/// Merge the signed release manifest's runtime identity into the package's
/// own manifest. The ZIP ships the executable and its cache identity; the
/// translator fingerprint and the contract are declared by the signed update
/// manifest and must not disappear from the managed record.
pub fn apply_metadata(
    record: &RuntimeRecord,
    translator: Option<&str>,
    cache_sha: Option<&str>,
    contract: Option<u32>,
) -> Result<RuntimeRecord, String> {
    let exe = Path::new(&record.path);
    let dir = exe.parent().ok_or("runtime sans dossier")?;
    let path = dir.join("VI Mzz Engine.json");
    let mut value: serde_json::Value = fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    {
        let object = value.as_object_mut().ok_or("manifeste runtime invalide")?;
        if let Some(translator) = translator.map(str::trim).filter(|value| !value.is_empty()) {
            object.insert("translator".into(), serde_json::Value::String(translator.into()));
        }
        if let Some(cache_sha) = cache_sha.map(str::trim).filter(|value| !value.is_empty()) {
            object.insert("cache_sha".into(), serde_json::Value::String(cache_sha.into()));
        }
        if let Some(contract) = contract.filter(|value| *value > 0) {
            object.insert("contract".into(), serde_json::Value::from(contract));
        }
    }
    let staging = dir.join(".VI Mzz Engine.json.tmp");
    fs::write(&staging, serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    if path.exists() {
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    fs::rename(&staging, &path).map_err(|e| e.to_string())?;
    let mut out = record.clone();
    out.translator = value.get("translator").and_then(|v| v.as_str()).unwrap_or_default().into();
    out.cache_sha = value.get("cache_sha").and_then(|v| v.as_str()).unwrap_or_default().into();
    out.contract = value.get("contract").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
    Ok(out)
}

fn release_kind(exe: &Path) -> Option<(&'static str, &'static str)> {
    match exe.file_name()?.to_str()?.to_ascii_lowercase().as_str() {
        "larp.exe" => Some(("LarpCity", "larp")),
        "minixs.exe" | "minivi.exe" => Some(("MiniXS", "larp")),
        "vodka.exe" => Some(("VODKA", "vodka")),
        "darner.exe" => Some(("Darner", "darner")),
        _ => None,
    }
}

fn native_release(exe: &Path, sha: &str) -> Result<RuntimeManifest, String> {
    use std::io::{Read, Seek, SeekFrom};
    let (name, family) = release_kind(exe).ok_or("Manifeste requis pour un renderer de type inconnu.")?;
    let mut file = fs::File::open(exe).map_err(|error| error.to_string())?;
    let mut header = [0; 64];
    file.read_exact(&mut header).map_err(|_| "En-tête PE incomplet.")?;
    let offset = u32::from_le_bytes(header[60..64].try_into().map_err(|_| "En-tête PE incomplet.")?);
    file.seek(SeekFrom::Start(u64::from(offset))).map_err(|error| error.to_string())?;
    let mut signature = [0; 6];
    file.read_exact(&mut signature).map_err(|_| "Signature PE incomplète.")?;
    if !header.starts_with(b"MZ") || &signature != b"PE\0\0\x64\x86" || sha.is_empty() {
        return Err("L’archive doit contenir un renderer PE Windows x64.".into());
    }
    let mut version = exe.parent().and_then(|dir| fs::read_to_string(dir.join("version.txt")).ok())
        .and_then(|text| semver::Version::parse(text.trim().trim_start_matches('v')).ok())
        .map(|version| version.to_string());
    if name == "LarpCity" && version.is_none() {
        let build = exe.parent().and_then(Path::parent)
            .and_then(|dir| std::fs::File::open(dir.join("BUILD.txt")).ok())
            .and_then(|file| {
                let mut text = String::new();
                file.take(8192).read_to_string(&mut text).ok().map(|_| text)
            });
        if let Some(text) = build {
            let expected = text.lines().find_map(|line| line.strip_prefix("larp.exe SHA-256: "));
            if expected.is_some_and(|expected| !expected.trim().eq_ignore_ascii_case(sha)) {
                return Err("Le SHA-256 du renderer diffère de BUILD.txt.".into());
            }
            version = text.lines().next().and_then(|line| line.strip_prefix("LarpCity v"))
                .and_then(|header| header.split_whitespace().next())
                .filter(|word| {
                    semver::Version::parse(word).is_ok() ||
                        word.split_once('-').is_some_and(|(core, suffix)|
                            semver::Version::parse(&format!("{core}.0-{suffix}")).is_ok())
                })
                .map(str::to_owned);
        }
    }
    let version = version.unwrap_or_else(|| "non déclarée".into());
    Ok(RuntimeManifest { schema: 2, name: name.into(), version, sha256: sha.into(),
        launch_family: family.into(), renderer_mode: "original".into(), ..Default::default() })
}

fn find_exe(root: &Path) -> Result<PathBuf, String> {
    let mut declared = Vec::new();
    let mut recognized = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let manifest = read_manifest(&dir);
        if let Some(entry) = manifest.as_ref().map(|manifest| manifest.entrypoint.as_str()).filter(|entry| !entry.is_empty()) {
            let path = package_file(&dir, Path::new(entry)).ok_or("Chemin de renderer déclaré invalide.")?;
            if !declared.contains(&path) {
                declared.push(path);
            }
            continue;
        }
        let has_manifest = manifest.is_some();
        for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            if kind.is_dir() {
                stack.push(path);
            } else if kind.is_file() {
                let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
                if has_manifest && name.eq_ignore_ascii_case("VI Mzz Engine.exe") {
                    if !declared.contains(&path) { declared.push(path); }
                } else if release_kind(&path).is_some() {
                    recognized.push(path);
                } else if has_manifest && name.eq_ignore_ascii_case("Grand Theft Auto VI.exe") {
                    if !declared.contains(&path) { declared.push(path); }
                }
            }
        }
    }
    let candidates = if declared.is_empty() { &mut recognized } else { &mut declared };
    if candidates.len() != 1 {
        return Err("L’archive doit désigner un seul exécutable de rendu compatible.".into());
    }
    candidates.pop().ok_or_else(|| "Exécutable absent.".into())
}

pub fn activate(paths: &AppPaths, record: &RuntimeRecord) -> Result<(), String> {
    if !Path::new(&record.path).is_file() {
        return Err("runtime introuvable".into());
    }
    let current = fs::read(paths.runtimes_dir.join("active.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
    let pointer = serde_json::json!({
        "schema": 1,
        "sha256": record.sha256,
        "path": record.path,
        "version": record.version,
        "activated_at": crate::launcher_state::now_iso(),
    });
    fs::create_dir_all(&paths.runtimes_dir).map_err(|e| e.to_string())?;
    if let Some(previous) = current.filter(|value| {
        value.get("path") != pointer.get("path") || value.get("sha256") != pointer.get("sha256")
    }) {
        let bytes = serde_json::to_vec_pretty(&previous).map_err(|error| error.to_string())?;
        crate::atomic_write(&paths.runtimes_dir.join("active.previous.json"), &bytes)?;
    }
    let bytes = serde_json::to_vec_pretty(&pointer).map_err(|error| error.to_string())?;
    crate::atomic_write(&paths.runtimes_dir.join("active.json"), &bytes)
}

pub fn previous(paths: &AppPaths) -> Result<serde_json::Value, String> {
    let previous = fs::read(paths.runtimes_dir.join("active.previous.json"))
        .map_err(|_| "Aucun runtime précédent.".to_string())?;
    serde_json::from_slice(&previous).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The build line names this package, never the layer it was compiled
    /// against: the interface must not read `-vodka072`.
    #[test]
    fn the_displayed_build_drops_the_layer_suffix_and_the_prefix() {
        let manifest = |build_id: &str, version: &str, correctif: &str| RuntimeManifest {
            build_id: build_id.into(), version: version.into(), correctif: correctif.into(),
            ..RuntimeManifest::default()
        };
        assert_eq!(manifest("mzz-0.0.1-rev2-vodka072", "0.0.1", "rev.2").display_build(), "0.0.1-rev2");
        assert_eq!(manifest("mzz-0.0.1-7bc5625131b9", "0.0.1", "").display_build(), "0.0.1-7bc5625131b9");
        assert_eq!(manifest("", "0.0.1", "rev.1").display_build(), "0.0.1 rev.1");
    }

    #[test]
    fn manifest_is_read_from_a_versioned_folder() {
        let root = std::env::temp_dir().join(format!("mzz-runtime-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("VI Mzz Engine.exe"), b"neutral").unwrap();
        fs::write(root.join("VI Mzz Engine.json"), br#"{"name":"VI Mzz Engine","version":"0.7.0","sha256":"","translator":"t","cache_sha":"c","contract":1}"#).unwrap();
        let manifest = read_manifest(&root).unwrap();
        assert_eq!(manifest.version, "0.7.0");
        assert_eq!(manifest.translator, "t");
        let _ = fs::remove_dir_all(root);
    }
}

/// Downloads a signed runtime package from the release manifest, verifies its
/// SHA-256 and minisign signature, then installs it into the versioned store.
/// The caller decides whether to activate it after a successful install.
pub fn install_url(paths: &AppPaths, url: &str, sha256: &str, signature: &str) -> Result<RuntimeRecord, String> {
    if !url.starts_with("https://") {
        return Err("URL de runtime non HTTPS refusée.".into());
    }
    if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("SHA-256 du runtime invalide.".into());
    }
    if signature.trim().is_empty() {
        return Err("Signature du runtime absente : installation refusée.".into());
    }
    let name = url.split('/').next_back().unwrap_or("VI-Mzz-Engine.zip").split('?').next().unwrap_or("VI-Mzz-Engine.zip");
    let name = name.rsplit('/').next().unwrap_or(name).replace(|c| matches!(c, '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'), "_");
    let dir = paths.downloads_dir.join("runtimes");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let archive = dir.join(&name);
    let part = dir.join(format!("{name}.part"));
    let _ = fs::remove_file(&part);
    let curl = if Path::new(r"C:\Windows\System32\curl.exe").is_file() { r"C:\Windows\System32\curl.exe" } else { "curl.exe" };
    let output = crate::background_command(curl)
        .args(["-L", "--fail", "--show-error", "--max-time", "900", "-o"])
        .arg(&part)
        .arg(url)
        .output()
        .map_err(|e| format!("curl indisponible: {e}"))?;
    if !output.status.success() {
        let _ = fs::remove_file(&part);
        return Err(format!("Téléchargement du runtime échoué: {}", String::from_utf8_lossy(&output.stderr).trim()));
    }
    let actual = crate::hash_file(&part);
    if !actual.eq_ignore_ascii_case(sha256) {
        let _ = fs::remove_file(&part);
        return Err(format!("SHA-256 du runtime incorrect: {actual}"));
    }
    crate::update_manager::verify_artifact(&part, sha256, signature, "")?;
    fs::rename(&part, &archive).map_err(|e| e.to_string())?;
    let record = install_zip(paths, &archive)?;
    crate::logging::event("runtime", "info", "runtime_downloaded", serde_json::json!({
        "url": url, "sha256": record.sha256, "version": record.version, "archive": archive.display().to_string()
    }));
    Ok(record)
}

// ---------------------------------------------------------------------------
// Default runtime bootstrap
// ---------------------------------------------------------------------------

/// The runtime component published in the signed stable manifest. The
/// launcher never invents a URL, a hash or a signature: all three come from
/// the same signed document the updater already trusts.
#[derive(Clone, Debug, Default, Serialize)]
pub struct DefaultRuntime {
    pub available: bool,
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub signature: String,
    pub size: u64,
    pub translator: String,
    pub cache_sha: String,
    pub contract: u32,
    pub notes: String,
    pub source: String,
    pub error: String,
    pub publisher_release: bool,
}

pub fn default_runtime() -> DefaultRuntime {
    if cfg!(all(windows, target_arch = "x86_64")) {
        return DefaultRuntime {
            available: true, version: format!("VODKA {VODKA_VERSION}"), url: VODKA_URL.into(),
            sha256: VODKA_SHA.into(), size: 18_398_054,
            source: "GitHub · skuza-oss/vodka".into(), publisher_release: true,
            ..Default::default()
        };
    }
    let check = crate::update_manager::check_url(crate::update_manager::DEFAULT_UPDATE_URL.trim());
    let mut out = DefaultRuntime {
        source: check.source.clone(),
        ..Default::default()
    };
    if !check.error.is_empty() {
        out.error = check.error;
        return out;
    }
    out.version = check.runtime_version.clone();
    out.url = check.runtime_url.clone();
    out.sha256 = check.runtime_sha256.clone();
    out.signature = check.runtime_signature.clone();
    out.size = check.runtime_size;
    out.translator = check.runtime_translator.clone();
    out.cache_sha = check.runtime_cache_sha.clone();
    out.contract = check.runtime_contract;
    out.notes = check.runtime_notes.clone();
    if !out.url.starts_with("https://") {
        out.error = "Le manifeste ne publie pas d’URL HTTPS pour le runtime.".into();
        return out;
    }
    if out.sha256.len() != 64 || !out.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        out.error = "Le manifeste ne publie pas de SHA-256 valide pour le runtime.".into();
        return out;
    }
    if out.signature.trim().is_empty() {
        out.error = "Le manifeste ne signe pas le runtime : installation refusée.".into();
        return out;
    }
    if out.contract < 1 {
        out.error = "Le runtime publié ne déclare pas le contrat de préparation requis.".into();
        return out;
    }
    out.available = true;
    out
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct RuntimeInstallStatus {
    pub state: String,
    pub phase: String,
    pub current: u64,
    pub total: u64,
    pub percent: Option<f64>,
    pub message: String,
    pub error: String,
    pub version: String,
    pub sha256: String,
    pub path: String,
    pub id: String,
}

static INSTALL_STATUS: OnceLock<Mutex<RuntimeInstallStatus>> = OnceLock::new();
static INSTALL_CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn install_status() -> &'static Mutex<RuntimeInstallStatus> {
    INSTALL_STATUS.get_or_init(|| Mutex::new(RuntimeInstallStatus { state: "idle".into(), ..Default::default() }))
}

pub fn install_snapshot() -> RuntimeInstallStatus {
    install_status().lock().map(|s| s.clone()).unwrap_or_default()
}

fn install_update(f: impl FnOnce(&mut RuntimeInstallStatus)) {
    if let Ok(mut s) = install_status().lock() {
        f(&mut s);
    }
}

pub fn cancel_install() -> bool {
    let running = install_status().lock().map(|s| s.state == "running").unwrap_or(false);
    if running {
        INSTALL_CANCEL.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = crate::download::cancel();
    }
    running
}

/// Download, verify (SHA-256 + minisign), extract into the versioned store,
/// merge the signed metadata and point the settings at the installed runtime.
/// The whole sequence reports real progress through `install_snapshot`.
pub fn start_default_install(paths: &AppPaths) -> Result<RuntimeInstallStatus, String> {
    {
        let mut status = install_status().lock().map_err(|error| error.to_string())?;
        if status.state == "running" {
            return Err("Une installation de runtime est déjà en cours.".into());
        }
        INSTALL_CANCEL.store(false, std::sync::atomic::Ordering::SeqCst);
        *status = RuntimeInstallStatus {
            state: "running".into(), phase: "manifest".into(),
            message: "Vérification de la source du runtime…".into(),
            ..Default::default()
        };
    }
    let paths = paths.clone();
    std::thread::spawn(move || {
        if let Err(error) = install_blocking(&paths) {
            let cancelled = INSTALL_CANCEL.load(std::sync::atomic::Ordering::SeqCst);
            install_update(|s| {
                s.state = if cancelled { "cancelled".into() } else { "failed".into() };
                s.error = error.clone();
                s.message = if cancelled { "Installation annulée.".into() } else { error };
            });
        }
    });
    Ok(install_snapshot())
}

fn install_blocking(paths: &AppPaths) -> Result<(), String> {
    let default = default_runtime();
    if !default.available {
        return Err(default.error);
    }
    install_update(|s| {
        s.phase = "download".into();
        s.version = default.version.clone();
        s.sha256 = default.sha256.clone();
        s.total = default.size;
        s.message = format!("Téléchargement de {}…", default.version);
    });
    let name = default.url.split('/').next_back().unwrap_or("VI-Mzz-Engine.zip");
    let name = name.split('?').next().unwrap_or(name);
    crate::download::start(
        default.url.clone(),
        paths.downloads_dir.join("runtimes").display().to_string(),
        name.to_string(),
        default.sha256.clone(),
    )?;
    loop {
        if INSTALL_CANCEL.load(std::sync::atomic::Ordering::SeqCst) {
            let _ = crate::download::cancel();
            return Err("Installation annulée.".into());
        }
        let dl = crate::download::snapshot();
        install_update(|s| {
            s.current = dl.current;
            if dl.total > 0 {
                s.total = dl.total;
            }
            s.percent = if s.total > 0 {
                Some((s.current as f64 / s.total as f64 * 100.0).clamp(0.0, 100.0))
            } else {
                None
            };
            s.message = dl.message.clone();
        });
        match dl.state.as_str() {
            "done" => break,
            "failed" => return Err(if dl.error.is_empty() { "Téléchargement du runtime échoué.".into() } else { dl.error }),
            "cancelled" => return Err("Installation annulée.".into()),
            _ => std::thread::sleep(std::time::Duration::from_millis(250)),
        }
    }
    let archive = PathBuf::from(crate::download::snapshot().destination);
    let record = if default.publisher_release {
        install_vodka(paths, &archive, VODKA_VERSION, VODKA_SHA, &INSTALL_CANCEL, true)?
    } else {
        install_update(|s| {
            s.phase = "verify".into();
            s.message = "Vérification de la signature du runtime…".into();
        });
        crate::update_manager::verify_artifact(&archive, &default.sha256, &default.signature, "")
            .map_err(|e| format!("Runtime non authentifié : {e}"))?;
        install_update(|s| {
            s.phase = "extract".into();
            s.message = "Extraction du runtime dans la bibliothèque…".into();
        });
        let record = install_zip(paths, &archive)?;
        apply_metadata(&record, Some(&default.translator), Some(&default.cache_sha), Some(default.contract))?
    };
    let _guard = crate::data_library::lock_idle()?;
    if INSTALL_CANCEL.load(std::sync::atomic::Ordering::SeqCst) {
        return Err("Installation annulée.".into());
    }
    install_update(|s| {
        s.phase = "activate".into();
        s.message = "Activation du runtime…".into();
    });
    activate(paths, &record)?;
    activate_settings(paths, &record)?;
    crate::logging::event("runtime", "info", "default_runtime_installed", serde_json::json!({
        "version": record.version,
        "sha256": record.sha256,
        "translator": record.translator,
        "cache_sha": record.cache_sha,
        "contract": record.contract,
    }));
    install_update(|s| {
        s.state = "done".into();
        s.phase = "done".into();
        s.current = s.total;
        s.percent = Some(100.0);
        s.message = format!("{} installé et activé.", record.version);
        s.path = record.path.clone();
        s.id = record.id.clone();
        s.sha256 = record.sha256.clone();
        s.version = record.version.clone();
    });
    Ok(())
}

static VODKA_INSTALL: Mutex<()> = Mutex::new(());

fn install_vodka(
    paths: &AppPaths, source: &Path, version: &str, expected: &str,
    cancel: &std::sync::atomic::AtomicBool, background: bool,
) -> Result<RuntimeRecord, String> {
    use std::sync::atomic::Ordering;
    let _guard = VODKA_INSTALL.try_lock().map_err(|_| "Une installation VODKA est déjà en cours.")?;
    let id = format!("vodka-{version}-win64");
    if !crate::hash_file(source).eq_ignore_ascii_case(expected) {
        return Err("Le SHA-256 de la publication officielle VODKA ne correspond pas.".into());
    }
    fs::create_dir_all(&paths.runtimes_dir).map_err(|error| error.to_string())?;
    if !crate::data_library::plain_dir(&paths.runtimes_dir) {
        return Err("Dossier des runtimes redirigé.".into());
    }
    let dest = paths.runtimes_dir.join(&id);
    if dest.exists() {
        let record = inventory(paths, "", "").into_iter().find(|record| record.id == id)
            .ok_or("Une installation VODKA incomplète occupe déjà cet emplacement.")?;
        if crate::data_library::plain_dir(&dest) && !record.sha256.is_empty()
            && crate::hash_file(Path::new(&record.path)) == record.sha256 {
            return Ok(record);
        }
        return Err("L’installation VODKA existante a été modifiée.".into());
    }
    let staging = crate::save_staging_path(&dest, "vodka")?;
    fs::create_dir(&staging).map_err(|error| error.to_string())?;
    let result = (|| {
        let local_zip = staging.join(".release.zip");
        fs::copy(source, &local_zip).map_err(|error| error.to_string())?;
        if !crate::hash_file(&local_zip).eq_ignore_ascii_case(expected) {
            return Err("Le SHA-256 de la publication officielle VODKA ne correspond pas.".into());
        }
        let bin = staging.join("bin");
        if background {
            install_update(|s| {
                s.phase = "extract".into();
                s.message = "Extraction du binaire officiel VODKA…".into();
            });
        }
        archive::extract_safe(&local_zip, &bin, cancel, |_, _| {})?;
        fs::remove_file(local_zip).map_err(|error| error.to_string())?;
        let exe = staging.join(VODKA_RENDERER);
        fs::copy(bin.join("vodka.exe"), &exe).map_err(|error| error.to_string())?;
        let sha256 = crate::hash_file(&exe);
        if sha256.is_empty() { return Err("Binaire VODKA illisible.".into()); }
        if background {
            install_update(|s| {
                s.phase = "dependencies".into();
                s.current = 0;
                s.total = 0;
                s.percent = None;
                s.message = "Téléchargement et vérification des dépendances par VODKA…".into();
            });
        }
        let transcript = staging.join("dependencies.log");
        let out = fs::File::create(&transcript).map_err(|error| error.to_string())?;
        let err = out.try_clone().map_err(|error| error.to_string())?;
        let powershell = std::env::var_os("SystemRoot").map(PathBuf::from)
            .ok_or("Dossier Windows introuvable.")?.join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let mut child = crate::background_command(powershell)
            .args(["-NoProfile", "-NonInteractive", "-Command"])
            .arg("[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false); Import-Module Microsoft.PowerShell.Utility,Microsoft.PowerShell.Security,Microsoft.PowerShell.Archive -ErrorAction Stop; & ([scriptblock]::Create([IO.File]::ReadAllText($env:MZZ_VODKA_DEPS))) -Destination $env:MZZ_VODKA_BIN -Components D3D12,DLSS,Streamline,FSR,SDL3 -Confirm:$false")
            .env_remove("PSModulePath")
            .env("MZZ_VODKA_DEPS", bin.join("scripts/get-runtimes.ps1"))
            .env("MZZ_VODKA_BIN", &bin)
            .stdin(std::process::Stdio::null()).stdout(out).stderr(err)
            .spawn().map_err(|error| format!("Impossible de préparer les dépendances VODKA : {error}"))?;
        let status = loop {
            if cancel.load(Ordering::SeqCst) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Installation annulée.".into());
            }
            if let Some(status) = child.try_wait().map_err(|error| error.to_string())? { break status; }
            std::thread::sleep(std::time::Duration::from_millis(250));
        };
        if !status.success() {
            let raw = fs::read(&transcript).unwrap_or_default();
            let log = String::from_utf8_lossy(&raw);
            let detail = log.lines().rev().filter(|line| !line.trim().is_empty()).take(6).collect::<Vec<_>>().join(" ");
            return Err(format!("Dépendances VODKA indisponibles ({status}). {detail}"));
        }
        let manifest = RuntimeManifest {
            schema: 2, name: "VODKA".into(), version: version.into(), sha256: sha256.clone(),
            launch_family: "vodka".into(), renderer_mode: "verified_copy".into(),
            entrypoint: "bin/vodka.exe".into(), ..Default::default()
        };
        let receipt = serde_json::json!({
            "schema": 2, "installed_at": crate::launcher_state::now_iso(), "renderer": VODKA_RENDERER,
            "original_renderer": "bin/vodka.exe", "archive_sha256": expected,
        });
        fs::write(staging.join("runtime-install.json"), serde_json::to_vec_pretty(&receipt).map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?;
        fs::write(staging.join("VI Mzz Engine.json"), serde_json::to_vec_pretty(&manifest).map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?;
        fs::rename(&staging, &dest).map_err(|error| error.to_string())?;
        let version = manifest.display_version();
        Ok(RuntimeRecord {
            id, name: manifest.name, version, sha256,
            path: dest.join(VODKA_RENDERER).display().to_string(), managed: true, active: false,
            translator: manifest.translator, cache_sha: manifest.cache_sha, contract: manifest.contract,
        })
    })();
    if result.is_err() { let _ = fs::remove_dir_all(&staging); }
    result
}

/// Point `settings.json` at a managed runtime without touching any other
/// field. The runtime identity (`translator`, `cache_sha`, `contract`) stays
/// in the runtime manifest; only the path and the binary pin are recorded here.
pub fn activate_settings(paths: &AppPaths, record: &RuntimeRecord) -> Result<(), String> {
    let path = paths.settings_path();
    let mut value: serde_json::Value = fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    let object = value.as_object_mut().ok_or("settings.json invalide")?;
    object.insert("runtime_path".into(), serde_json::Value::String(record.path.clone()));
    object.insert("runtime_sha".into(), serde_json::Value::String(record.sha256.clone()));
    object.insert("profile".into(), serde_json::Value::String("stable".into()));
    let bytes = serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?;
    crate::atomic_write(&path, &bytes)
}

/// Recognize the upstream Windows archive without invoking anything in it.
/// A matching digest from the publisher is required before its dependency
/// installer can run.
fn local_vodka_version(source: &Path) -> Result<Option<String>, String> {
    use std::io::{BufRead, BufReader, Read};
    let file = fs::File::open(source).map_err(|err| err.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|err| err.to_string())?;
    if zip.by_name("vodka.exe").is_err() || zip.by_name("vodka-launcher.exe").is_err() {
        return Ok(None);
    }
    let changelog = zip.by_name("CHANGELOG.md").map_err(|_| "Archive VODKA sans changelog.")?;
    let version = BufReader::new(changelog.take(16 * 1024)).lines().map_while(Result::ok).find_map(|line| {
        let value = line.strip_prefix("## ")?.split_whitespace().next()?.trim_start_matches('v');
        semver::Version::parse(value).ok()
    }).ok_or("Version VODKA absente du changelog.")?;
    Ok(Some(version.to_string()))
}

fn official_zip_sha(version: &str) -> Result<String, String> {
    if version == VODKA_VERSION { return Ok(VODKA_SHA.into()); }
    let url = format!("https://api.github.com/repos/skuza-oss/vodka/releases/tags/v{version}");
    let out = crate::background_command("curl.exe").args([
        "--fail", "--silent", "--show-error", "--proto", "=https", "--max-time", "12", "--max-filesize", "2097152",
        "--user-agent", "VI-Mzz-Launcher", &url,
    ]).output().map_err(|err| err.to_string())?;
    let release: serde_json::Value = serde_json::from_slice(&out.stdout)
        .map_err(|_| "Publication officielle VODKA indisponible. Réessaie avec Internet ou utilise une archive VI Mzz.")?;
    release["assets"].as_array().into_iter().flatten().find(|asset| asset["name"] == "vodka-win64.zip")
        .and_then(|asset| asset["digest"].as_str()?.strip_prefix("sha256:"))
        .filter(|sha| sha.len() == 64 && sha.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .map(str::to_owned).ok_or("GitHub ne fournit pas l’empreinte officielle de cette archive Windows.".into())
}

pub fn install_archive(paths: &AppPaths, source: &Path, signature: Option<&str>, activate_now: bool)
    -> Result<RuntimeRecord, String> {
    if let Some(signature) = signature.map(str::trim).filter(|s| !s.is_empty()) {
        let sha = crate::hash_file(source);
        crate::update_manager::verify_artifact(source, &sha, signature, "")?;
    }
    let vodka = if source.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe")) {
        None
    } else {
        local_vodka_version(source)?
    };
    let record = if let Some(version) = vodka {
        let sha = official_zip_sha(&version)?;
        install_vodka(paths, source, &version, &sha, &std::sync::atomic::AtomicBool::new(false), false)?
    } else {
        install_zip(paths, source)?
    };
    if activate_now {
        activate(paths, &record)?;
        activate_settings(paths, &record)?;
    }
    Ok(record)
}


#[cfg(test)]
mod import_tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    #[test]
    fn imports_native_exe_and_keeps_its_original_bytes() {
        let root = crate::save_staging_path(&std::env::temp_dir().join("mzz-test"), "native-import").unwrap();
        fs::create_dir_all(&root).unwrap();
        let paths = AppPaths::from_parts(&root, root.join("launcher-data"), false);
        let source = root.join("MiniXS.exe");
        let mut pe = [0; 70];
        pe[..2].copy_from_slice(b"MZ");
        pe[60] = 64;
        pe[64..].copy_from_slice(b"PE\0\0\x64\x86");
        fs::write(&source, pe).unwrap();
        let record = install_archive(&paths, &source, None, false).unwrap();
        let renderer = Path::new(&record.path);
        assert!(renderer.ends_with("MiniXS.exe"));
        assert_eq!(fs::read(renderer).unwrap(), pe);
        assert_eq!(verify_launch(&paths, renderer, &record.sha256).unwrap().unwrap().launch_family, "larp");
        fs::write(renderer, b"changed").unwrap();
        assert!(verify_launch(&paths, renderer, &crate::hash_file(renderer)).is_err());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    #[ignore = "requires a verified local candidate archive and an isolated data root"]
    fn inspect_actual_candidate_package() {
        let archive = std::env::var("MZZ_RUNTIME_FIXTURE_ARCHIVE").unwrap();
        let root = PathBuf::from(std::env::var_os("MZZ_TEST_DATA_ROOT").unwrap());
        let paths = crate::app_paths();
        assert_eq!(paths.data_root, root);
        let record = install_archive(&paths, Path::new(&archive), None, true).unwrap();
        let renderer = Path::new(&record.path);
        assert!(renderer.ends_with("Grand Theft Auto VI.exe"));
        assert_eq!(crate::hash_file(renderer), record.sha256);
        assert_eq!(verify_launch(&paths, renderer, &record.sha256).unwrap().unwrap().launch_family, "larp");
        let mut settings = crate::load_settings();
        if let Some(game) = std::env::var_os("MZZ_RUNTIME_FIXTURE_GAME") {
            settings.game_dir = PathBuf::from(game).display().to_string();
        }
        let game = crate::detect_game(&settings.game_dir);
        assert!(game.valid);
        let mut profile = crate::larp::profile(&root, &settings).unwrap();
        profile.upscaler_scale = "0.72".into();
        profile.preload_threads = "6".into();
        let scoped = root.join("profiles/by-runtime").join(hex::encode(
            <sha2::Sha256 as sha2::Digest>::digest(settings.runtime_path.replace('/', "\\").to_lowercase().as_bytes())
        )).join("stable.json");
        crate::atomic_write(&scoped, &serde_json::to_vec_pretty(&profile).unwrap()).unwrap();
        crate::atomic_write(&paths.settings_path(), &serde_json::to_vec_pretty(&settings).unwrap()).unwrap();
        if let Some(source) = std::env::var_os("MZZ_RUNTIME_FIXTURE_PRELOAD_CATALOG") {
            let pipeline = Path::new(&profile.cache_dir).join("pipelines");
            fs::create_dir_all(&pipeline).unwrap();
            let title_dir = Path::new(&profile.data_dir).join("7952987A");
            fs::create_dir_all(&title_dir).unwrap();
            fs::write(title_dir.join("settings.ini"),
                b"[picture]\nmotion_blur = off\nvignette = off\n\n[untested]\ntransfer_queues_enabled = on\n").unwrap();
            for name in ["created-shaders.bin", "created-pipelines.bin"] {
                let from = Path::new(&source).join(name);
                let to = pipeline.join(name);
                assert!(!to.exists(), "Use a fresh candidate cache for first seeding");
                fs::copy(&from, &to).unwrap();
                assert_eq!(crate::hash_file(&from), crate::hash_file(&to));
            }
            if let Some(keys) = std::env::var_os("MZZ_RUNTIME_FIXTURE_OBSERVED_KEYS") {
                let from = Path::new(&keys);
                let to = pipeline.join("mzz-preload-observed.txt");
                fs::copy(from, &to).unwrap();
                assert_eq!(crate::hash_file(from), crate::hash_file(&to));
            }
            println!("NATIVE PREPARATION LOG: {}", crate::runtime_native_preload().unwrap());
        }
        println!("renderer={:?} cache={} data={} nvidia={:?}", renderer, profile.cache_dir, profile.data_dir,
            crate::nvidia_profile::inspect_selected(&settings));
        let mut command = crate::background_command(renderer);
        command.current_dir(renderer.parent().unwrap())
            .args(["run", &game.exe, "--console", "series-s"])
            .envs(crate::larp::env(&settings, &profile));
        let output = command.output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        assert!(stdout.contains("not executing"), "{stdout}");
    }

    #[test]
    #[ignore = "requires downloaded official packages with publisher hashes already verified"]
    fn inspect_official_native_packages() {
        let assets = PathBuf::from(std::env::var_os("MZZ_RUNTIME_FIXTURE_OFFICIAL").unwrap());
        let paths = crate::app_paths();
        for (archive, name, renderer_name, family) in [
            ("larp-v1.4-rc.1-windows-FULL.zip", "LarpCity", "larp.exe", "larp"),
            ("MiniXS.exe", "MiniXS", "MiniXS.exe", "larp"),
            ("darner.exe", "Darner", "darner.exe", "darner"),
        ] {
            let record = install_archive(&paths, &assets.join(archive), None, false).unwrap();
            let renderer = Path::new(&record.path);
            assert!(renderer.ends_with(renderer_name));
            assert_eq!(record.name, name);
            if name == "LarpCity" { assert_eq!(record.version, "1.4-rc.1"); }
            assert_eq!(crate::hash_file(renderer), record.sha256);
            let manifest = verify_launch(&paths, renderer, &record.sha256).unwrap().unwrap();
            assert_eq!(manifest.launch_family, family);
            assert_eq!(manifest.renderer_mode, "original");
            let settings = crate::Settings { runtime_path: record.path.clone(), ..Default::default() };
            let expected = paths.data_root.join("runtime-state").join(&record.id);
            if family == "darner" {
                assert!(crate::darner::selected(&settings));
                assert_eq!(crate::data_root(&settings), expected);
            } else {
                let profile = crate::larp::profile_snapshot(&paths.data_root, &settings).unwrap();
                assert_eq!(Path::new(&profile.cache_dir), expected.join("cache"));
                assert_eq!(Path::new(&profile.data_dir), expected.join("data"));
            }
            println!("{name}: {} ({})", renderer.display(), record.sha256);
        }
    }

    #[test]
    fn imports_versioned_archive_on_empty_machine_without_changing_active_settings() {
        let root = crate::save_staging_path(&std::env::temp_dir().join("mzz-test"), "runtime-import").unwrap();
        fs::create_dir_all(&root).unwrap();
        let paths = AppPaths::from_parts(&root, root.join("launcher-data"), false);
        let source = root.join("runtime.zip");
        let binary = b"renderer fixture";
        let sha = hex::encode(<sha2::Sha256 as sha2::Digest>::digest(binary));
        let manifest = serde_json::json!({"schema": 1, "name": "Test LARP", "version": "2.0.0", "sha256": sha});
        let mut zip = zip::ZipWriter::new(fs::File::create(&source).unwrap());
        zip.start_file("VI Mzz Engine.json", SimpleFileOptions::default()).unwrap();
        zip.write_all(&serde_json::to_vec(&manifest).unwrap()).unwrap();
        zip.start_file("bin/larp.exe", SimpleFileOptions::default()).unwrap();
        zip.write_all(binary).unwrap();
        zip.finish().unwrap();

        let record = install_archive(&paths, &source, None, false).unwrap();
        assert_eq!(record.sha256, sha);
        assert!(Path::new(&record.path).ends_with("bin/larp.exe"));
        assert!(!paths.settings_path().exists());
        assert_eq!(inventory(&paths, "", "")[0].path, record.path);

        let again = install_archive(&paths, &source, None, true).unwrap();
        let settings: serde_json::Value = serde_json::from_slice(&fs::read(paths.settings_path()).unwrap()).unwrap();
        assert_eq!(settings["runtime_path"].as_str(), Some(again.path.as_str()));
        fs::remove_dir_all(&root).unwrap();
    }
}

#[cfg(test)]
mod mods_radio_tests {
    use super::*;
    #[test]
    fn moonshot_radio_may_be_disabled_but_not_duplicated() {
        let root = std::env::temp_dir().join(format!("mzz-lmb-radio-{}", std::process::id()));
        fs::create_dir_all(root.join("plugins")).unwrap();
        let radio = root.join("plugins/vi_radio.asi");
        let off = root.join("plugins/vi_radio.asi.off");
        fs::write(&radio, b"example").unwrap();
        let mut m = RuntimeManifest { build_id: "mzz-lmb-090".into(), ..Default::default() };
        m.dependencies.insert("plugins/vi_radio.asi".into(), crate::hash_file(&radio));
        assert!(verify_dependencies(&root, &m).is_ok());
        fs::rename(&radio, &off).unwrap();
        assert!(verify_dependencies(&root, &m).is_ok());
        fs::write(&radio, b"example").unwrap();
        assert!(verify_dependencies(&root, &m).is_err());
        fs::remove_dir_all(&root).unwrap();
    }
    #[test]
    fn disabled_radio_still_requires_matching_hash() {
        let root=std::env::temp_dir().join(format!("mzz-radio-{}",std::process::id()));
        fs::create_dir_all(root.join("mods")).unwrap();
        let file=root.join("mods/vi_radio.asi.off");
        fs::write(&file,b"radio").unwrap();
        let mut m=RuntimeManifest::default();
        m.dependencies.insert("mods/vi_radio.asi".into(),crate::hash_file(&file));
        assert!(verify_dependencies(&root,&m).is_err());
        m.build_id="mzz-vodka-090-lite1".into();
        assert!(verify_dependencies(&root,&m).is_ok());
        fs::write(&file,b"changed").unwrap();
        assert!(verify_dependencies(&root,&m).is_err());
        fs::remove_file(&file).unwrap();
        assert!(verify_dependencies(&root,&m).is_err());
    }
}
