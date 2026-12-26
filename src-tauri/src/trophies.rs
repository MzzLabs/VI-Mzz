//! Trophées: the game's 55-trophy catalogue, the readable part of an Xbox
//! ASAV save, and the launcher's own persistent registry.
//!
//! The ASAV header is read without key material. When a local
//! `xbox-keys.json` is present, the encrypted JSAV payload is decoded too:
//! play time, story and overall completion, the 35-line 100% checklist and
//! the 54 profile awards. Without those keys the page falls back to the
//! header and says so. A trophy whose condition cannot be proven is reported
//! `unknown`, never invented; no save file is ever written.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Emitter};

const HEADER: usize = 0x170;
const TAG: usize = 32;
const MAGIC: &[u8; 4] = b"ASAV";
const STORY_KIND: u32 = 1;
const STORY_MODE: u32 = 3;
const STORY_FLAGS: u32 = 0x180;
const CHECKSUM_SEED: u32 = 0x4BF6_72ED;
const AUTOSAVE_SLOT: &str = "SARC0015";

const CATALOG: &str = include_str!("../data/trophies.json");

#[derive(Deserialize)]
struct CatalogFile {
    version: u32,
    trophies: Vec<CatalogTrophy>,
}

#[derive(Deserialize, Clone)]
pub struct CatalogTrophy {
    pub id: String,
    pub name: String,
    pub description_fr: String,
    pub description_en: String,
    pub grade: String,
    pub hidden: bool,
    pub verify: String,
    #[serde(default)]
    pub reason: Option<String>,
}

fn catalog() -> &'static CatalogFile {
    static DATA: OnceLock<CatalogFile> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(CATALOG).expect("the embedded trophy catalogue"))
}

/// One story save the launcher can read without the key material.
#[derive(Clone, Debug, Serialize)]
pub struct SaveSlot {
    pub profile: String,
    pub slot: String,
    pub autosave: bool,
    pub title: String,
    pub saved_unix: u64,
    pub completion: f32,
    /// The committed container version (`v854` gives 854).
    pub version: u32,
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Serialize)]
pub struct Stats {
    pub playtime_s: Option<u64>,
    pub story_percent: Option<f32>,
    pub overall_percent: Option<f32>,
    pub chapter: Option<u32>,
    pub mission: Option<String>,
    pub missions_completed: Option<u32>,
    pub awards_done: Option<u32>,
    pub awards_total: Option<u32>,
    pub detailed: bool,
    pub saved_unix: Option<u64>,
    pub slot: Option<String>,
}

#[derive(Serialize)]
pub struct GradeCount {
    pub obtained: u32,
    pub total: u32,
}

#[derive(Serialize)]
pub struct Counts {
    pub total: u32,
    pub obtained: u32,
    pub locked: u32,
    pub partial: u32,
    pub unknown: u32,
    pub percent: f32,
    pub by_grade: BTreeMap<String, GradeCount>,
}

#[derive(Serialize)]
pub struct TrophyRow {
    pub id: String,
    pub name: String,
    pub description: String,
    pub description_en: String,
    pub grade: String,
    pub hidden: bool,
    pub state: String,
    pub deduced: bool,
    pub value: Option<f32>,
    pub of: Option<f32>,
    pub unit: Option<String>,
    pub detected_at: Option<u64>,
    pub reason: Option<String>,
    pub evidence: Option<String>,
}

#[derive(Serialize)]
pub struct TrophiesView {
    pub available: bool,
    pub message: String,
    pub profile: String,
    pub save: Option<SaveSlot>,
    pub slots: Vec<SaveSlot>,
    pub stats: Stats,
    pub counts: Counts,
    pub trophies: Vec<TrophyRow>,
    pub completion: Vec<crate::save_reader::CompletionLine>,
    #[serde(skip)]
    pub(crate) current_awards: Vec<String>,
    pub catalog_version: u32,
    pub(crate) missions: Vec<crate::save_progress::MissionRow>,
    pub(crate) additional_rewards: [crate::ultimate::PackSummary; 2],
    #[serde(skip)]
    pub(crate) save_progress: crate::save_progress::Progress,
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct RegistryEntry {
    #[serde(default)]
    detected_at: Option<u64>,
    #[serde(default)]
    evidence: String,
    #[serde(default)]
    deduced: bool,
}

#[derive(Serialize, Deserialize, Default)]
struct Registry {
    #[serde(default = "one")]
    version: u32,
    #[serde(default)]
    profile: String,
    #[serde(default)]
    catalog: u32,
    #[serde(default)]
    trophies: BTreeMap<String, RegistryEntry>,
}

fn one() -> u32 {
    1
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|u| *u != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

fn ascii(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_string()
}

/// Jenkins one-at-a-time over signed bytes, over the 0x170-byte header with
/// the checksum field zeroed. Same seed and order as the game.
fn header_checksum(raw: &[u8]) -> u32 {
    let mut hash = CHECKSUM_SEED;
    for i in 0..HEADER {
        let byte = if (0x160..0x164).contains(&i) {
            0
        } else {
            raw.get(i).copied().unwrap_or(0) as i8 as i32
        };
        hash = hash.wrapping_add(byte as u32);
        hash = hash.wrapping_add(hash << 10);
        hash ^= hash >> 6;
    }
    hash = hash.wrapping_add(hash << 3);
    hash ^= hash >> 11;
    hash = hash.wrapping_add(hash << 15);
    hash
}

fn u32_at(raw: &[u8], at: usize) -> Option<u32> {
    raw.get(at..at + 4)
        .and_then(|b| b.try_into().ok())
        .map(u32::from_le_bytes)
}

fn u64_at(raw: &[u8], at: usize) -> Option<u64> {
    raw.get(at..at + 8)
        .and_then(|b| b.try_into().ok())
        .map(u64::from_le_bytes)
}

fn f32_at(raw: &[u8], at: usize) -> Option<f32> {
    raw.get(at..at + 4)
        .and_then(|b| b.try_into().ok())
        .map(f32::from_le_bytes)
}

/// The ASAV header of a story save, or `None` for anything that is not one
/// the game wrote: magic, kind, mode, flags, checksum, sizes, slot and a
/// finite 0..100 completion.
fn parse_header(raw: &[u8], version: u32, path: &Path, profile: &str) -> Option<SaveSlot> {
    if raw.len() < HEADER + TAG || raw.get(..4)? != MAGIC {
        return None;
    }
    if u32_at(raw, 4)? != 2
        || u32_at(raw, 8)? != STORY_KIND
        || u32_at(raw, 0xC)? != STORY_MODE
        || u32_at(raw, 0x10)? != STORY_FLAGS
        || u32_at(raw, 0x14)? as usize != HEADER
    {
        return None;
    }
    let clear = u32_at(raw, 0x18)? as usize;
    let decoded = u32_at(raw, 0x1C)? as usize;
    let end = u32_at(raw, 0x168)? as usize;
    if end < HEADER + 16 + TAG || end > raw.len() || (end - HEADER - TAG) % 16 != 0 {
        return None;
    }
    if !(HEADER < clear && clear <= end - TAG) {
        return None;
    }
    if !(HEADER < decoded && decoded <= HEADER + 64 * 1024 * 1024) {
        return None;
    }
    if header_checksum(raw) != u32_at(raw, 0x160)? {
        return None;
    }
    let slot = ascii(&raw[0x128..0x150]);
    if !slot.starts_with("SARC") || slot.len() < 8 {
        return None;
    }
    let completion = f32_at(raw, 0x158)?;
    if !completion.is_finite() || !(0.0..=100.0).contains(&completion) {
        return None;
    }
    let title = utf16(&raw[0x28..0x128])
        .trim_start_matches("(Auto) ")
        .trim_start_matches("(Autosave) ")
        .trim()
        .to_string();
    let title = if title.is_empty() { slot.clone() } else { title };
    let saved_unix = u64_at(raw, 0x20)?;
    if saved_unix == 0 {
        return None;
    }
    let autosave = slot == AUTOSAVE_SLOT || u32_at(raw, 0x150) == Some(0x10000);
    Some(SaveSlot {
        profile: profile.to_string(),
        slot,
        autosave,
        title,
        saved_unix,
        completion,
        version,
        path: path.to_string_lossy().into_owned(),
        size: raw.len() as u64,
        sha256: hex::encode(Sha256::digest(raw)),
    })
}

// Save Game Data may follow several mod-owned blobs. Only use numeric
// paths derived from validated manifest positions, never names as paths.
fn story_blob(dir: &Path) -> Option<PathBuf> {
    let path=dir.join("manifest");
    match fs::metadata(&path) {
        Err(e) if e.kind()==std::io::ErrorKind::NotFound && !dir.join("blobs").exists() =>
            return Some(dir.join("0")), // legacy single-blob exports
        Ok(m) if m.is_file() && m.len()<=1024*1024 => (),
        _=>return None,
    }
    let bytes=fs::read(path).ok()?;
    let mut left=&bytes[..];
    let mut fields=Vec::new();
    while !left.is_empty() {
        let n=u32_at(left,0)? as usize;
        left=left.get(4..)?;
        if fields.len()>=1026 {return None}
        fields.push(std::str::from_utf8(left.get(..n)?).ok()?);
        left=left.get(n..)?;
    }
    let name=dir.parent()?.file_name()?.to_str()?.split('~').next()?;
    if fields.first().copied()!=Some(name) {return None}
    let blobs=fields.get(2..)?;
    match fs::read(dir.join("blobs")) {
        Ok(count) if count==(blobs.len() as u32).to_le_bytes()=>(),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>(),
        _=>return None,
    }
    let mut found=None;
    for (i,key) in blobs.iter().enumerate() {
        let file=dir.join(i.to_string());
        if !file.is_file() {return None}
        if *key=="Save Game Data" && found.replace(file).is_some(){return None}
    }
    found
}

/// The highest committed version of one container that still parses; a
/// half-written newest version falls back to the previous one.
fn read_slot(container: &Path, profile: &str) -> Option<SaveSlot> {
    let mut versions: Vec<(u32, PathBuf)> = fs::read_dir(container)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            if !entry.path().is_dir() {
                return None;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let number = name.strip_prefix('v')?.parse::<u32>().ok()?;
            Some((number, entry.path()))
        })
        .collect();
    versions.sort_by(|a, b| b.0.cmp(&a.0));
    for (version, dir) in versions {
        let Some(path) = story_blob(&dir) else { continue };
        if !fs::metadata(&path).is_ok_and(|m| m.len() <= 68*1024*1024) {continue}
        let Ok(raw) = fs::read(&path) else { continue };
        if let Some(slot) = parse_header(&raw, version, &path, profile) {
            let expected=container.file_name()?.to_str()?.split('~').next()?;
            if !expected.starts_with("SARC") || slot.slot==expected {return Some(slot)}
        }
    }
    None
}

fn scan_profile(profile_dir: &Path) -> Vec<SaveSlot> {
    let Some(profile) = profile_dir.file_name().and_then(|n| n.to_str()) else {
        return Vec::new();
    };
    let saves = profile_dir.join("saves");
    let mut out = Vec::new();
    // saves/<title id>/<user id>/SARCnnnn~.../vN/<blob>: the title and user
    // folders differ between builds, so walk down to the containers.
    fn walk(dir: &Path, profile: &str, out: &mut Vec<SaveSlot>, depth: u8) {
        if depth > 3 {
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            if !entry.path().is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("SARC") {
                if let Some(slot) = read_slot(&entry.path(), profile) {
                    out.push(slot);
                }
            } else {
                walk(&entry.path(), profile, out, depth + 1);
            }
        }
    }
    walk(&saves, profile, &mut out, 0);
    out.sort_by(|a, b| b.saved_unix.cmp(&a.saved_unix).then(b.version.cmp(&a.version)));
    out
}

/// Every profile with at least one readable story save, newest profile first.
fn scan(data_dir: &Path) -> Vec<(String, Vec<SaveSlot>)> {
    let mut out = Vec::new();
    if data_dir.join("saves").is_dir() {
        if let Some(profile) = data_dir.file_name().and_then(|n| n.to_str()) {
            let slots = scan_profile(data_dir);
            if !slots.is_empty() {
                out.push((profile.to_string(), slots));
            }
        }
    } else if let Ok(entries) = fs::read_dir(data_dir) {
        for entry in entries.flatten() {
            if !entry.path().join("saves").is_dir() {
                continue;
            }
            let Some(profile) = entry.file_name().to_str().map(str::to_owned) else { continue };
            let slots = scan_profile(&entry.path());
            if !slots.is_empty() {
                out.push((profile, slots));
            }
        }
    }
    out.sort_by(|a, b| {
        let latest = |slots: &[SaveSlot]| slots.first().map(|s| s.saved_unix).unwrap_or(0);
        latest(&b.1).cmp(&latest(&a.1))
    });
    out
}

fn registry_path(root: &Path, profile: &str) -> PathBuf {
    let safe: String = profile
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    root.join("trophies").join(format!("{safe}.json"))
}

fn load_registry(root: &Path, profile: &str) -> Registry {
    let path = registry_path(root, profile);
    let mut registry = fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Registry>(&bytes).ok())
        .unwrap_or_default();
    registry.version = 1;
    registry.profile = profile.to_string();
    registry.catalog = catalog().version;
    registry
}

