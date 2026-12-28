//! Recent base pipelines that blocked a draw, kept apart from the cache blobs.
use std::collections::HashSet;
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::Mutex;

const FILE: &str = "stalled-pipelines.txt";
const LIMIT: usize = 32;
const MAX_FILE_BYTES: u64 = 4096;
static PENDING: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn remember(keys: &mut Vec<String>, key: &str) {
    keys.retain(|old| old != key);
    if keys.len() == LIMIT {
        keys.remove(0);
    }
    keys.push(key.to_owned());
}

fn read(path: &Path) -> Vec<String> {
    let mut keys = Vec::new();
    let mut contents = String::new();
    if let Ok(file) = std::fs::File::open(path)
        && file.take(MAX_FILE_BYTES).read_to_string(&mut contents).is_ok()
    {
        for key in contents.lines() {
            if key.len() == 32 && key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
                remember(&mut keys, key);
            }
        }
    }
    keys
}

pub(super) fn previous() -> HashSet<String> {
    super::blobs::dir()
        .map(|dir| read(&dir.join(FILE)).into_iter().collect())
        .unwrap_or_default()
}

pub(super) fn note(key: &str) {
    if super::blobs::dir().is_some() {
        remember(&mut PENDING.lock().unwrap_or_else(|e| e.into_inner()), key);
    }
}

pub(super) fn waiting() -> bool {
    !PENDING.lock().unwrap_or_else(|e| e.into_inner()).is_empty()
}

// Called only by the serialized metadata writer, never by a draw thread.
pub(super) fn flush() -> io::Result<()> {
    let Some(dir) = super::blobs::dir() else { return Ok(()) };
    let pending = std::mem::take(&mut *PENDING.lock().unwrap_or_else(|e| e.into_inner()));
    if pending.is_empty() {
        return Ok(());
    }
    let path = dir.join(FILE);
    let mut keys = read(&path);
    for key in &pending {
        remember(&mut keys, key);
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let result = std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::File::create(&tmp))
        .and_then(|mut file| {
            file.write_all((keys.join("\n") + "\n").as_bytes())?;
            file.sync_data()
        })
        .and_then(|()| std::fs::rename(&tmp, &path));
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
        let mut queued = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        let mut retry = pending;
        for key in queued.iter() {
            remember(&mut retry, key);
        }
        *queued = retry;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stalled_history_is_recent_bounded_and_unique() {
        let mut keys = Vec::new();
        for i in 0..LIMIT {
            remember(&mut keys, &i.to_string());
        }
        remember(&mut keys, "0");
        remember(&mut keys, "next");
        assert_eq!(keys.len(), LIMIT);
        assert_eq!(keys.first().map(String::as_str), Some("2"));
        assert_eq!(&keys[LIMIT - 2..], ["0", "next"]);
    }
}
