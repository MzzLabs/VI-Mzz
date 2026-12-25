//! Stable-channel update manifest for the launcher and its runtime component.
//!
//! Checking and staging are implemented; replacing the running launcher is
//! delegated to the signed NSIS installer only after an explicit user action.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
#[cfg(not(windows))]
use std::process::Command;

pub const CURRENT_LAUNCHER: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_UPDATE_URL: &str = include_str!("../update-url.txt");
const RUNTIME_CATALOG_URL: &str = "https://raw.githubusercontent.com/MzzLabs/VI-Mzz/main/updates/runtimes.json";

#[derive(Deserialize)]
struct RuntimeCatalog {
    schema: u32,
    versions: Vec<Component>,
}

fn parse_runtime_catalog(bytes: &[u8]) -> Result<Vec<Component>, String> {
    let catalog: RuntimeCatalog = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    if catalog.schema != 1 {
        return Err("Format du catalogue de runtimes inconnu.".into());
    }
    let mut valid = Vec::new();
    for entry in catalog.versions {
        if entry.version.trim().is_empty() || !entry.url.starts_with("https://")
            || entry.sha256.len() != 64 || !entry.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            || entry.signature.trim().is_empty()
            || (!entry.min_launcher.is_empty() && version_gt(&entry.min_launcher, CURRENT_LAUNCHER))
        {
            continue;
        }
        valid.push(entry);
    }
    Ok(valid)
}

pub fn runtime_catalog() -> Result<Vec<Component>, String> {
    let output = crate::background_command(curl())
        .args(["--fail", "--silent", "--show-error", "--max-time", "8",
            "--max-filesize", "524288", "--write-out", "\\n%{http_code}", RUNTIME_CATALOG_URL])
        .output().map_err(|error| error.to_string())?;
    if output.stdout.ends_with(b"\n404") {
        return Ok(Vec::new());
    }
    if !output.status.success() {
        return Err("Catalogue GitHub indisponible. Les versions installées restent accessibles.".into());
    }
    let (body, _) = output.stdout.iter().rposition(|byte| *byte == b'\n').map(|split| output.stdout.split_at(split))
        .ok_or("Réponse du catalogue invalide.")?;
    parse_runtime_catalog(body)
}

pub const GITHUB_RELEASE_PAGE: &str = "https://github.com/MzzLabs/VI-Mzz/releases/latest";
const GITHUB_RELEASE_API: &str = "https://api.github.com/repos/MzzLabs/VI-Mzz/releases/latest";
pub const TRUSTED_UPDATE_PUBKEY: &str = include_str!("../update-pubkey.txt");

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Component {
    #[serde(default)] pub version: String,
    #[serde(default)] pub url: String,
    #[serde(default)] pub sha256: String,
    #[serde(default)] pub size: u64,
    #[serde(default)] pub signature: String,
    #[serde(default)] pub notes: String,
    #[serde(default)] pub min_launcher: String,
    #[serde(default)] pub translator: String,
    #[serde(default)] pub cache_sha: String,
    #[serde(default)] pub contract: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UpdateManifest {
    #[serde(default)] pub schema: u32,
    #[serde(default)] pub channel: String,
    #[serde(default)] pub generated_at: String,
    #[serde(default)] pub launcher: Component,
    #[serde(default)] pub runtime: Component,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct UpdateCheck {
    pub available: bool,
    pub unpublished: bool,
    pub current: String,
    pub latest: String,
    pub channel: String,
    pub launcher_url: String,
    pub launcher_sha256: String,
    pub launcher_signature: String,
    pub launcher_size: u64,
    pub runtime_version: String,
    pub runtime_translator: String,
    pub runtime_cache_sha: String,
    pub runtime_contract: u32,
    pub runtime_url: String,
    pub runtime_sha256: String,
    pub runtime_signature: String,
    pub runtime_size: u64,
    pub runtime_notes: String,
    pub notes: String,
    pub error: String,
    pub source: String,
}

fn curl() -> &'static str {
    if Path::new(r"C:\Windows\System32\curl.exe").is_file() { r"C:\Windows\System32\curl.exe" } else { "curl.exe" }
}