pub(crate) fn known_ids(root: &Path, profile: &str) -> Vec<String> {
    load_registry(root,profile).trophies.into_keys().collect()
}

fn save_registry(root: &Path, registry: &Registry) -> std::io::Result<()> {
    let path = registry_path(root, &registry.profile);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("json.{}.tmp",std::process::id()));
    fs::write(&tmp, serde_json::to_vec_pretty(registry)?)?;
    fs::rename(&tmp, &path)
}

// Serialize read/merge/replace across the launcher and its headless worker.
// A failed write never deletes a previously valid registry.
fn registry_guard(root: &Path, profile: &str) -> std::io::Result<fs::File> {
    let path=registry_path(root, profile);
    fs::create_dir_all(path.parent().unwrap())?;
    let mut opts=fs::OpenOptions::new();
    opts.create(true).write(true).truncate(false);
    #[cfg(windows)] {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(0);
    }
    let mut attempt=0;
    let guard=loop {
        match opts.open(path.with_extension("lock")) {
            Ok(f)=>break f,
            Err(e) if e.raw_os_error()==Some(32) && attempt<10 => {
                std::thread::sleep(std::time::Duration::from_millis(5));
                attempt+=1;
            }
            Err(e)=>return Err(e)
        }
    };
    match fs::read(path) {
        Ok(bytes)=>{serde_json::from_slice::<Registry>(&bytes)?;}
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>(),
        Err(e)=>return Err(e)
    }
    Ok(guard)
}

fn chapter_of_mission(title: &str) -> Option<u32> {
    const CHAPTER_1: &[&str] = &[
        "Prologue",
        "Gone Fishing",
        "Repair Jason's House (Optional)",
        "Gear Up",
        "Just a Scratch",
        "Lab Fees",
        "Pipework",
        "Unwanted Attention",
        "Hey Arnold",
        "Island Dreams",
        "Feng Shui",
        "Prepare for Lucia's arrival (optional)",
        "Coming Home",
        "Clean Up After Donnie",
        "Buck Me",
        "Down to Earth",
        "Clear Skies",
        "Building a Life",
        "Day Release",
        "Swamped",
        "Don Gone",
        "Recalibration",
        "Recalibrage",
        "Tourist Trap",
        "Home Sweet Home",
        "Discharge Time",
    ];
    if CHAPTER_1.iter().any(|m| m.eq_ignore_ascii_case(title)) {
        Some(1)
    } else if ["Meet the Heders", "Rencontre avec les Heder"].iter().any(|mission| mission.eq_ignore_ascii_case(title)) {
        // Both localized save titles identify chapter 3.
        // https://www.leonidakit.com/missions/meet-the-heders.html
        Some(3)
    } else {
        None
    }
}

/// `true` once the save's mission lies after Gone Fishing, `false` on the
/// prologue or Gone Fishing, `None` for a mission this table does not know.
fn opening_done(title: &str) -> Option<bool> {
    const CHAPTER_1: &[&str] = &[
        "Prologue",
        "Gone Fishing",
        "Repair Jason's House (Optional)",
        "Gear Up",
        "Just a Scratch",
        "Lab Fees",
        "Pipework",
        "Unwanted Attention",
        "Hey Arnold",
        "Island Dreams",
        "Feng Shui",
        "Prepare for Lucia's arrival (optional)",
        "Coming Home",
        "Clean Up After Donnie",
        "Buck Me",
        "Down to Earth",
        "Clear Skies",
        "Building a Life",
        "Day Release",
        "Swamped",
        "Don Gone",
        "Recalibration",
        "Recalibrage",
        "Tourist Trap",
        "Home Sweet Home",
        "Discharge Time",
    ];
    let index = CHAPTER_1.iter().position(|m| m.eq_ignore_ascii_case(title))?;
    Some(index > 1)
}

