use serde_json::{json, Value};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const SITE: &str = "https://portwatch-vi.xyz/";
const FEED: &str = "https://portwatch-vi.xyz/data/community.json";
static CATALOG: Mutex<Option<(Instant, Value)>> = Mutex::new(None);
static HARDWARE: OnceLock<Value> = OnceLock::new();

fn bundled() -> Value {
    serde_json::from_str(include_str!("../../ui/assets/community/catalog.json"))
        .unwrap_or_else(|_| json!({"records": []}))
}

fn repo_url(repo: &str) -> Option<String> {
    let (owner, project) = repo.split_once('/')?;
    let valid = |part: &str| !part.is_empty() && part != "." && part != ".."
        && part.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c));
    (valid(owner) && valid(project)).then(|| format!("https://github.com/{repo}"))
}

fn normalize(feed: &Value) -> Option<Value> {
    let updated = feed["updated"].as_str()?;
    let snapshot = bundled();
    let mut records = Vec::new();
    for (id, build) in feed["builds"].as_object()? {
        if matches!(build["status"].as_str(), Some("retired" | "blocked" | "archived")) { continue; }
        let Some(repo) = build["repo"].as_str() else { continue };
        let Some(url) = repo_url(repo) else { continue };
        let old = snapshot["records"].as_array().and_then(|list| list.iter().find(|row| row["id"].as_str() == Some(id)));
        let mode_record = |value: &Value| {
            let score = value["score"].as_f64().or_else(|| value["lab"]["score"].as_f64())?;
            if !(0.0..=100.0).contains(&score) { return None; }
            Some(json!({
                "score": score, "fps": value["fps"].as_f64().or_else(|| value["gta"]["fps"].as_f64()),
                "reports": value["reports"].as_u64().unwrap_or_default(),
                "byVendor": value["byVendor"], "byOs": value["byOs"]
            }))
        };
        let mut modes = serde_json::Map::new();
        for mode in ["on", "off"] {
            if let Some(row) = mode_record(&build["modes"][mode]) { modes.insert(mode.into(), row); }
        }
        if modes.is_empty() {
            if let Some(mode @ ("on" | "off")) = build["rt"].as_str() {
                if let Some(row) = mode_record(build) { modes.insert(mode.into(), row); }
            }
        }
        records.push(json!({"id": id, "name": old.and_then(|row| row["name"].as_str()).or(build["name"].as_str()).unwrap_or(id),
            "url": url, "avatar": old.and_then(|row| row["avatar"].as_str()),
            "testers": build["testers"].as_u64().unwrap_or_default(), "modes": modes}));
    }
    (!records.is_empty()).then(|| json!({"updated": updated, "records": records}))
}

fn hardware() -> Value {
    HARDWARE.get_or_init(|| {
        let windows = std::env::var_os("SystemRoot");
        let Some(root) = windows else { return json!({}) };
        let powershell = std::path::PathBuf::from(root).join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let output = crate::background_command(powershell).args(["-NoProfile", "-NonInteractive", "-Command",
            "[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); $g = @(Get-CimInstance Win32_VideoController -OperationTimeoutSec 3 | Where-Object PNPDeviceID -like 'PCI*' | Select-Object Name,PNPDeviceID); $c = Get-CimInstance Win32_Processor -OperationTimeoutSec 3 | Select-Object -First 1; @{gpu=$g;cpu=$c.Name} | ConvertTo-Json -Compress"]).output();
        let data: Value = output.ok().filter(|o| o.status.success())
            .and_then(|o| serde_json::from_slice(&o.stdout).ok()).unwrap_or_default();
        let adapters: Vec<Value> = data["gpu"].as_array().into_iter().flatten().filter_map(|adapter| {
            let name = adapter["Name"].as_str()?;
            let id = adapter["PNPDeviceID"].as_str()?.to_ascii_uppercase();
            let vendor = if id.contains("VEN_10DE") { "NVIDIA" } else if id.contains("VEN_1002") { "AMD" }
                else if id.contains("VEN_8086") { "Intel" } else { return None };
            Some(json!({"name": name, "vendor": vendor}))
        }).collect();
        json!({"adapters": adapters, "cpu": data["cpu"]})
    }).clone()
}

#[tauri::command(async)]
pub fn community_catalog(force: Option<bool>) -> Value {
    let Ok(mut cache) = CATALOG.lock() else { return bundled() };
    if force != Some(true) {
        if let Some((at, value)) = cache.as_ref() {
            if at.elapsed() < Duration::from_secs(300) { return value.clone(); }
        }
    }
    let file = crate::local_root().join("portwatch-community.json");
    let remote = crate::background_command("curl.exe")
        .args(["--fail", "--silent", "--show-error", "--proto", "=https", "--max-time", "8",
            "--max-filesize", "2097152", FEED]).output().ok().filter(|o| o.status.success())
        .and_then(|o| serde_json::from_slice::<Value>(&o.stdout).ok());
    let mut result = if let Some(value) = remote.as_ref().and_then(normalize) {
        if let Some(bytes) = remote.as_ref().and_then(|raw| serde_json::to_vec(raw).ok()) {
            let _ = crate::atomic_write(&file, &bytes);
        }
        value
    } else {
        let mut value = fs_catalog(&file).unwrap_or_else(bundled);
        value["offline"] = json!(true);
        value
    };
    result["hardware"] = hardware();
    *cache = Some((Instant::now(), result.clone()));
    result
}

fn fs_catalog(file: &Path) -> Option<Value> {
    if std::fs::metadata(file).ok()?.len() > 2 * 1024 * 1024 { return None; }
    normalize(&serde_json::from_slice(&std::fs::read(file).ok()?).ok()?)
}

#[tauri::command]
pub fn open_community_source(project: String) -> Result<(), String> {
    if project == "portwatch" { return crate::open_path(Path::new(SITE)); }
    let cached = CATALOG.lock().map_err(|error| error.to_string())?;
    let snapshot = cached.as_ref().map(|(_, value)| value.clone()).unwrap_or_else(bundled);
    let url = snapshot["records"].as_array().and_then(|records| records.iter()
        .find(|row| row["id"].as_str() == Some(project.as_str())))
        .and_then(|row| row["url"].as_str()).ok_or("Source communautaire inconnue.")?;
    crate::open_path(Path::new(url))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_published_vendor_figures_and_skips_retired_projects() {
        let catalog = normalize(&json!({
            "updated": "2026-12-14T06:07:31Z",
            "builds": {
                "vodka": {"repo": "skuza-oss/vodka", "modes": {"off": {
                    "score": 93.3, "fps": 32.9, "reports": 382,
                    "byVendor": {"NVIDIA": {"fps": 33.5, "reports": 347}}
                }}},
                "retired": {"repo": "owner/old", "status": "retired"},
                "unsupported": {"repo": "owner/../wrong"}
            }
        })).unwrap();
        let rows = catalog["records"].as_array().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["modes"]["off"]["byVendor"]["NVIDIA"]["reports"], 347);
        assert_eq!(rows[0]["modes"]["off"]["score"], 93.3);
    }
}