pub fn parse(bytes: &[u8]) -> Result<UpdateManifest, String> {
    if bytes.len() > 2 * 1024 * 1024 {
        return Err("manifeste trop volumineux".into());
    }
    let manifest: UpdateManifest = serde_json::from_slice(bytes).map_err(|e| format!("manifeste JSON invalide: {e}"))?;
    if manifest.schema != 1 {
        return Err(format!("schéma de manifeste non supporté: {}", manifest.schema));
    }
    if manifest.channel != "stable" {
        return Err(format!("canal refusé: {}", manifest.channel));
    }
    if manifest.launcher.version.is_empty() || manifest.launcher.url.is_empty() {
        return Err("manifeste incomplet: launcher.version/url requis".into());
    }
    if !manifest.launcher.url.starts_with("https://") {
        return Err("URL de mise à jour non HTTPS refusée".into());
    }
    if manifest.launcher.sha256.len() != 64 || !manifest.launcher.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("SHA-256 du launcher invalide".into());
    }
    Ok(manifest)
}

pub fn check_url(url: &str) -> UpdateCheck {
    let mut out = UpdateCheck {
        current: CURRENT_LAUNCHER.into(),
        source: url.into(),
        ..Default::default()
    };
    if !url.starts_with("https://") && !url.starts_with("http://127.0.0.1:") && !url.starts_with("http://localhost:") {
        out.error = "URL HTTPS requise.".into();
        return out;
    }
    let output = crate::background_command(curl())
        .args(["-L", "-sS", "--fail", "--max-time", "30", "--max-filesize", "2097152",
            "--write-out", "\\n%{http_code}", url])
        .output();
    let output = match output {
        Ok(output) if output.status.success() => output,
        Ok(output) => {
            if url == DEFAULT_UPDATE_URL.trim() && output.stdout.ends_with(b"\n404") {
                return check_github_release(out);
            }
            out.error = format!("Téléchargement du manifeste échoué: {}", String::from_utf8_lossy(&output.stderr).trim());
            return out;
        }
        Err(error) => {
            out.error = format!("curl indisponible: {error}");
            return out;
        }
    };
    let Some(split) = output.stdout.iter().rposition(|byte| *byte == b'\n') else {
        out.error = "Code HTTP du manifeste introuvable.".into();
        return out;
    };
    let manifest_bytes = &output.stdout[..split];
    if url.starts_with("https://") {
        let signature_url = format!("{url}.sig");
        let signature_output = crate::background_command(curl())
            .args(["-L", "-sS", "--fail", "--max-time", "30", &signature_url])
            .output();
        let signature = match signature_output {
            Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout).trim().to_string(),
            Ok(output) => {
                out.error = format!("Signature du manifeste indisponible: {}", String::from_utf8_lossy(&output.stderr).trim());
                return out;
            }
            Err(error) => {
                out.error = format!("curl indisponible pour la signature: {error}");
                return out;
            }
        };
        if let Err(error) = verify_bytes(manifest_bytes, &signature, "") {
            out.error = format!("Manifeste non authentifié: {error}");
            return out;
        }
    }
    match parse(manifest_bytes) {
        Ok(manifest) => {
            out.channel = manifest.channel.clone();
            out.latest = manifest.launcher.version.clone();
            out.launcher_url = manifest.launcher.url.clone();
            out.launcher_sha256 = manifest.launcher.sha256.clone();
            out.launcher_signature = manifest.launcher.signature.clone();
            out.launcher_size = manifest.launcher.size;
            out.runtime_version = manifest.runtime.version.clone();
            out.runtime_translator = manifest.runtime.translator.clone();
            out.runtime_cache_sha = manifest.runtime.cache_sha.clone();
            out.runtime_contract = manifest.runtime.contract;
            out.runtime_url = manifest.runtime.url.clone();
            out.runtime_sha256 = manifest.runtime.sha256.clone();
            out.runtime_signature = manifest.runtime.signature.clone();
            out.runtime_size = manifest.runtime.size;
            out.runtime_notes = manifest.runtime.notes.clone();
            out.notes = manifest.launcher.notes.clone();
            out.available = version_gt(&manifest.launcher.version, CURRENT_LAUNCHER);
            out
        }
        Err(error) => {
            out.error = error;
            out
        }
    }
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    size: u64,
    state: String,
}

