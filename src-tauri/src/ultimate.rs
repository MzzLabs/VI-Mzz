//! Catalogue and read-only progression for the two story add-on packs.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const OFFICIAL: &str = "https://support.rockstargames.com/articles/4QfG4FmZCf5W1gS8jy4UVT/grand-theft-auto-vi-platform-editions-and-versions";
const GUIDE: &str = "https://www.gamesradar.com/games/grand-theft-auto/gta-6-ultimate-edition-pre-order-bonuses/";
use crate::ultimate_runtime::{self, Observation, Recognition};
static PREFERENCES: Mutex<()> = Mutex::new(());

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Tracking {
    ultimate: bool,
    vintage: bool,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    acquisitions: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Deserialize, Serialize)]
struct Reward {
    id: String,
    name: String,
    original: String,
    pack: String,
    category: String,
    chapter: Option<u32>,
    last_chapter: Option<u32>,
    location: String,
    description: String,
    requires: String,
    mission: Option<String>,
    group: Option<String>,
    retroactive: Option<bool>,
    source: String,
    evidence: String,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Stage { Accessible, Locked, Limited, Requirements, Unknown }

fn stage(reward: &Reward, chapter: Option<u32>) -> Stage {
    match (chapter, reward.chapter) {
        (Some(current), Some(first)) if current < first => Stage::Locked,
        (Some(current), Some(_)) if reward.last_chapter.is_some_and(|last| current > last) => Stage::Limited,
        (Some(_), Some(_)) if reward.requires.is_empty() && reward.mission.is_none() => Stage::Accessible,
        (Some(_), Some(_)) => Stage::Requirements,
        _ => Stage::Unknown,
    }
}

fn catalogue() -> &'static [Reward] {
    static DATA: OnceLock<Vec<Reward>> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("../data/ultimate.json"))
        .expect("valid embedded Ultimate catalogue"))
}

#[derive(Serialize)]
struct Pack {
    id: &'static str,
    name: &'static str,
    tracked: bool,
    license: &'static str,
    recognition: Recognition,
    checked_at: Option<String>,
}

fn load_tracking(path: &Path) -> Result<Tracking, String> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Tracking::default()),
        Err(error) => Err(error.to_string()),
    }
}

fn packs(tracking: &Tracking, [ultimate, vintage]: [Observation; 2]) -> [Pack; 2] {
    // The audited XStore hooks on both installed VODKA builds emulate the
    // license from a local declaration. It is not authoritative. No launcher
    // preference is passed into that interface as proof of purchase.
    [
        Pack { id: "ultimate", name: "Ultimate Edition Upgrade", tracked: tracking.ultimate,
            license: "unconfirmed", recognition: ultimate.state, checked_at: ultimate.at },
        Pack { id: "vintage", name: "Vintage Vice City Pack", tracked: tracking.vintage,
            license: "unconfirmed", recognition: vintage.state, checked_at: vintage.at },
    ]
}

#[derive(Serialize)]
pub struct View {
    slot: Option<String>,
    slots: Vec<crate::trophies::SaveSlot>,
    chapter: Option<u32>,
    mission: Option<String>,
    synced_unix: u64,
    save_sha: Option<String>,
    store_api: &'static str,
    runtime_version: Option<String>,
    edition: ultimate_runtime::Status,
    packs: [Pack; 2],
    rewards: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    #[serde(flatten)]
    reward: &'static Reward,
    stage: Stage,
    manual: bool,
    collection_complete: bool,
    edition_vehicle_present: bool,
    inventory_evidence: Option<&'static str>,
    garage_present: bool,
    wyman_cars: Option<u8>,
    obtained: bool,
}

fn confirmed(progress: &crate::save_progress::Progress, id: &str) -> bool {
    if id == "classic" {
        return progress.wyman_cars == Some(5);
    }
    progress.collection_complete(id) && progress.edition_vehicle_present(id)
}

#[derive(Serialize)]
pub(crate) struct PackSummary {
    pub id: &'static str,
    pub total: usize,
    pub obtained: usize,
}

