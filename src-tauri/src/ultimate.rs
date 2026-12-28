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
    lite1_packs: [bool; 2],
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
    // The local launch preference is neither an observed reply nor proof of purchase.
    [
        Pack { id: "ultimate", name: "Ultimate Edition Upgrade", tracked: tracking.ultimate,
            license: "unconfirmed", recognition: ultimate.state, checked_at: ultimate.at },
        Pack { id: "vintage", name: "Vintage Vice City Pack", tracked: tracking.vintage,
            license: "unconfirmed", recognition: vintage.state, checked_at: vintage.at },
    ]
}

#[derive(Serialize)]
pub struct View {
    detailed: bool,
    lite1_packs: Option<[bool; 2]>,
    archived_preferences: [bool; 2],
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
    let key = crate::moonshot::edition_key(&settings);
    let edition = ultimate_runtime::status(&root, key, crate::darner::selected(&settings));
    let runtime_version = edition.version.clone();
    let marks = save.save.as_ref().and_then(|slot| tracking.acquisitions.get(&slot.sha256));
    Ok(View {
        detailed: save.stats.detailed,
        archived_preferences: tracking.lite1_packs,
        lite1_packs: supports_packs(key).then_some(tracking.lite1_packs),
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

// Only locally verified offline builds use these startup preferences.
// Recognition still comes exclusively from the running engine's replies.
pub(crate) const VICE_110: &str = "da29561165dc6fa0d9455c6fb06e5c7a77504cb326db1a993e58ad9113ebe7de";
pub(crate) const VICE_100: &str = "4e5333276a570f8cd5b3c8e4327bbc3e4274b4c8406a872b52145456d7d7d73c";
/// Larp More Better 0.8.1 renderer: the verified binary of the new base.
pub(crate) const LMB_081: &str = "b5c223483973cadf346830588501bda7d236e008aa8fbc70b55db7ea39efda3d";
const LITE1_092: &str = "b7558071e9a5133545506eb84fc66a1997668d3c36dfd7be6c27724af44fb006";
const LITE1_091: &str = "ecf2acf6eb1c3f6a4121749d15306423b6a885d689cb98d5dea162f8bc3cf243";
const LITE1_090: &str = "f942c533f4ead9c04112cb18e6a5b0d05ede6d72d875f9865d1f9feb72f4cd53";
const LITE1_081: &str = "7c93b472a37935636e38e6ccefae2d58a3529df576ffbeec600fc829d52b535d";

fn supports_packs(sha: &str) -> bool {
    if crate::continued::supported(sha) { return true; }
    [crate::moonshot::RC2_DLL, crate::moonshot::RC1_DLL, crate::moonshot::VICE23_DLL, crate::moonshot::HOTFIX_DLL, crate::moonshot::COMPAT_DLL, VICE_110, VICE_100, LMB_081, LITE1_092, LITE1_091, LITE1_081, LITE1_090].iter().any(|id| sha.eq_ignore_ascii_case(id))
}

pub(crate) fn configure_moonshot(
    cmd: &mut std::process::Command, root: &Path,
    manifest: Option<&crate::runtime_manager::RuntimeManifest>,
) -> Result<Option<[bool; 2]>, String> {
    cmd.env_remove("LARP_OWNED");
    if !manifest.is_some_and(crate::moonshot::is_compat) {
        return Ok(None);
    }
    let file = root.join("ultimate-preferences.json");
    if !file.is_file() {
        return Err("Préférences des packs introuvables. Vérifie la page Ultimate avant de jouer.".into());
    }
    let requested = load_tracking(&file)?.lite1_packs;
    let previous = ultimate_runtime::prior_lmb_profile(root);
    for (i, label) in ["Ultimate", "Vintage Vice"].iter().enumerate() {
        if requested[i] && !previous[i] {
            return Err(format!("Pack {label} non confirmé dans le profil 2.0. Démarrage interrompu pour protéger la progression."));
        }
    }
    apply_packs(cmd, requested);
    Ok(Some(requested))
}

pub(crate) fn configure_lite1(cmd: &mut std::process::Command, root: &Path, sha: &str) -> Result<(), String> {
    if !supports_packs(sha) {
        return Ok(());
    }
    let options = load_tracking(&root.join("ultimate-preferences.json"))?.lite1_packs;
    apply_packs(cmd, options);
    Ok(())
}

pub(crate) fn continued_preferences(root: &Path) -> Result<[bool;2],String> {
    let path = root.join("ultimate-preferences.json");
    if !path.is_file() {
        return Err("Préférences Ultimate et Vintage absentes. Vérifie la page Ultimate.".into());
    }
    Ok(load_tracking(&path)?.lite1_packs)
}

pub(crate) fn apply_packs(cmd: &mut std::process::Command, options: [bool; 2]) {
    let ids = ultimate_runtime::PRODUCTS.into_iter().zip(options)
        .filter_map(|(id, enabled)| enabled.then_some(id)).collect::<Vec<_>>();
    if ids.is_empty() {
        cmd.env_remove("LARP_OWNED");
    } else {
        cmd.env("LARP_OWNED", ids.join(","));
    }
}

#[tauri::command(async)]
pub fn set_lite1_pack(pack: String, enabled: bool) -> Result<(), String> {
    if !supports_packs(crate::moonshot::edition_key(&crate::load_settings())) {
        return Err("Sélectionne une version compatible avec les packs dans Runtimes.".into());
    }
    let index = match pack.as_str() {
        "ultimate" => 0,
        "vintage" => 1,
        _ => return Err("Extension inconnue.".into()),
    };
    update_tracking(|tracking| {
        tracking.lite1_packs[index] = enabled;
        Ok(())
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
    #[ignore = "Read the installed launcher's latest save only on explicit request"]
    fn inspect_installed_ultimate() {
        let root = crate::local_root();
        let data = crate::trophies_data_dir(&crate::load_settings());
        let before = crate::trophies::save_slots(&data);
        assert!(!before.is_empty());
        for auto in [false, true] {
            let Some(slot) = before.iter().find(|s| s.autosave == auto) else { continue };
            let view = crate::trophies::view(&data, &root, Some(&slot.slot), false);
            let save = view.save.expect("no committed save");
            assert_eq!(slot.sha256, save.sha256);
            assert!(view.stats.detailed, "partial read");
            let progress = &view.save_progress;
            let entries = summaries(progress);
            println!("slot={} auto={} version={} chapter={:?} ultimate={} vintage={} shore_court={}",
                save.slot, auto, save.version, view.stats.chapter, entries[0].obtained,
                entries[1].obtained, progress.properties.contains(&0x6b73f22b));
            for id in ["stanier", "dominator"] {
                println!("{} collected={} delivered={} confirmed={}", id,
                    progress.collection_complete(id), progress.edition_vehicle_present(id),
                    confirmed(progress, id));
            }
        }
        let after = crate::trophies::save_slots(&data);
        assert!(before.iter().map(|s| &s.sha256).eq(after.iter().map(|s| &s.sha256)));
    }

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
    fn moonshot_requested_packs_require_matching_install_and_previous_session() {
        let root = std::env::temp_dir().join(format!("vice21-pack-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let mut m = crate::runtime_manager::RuntimeManifest {
            build_id: "mzz-lmb-090".into(), version: "2.1".into(), sha256: crate::moonshot::SHA.into(), ..Default::default()
        };
        let mut cmd = std::process::Command::new("not-started");
        cmd.env("LARP_OWNED", "ignored");
        assert_eq!(configure_moonshot(&mut cmd, &root, Some(&m)).unwrap(), None);
        let passed = |cmd: &std::process::Command| cmd.get_envs()
            .find(|(k,_)| *k == "LARP_OWNED").and_then(|(_,v)| v).map(|s| s.to_string_lossy().to_string());
        assert_eq!(passed(&cmd), None);
        m.dependencies.insert("larp_runtime.dll".into(), crate::moonshot::COMPAT_DLL.into());
        let file = root.join("ultimate-preferences.json");
        let archive = root.join("edition-sessions.json");
        let session = serde_json::json!({"id":"1","pid":4,"sha":LMB_081,"responses":[
            {"state":"recognized","at":"2026-12-25T10:00:00Z"},
            {"state":"recognized","at":"2026-12-25T10:00:01Z"}]});
        let history = serde_json::json!({(LMB_081):{"verified":[session,session]}});
        fs::write(&archive, history.to_string()).unwrap();
        for (options, expected) in [
            ([true,true], Some("9PN4LLBR8RCH,9PLVSSH8849X")),
            ([false,false], None), ([true,false], Some("9PN4LLBR8RCH")),
            ([false,true], Some("9PLVSSH8849X")),
        ] {
            fs::write(&file,serde_json::json!({"lite1_packs":options}).to_string()).unwrap();
            assert_eq!(configure_moonshot(&mut cmd, &root, Some(&m)).unwrap(),Some(options));
            assert_eq!(passed(&cmd).as_deref(),expected);
        }
        let mut denied = history;
        denied[LMB_081]["verified"][1]["responses"][1]["state"] = "not_recognized".into();
        fs::write(&archive,denied.to_string()).unwrap();
        assert!(configure_moonshot(&mut cmd, &root, Some(&m)).is_err());
        assert!(passed(&cmd).is_none());
        fs::remove_file(archive).unwrap();
        assert!(configure_moonshot(&mut cmd, &root, Some(&m)).is_err());
        fs::remove_dir_all(&root).unwrap();
    }
    #[test]
    fn lite1_options_are_process_local_and_independent() {
        let root = std::env::temp_dir().join(format!("ultimate-options-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("ultimate-preferences.json");
        for (options, expected) in [
            ([false,false], None),
            ([true,false], Some("9PN4LLBR8RCH")),
            ([false,true], Some("9PLVSSH8849X")),
            ([true,true], Some("9PN4LLBR8RCH,9PLVSSH8849X")),
        ] {
            let tracking = Tracking { lite1_packs: options, ..Default::default() };
            fs::write(&path, serde_json::to_vec(&tracking).unwrap()).unwrap();
            let mut cmd = std::process::Command::new("unused");
            configure_lite1(&mut cmd, &root, "other").unwrap();
            assert_eq!(cmd.get_envs().count(), 0);
            assert!(supports_packs(crate::continued::SHA));
            assert!(supports_packs(crate::continued::VICE_SHA));
            assert_eq!(crate::ultimate_runtime::version(crate::continued::VICE_SHA), Some(crate::continued::VICE_TITLE));
            let mut vc = std::process::Command::new("unused");
            vc.env("LARP_OWNED", "ignored");
            assert_eq!(crate::continued::packs(&mut vc, &root).unwrap(), options);
            let (key, value) = vc.get_envs().next().unwrap();
            assert_eq!(key,"LARP_OWNED");
            assert_eq!(value.and_then(|v| v.to_str()),expected);
            for sha in [LMB_081, VICE_110, VICE_100, LITE1_092, LITE1_091, LITE1_081, LITE1_090, &LITE1_090.to_ascii_uppercase()] {
                let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
                configure_lite1(&mut cmd, &root, sha).unwrap();
                assert_eq!(cmd.get_envs().count(), 1);
                let (key, value) = cmd.get_envs().next().unwrap();
                assert_eq!(key, "LARP_OWNED");
                assert_eq!(value.and_then(|v| v.to_str()), expected);
                if sha == LITE1_090 || sha == LITE1_091 || sha == LITE1_092 || sha == VICE_100 || sha == VICE_110 {
                    cmd.args(["--exact", "ultimate::tests::lite1_child_probe", "--nocapture"]);
                    cmd.env("MZZ_PROBE_EXPECTED", expected.unwrap_or(""));
                    let result = cmd.output().unwrap();
                    assert!(result.status.success() && String::from_utf8_lossy(&result.stdout).contains("probe OK"), "{result:?}");
                }
            }
            assert!(packs(&tracking, Default::default()).iter().all(|p| p.recognition == Recognition::Unverified));
        }
        fs::remove_file(path).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn lite1_child_probe() {
        let Ok(expected) = std::env::var("MZZ_PROBE_EXPECTED") else { return };
        assert_eq!(std::env::var("LARP_OWNED").unwrap_or_default(), expected);
        println!("probe OK");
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