fn check_github_release(mut out: UpdateCheck) -> UpdateCheck {
    out.channel = "stable".into();
    out.source = GITHUB_RELEASE_PAGE.into();
    let output = crate::background_command(curl())
        .args(["--fail", "-sS", "--max-time", "10", "--max-filesize", "2097152",
            "-A", "VI-Mzz-Launcher", "--write-out", "\\n%{http_code}", GITHUB_RELEASE_API])
        .output();
    let release = match output {
        Ok(value) if value.status.success() => value.stdout.rsplitn(2, |b| *b == b'\n')
            .nth(1).and_then(|bytes| serde_json::from_slice::<GitHubRelease>(bytes).ok()),
        Ok(value) if value.stdout.ends_with(b"\n404") => {
            out.unpublished = true;
            return out;
        }
        _ => None,
    };
    let Some(release) = release else {
        out.error = "Impossible de vérifier les releases du launcher sur GitHub.".into();
        return out;
    };
    if release.draft || release.prerelease || !release.assets.iter().any(|asset|
        asset.name.to_ascii_lowercase().ends_with("_x64-setup.exe") && asset.size > 0 && asset.state == "uploaded")
    {
        out.unpublished = true;
        return out;
    }
    out.latest = release.tag_name;
    out.available = version_gt(&out.latest, CURRENT_LAUNCHER);
    if out.available {
        out.notes = "L’installateur est disponible sur GitHub.".into();
    }
    out
}

pub fn version_gt(candidate: &str, current: &str) -> bool {
    let Ok(candidate) = semver::Version::parse(candidate.trim_start_matches('v')) else { return false };
    let Ok(current) = semver::Version::parse(current.trim_start_matches('v')) else { return false };
    candidate > current
}

pub fn verify_bytes(bytes: &[u8], signature: &str, public_key: &str) -> Result<String, String> {
    if signature.trim().is_empty() {
        return Err("signature absente".into());
    }
    let public_key = if public_key.trim().is_empty() {
        TRUSTED_UPDATE_PUBKEY.trim()
    } else {
        public_key.trim()
    };
    let key = minisign_verify::PublicKey::from_base64(public_key).map_err(|e| format!("clé publique: {e}"))?;
    use base64::prelude::*;
    let decoded;
    let signature_text = if signature.contains("untrusted comment") {
        signature
    } else {
        decoded = BASE64_STANDARD.decode(signature.trim()).map_err(|e| format!("signature base64: {e}"))?;
        std::str::from_utf8(&decoded).map_err(|e| format!("signature UTF-8: {e}"))?
    };
    let sig = minisign_verify::Signature::decode(signature_text).map_err(|e| format!("signature: {e}"))?;
    key.verify(bytes, &sig, false).map_err(|e| format!("signature invalide: {e}"))?;
    Ok("SIGNED".into())
}