fn reason_text(reason: &str) -> &'static str {
    match reason {
        "story" => "Mission d’histoire : sa progression détaillée est dans la partie chiffrée de la sauvegarde.",
        "oneoff" => "Action unique : la sauvegarde ne conserve pas de compteur lisible pour la prouver.",
        "money" => "Dépense à effectuer en jeu ; le compteur n’est pas lisible dans cette sauvegarde.",
        "cards" => "Sets de cartes : un compteur de cartes trouvées ne prouve pas la récompense.",
        "waink" => "La sauvegarde ne conserve pas la liste des lieux WAiNK scannés.",
        "gangs" => "Opérations de gang : plusieurs compteurs internes, non lisibles ici.",
        "mirror" => "Profil criminel : le compteur n’est pas lisible dans cette sauvegarde.",
        "gym" => "La dernière étape de Force se gagne à la salle de sport ; non lisible ici.",
        "hundred" => "La complétion à 100 % dépend de lignes internes non lisibles ici.",
        "platinum" => "Le platine exige que tous les autres trophées soient prouvés.",
        _ => "Statistiques détaillées chiffrées : trophée non vérifiable localement.",
    }
}

// Mission completion IDs from story-missions.json, never medal owners or
// localized save titles. A mission in progress cannot satisfy these rules.
const MISSION_RULES: &[(&str, u32, &str)] = &[
    ("trust", 0x9b42c930, "Breakfast Run"),
    ("break_the_bank", 0xe9816d77, "The Cartel Heist"),
    ("family_matters", 0x766ee092, "Child's Play"),
    ("dwnfall", 0x125aa80e, "Headliners"),
    ("hi_jacked", 0x360a9f27, "VCIA Takedown"),
    ("snow_storm", 0x050f6e37, "Operation Savage Glory"),
];

// Save Garage's trophydata/checklist associates objectives with these
// counters. Only six measure the whole condition. The other four lack
// uniqueness, venue or escape information and only show partial progress.
fn progress_for(
    id: &str,
    details: Option<&crate::save_reader::DetailedData>,
) -> Option<(f64, f64, String, bool)> {
    let details = details.filter(|d| d.detailed)?;
    let (key, need, complete_condition) = match id {
        "cunning_stunts" => ("stunts", 250.0, false),
        "the_shootist" => ("shootingranges", 42.0, true),
        "top_fun" => ("drones", 42.0, false),
        "earn_cash_not_kudos" => ("races", 20.0, true),
        "positive_mental_attitude" => ("meditation", 15.0, true),
        "fair_game" => ("bret", 1.0, false),
        "one_last_thing" => ("challenges", 50.0, true),
        "whip_it_good" => ("vehicles", 100.0, true),
        "maximum_withdrawal" => ("vaults", 5.0, false),
        "dime_on_the_dollar" => ("markedbills", 250000.0, true),
        _ => return None,
    };
    let line = details.completion.iter().find(|line| line.key == key)?;
    let value = line.value?;
    let total = line.of?;
    let unit = if key == "markedbills" { "dollars" } else { "count" };
    if !value.is_finite() || value < 0.0 || value.fract() != 0.0 || line.unit != unit
        || !total.is_finite() || total < need
        || (matches!(key, "shootingranges" | "meditation") && (total != need || value > total))
    {
        return None;
    }
    Some((value, need, line.unit.clone(), complete_condition))
}

/// One profile award: the identifier the save stores, the catalogue trophy it
/// belongs to, and whether that correspondence is proven by data the save also
/// records (chapters, completed missions, counters) rather than by the
/// catalogue order alone.
struct AwardEntry {
    id: u32,
    trophy: &'static str,
    proven: bool,
}

/// The explicit award table. The save stores unnamed ids: this table is the
/// only place the correspondence lives, so it is written out, reviewed and
/// tested here. The thirteen `proven` entries are anchored by independent
/// data: the story and mission trophies whose flags match the chapter and
/// mission progression of the saves, and `whip_it_good`, whose counter the
/// save carries. The other entries follow the catalogue order and stay
/// unresolved until external evidence confirms them — no trophy is attributed
/// on the order alone.
const AWARD_MAP: [AwardEntry; 54] = [
    AwardEntry { id: 0xaf85_0e8d, trophy: "just_like_paradise", proven: true },
    AwardEntry { id: 0xbd49_aa16, trophy: "paradise_lost", proven: true },
    AwardEntry { id: 0x2125_7204, trophy: "tits_ass_drug_money", proven: true },
    AwardEntry { id: 0x13a0_d6fb, trophy: "vice_city_baby", proven: true },
    AwardEntry { id: 0x45cb_3b4f, trophy: "top_of_the_world_ma", proven: true },
    AwardEntry { id: 0x3639_9c2c, trophy: "you_gotta_know", proven: true },
    AwardEntry { id: 0xd88d_e0da, trophy: "trust", proven: true },
    AwardEntry { id: 0xcadb_4575, trophy: "break_the_bank", proven: true },
    AwardEntry { id: 0xfd1b_a9f1, trophy: "family_matters", proven: true },
    AwardEntry { id: 0x3c69_0b8e, trophy: "dwnfall", proven: true },
    AwardEntry { id: 0x2241_d73c, trophy: "hi_jacked", proven: true },
    AwardEntry { id: 0xcabd_2838, trophy: "snow_storm", proven: true },
    AwardEntry { id: 0x8b8e_2c87, trophy: "a_long_road", proven: false },
    AwardEntry { id: 0xbf71_9465, trophy: "cunning_stunts", proven: false },
    AwardEntry { id: 0x2778_e472, trophy: "master_of_none", proven: false },
    AwardEntry { id: 0x1588_4091, trophy: "the_shootist", proven: false },
    AwardEntry { id: 0x62eb_db5b, trophy: "top_fun", proven: false },
    AwardEntry { id: 0xf925_07cb, trophy: "earn_cash_not_kudos", proven: false },
    AwardEntry { id: 0x44ae_9ee1, trophy: "baited_my_tackle", proven: false },
    AwardEntry { id: 0x71df_7942, trophy: "stick_fiddler", proven: false },
    AwardEntry { id: 0xd6a0_1a0d, trophy: "road_to_rehabilitation", proven: false },
    AwardEntry { id: 0x0918_fefe, trophy: "this_was_no_boat_accident", proven: false },
    AwardEntry { id: 0xea51_c170, trophy: "the_lone_rider", proven: false },
    AwardEntry { id: 0x69dc_408b, trophy: "strangers_and_freaks", proven: false },
    AwardEntry { id: 0x9c98_25fe, trophy: "supply_and_demand", proven: false },
    AwardEntry { id: 0x8dff_08cc, trophy: "spin_on_this", proven: false },
    AwardEntry { id: 0x8450_c383, trophy: "positive_mental_attitude", proven: false },
    AwardEntry { id: 0xcbe6_d2ae, trophy: "fair_game", proven: false },
    AwardEntry { id: 0x6a1d_0f1c, trophy: "dont_touch_my_deck", proven: false },
    AwardEntry { id: 0xad79_95d4, trophy: "you_wainker", proven: false },
    AwardEntry { id: 0xdda8_7631, trophy: "one_last_thing", proven: false },
    AwardEntry { id: 0xdcaa_0171, trophy: "hot_together", proven: false },
    AwardEntry { id: 0x4be1_dfe3, trophy: "retail_therapy", proven: false },
    AwardEntry { id: 0x39c8_3bb0, trophy: "whip_it_good", proven: true },
    AwardEntry { id: 0xb56d_32f8, trophy: "gunslinger", proven: false },
    AwardEntry { id: 0xa373_0f04, trophy: "catch_me_if_you_can", proven: false },
    AwardEntry { id: 0x12ea_6df1, trophy: "challenging_tank", proven: false },
    AwardEntry { id: 0x008a_c932, trophy: "sneakthief", proven: false },
    AwardEntry { id: 0x5c81_8122, trophy: "maximum_withdrawal", proven: false },
    AwardEntry { id: 0xca20_5c52, trophy: "a_classic_blitz_play", proven: false },
    AwardEntry { id: 0x713a_950b, trophy: "the_goodtime_state", proven: false },
    AwardEntry { id: 0xaa5d_8750, trophy: "pest_control", proven: false },
    AwardEntry { id: 0xb867_2363, trophy: "in_the_beginning", proven: false },
    AwardEntry { id: 0xd500_5c95, trophy: "capital_offense", proven: false },
    AwardEntry { id: 0xe2c2_f81a, trophy: "lets_go_bowling", proven: false },
    AwardEntry { id: 0xd51b_5cc7, trophy: "personal_best", proven: false },
    AwardEntry { id: 0xe37d_f98c, trophy: "actions_speak_louder", proven: false },
    AwardEntry { id: 0xf13a_1508, trophy: "bad_luck_i_guess", proven: false },
    AwardEntry { id: 0x01f9_b687, trophy: "the_truth_is_out_there", proven: false },
    AwardEntry { id: 0x37bc_a20c, trophy: "ten_pin", proven: false },
    AwardEntry { id: 0xbf08_95b1, trophy: "dime_on_the_dollar", proven: false },
    AwardEntry { id: 0x04a5_a0ce, trophy: "treat_yo_self", proven: false },
    AwardEntry { id: 0x72cd_fd39, trophy: "little_boxes", proven: false },
    AwardEntry { id: 0x25e8_6353, trophy: "on_the_spot", proven: false },
];

