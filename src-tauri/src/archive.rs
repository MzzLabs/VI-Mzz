//! Safe archive inspection and extraction.
//!
//! A downloaded package is untrusted until proven otherwise: no absolute path,
//! no `..`, no symlink, no duplicate, a bounded total size, and a staging
//! directory outside the final location.

use serde::Serialize;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const MAX_FILES: usize = 200_000;
const MAX_TOTAL_BYTES: u64 = 64 * 1024 * 1024 * 1024;
const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
pub struct ArchiveEntry {
    pub name: String,
    pub size: u64,
    pub directory: bool,
    pub symlink: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ArchiveSummary {
    pub files: u64,
    pub directories: u64,
    pub bytes: u64,
    pub entries: Vec<ArchiveEntry>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ExtractReport {
    pub files: u64,
    pub bytes: u64,
    pub root: String,
}

fn safe_name(path: &Path) -> bool {
    if path.is_absolute() {
        return false;
    }
    for component in path.components() {
        match component {
            Component::Normal(_) => {}
            _ => return false,
        }
    }
    true
}

pub fn inspect(path: &Path) -> Result<ArchiveSummary, String> {
    let file = File::open(path).map_err(|e| format!("archive illisible: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("archive ZIP invalide: {e}"))?;
    if archive.len() > MAX_FILES {
        return Err(format!("archive refusée: {} entrées (max {MAX_FILES})", archive.len()));
    }
    let mut names = HashSet::new();
    let mut files = 0u64;
    let mut directories = 0u64;
    let mut bytes = 0u64;
    let mut entries = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|e| e.to_string())?;
        let name = entry.enclosed_name().ok_or_else(|| format!("entrée dangereuse refusée: {}", entry.name().map(|n| n.into_owned()).unwrap_or_else(|_| "<nom invalide>".into())))?;
        if !safe_name(&name) {
            return Err(format!("entrée dangereuse refusée: {}", entry.name().map(|n| n.into_owned()).unwrap_or_else(|_| "<nom invalide>".into())));
        }
        let key = name.to_string_lossy().replace('/', "\\").to_lowercase();
        if !names.insert(key) {
            return Err(format!("entrée dupliquée refusée: {}", entry.name().map(|n| n.into_owned()).unwrap_or_else(|_| "<nom invalide>".into())));
        }
        let mode = entry.unix_mode().unwrap_or(0);
        let symlink = mode & 0o170000 == 0o120000;
        if symlink {
            return Err(format!("lien symbolique refusé: {}", entry.name().map(|n| n.into_owned()).unwrap_or_else(|_| "<nom invalide>".into())));
        }
        if entry.size() > MAX_FILE_BYTES || bytes.saturating_add(entry.size()) > MAX_TOTAL_BYTES {
            return Err("archive refusée: taille non bornée".into());
        }
        if entry.is_dir() {
            directories += 1;
        } else {
            files += 1;
            bytes += entry.size();
        }
        entries.push(ArchiveEntry {
            name: name.to_string_lossy().replace('\\', "/"),
            size: entry.size(),
            directory: entry.is_dir(),
            symlink,
        });
    }
    Ok(ArchiveSummary { files, directories, bytes, entries })
}

pub fn extract_safe(
    archive_path: &Path,
    destination: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, u64),
) -> Result<ExtractReport, String> {
    let summary = inspect(archive_path)?;
    let total = summary.bytes;
    let staging = destination.with_extension(format!("staging-{}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|e| format!("staging impossible: {e}"))?;
    let result = (|| -> Result<ExtractReport, String> {
        let file = File::open(archive_path).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        let mut written = 0u64;
        let mut count = 0u64;
        for index in 0..archive.len() {
            if cancel.load(Ordering::SeqCst) {
                return Err("extraction annulée".into());
            }
            let mut entry = archive.by_index(index).map_err(|e| e.to_string())?;
            let name = entry.enclosed_name().ok_or_else(|| "entrée dangereuse".to_string())?;
            if !safe_name(&name) {
                return Err("entrée dangereuse".into());
            }
            let target = staging.join(&name);
            if entry.is_dir() {
                fs::create_dir_all(&target).map_err(|e| e.to_string())?;
                continue;
            }
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut output = File::create(&target).map_err(|e| e.to_string())?;
            let mut buffer = [0u8; 64 * 1024];
            loop {
                if cancel.load(Ordering::SeqCst) {
                    return Err("extraction annulée".into());
                }
                let read = entry.read(&mut buffer).map_err(|e| e.to_string())?;
                if read == 0 {
                    break;
                }
                output.write_all(&buffer[..read]).map_err(|e| e.to_string())?;
                written += read as u64;
                progress(written, total);
            }
            count += 1;
        }
        if destination.exists() {
            return Err(format!("la destination existe déjà: {}", destination.display()));
        }
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::rename(&staging, destination).map_err(|e| format!("publication impossible: {e}"))?;
        Ok(ExtractReport { files: count, bytes: written, root: destination.display().to_string() })
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    fn make_zip(path: &Path, names: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        for (name, bytes) in names {
            writer.start_file(*name, SimpleFileOptions::default()).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }

    #[test]
    fn inspects_and_extracts_a_neutral_zip() {
        let root = std::env::temp_dir().join(format!("mzz-zip-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let zip = root.join("fixture.zip");
        make_zip(&zip, &[("readme.txt", b"hello"), ("data/a.bin", b"1234")]);
        let summary = inspect(&zip).unwrap();
        assert_eq!(summary.files, 2);
        assert_eq!(summary.bytes, 9);
        let dest = root.join("out");
        let report = extract_safe(&zip, &dest, &AtomicBool::new(false), |_, _| {}).unwrap();
        assert_eq!(report.files, 2);
        assert_eq!(fs::read_to_string(dest.join("readme.txt")).unwrap(), "hello");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_parent_traversal() {
        let root = std::env::temp_dir().join(format!("mzz-zip-evil-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let zip = root.join("evil.zip");
        make_zip(&zip, &[("../evil.txt", b"x")]);
        assert!(inspect(&zip).is_err());
        let _ = fs::remove_dir_all(root);
    }
}