pub fn verify_artifact(path: &Path, sha256: &str, signature: &str, public_key: &str) -> Result<String, String> {
    if !path.is_file() {
        return Err("artefact introuvable".into());
    }
    let actual = crate::hash_file(path);
    if sha256.len() != 64 || !actual.eq_ignore_ascii_case(sha256) {
        return Err(format!("SHA-256 incorrect: {actual}"));
    }
    if signature.trim().is_empty() {
        return Err("signature absente : un SHA-256 seul ne prouve pas l’authenticité".into());
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    verify_bytes(&bytes, signature, public_key)
}

/// Explicit, user-triggered launcher replacement. The installer path must stay
/// inside the launcher's updates directory.
pub fn apply_launcher(updates_root: &Path, installer: &Path, sha256: &str, signature: &str) -> Result<(), String> {
    let installer = validated_installer(updates_root, installer)?;
    verify_artifact(&installer, sha256, signature, "")?;
    launch_installer(&installer)?;
    crate::logging::event("updates", "info", "installer_launched", serde_json::json!({"installer": installer.display().to_string()}));
    std::process::exit(0);
}

fn validated_installer(updates_root: &Path, installer: &Path) -> Result<PathBuf, String> {
    let root = updates_root.canonicalize().map_err(|e| e.to_string())?;
    let installer = installer.canonicalize().map_err(|e| e.to_string())?;
    if !installer.starts_with(&root) || !installer.is_file() {
        return Err("installateur hors du dossier de mises à jour".into());
    }
    if installer.extension().is_none_or(|ext| !ext.eq_ignore_ascii_case("exe")) {
        return Err("installateur attendu (.exe)".into());
    }
    Ok(installer)
}

#[cfg(windows)]
fn launch_installer(installer: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let mut verb: Vec<u16> = "runas".encode_utf16().collect();
    verb.push(0);
    let mut params: Vec<u16> = "/S /UPDATE /R".encode_utf16().collect();
    params.push(0);
    let file: Vec<u16> = installer.as_os_str().encode_wide().chain(Some(0)).collect();
    let directory: Vec<u16> = installer
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            directory.as_ptr(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize > 32 {
        Ok(())
    } else {
        let code = unsafe { GetLastError() };
        Err(format!(
            "lancement élevé de l’installateur refusé ou impossible (ShellExecute {result:?}, erreur Windows {code})"
        ))
    }
}

#[cfg(not(windows))]
fn launch_installer(installer: &Path) -> Result<(), String> {
    Command::new(installer)
        .args(["/S", "/UPDATE", "/R"])
        .current_dir(installer.parent().unwrap_or_else(|| Path::new(".")))
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("lancement de l’installateur: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_without_lexicographic_errors() {
        assert!(version_gt("1.0.1", "1.0.0"));
        assert!(version_gt("1.10.0", "1.9.9"));
        assert!(!version_gt("1.0.0", "1.0.0"));
        assert!(!version_gt("0.9.9", "1.0.0"));
    }

    #[test]
    #[ignore = "network: run against the published stable manifest"]
    fn live_manifest_is_signed_and_newer_than_1_0_4() {
        let check = check_url(DEFAULT_UPDATE_URL.trim());
        assert!(check.error.is_empty(), "{}", check.error);
        assert!(version_gt(&check.latest, "1.0.4"), "latest = {}", check.latest);
        assert!(check.launcher_url.starts_with("https://"));
        assert_eq!(check.launcher_sha256.len(), 64);
        assert!(!check.launcher_signature.is_empty());
        assert!(!check.runtime_url.is_empty());
        assert_eq!(check.runtime_sha256.len(), 64);
        assert!(!check.runtime_signature.is_empty());
    }

    #[test]
    fn the_public_1_0_0_generation_is_carried_by_technical_1_1_0() {
        // The public reset must not be used as the package version: 1.0.0 is
        // older than the installed 1.0.4. The technical package stays 1.1.0 so
        // the anti-downgrade comparison keeps working.
        assert!(version_gt("1.1.0", "1.0.4"));
        assert!(!version_gt("1.0.0", "1.0.4"));
    }

    #[test]
    fn refuses_installers_outside_the_updates_directory_or_without_exe_extension() {
        let root = std::env::temp_dir().join(format!("mzz-update-test-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let inside = root.join("setup.exe");
        std::fs::write(&inside, b"stub").unwrap();
        let outside_dir = root.with_extension("outside");
        std::fs::create_dir_all(&outside_dir).unwrap();
        let outside = outside_dir.join("setup.exe");
        std::fs::write(&outside, b"stub").unwrap();
        assert!(super::validated_installer(&root, &inside).is_ok());
        assert!(super::validated_installer(&root, &outside).is_err());
        let wrong = root.join("setup.zip");
        std::fs::write(&wrong, b"stub").unwrap();
        assert!(super::validated_installer(&root, &wrong).is_err());
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside_dir);
    }

    #[test]
    fn rejects_an_unsigned_or_malformed_manifest_signature() {
        assert!(super::verify_bytes(b"{}", "", "").is_err());
        assert!(super::verify_bytes(b"{}", "AAAA", "").is_err());
    }

    #[test]
    fn rejects_wrong_channel_and_non_https() {
        let bad = br#"{"schema":1,"channel":"beta","launcher":{"version":"1.0.1","url":"https://x/y","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}}"#;
        assert!(parse(bad).is_err());
        let bad = br#"{"schema":1,"channel":"stable","launcher":{"version":"1.0.1","url":"http://x/y","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}}"#;
        assert!(parse(bad).is_err());
        let good = br#"{"schema":1,"channel":"stable","launcher":{"version":"1.0.1","url":"https://x/y","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}}"#;
        assert!(parse(good).is_ok());
    }
}