/// The save's flag for one trophy, with the confidence of the correspondence.
fn award_for(trophy: &str, records: &[(u32, bool)]) -> Option<(bool, bool)> {
    let entry = AWARD_MAP.iter().find(|entry| entry.trophy == trophy)?;
    let (_, done) = records.iter().find(|(id, _)| *id == entry.id)?;
    Some((*done, entry.proven))
}

/// The catalogue's verification plan for one save. The saved registry always
/// wins: a trophy once detected stays obtained, even on an older save. When
/// the JSAV awards are readable they are the authority for the negative
/// states: one award is proven by the story opening, so every other award is
/// absent and the corresponding trophy is locked, not "unknown".
fn evaluate(
    save: &SaveSlot,
    registry: &Registry,
    details: Option<&crate::save_reader::DetailedData>,
) -> (Vec<TrophyRow>, Counts) {
    let chapter = details.and_then(|data| data.progress.chapter).or_else(|| chapter_of_mission(&save.title));
    let opening_recorded = details.is_some_and(|data| data.progress.story_complete(0x03da4607));
    let opening = if opening_recorded { Some(true) } else { opening_done(&save.title) };
    let awards_read = details
        .and_then(|data| data.awards_total)
        .map(|total| total >= 54)
        .unwrap_or(false);
    let awards_done = details.and_then(|data| data.awards_done).unwrap_or(0);
    let proven_earned = if opening == Some(true) { 1 } else { 0 };
    let conservative_locked = awards_read && awards_done <= proven_earned;
    let overall = details
        .and_then(|data| data.overall_percent)
        .unwrap_or(save.completion);
    let mut rows: Vec<TrophyRow> = Vec::new();
    for trophy in &catalog().trophies {
        if let Some(entry) = registry.trophies.get(&trophy.id) {
            rows.push(row_from_registry(trophy, entry));
            continue;
        }
        let award = details.and_then(|data| award_for(&trophy.id, &data.awards));
        let mut row = TrophyRow {
            id: trophy.id.clone(),
            name: trophy.name.clone(),
            description: trophy.description_fr.clone(),
            description_en: trophy.description_en.clone(),
            grade: trophy.grade.clone(),
            hidden: trophy.hidden,
            state: "unknown".into(),
            deduced: false,
            value: None,
            of: None,
            unit: None,
            detected_at: None,
            reason: None,
            evidence: None,
        };
        if let Some((done, proven)) = award {
            if proven {
                row.state = if done { "obtained" } else { "locked" }.into();
                row.evidence = Some(
                    if done {
                        "Récompense de profil active dans la sauvegarde : drapeau lu directement."
                    } else {
                        "Récompense de profil inactive dans la sauvegarde."
                    }
                    .into(),
                );
                rows.push(row);
                continue;
            }
            if done {
                row.reason = Some(
                    "Récompense active dans la sauvegarde, mais correspondance non confirmée : aucun trophée n’est annoncé."
                        .into(),
                );
            }
        }
        match trophy.verify.as_str() {
            "platinum" => {
                if details.is_some() || awards_read {
                    row.state = "locked".into();
                }
                row.reason = Some(reason_text("platinum").into());
            }
            "opening" => match opening {
                Some(true) => {
                    row.state = "obtained".into();
                    row.deduced = !opening_recorded;
                    row.evidence = Some(if opening_recorded {
                        "Gone Fishing figure parmi les missions terminées de cette sauvegarde.".into()
                    } else {
                        format!("La mission « {} » vient après Gone Fishing.", save.title)
                    });
                }
                Some(false) => row.state = "locked".into(),
                None => {
                    if awards_read {
                        row.state = if conservative_locked { "locked" } else { "unknown" }.into();
                    }
                }
            },
            "chapter_not_finished:1" => match chapter {
                Some(1) => row.state = "locked".into(),
                Some(c) if c > 1 => row.state = "obtained".into(),
                _ => {
                    if awards_read {
                        row.state = if conservative_locked { "locked" } else { "unknown" }.into();
                    }
                }
            },
            "chapter_after:2" => match chapter {
                Some(c) if c <= 2 => row.state = "locked".into(),
                Some(c) if c > 2 => row.state = "obtained".into(),
                _ => {
                    if awards_read {
                        row.state = if conservative_locked { "locked" } else { "unknown" }.into();
                    }
                }
            },
            "chapter_after:3" => match chapter {
                Some(c) if c <= 3 => row.state = "locked".into(),
                Some(c) if c > 3 => row.state = "obtained".into(),
                _ => {
                    if awards_read {
                        row.state = if conservative_locked { "locked" } else { "unknown" }.into();
                    }
                }
            },
            "chapter_after:4" => match chapter {
                Some(c) if c <= 4 => row.state = "locked".into(),
                Some(c) if c > 4 => row.state = "obtained".into(),
                _ => {
                    if awards_read {
                        row.state = if conservative_locked { "locked" } else { "unknown" }.into();
                    }
                }
            },
            "story_final" => match chapter {
                Some(c) if c <= 4 => row.state = "locked".into(),
                _ if details.is_some_and(|data| [0x9530ab91, 0x96f9a142, 0x9fd04b65].into_iter()
                    .any(|id| data.progress.story_complete(id))) => {
                    row.state = "obtained".into();
                    row.evidence = Some("La dernière mission figure parmi les missions terminées.".into());
                }
                Some(_) => {},
                None => {
                    if awards_read {
                        row.state = if conservative_locked { "locked" } else { "unknown" }.into();
                    }
                }
            },
            "completion:100" => {
                row.state = if overall == 100.0 {
                    "obtained".into()
                } else if overall > 0.0 {
                    "partial".into()
                } else {
                    "locked".into()
                };
                row.value = Some(overall);
                row.of = Some(100.0);
                row.unit = Some("percent".into());
                if details.is_some() {
                    row.evidence = Some(format!(
                        "Complétion globale lue dans la sauvegarde : {:.2} %.",
                        overall
                    ));
                }
            }
            _ => {
                if awards_read {
                    row.state = if conservative_locked { "locked" } else { "unknown" }.into();
                }
                if row.state == "unknown" && row.reason.is_none() {
                    row.reason = Some(
                        trophy
                            .reason
                            .as_deref()
                            .map(reason_text)
                            .unwrap_or_else(|| reason_text(""))
                            .into(),
                    );
                }
            }
        }
        if let Some(data) = details {
            let chapter_goal = match trophy.id.as_str() {
                "paradise_lost" => Some(1),
                "tits_ass_drug_money" => Some(2),
                "vice_city_baby" => Some(3),
                "top_of_the_world_ma" => Some(4),
                _ => None,
            };
            if let Some(completed) = chapter_goal.filter(|goal| data.progress.completed_chapter.is_some_and(|chapter| chapter >= *goal)) {
                row.state = "obtained".into();
                row.reason = None;
                row.evidence = Some(format!("La sauvegarde marque le chapitre {completed} comme terminé."));
            }
            if let Some(&(_, _, mission)) = MISSION_RULES.iter().find(|&&(id, key, _)| {
                trophy.id == id && data.progress.story_complete(key)
            }) {
                row.state = "obtained".into();
                row.reason = None;
                row.evidence = Some(format!("« {mission} » figure parmi les missions terminées."));
            }
        }
        if row.state != "obtained" {
            if let Some((value, of, unit, complete_condition)) = progress_for(&trophy.id, details) {
                if value < of {
                    row.value = Some(value as f32);
                    row.of = Some(of as f32);
                    row.unit = Some(unit);
                    if value > 0.0 {
                        row.state = "partial".into();
                        row.reason = None;
                    }
                } else if complete_condition && !conservative_locked {
                    row.state = "obtained".into();
                    row.deduced = true;
                    row.reason = None;
                    row.evidence = Some(format!(
                        "Objectif Mzz déduit du compteur de la sauvegarde ({value:.0} sur {of:.0})."
                    ));
                } else {
                    row.reason = Some(
                        "Le compteur atteint le seuil, mais la récompense reste à confirmer."
                            .into(),
                    );
                }
            }
        }
        if row.state == "unknown" && row.reason.is_none() {
            row.reason = Some(reason_text(trophy.reason.as_deref().unwrap_or("")).into());
        }
        rows.push(row);
    }

    // Anonymous awards are not individually identified trophies.
    let all_others = rows
        .iter()
        .filter(|r| r.id != "vice_got_a_price")
        .all(|r| r.state == "obtained" && !r.deduced);
    if all_others {
        if let Some(platinum) = rows.iter_mut().find(|r| r.id == "vice_got_a_price") {
            platinum.state = "obtained".into();
            platinum.reason = None;
        }
    }

    let mut counts = Counts {
        total: rows.len() as u32,
        obtained: 0,
        locked: 0,
        partial: 0,
        unknown: 0,
        percent: 0.0,
        by_grade: BTreeMap::new(),
    };
    for grade in ["platinum", "gold", "silver", "bronze"] {
        let total = catalog().trophies.iter().filter(|t| t.grade == grade).count() as u32;
        counts.by_grade.insert(grade.into(), GradeCount { obtained: 0, total });
    }
    for row in &rows {
        match row.state.as_str() {
            "obtained" => counts.obtained += 1,
            "locked" => counts.locked += 1,
            "partial" => counts.partial += 1,
            _ => counts.unknown += 1,
        }
        if row.state == "obtained" {
            if let Some(grade) = counts.by_grade.get_mut(&row.grade) {
                grade.obtained += 1;
            }
        }
    }
    counts.percent = if counts.total > 0 {
        (counts.obtained as f32) * 100.0 / counts.total as f32
    } else {
        0.0
    };
    (rows, counts)
}