pub(crate) fn summaries(progress: &crate::save_progress::Progress) -> [PackSummary; 2] {
    ["ultimate", "vintage"].map(|id| {
        let entries = catalogue().iter().filter(|reward| reward.pack == id);
        PackSummary {
            id,
            total: entries.clone().count(),
            obtained: entries.filter(|reward| confirmed(progress, &reward.id)).count(),
        }
    })
}

#[tauri::command(async)]
pub fn ultimate_view(app: tauri::AppHandle, slot: Option<String>) -> Result<View, String> {
    let settings = crate::load_settings();
    let data_dir = crate::trophies_data_dir(&settings);
    if data_dir.is_dir() {
        crate::trophies::watch(app, data_dir.clone());
    }
    let root = crate::local_root();
    let save = crate::trophies::view(&data_dir, &root, slot.as_deref(), false);
    let chapter = save.stats.chapter;
    let tracking = load_tracking(&root.join("ultimate-preferences.json"))?;
    let store_api = if ultimate_runtime::version(&settings.runtime_sha).is_some() { "offline_emulated" } else { "unverified" };
    let edition = ultimate_runtime::status(&root, &settings.runtime_sha, crate::darner::selected(&settings));
    let runtime_version = edition.version.clone();
    let marks = save.save.as_ref().and_then(|slot| tracking.acquisitions.get(&slot.sha256));
    Ok(View {
        slot: save.save.as_ref().map(|slot| slot.slot.clone()), slots: save.slots, chapter,
        mission: save.stats.mission,
        synced_unix: SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs(),
        save_sha: save.save.as_ref().map(|slot| slot.sha256.clone()), store_api, runtime_version, packs: packs(&tracking, edition.packs.clone()), edition,
        rewards: catalogue().iter().map(|reward| {
            let collection_complete = save.save_progress.collection_complete(&reward.id);
            let edition_vehicle_present = save.save_progress.edition_vehicle_present(&reward.id);
            let stage = if reward.id == "cheetah" && save.save_progress.story_complete(0xb55619a6) {
                Stage::Accessible
            } else {
                stage(reward, chapter)
            };
            let inventory_evidence = match reward.id.as_str() {
                "girardi" if save.save_progress.weapons.contains(&0x362c337e) => Some("Girardi ES9 présente dans l’inventaire. Variante exclusive indéterminée."),
                "klose" if save.save_progress.weapons.contains(&0x5875b5dc) => Some("Klose K17 présente dans l’inventaire. Variante exclusive indéterminée."),
                "morgan" if save.save_progress.weapons.contains(&0x796a1f2a) => Some("Hawk & Little Morgan inscrit dans l’inventaire. Origine et nombre de revolvers indéterminés."),
                _ => None,
            };
            let garage = match reward.id.as_str() {
                "dominator" => Some(0x3a65e599),
                "stanier" => Some(0x6b73f22b),
                _ => None,
            };
            Row {
                reward, stage, collection_complete, edition_vehicle_present, inventory_evidence,
                garage_present: garage.is_some_and(|id| save.save_progress.properties.contains(&id)),
                wyman_cars: (reward.id == "classic").then_some(save.save_progress.wyman_cars).flatten(),
                obtained: confirmed(&save.save_progress, &reward.id),
                manual: marks.is_some_and(|ids| ids.contains(&reward.id)),
            }
        }).collect(),
    })
}

#[tauri::command(async)]
pub fn set_ultimate_tracking(pack: String, tracked: bool) -> Result<(), String> {
    update_tracking(|tracking| {
        match pack.as_str() {
            "ultimate" => tracking.ultimate = tracked,
            "vintage" => tracking.vintage = tracked,
            _ => return Err("Extension inconnue.".into()),
        }
        Ok(())
    })
}

