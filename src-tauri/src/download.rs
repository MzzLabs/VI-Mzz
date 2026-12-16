//! Visible, resumable HTTP downloads.
//!
//! The launcher never hides network activity. `curl.exe` is used as the
//! transport so the candidate has no extra TLS stack; every completed file is
//! checked against a caller-supplied SHA-256 before it can be used.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default, Serialize)]
pub struct DownloadStatus {
    pub state: String,
    pub url: String,
    pub destination: String,
    pub current: u64,
    pub total: u64,
    pub speed_bps: u64,
    pub message: String,
    pub error: String,
    pub sha256: String,
}

static STATUS: OnceLock<Mutex<DownloadStatus>> = OnceLock::new();
static PAUSE: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);

fn status() -> &'static Mutex<DownloadStatus> {
    STATUS.get_or_init(|| Mutex::new(DownloadStatus { state: "idle".into(), ..Default::default() }))
}

pub fn snapshot() -> DownloadStatus {
    status().lock().map(|s| s.clone()).unwrap_or_default()
}

fn update(f: impl FnOnce(&mut DownloadStatus)) {
    if let Ok(mut s) = status().lock() {
        f(&mut s);
    }
}

fn curl() -> &'static str {
    if Path::new(r"C:\Windows\System32\curl.exe").is_file() { r"C:\Windows\System32\curl.exe" } else { "curl.exe" }
}

fn safe_url(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    // Local fixtures only; never a remote plaintext source.
    url.starts_with("http://127.0.0.1:") || url.starts_with("http://localhost:")
}

fn safe_filename(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 180
        && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        && name != "."
        && name != ".."
}

fn content_length(url: &str) -> u64 {
    let output = crate::background_command(curl())
        .args(["-L", "-sI", "--max-time", "20", url])
        .output();
    let Ok(output) = output else { return 0 };
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines()
        .find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case("content-length").then(|| value.trim().parse().ok())?
        })
        .unwrap_or(0)
}

pub fn start(url: String, destination: String, filename: String, expected_sha256: String) -> Result<DownloadStatus, String> {
    if !safe_url(&url) {
        return Err("URL refusée : HTTPS requis (HTTP localhost toléré pour les tests).".into());
    }
    if !safe_filename(&filename) {
        return Err("Nom de fichier refusé.".into());
    }
    let mut guard = status().lock().map_err(|e| e.to_string())?;
    if guard.state == "running" {
        return Err("Un téléchargement est déjà en cours.".into());
    }
    let dest = PathBuf::from(&destination);
    fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let part = dest.join(format!("{filename}.part"));
    let final_path = dest.join(&filename);
    PAUSE.store(false, Ordering::SeqCst);
    CANCEL.store(false, Ordering::SeqCst);
    *guard = DownloadStatus {
        state: "running".into(),
        url: url.clone(),
        destination: final_path.display().to_string(),
        message: "Connexion…".into(),
        sha256: expected_sha256.clone(),
        total: content_length(&url),
        ..Default::default()
    };
    drop(guard);
    std::thread::spawn(move || run(url, dest, filename, expected_sha256, part, final_path));
    Ok(snapshot())
}

fn run(url: String, _dest: PathBuf, _filename: String, expected: String, part: PathBuf, final_path: PathBuf) {
    let args = [
        "-L".to_string(),
        "--fail".to_string(),
        "--retry".to_string(), "2".to_string(),
        "--connect-timeout".to_string(), "20".to_string(),
        "-C".to_string(), "-".to_string(),
        "-o".to_string(), part.display().to_string(),
        url.clone(),
    ];
    let child = crate::background_command(curl())
        .args(&args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn();
    let mut child: Child = match child {
        Ok(child) => child,
        Err(error) => {
            update(|s| { s.state = "failed".into(); s.error = format!("curl: {error}"); s.message = s.error.clone(); });
            return;
        }
    };
    let started = Instant::now();
    let mut last_size = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let mut last_tick = Instant::now();
    loop {
        if CANCEL.load(Ordering::SeqCst) || PAUSE.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            if CANCEL.load(Ordering::SeqCst) {
                let _ = fs::remove_file(&part);
                update(|s| { s.state = "cancelled".into(); s.message = "Téléchargement annulé.".into(); });
            } else {
                update(|s| { s.state = "paused".into(); s.message = "Téléchargement en pause.".into(); });
            }
            return;
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    let code = status.code().unwrap_or(-1);
                    update(|s| {
                        s.state = "failed".into();
                        s.error = format!("curl a échoué (code {code}).");
                        s.message = s.error.clone();
                    });
                    return;
                }
                break;
            }
            Ok(None) => {}
            Err(error) => {
                update(|s| { s.state = "failed".into(); s.error = error.to_string(); s.message = s.error.clone(); });
                return;
            }
        }
        let size = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if last_tick.elapsed() >= Duration::from_millis(400) {
            let speed = ((size.saturating_sub(last_size)) as f64 / last_tick.elapsed().as_secs_f64()) as u64;
            last_size = size;
            last_tick = Instant::now();
            update(|s| {
                s.current = size;
                s.speed_bps = speed;
                s.message = format!("{:.1} Mo reçus", size as f64 / 1e6);
            });
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    let size = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if size == 0 {
        update(|s| { s.state = "failed".into(); s.error = "Fichier vide.".into(); s.message = s.error.clone(); });
        return;
    }
    if !expected.is_empty() {
        update(|s| s.message = "Vérification SHA-256…".into());
        let actual = crate::hash_file(&part);
        if !actual.eq_ignore_ascii_case(&expected) {
            let _ = fs::remove_file(&part);
            update(|s| {
                s.state = "failed".into();
                s.error = format!("SHA-256 incorrect : {actual}");
                s.message = s.error.clone();
            });
            return;
        }
    }
    if final_path.exists() {
        let _ = fs::remove_file(&final_path);
    }
    if let Err(error) = fs::rename(&part, &final_path) {
        update(|s| { s.state = "failed".into(); s.error = error.to_string(); s.message = s.error.clone(); });
        return;
    }
    update(|s| {
        s.state = "done".into();
        s.current = size;
        s.total = size;
        s.speed_bps = 0;
        s.message = format!("Téléchargement terminé en {:.1} s.", started.elapsed().as_secs_f64());
    });
}

pub fn pause() -> Result<DownloadStatus, String> {
    let running = status().lock().map(|s| s.state == "running").unwrap_or(false);
    if !running {
        return Err("Aucun téléchargement en cours.".into());
    }
    PAUSE.store(true, Ordering::SeqCst);
    Ok(snapshot())
}

pub fn cancel() -> Result<DownloadStatus, String> {
    let state = status().lock().map(|s| s.state.clone()).unwrap_or_default();
    if state != "running" && state != "paused" {
        return Err("Aucun téléchargement à annuler.".into());
    }
    CANCEL.store(true, Ordering::SeqCst);
    if state == "paused" {
        update(|s| { s.state = "cancelled".into(); s.message = "Téléchargement annulé.".into(); });
    }
    Ok(snapshot())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_remote_plaintext_and_escaping_names() {
        assert!(!safe_url("http://example.com/file"));
        assert!(safe_url("https://github.com/file"));
        assert!(safe_url("http://127.0.0.1:8080/file"));
        assert!(!safe_filename("../evil"));
        assert!(!safe_filename("a/b"));
        assert!(safe_filename("VI-Mzz.zip"));
    }
}