fn row_from_registry(trophy: &CatalogTrophy, entry: &RegistryEntry) -> TrophyRow {
    TrophyRow {
        id: trophy.id.clone(),
        name: trophy.name.clone(),
        description: trophy.description_fr.clone(),
        description_en: trophy.description_en.clone(),
        grade: trophy.grade.clone(),
        hidden: trophy.hidden,
        state: "obtained".into(),
        deduced: entry.deduced,
        value: None,
        of: None,
        unit: None,
        detected_at: entry.detected_at,
        reason: None,
        evidence: if entry.evidence.is_empty() { None } else { Some(entry.evidence.clone()) },
    }
}

fn empty_stats() -> Stats {
    Stats {
        playtime_s: None,
        story_percent: None,
        overall_percent: None,
        chapter: None,
        mission: None,
        missions_completed: None,
        awards_done: None,
        awards_total: None,
        detailed: false,
        saved_unix: None,
        slot: None,
    }
}

fn empty_counts() -> Counts {
    Counts {
        total: catalog().trophies.len() as u32,
        obtained: 0,
        locked: 0,
        partial: 0,
        unknown: catalog().trophies.len() as u32,
        percent: 0.0,
        by_grade: BTreeMap::new(),
    }
}

/// Reads the newest valid save (or `requested_slot`), evaluates the
/// catalogue against it, merges the profile's registry, and writes the
/// registry atomically. Game save files are opened read-only.
pub(crate) fn save_slots(data_dir: &Path) -> Vec<SaveSlot> {
    let mut slots: Vec<_> = scan(data_dir).into_iter().flat_map(|(_, slots)| slots).collect();
    slots.sort_by(|a, b| b.saved_unix.cmp(&a.saved_unix).then(b.version.cmp(&a.version)));
    slots
}

pub fn view(data_dir: &Path, registry_root: &Path, requested_slot: Option<&str>, sync_registry: bool) -> TrophiesView {
    evaluate_slots(save_slots(data_dir),registry_root,requested_slot,sync_registry)
}

// Validate the committed event against the very same snapshot used for decoding.
// A newer version, a partial read or a mod-only write cannot unlock an award here.
pub(crate) fn committed_view(data:&Path, root:&Path, slot:&str, version:u64) -> Option<TrophiesView> {
    let save=save_slots(data).into_iter().find(|s|s.profile=="7952987A" && s.slot==slot && u64::from(s.version)==version)?;
    Some(evaluate_slots(vec![save],root,Some(slot),true))
}

fn evaluate_slots(slots:Vec<SaveSlot>, registry_root:&Path, requested_slot:Option<&str>,sync_registry:bool)->TrophiesView {
    if slots.is_empty() {
        return TrophiesView {
            available: false,
            message: "Aucune sauvegarde GTA VI lisible pour ce profil.".into(),
            profile: String::new(),
            save: None,
            slots: Vec::new(),
            stats: empty_stats(),
            counts: empty_counts(),
            trophies: Vec::new(),
            completion: Vec::new(),
            current_awards: Vec::new(),
            catalog_version: catalog().version,
            missions: Vec::new(),
            save_progress: Default::default(),
            additional_rewards: crate::ultimate::summaries(&Default::default()),
        };
    };
    let save = requested_slot
        .and_then(|reference| slots.iter().find(|save| {
            Path::new(&save.path).parent().and_then(Path::parent) == Some(Path::new(reference))
        }).or_else(|| slots.iter().find(|save| save.slot == reference)))
        .unwrap_or(&slots[0]).clone();
    let sync_registry = sync_registry && requested_slot.map_or(true,|r| save.slot==r || Path::new(&save.path).parent().and_then(Path::parent)==Some(Path::new(r)));
    let profile = save.profile.clone();
    let mut details = crate::save_reader::read_selected(Path::new(&save.path), registry_root, &save.sha256);
    let sync_registry = sync_registry && details.detailed;
    let current_awards = if sync_registry {
        evaluate(&save, &Registry::default(), Some(&details)).0.into_iter()
            .filter(|r| r.state == "obtained").map(|r| r.id).collect()
    } else {Vec::new()};
    let guard = sync_registry.then(|| registry_guard(registry_root,&profile)).and_then(|r| r.map_err(|e|eprintln!("trophies registry read-only: {e}")).ok());
    let mut registry = load_registry(registry_root, &profile);
    let (mut rows, counts) = evaluate(&save, &registry, Some(&details));
    if guard.is_some() {
        let before = registry.trophies.len();
        let first_sync = registry.trophies.is_empty();
        for row in &rows {
            if row.state != "obtained" {
                continue;
            }
            if registry.trophies.contains_key(&row.id) {
                continue;
            }
            registry.trophies.insert(
                row.id.clone(),
                RegistryEntry {
                    detected_at: if first_sync { None } else { Some(now_unix()) },
                    evidence: row.evidence.clone().unwrap_or_default(),
                    deduced: row.deduced,
                },
            );
        }
        if registry.trophies.len() != before {
            if let Err(error) = save_registry(registry_root, &registry) {
                eprintln!("trophies: registry write failed: {error}");
            }
        }
    }
    let chapter = details.progress.chapter.or_else(|| chapter_of_mission(&save.title));
    let obtained_label = if counts.obtained == 1 { "trophée obtenu" } else { "trophées obtenus" };
    let missing = counts.unknown;
    let message = if details.detailed {
        match (details.awards_done, details.awards_total) {
            (Some(done), Some(total)) => format!(
                "{} {} · {} indéterminés · récompenses de profil {}/{} · {} objectifs de complétion lus.",
                counts.obtained,
                obtained_label,
                missing,
                done,
                total,
                details.completion.len()
            ),
            _ => format!(
                "{} {} · {} indéterminés · statistiques détaillées lues · récompenses de profil indisponibles.",
                counts.obtained, obtained_label, missing
            ),
        }
    } else if counts.obtained > 0 {
        format!(
            "{} {} · {} non vérifiables : {}. Lecture seule.",
            counts.obtained,
            obtained_label,
            counts.unknown,
            details.problem.as_deref().unwrap_or("statistiques détaillées indisponibles.")
        )
    } else {
        format!(
            "Aucun trophée prouvé pour l’instant · {} non vérifiables : {}",
            counts.unknown,
            details.problem.as_deref().unwrap_or("statistiques détaillées indisponibles.")
        )
    };
    TrophiesView {
        available: true,
        message,
        profile,
        save: Some(save.clone()),
        slots,
        stats: Stats {
            playtime_s: details.playtime_s,
            story_percent: details.story_percent.or(Some(save.completion)),
            overall_percent: details.overall_percent,
            chapter,
            mission: Some(save.title.clone()),
            missions_completed: details.missions_completed,
            awards_done: details.awards_done,
            awards_total: details.awards_total,
            detailed: details.detailed,
            saved_unix: Some(save.saved_unix),
            slot: Some(save.slot.clone()),
        },
        counts,
        trophies: std::mem::take(&mut rows),
        current_awards,
        completion: details.completion,
        catalog_version: catalog().version,
        additional_rewards: crate::ultimate::summaries(&details.progress),
        missions: std::mem::take(&mut details.progress.missions),
        save_progress: details.progress,
    }
}