#[tauri::command(async)]
pub fn set_ultimate_acquisition(save_sha: String, reward_id: String, obtained: bool) -> Result<(), String> {
    if !catalogue().iter().any(|reward| reward.id == reward_id) {
        return Err("Récompense inconnue.".into());
    }
    let settings = crate::load_settings();
    let data_dir = crate::trophies_data_dir(&settings);
    if !crate::trophies::save_slots(&data_dir).iter().any(|slot| slot.sha256 == save_sha) {
        return Err("La sauvegarde a changé. Actualise la page avant de continuer.".into());
    }
    update_tracking(|tracking| {
        tracking.set_acquisition(save_sha, reward_id, obtained);
        Ok(())
    })
}

impl Tracking {
    fn set_acquisition(&mut self, save_sha: String, reward_id: String, obtained: bool) {
        if obtained {
            self.acquisitions.entry(save_sha).or_default().insert(reward_id);
        } else if let Some(ids) = self.acquisitions.get_mut(&save_sha) {
            ids.remove(&reward_id);
            if ids.is_empty() {
                self.acquisitions.remove(&save_sha);
            }
        }
    }
}

fn update_tracking(update: impl FnOnce(&mut Tracking) -> Result<(), String>) -> Result<(), String> {
    let _guard = PREFERENCES.lock().map_err(|error| error.to_string())?;
    let path = crate::local_root().join("ultimate-preferences.json");
    let mut tracking = load_tracking(&path)?;
    update(&mut tracking)?;
    let bytes = serde_json::to_vec_pretty(&tracking).map_err(|error| error.to_string())?;
    crate::atomic_write(&path, &bytes)
}

#[tauri::command]
pub fn open_ultimate_source(source: String) -> Result<(), String> {
    let url = match source.as_str() {
        "rockstar" => OFFICIAL,
        "guide" => GUIDE,
        "pushsquare" => "https://www.pushsquare.com/guides/gta-6-how-to-get-ultimate-edition-items-and-pre-order-bonuses",
        _ => return Err("Référence inconnue.".into()),
    };
    crate::open_path(Path::new(url))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn rewards_distinguish_chapter_from_inventory_and_missing_evidence() {
        let find = |id| catalogue().iter().find(|row| row.id == id).unwrap();
        assert_eq!(catalogue().iter().map(|row| &row.id).collect::<BTreeSet<_>>().len(), catalogue().len());
        assert_eq!(stage(find("ganado"), None), Stage::Unknown);
        assert_eq!(stage(find("ganado"), Some(1)), Stage::Requirements);
        assert_eq!(stage(find("ganado"), Some(2)), Stage::Limited);
        assert_eq!(stage(find("squalo"), Some(3)), Stage::Locked);
        assert_eq!(stage(find("squalo"), Some(4)), Stage::Accessible);
        assert_eq!(stage(find("vintage-hair"), Some(4)), Stage::Requirements);
        assert_eq!(stage(find("goodtime"), Some(5)), Stage::Accessible);
    }

    #[test]
    fn local_preferences_do_not_change_pack_licenses() {
        let path = std::env::temp_dir().join(format!("mzz-ultimate-tracking-{}.json", std::process::id()));
        assert!(!load_tracking(&path).unwrap().ultimate);
        crate::atomic_write(&path, br#"{"ultimate":true,"vintage":false}"#).unwrap();
        let packs = packs(&load_tracking(&path).unwrap(), Default::default());
        assert!(packs[0].tracked);
        assert!(!packs[1].tracked);
        assert!(packs.iter().all(|pack| pack.license == "unconfirmed" && pack.recognition == Recognition::Unverified));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn manual_marks_are_reversible_and_scoped_to_the_save_revision() {
        let mut tracking: Tracking = serde_json::from_str(r#"{"ultimate":true}"#).unwrap();
        tracking.set_acquisition("first".into(), "stanier".into(), true);
        let mut restored: Tracking = serde_json::from_slice(&serde_json::to_vec(&tracking).unwrap()).unwrap();
        assert!(restored.acquisitions["first"].contains("stanier"));
        assert!(!restored.acquisitions.contains_key("second"));
        assert!(packs(&restored, Default::default()).iter().all(|pack| pack.license == "unconfirmed"));
        restored.set_acquisition("first".into(), "stanier".into(), false);
        assert!(restored.acquisitions.is_empty());
    }

}