pub(crate) fn save_event(event: &notify::Event) -> bool {
    if !matches!(event.kind, notify::EventKind::Create(_) | notify::EventKind::Modify(_) | notify::EventKind::Remove(_)) {
        return false;
    }
    event.paths.iter().any(|path| {
        let version_dir = |segment: &str| segment.strip_prefix('v').is_some_and(|version| version.parse::<u32>().is_ok());
        let Some(name) = path.file_name().and_then(|part| part.to_str()) else { return false };
        if !(name.parse::<u32>().is_ok() || name == "manifest" || version_dir(name) || name.starts_with("SARC")) {
            return false;
        }
        let components: Vec<_> = path.iter().filter_map(|part| part.to_str()).collect();
        components.iter().position(|part| *part == "saves").is_some_and(|index| {
            components.get(index + 3).is_some_and(|part| part.starts_with("SARC"))
        })
    })
}

/// Watches the active data directory with Windows file notifications; the
/// UI is told to refresh after a short settling delay. No decoding runs here.
pub fn watch(app: AppHandle, data_dir: PathBuf) {
    static WATCHED: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    let watched = WATCHED.get_or_init(|| Mutex::new(HashSet::new()));
    {
        let Ok(mut guard) = watched.lock() else { return };
        if !guard.insert(data_dir.clone()) {
            return;
        }
    }
    std::thread::spawn(move || {
        use notify::{RecursiveMode, Watcher};
        let (tx, rx) = std::sync::mpsc::channel();
        let Ok(mut watcher) = notify::recommended_watcher(move |event| {
            let _ = tx.send(event);
        }) else {
            return;
        };
        if watcher.watch(&data_dir, RecursiveMode::Recursive).is_err() {
            return;
        }
        loop {
            match rx.recv() {
                Ok(Ok(event)) if save_event(&event) => {
                    let quiet = Duration::from_millis(1500);
                    let mut deadline = std::time::Instant::now() + quiet;
                    while let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) {
                        let Ok(next) = rx.recv_timeout(left) else { break };
                        if next.is_ok_and(|event| save_event(&event)) {
                            deadline = std::time::Instant::now() + quiet;
                        }
                    }
                    let _ = app.emit("trophies-changed", ());
                }
                Ok(_) => {},
                Err(_) => break,
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_save_container_writes_trigger_refreshes() {
        let event = |path| notify::Event::new(notify::EventKind::Modify(notify::event::ModifyKind::Any))
            .add_path(PathBuf::from(path));
        assert!(save_event(&event("profile/saves/title/user/SARC0015~test/v2/manifest")));
        assert!(save_event(&event("profile/saves/title/user/SARC0015~test/v2/0")));
        assert!(!save_event(&event("profile/storage/settings.xml")));
        assert!(!save_event(&event("profile/saves/title/user/SARC0015~test/v2/log")));
        assert!(!save_event(&notify::Event::new(notify::EventKind::Access(notify::event::AccessKind::Read))
            .add_path(PathBuf::from("profile/saves/title/user/SARC0015~test/v2/0"))));
    }

    fn header(title: &str, slot: &str, completion: f32, saved: u64) -> Vec<u8> {
        let mut raw = vec![0u8; HEADER + 64 + TAG];
        raw[..4].copy_from_slice(MAGIC);
        raw[4..8].copy_from_slice(&2u32.to_le_bytes());
        raw[8..12].copy_from_slice(&STORY_KIND.to_le_bytes());
        raw[0xC..0x10].copy_from_slice(&STORY_MODE.to_le_bytes());
        raw[0x10..0x14].copy_from_slice(&STORY_FLAGS.to_le_bytes());
        raw[0x14..0x18].copy_from_slice(&(HEADER as u32).to_le_bytes());
        raw[0x18..0x1C].copy_from_slice(&((HEADER + 32) as u32).to_le_bytes());
        raw[0x1C..0x20].copy_from_slice(&((HEADER + 64) as u32).to_le_bytes());
        raw[0x20..0x28].copy_from_slice(&saved.to_le_bytes());
        for (i, unit) in title.encode_utf16().enumerate() {
            let at = 0x28 + i * 2;
            raw[at..at + 2].copy_from_slice(&unit.to_le_bytes());
        }
        for (i, byte) in slot.bytes().enumerate() {
            raw[0x128 + i] = byte;
        }
        raw[0x150..0x154].copy_from_slice(&(if slot == AUTOSAVE_SLOT { 0x10000u32 } else { 0 }).to_le_bytes());
        raw[0x158..0x15C].copy_from_slice(&completion.to_le_bytes());
        raw[0x15C..0x160].copy_from_slice(&(slot[4..].parse::<u32>().unwrap_or(0)).to_le_bytes());
        let end = raw.len() as u32;
        raw[0x168..0x16C].copy_from_slice(&end.to_le_bytes());
        let checksum = header_checksum(&raw);
        raw[0x160..0x164].copy_from_slice(&checksum.to_le_bytes());
        raw
    }

    fn slot(title: &str, completion: f32, saved: u64) -> SaveSlot {
        let path = Path::new("C:/synthetic/SARC0000/v1/0");
        parse_header(&header(title, "SARC0000", completion, saved), 1, path, "7952987A").unwrap()
    }

    #[test]
    fn the_catalogue_is_the_verified_55() {
        let data = catalog();
        assert_eq!(data.trophies.len(), 55);
        assert_eq!(data.trophies.iter().filter(|t| t.grade == "platinum").count(), 1);
        assert_eq!(data.trophies.iter().filter(|t| t.grade == "gold").count(), 2);
        assert_eq!(data.trophies.iter().filter(|t| t.grade == "silver").count(), 6);
        assert_eq!(data.trophies.iter().filter(|t| t.grade == "bronze").count(), 46);
        assert!(data.trophies.iter().all(|t| !t.description_fr.trim().is_empty()));
        assert_eq!(
            data.trophies.iter().find(|t| t.id == "vice_got_a_price").map(|t| t.name.as_str()),
            Some("Vice Got a Price!")
        );
    }

    #[test]
    fn the_header_round_trips_and_rejects_a_corrupt_byte() {
        let raw = header("Recalibrage", "SARC0000", 20.79, 1_796_930_000);
        let slot = parse_header(&raw, 1, Path::new("0"), "p").unwrap();
        assert_eq!(slot.slot, "SARC0000");
        assert_eq!(slot.title, "Recalibrage");
        assert!((slot.completion - 20.79).abs() < 0.001);
        assert!(!slot.autosave);
        let mut corrupt = raw;
        corrupt[0x30] ^= 1;
        assert!(parse_header(&corrupt, 1, Path::new("0"), "p").is_none());
    }

    #[test]
    fn a_bad_completion_is_refused() {
        let raw = header("Recalibrage", "SARC0000", f32::NAN, 1);
        assert!(parse_header(&raw, 1, Path::new("0"), "p").is_none());
        let raw = header("Recalibrage", "SARC0000", 120.0, 1);
        assert!(parse_header(&raw, 1, Path::new("0"), "p").is_none());
    }

    #[test]
    fn autosave_after_mod_data_requires_a_complete_manifest() {
        let base=std::env::temp_dir().join(format!("mzz-vice-autosave-{}", std::process::id()));
        let root=base.join("SARC0015~example");
        let v=root.join("v2");
        fs::create_dir_all(&v).unwrap();
        let mut bytes=Vec::new();
        for field in ["SARC0015","label","Leonida Exchange","Save Game Data","Save Game Header"] {
            bytes.extend((field.len() as u32).to_le_bytes());
            bytes.extend(field.as_bytes());
        }
        fs::write(v.join("manifest"),bytes).unwrap();
        fs::write(v.join("blobs"),3u32.to_le_bytes()).unwrap();
        fs::write(v.join("0"),b"mod").unwrap();
        fs::write(v.join("1"),header("Avocat","SARC0015",50.3,1)).unwrap();
        assert!(read_slot(&root,"p").is_none());
        fs::write(v.join("2"),b"header").unwrap();
        assert_eq!(read_slot(&root,"p").unwrap().slot,"SARC0015");
        fs::write(v.join("blobs"),4u32.to_le_bytes()).unwrap();
        assert!(read_slot(&root,"p").is_none());
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn external_data_must_be_readable_and_match_the_committed_version() {
        let base = std::env::temp_dir().join(format!("mzz-vice-external-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let root = base.join("launcher");
        let selection = root.join("runtime-state").join("mzz-vodka-092-lite1");
        let data = base.join("player");
        let version = data.join("7952987A/saves/title/user/SARC0000~fixture/v1");
        fs::create_dir_all(&version).unwrap();
        fs::create_dir_all(&selection).unwrap();
        let mut manifest = Vec::new();
        for field in ["SARC0000", "Fixture", "Save Game Data"] {
            manifest.extend((field.len() as u32).to_le_bytes());
            manifest.extend(field.as_bytes());
        }
        fs::write(version.join("manifest"), manifest).unwrap();
        fs::write(version.join("blobs"), 1u32.to_le_bytes()).unwrap();
        fs::write(version.join("0"), header("Fixture", "SARC0000", 20.79, 1)).unwrap();
        let pick = serde_json::json!({"external": data.display().to_string(), "previous": "auto"});
        fs::write(selection.join("play-selection.txt"), serde_json::to_vec(&pick).unwrap()).unwrap();

        assert!(crate::mods_manager::selection::approved_external(&root, &data));
        let view = committed_view(&data, &root, "SARC0000", 1).unwrap();
        assert_eq!(view.save.as_ref().map(|save| save.version), Some(1));
        assert!(committed_view(&data, &root, "SARC0000", 2).is_none());
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn the_newest_version_falls_back_when_half_written() {
        let root = std::env::temp_dir().join(format!("mzz-trophy-slot-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let v1 = root.join("v1");
        let v2 = root.join("v2");
        fs::create_dir_all(&v1).unwrap();
        fs::create_dir_all(&v2).unwrap();
        fs::write(v1.join("0"), header("Recalibrage", "SARC0000", 20.79, 1)).unwrap();
        fs::write(v2.join("0"), b"ASAV truncated").unwrap();
        let slot = read_slot(&root, "p").unwrap();
        assert_eq!(slot.version, 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_registry_keeps_a_trophy_on_an_older_save() {
        let mut registry = Registry::default();
        registry.trophies.insert(
            "just_like_paradise".into(),
            RegistryEntry { detected_at: None, evidence: "first sync".into(), deduced: true },
        );
        let older = slot("Livraison de Donnie", 16.83, 1);
        let (rows, counts) = evaluate(&older, &registry, None);
        let row = rows.iter().find(|r| r.id == "just_like_paradise").unwrap();
        assert_eq!(row.state, "obtained");
        assert_eq!(counts.obtained, 1);
    }

    #[test]
    fn recalibrage_proves_the_opening_and_locks_chapter_one() {
        let save = slot("Recalibrage", 20.79, 1);
        let (rows, counts) = evaluate(&save, &Registry::default(), None);
        let opening = rows.iter().find(|r| r.id == "just_like_paradise").unwrap();
        assert_eq!(opening.state, "obtained");
        assert!(opening.deduced);
        let chapter_one = rows.iter().find(|r| r.id == "paradise_lost").unwrap();
        assert_eq!(chapter_one.state, "locked");
        let long_road = rows.iter().find(|r| r.id == "a_long_road").unwrap();
        assert_eq!(long_road.state, "partial");
        assert_eq!(long_road.value, Some(20.79));
        assert_eq!(counts.obtained, 1);
        assert_eq!(counts.locked, 5);
        assert_eq!(counts.unknown, 48);
    }

    #[test]
    fn entering_the_final_chapter_does_not_prove_the_last_mission() {
        let save = slot("Honest Abe", 84.0, 1);
        let mut details = crate::save_reader::DetailedData::default();
        details.progress.chapter = Some(5);
        details.progress.completed_chapter = Some(4);
        let (rows, _) = evaluate(&save, &Registry::default(), Some(&details));
        let state = |id| rows.iter().find(|row| row.id == id).unwrap().state.as_str();
        assert_eq!(state("top_of_the_world_ma"), "obtained");
        assert_eq!(state("you_gotta_know"), "unknown");
    }

    fn detail_line(key: &str, value: f64, of: f64, unit: &str) -> crate::save_reader::CompletionLine {
        crate::save_reader::CompletionLine {
            key: key.into(),
            label: key.into(),
            section: "Test".into(),
            percent: Some(((value / of) * 100.0) as f32),
            value: Some(value),
            of: Some(of),
            unit: unit.into(),
            done: value >= of,
            weight: 1,
        }
    }

    fn mission_progress(id: u32, kind: u32) -> crate::save_progress::Progress {
        let block = serde_json::to_vec(&serde_json::json!({
            "$0x24d043f2": {"$0x5299e475": {"$0x45a134ec": {"$0x7ed0c5af": [
                {"$0xea0ddfb4": id, "$0x56a4ee91": kind}
            ]}}}
        })).unwrap();
        let mut bytes = vec![0; 36];
        bytes[..4].copy_from_slice(b"JSAV");
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes[16..20].copy_from_slice(&0x5299e475u32.to_le_bytes());
        bytes[28..32].copy_from_slice(&36u32.to_le_bytes());
        bytes[32..36].copy_from_slice(&(block.len() as u32).to_le_bytes());
        bytes.extend(block);
        crate::save_progress::read(&bytes)
    }

    #[test]
    fn mission_trophies_need_the_exact_story_completion_not_a_medal_or_collection() {
        let missions: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../data/story-missions.json")).unwrap();
        let save = slot("Recalibrage", 20.79, 1);
        let mut details = crate::save_reader::DetailedData::default();
        for &(id, key, title) in MISSION_RULES {
            let mission = missions.iter().find(|m| m["title"] == title).unwrap();
            assert_eq!(mission["parts"][0]["ids"], serde_json::json!([key]));
            for (record, kind, expected) in [(key, 1, true), (key, 3, true), (key, 2, false),
                (0x37108ffc, 1, false)] {
                details.progress = mission_progress(record, kind);
                let (rows, _) = evaluate(&save, &Registry::default(), Some(&details));
                let row = rows.iter().find(|row| row.id == id).unwrap();
                assert_eq!(row.state == "obtained", expected, "{title} {record:#x} {kind}");
                assert!(!row.deduced);
                if expected {
                    assert!(row.evidence.as_deref().unwrap().contains(title));
                }
            }
        }
    }

    #[test]
    fn only_complete_objectives_can_be_deduced_from_exact_counters() {
        let save = slot("Recalibrage", 20.79, 1);
        let mut details = crate::save_reader::DetailedData::default();
        details.detailed = true;
        details.awards_total = Some(54);
        details.awards_done = Some(10);
        let objectives = [
            ("the_shootist", "shootingranges", 42.0, 42.0),
            ("positive_mental_attitude", "meditation", 15.0, 15.0),
            ("earn_cash_not_kudos", "races", 20.0, 30.0),
            ("whip_it_good", "vehicles", 100.0, 200.0),
            ("one_last_thing", "challenges", 50.0, 70.0),
            ("dime_on_the_dollar", "markedbills", 250000.0, 250000.0),
        ];
        for (id, key, threshold, total) in objectives {
            let unit = if key == "markedbills" { "dollars" } else { "count" };
            for value in [threshold - 1.0, threshold, threshold + 0.5, f64::NAN] {
                let mut line = detail_line(key, value, total, unit);
                line.percent = Some(100.0);
                details.completion = vec![line];
                let (rows, _) = evaluate(&save, &Registry::default(), Some(&details));
                let row = rows.iter().find(|row| row.id == id).unwrap();
                assert_eq!(row.state == "obtained", value == threshold, "{id} {value}");
                assert_eq!(row.deduced, value == threshold);
            }
        }
        details.completion = vec![
            detail_line("stunts", 300.0, 300.0, "count"),
            detail_line("drones", 42.0, 42.0, "count"),
            detail_line("bret", 15.0, 15.0, "count"),
            detail_line("vaults", 8.0, 8.0, "count"),
        ];
        let (_, counts) = evaluate(&save, &Registry::default(), Some(&details));
        assert_eq!(counts.obtained, 1);
        details.completion = vec![detail_line("vehicles", 101.0, 200.0, "count")];
        details.awards_done = Some(1);
        let (_, counts) = evaluate(&save, &Registry::default(), Some(&details));
        assert_eq!(counts.obtained, 1);
    }

    #[test]
    fn anonymous_awards_cannot_identify_a_trophy_or_imply_platinum() {
        let save = slot("Recalibrage", 100.0, 1);
        let mut details = crate::save_reader::DetailedData::default();
        details.detailed = true;
        details.awards_total = Some(54);
        details.awards_done = Some(54);
        let (rows, counts) = evaluate(&save, &Registry::default(), Some(&details));
        assert_eq!(counts.obtained, 2);
        assert_ne!(rows.iter().find(|r| r.id == "vice_got_a_price").unwrap().state, "obtained");
    }

    #[test]
    fn detailed_awards_lock_the_rest_and_show_real_progress() {
        let mut details = crate::save_reader::DetailedData::default();
        details.detailed = true;
        details.awards_done = Some(1);
        details.awards_total = Some(54);
        details.overall_percent = Some(14.411143);
        details.story_percent = Some(20.79);
        details.completion = vec![
            detail_line("stunts", 3.0, 300.0, "count"),
            detail_line("vehicles", 70.0, 200.0, "count"),
            detail_line("challenges", 4.0, 70.0, "count"),
            detail_line("markedbills", 0.0, 250000.0, "dollars"),
        ];
        let save = slot("Recalibrage", 20.79, 1);
        let (rows, counts) = evaluate(&save, &Registry::default(), Some(&details));
        let row = |id: &str| rows.iter().find(|row| row.id == id).unwrap();
        assert_eq!(row("just_like_paradise").state, "obtained");
        let stunts = row("cunning_stunts");
        assert_eq!(stunts.state, "partial");
        assert_eq!(stunts.value, Some(3.0));
        assert_eq!(stunts.of, Some(250.0));
        let whip = row("whip_it_good");
        assert_eq!(whip.state, "partial");
        assert_eq!(whip.value, Some(70.0));
        assert_eq!(whip.of, Some(100.0));
        let one_last = row("one_last_thing");
        assert_eq!(one_last.state, "partial");
        assert_eq!(one_last.value, Some(4.0));
        assert_eq!(one_last.of, Some(50.0));
        let long_road = row("a_long_road");
        assert_eq!(long_road.state, "partial");
        assert!((long_road.value.unwrap() - 14.411143).abs() < 0.001);
        assert_eq!(row("the_shootist").state, "locked");
        assert_eq!(row("vice_got_a_price").state, "locked");
        assert_eq!(counts.obtained, 1);
        assert_eq!(counts.unknown, 0);
        assert_eq!(counts.partial, 4);
    }

    #[test]
    fn a_proven_award_flag_proves_or_locks_its_trophy() {
        let save = slot("Poids lourd", 40.0, 1);
        let mut details = crate::save_reader::DetailedData::default();
        details.detailed = true;
        details.awards_total = Some(54);
        details.awards_done = Some(2);
        details.awards = vec![
            (0xaf85_0e8d, true),
            (0xbd49_aa16, false),
            (0xea51_c170, true),
        ];
        let (rows, _) = evaluate(&save, &Registry::default(), Some(&details));
        let row = |id: &str| rows.iter().find(|row| row.id == id).unwrap();
        assert_eq!(row("just_like_paradise").state, "obtained");
        assert_eq!(row("paradise_lost").state, "locked");
        // An order-only correspondence stays unresolved, even when its flag is active.
        assert_eq!(row("the_lone_rider").state, "unknown");
        assert!(row("the_lone_rider")
            .reason
            .as_deref()
            .unwrap_or("")
            .contains("non confirmée"));
    }

    #[test]
    fn the_award_table_covers_every_catalogue_trophy_once() {
        let expected: std::collections::BTreeSet<&str> = catalog()
            .trophies
            .iter()
            .filter(|trophy| trophy.grade != "platinum")
            .map(|trophy| trophy.id.as_str())
            .collect();
        let mapped: std::collections::BTreeSet<&str> =
            AWARD_MAP.iter().map(|entry| entry.trophy).collect();
        assert_eq!(expected, mapped);
        let ids: std::collections::BTreeSet<u32> = AWARD_MAP.iter().map(|entry| entry.id).collect();
        assert_eq!(ids.len(), 54);
        assert_eq!(AWARD_MAP.iter().filter(|entry| entry.proven).count(), 13);
    }

    #[test]
    fn a_full_completion_opens_a_long_road_and_all_54_open_the_platinum() {
        let save = slot("Discharge Time", 100.0, 1);
        let mut registry = Registry::default();
        for trophy in &catalog().trophies {
            if trophy.id != "vice_got_a_price" {
                registry.trophies.insert(
                    trophy.id.clone(),
                    RegistryEntry { detected_at: Some(1), evidence: String::new(), deduced: false },
                );
            }
        }
        let (rows, counts) = evaluate(&save, &registry, None);
        assert_eq!(rows.iter().find(|r| r.id == "a_long_road").unwrap().state, "obtained");
        assert_eq!(rows.iter().find(|r| r.id == "vice_got_a_price").unwrap().state, "obtained");
        assert_eq!(counts.obtained, 55);
        assert!((counts.percent - 100.0).abs() < 0.01);
    }

    #[test]
    fn completion_100_opens_a_long_road_without_a_registry() {
        let save = slot("Discharge Time", 100.0, 1);
        let (rows, counts) = evaluate(&save, &Registry::default(), None);
        assert_eq!(rows.iter().find(|r| r.id == "a_long_road").unwrap().state, "obtained");
        assert_eq!(counts.obtained, 2);
    }

    #[test]
    fn the_real_save_is_read_only_and_reports_its_header() {
        let data = Path::new(r"C:\mzz-v2\mzz\data");
        if !data.is_dir() {
            return;
        }
        let registry = std::env::temp_dir().join(format!("mzz-trophy-real-{}", std::process::id()));
        let _ = fs::remove_dir_all(&registry);
        let preview = view(data, &registry, None, false);
        assert!(preview.available);
        assert!(!registry_path(&registry, &preview.profile).exists());

        let first = view(data, &registry, None, true);
        assert_eq!(preview.counts.obtained, first.counts.obtained);
        assert!(first.available, "{}", first.message);
        let save = first.save.as_ref().expect("a readable save");
        assert!(!save.slot.is_empty());
        assert!(save.completion >= 0.0 && save.completion <= 100.0);
        assert_eq!(first.trophies.len(), 55);
        assert_eq!(first.counts.obtained as usize, first.trophies.iter().filter(|row| row.state == "obtained").count());
        println!(
            "REAL profile={} slot={} title={} header={:.2} chapter={:?} obtained={} locked={} partial={} unknown={}",
            first.profile,
            save.slot,
            save.title,
            save.completion,
            first.stats.chapter,
            first.counts.obtained,
            first.counts.locked,
            first.counts.partial,
            first.counts.unknown
        );
        println!(
            "REAL DETAIL detailed={} playtime={:?} story={:?} overall={:?} missions={:?} awards={:?}/{:?} lines={} problem={:?}",
            first.stats.detailed,
            first.stats.playtime_s,
            first.stats.story_percent,
            first.stats.overall_percent,
            first.stats.missions_completed,
            first.stats.awards_done,
            first.stats.awards_total,
            first.completion.len(),
            first.stats.detailed.then(|| None::<String>).flatten()
        );
        if first.stats.detailed {
            assert!(first.stats.playtime_s.unwrap_or(0) > 0);
            assert!(first.stats.story_percent.unwrap_or(0.0) > 0.0);
            assert!(first.stats.overall_percent.unwrap_or(0.0) > 0.0);
            assert_eq!(first.stats.awards_total, Some(54));
            assert!(first.stats.awards_done.unwrap_or(0) >= 1);
            assert_eq!(first.completion.len(), 35);
        }
        let before = Sha256::digest(fs::read(&save.path).unwrap());
        let again = view(data, &registry, Some(&save.slot), true);
        let after = Sha256::digest(fs::read(&again.save.as_ref().unwrap().path).unwrap());
        assert_eq!(before, after, "the save file was not modified");
        let _ = fs::remove_dir_all(&registry);
    }

    #[test]
    fn profiles_keep_separate_registries() {
        let root = std::env::temp_dir().join(format!("mzz-trophy-reg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mut a = Registry { profile: "AAA".into(), ..Registry::default() };
        a.trophies.insert("just_like_paradise".into(), RegistryEntry::default());
        save_registry(&root, &a).unwrap();
        let loaded_a = load_registry(&root, "AAA");
        let loaded_b = load_registry(&root, "BBB");
        assert!(loaded_a.trophies.contains_key("just_like_paradise"));
        assert!(!loaded_b.trophies.contains_key("just_like_paradise"));
        let _ = fs::remove_dir_all(&root);
    }
}
