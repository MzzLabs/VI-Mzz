//! Read-only reader for the encrypted JSAV payload of a GTA VI story save.
//!
//! The ASAV container is the game's own format (see Save Garage's
//! `engine/xboxsave.py`, GPL-3.0): a 0x170-byte header, AES-256-CTR over the
//! PKCS#7-padded LZ4 block, and a 32-byte integrity trailer. The key material
//! is not part of this repository: it is read from a local `xbox-keys.json`
//! next to the launcher's data. Without it the caller falls back to the clear
//! header and reports the detailed statistics as unavailable.
//!
//! Nothing in this module writes a game file. The JSAV body is parsed as JSON;
//! the statistics section is the same `$0x7a47cb05.$0x0635cbd9` layout Save
//! Garage documents, and the 54 profile awards are the `$0x3000010d` set.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const HEADER: usize = 0x170;
const TAG: usize = 32;
const BODY_MAGIC: &[u8] = b"{\"CodeSaveBlocks\":[";
const CODE: &str = "$0x7a47cb05";
const STATS: &str = "$0x0635cbd9";
const CHALLENGES: &str = "$0x3000010d";
const AWARD_SET: u32 = 0x348d_4be2;
const KEYS_FINGERPRINT: &str = "b988fa760a79070220eefecbf274a5fc549f49d4d983a1d54cb6ac878ec09ebb";

const TP: u32 = 0xd352_6971; // totalprogressmade
const STORY: u32 = 0x5b5e_effe; // owner story000
const PLAY_TIME: u32 = 0xfcf3_7417; // totalplayingtimems
const MISSIONS: u32 = 0x2c89_e9c5; // numcompleted
const STORY_MISSIONS: u32 = 0xb952_19d4; // qualifier storymissions

#[derive(Clone, Debug, Serialize)]
pub struct CompletionLine {
    pub key: String,
    pub label: String,
    pub section: String,
    pub percent: Option<f32>,
    pub value: Option<f64>,
    pub of: Option<f64>,
    pub unit: String,
    pub done: bool,
    pub weight: u32,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct DetailedData {
    pub detailed: bool,
    #[serde(skip)]
    pub(crate) progress: crate::save_progress::Progress,
    pub playtime_s: Option<u64>,
    pub story_percent: Option<f32>,
    pub overall_percent: Option<f32>,
    pub missions_completed: Option<u32>,
    pub awards_done: Option<u32>,
    pub awards_total: Option<u32>,
    /// The 54 `(award id, obtained)` records of the profile set, in save
    /// order, when the JSAV payload is readable. Empty otherwise.
    #[serde(skip)]
    pub(crate) awards: Vec<(u32, bool)>,
    pub completion: Vec<CompletionLine>,
    pub problem: Option<String>,
}

impl DetailedData {
    fn unavailable(problem: impl Into<String>) -> Self {
        Self { problem: Some(problem.into()), ..Self::default() }
    }
}

struct Keys {
    key: [u8; 32],
    counter: [u8; 16],
}

#[derive(Deserialize)]
struct KeysFile {
    key: String,
    counter: String,
    inner: Vec<String>,
    outer: Vec<String>,
}

fn local_key_candidates(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(path) = std::env::var_os("MZZ_XBOX_KEYS") {
        out.push(PathBuf::from(path));
    }
    out.push(root.join("xbox-keys.json"));
    out.push(root.join("trophies").join("xbox-keys.json"));
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        out.push(
            PathBuf::from(local)
                .join("MzzLabs")
                .join("VI Mzz Launcher")
                .join("xbox-keys.json"),
        );
    }
    out
}

fn load_keys(root: &Path) -> Result<Keys, String> {
    let path = local_key_candidates(root)
        .into_iter()
        .find(|path| path.is_file())
        .ok_or_else(|| "Clé locale absente : les statistiques détaillées ne sont pas lisibles.".to_string())?;
    let bytes = fs::read(&path).map_err(|_| "Clé locale illisible.".to_string())?;
    let file: KeysFile =
        serde_json::from_slice(&bytes).map_err(|_| "Fichier de clés local invalide.".to_string())?;
    if file.inner.len() != 8 || file.outer.len() != 8 {
        return Err("Fichier de clés local invalide.".into());
    }
    let decode_array = |value: &str, expected: usize| -> Result<Vec<u8>, String> {
        let value = value.strip_prefix("0x").unwrap_or(value);
        let bytes = hex::decode(value).map_err(|_| "Fichier de clés local invalide.".to_string())?;
        if bytes.len() != expected {
            return Err("Fichier de clés local invalide.".into());
        }
        Ok(bytes)
    };
    let key: [u8; 32] = decode_array(&file.key, 32)?.try_into().map_err(|_| "Clé locale invalide.")?;
    let counter: [u8; 16] =
        decode_array(&file.counter, 16)?.try_into().map_err(|_| "Clé locale invalide.")?;
    let word = |text: &str| u32::from_str_radix(text.trim_start_matches("0x"), 16);
    let mut inner = [0u32; 8];
    let mut outer = [0u32; 8];
    for (index, text) in file.inner.iter().enumerate() {
        inner[index] = word(text).map_err(|_| "Fichier de clés local invalide.".to_string())?;
    }
    for (index, text) in file.outer.iter().enumerate() {
        outer[index] = word(text).map_err(|_| "Fichier de clés local invalide.".to_string())?;
    }
    if keys_fingerprint(&key, &counter, &inner, &outer) != KEYS_FINGERPRINT {
        return Err("Fichier de clés local non reconnu.".into());
    }
    Ok(Keys { key, counter })
}

fn keys_fingerprint(key: &[u8; 32], counter: &[u8; 16], inner: &[u32; 8], outer: &[u32; 8]) -> String {
    let mut hash = Sha256::new();
    hash.update(b"save-garage xbox keys v1\0");
    hash.update(key);
    hash.update(counter);
    for word in inner.iter().chain(outer.iter()) {
        hash.update(word.to_be_bytes());
    }
    hex::encode(hash.finalize())
}

fn u32_at(raw: &[u8], at: usize) -> Option<u32> {
    raw.get(at..at + 4).and_then(|bytes| bytes.try_into().ok()).map(u32::from_le_bytes)
}

fn header_checksum(raw: &[u8]) -> u32 {
    let mut hash = 0x4BF6_72EDu32;
    for index in 0..HEADER {
        let byte = if (0x160..0x164).contains(&index) {
            0
        } else {
            raw.get(index).copied().unwrap_or(0) as i8 as i32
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

fn unpad(data: Vec<u8>) -> Result<Vec<u8>, String> {
    if data.is_empty() || data.len() % 16 != 0 {
        return Err("Remplissage de sauvegarde invalide.".into());
    }
    let amount = *data.last().unwrap_or(&0) as usize;
    if !(1..=16).contains(&amount) || amount > data.len() {
        return Err("Remplissage de sauvegarde invalide.".into());
    }
    if !data[data.len() - amount..].iter().all(|byte| *byte as usize == amount) {
        return Err("Remplissage de sauvegarde invalide.".into());
    }
    let mut out = data;
    out.truncate(out.len() - amount);
    Ok(out)
}

fn decrypt(raw: &[u8], keys: &Keys) -> Result<Vec<u8>, String> {
    if raw.len() < HEADER + TAG || raw.get(..4) != Some(b"ASAV") {
        return Err("Conteneur ASAV absent.".into());
    }
    let version = u32_at(raw, 4).ok_or("En-tête ASAV tronqué.")?;
    if version != 1 && version != 2 {
        return Err("Version ASAV inconnue.".into());
    }
    if u32_at(raw, 8) != Some(1)
        || u32_at(raw, 0x0C) != Some(3)
        || u32_at(raw, 0x10) != Some(0x180)
        || u32_at(raw, 0x14) != Some(HEADER as u32)
    {
        return Err("En-tête ASAV inattendu.".into());
    }
    let clear = u32_at(raw, 0x18).ok_or("En-tête ASAV tronqué.")? as usize;
    let decoded = u32_at(raw, 0x1C).ok_or("En-tête ASAV tronqué.")? as usize;
    let end = u32_at(raw, 0x168).ok_or("En-tête ASAV tronqué.")? as usize;
    if end < HEADER + 16 + TAG
        || end > raw.len()
        || (end - HEADER - TAG) % 16 != 0
        || !(HEADER < clear && clear <= end - TAG)
        || !(HEADER < decoded && decoded <= HEADER + 64 * 1024 * 1024)
    {
        return Err("Tailles ASAV incohérentes.".into());
    }
    if header_checksum(raw) != u32_at(raw, 0x160).unwrap_or(0) {
        return Err("Somme de contrôle ASAV invalide.".into());
    }
    let mut buffer = raw[HEADER..end - TAG].to_vec();
    use aes::cipher::{KeyIvInit, StreamCipher};
    let mut cipher = ctr::Ctr128BE::<aes::Aes256>::new(
        aes::cipher::generic_array::GenericArray::from_slice(&keys.key),
        aes::cipher::generic_array::GenericArray::from_slice(&keys.counter),
    );
    cipher.apply_keystream(&mut buffer);
    let compressed = unpad(buffer)?;
    if HEADER + compressed.len() != clear {
        return Err("Taille compressée incohérente.".into());
    }
    let expected = decoded - HEADER;
    let jsav = lz4_flex::block::decompress(&compressed, expected)
        .map_err(|_| "Bloc LZ4 illisible.".to_string())?;
    if jsav.len() != expected {
        return Err("Taille décompressée incohérente.".into());
    }
    if jsav.get(..4) != Some(b"JSAV") {
        return Err("Contenu JSAV absent.".into());
    }
    Ok(jsav)
}

fn parse_body(jsav: &[u8]) -> Result<Value, String> {
    let start = jsav
        .windows(BODY_MAGIC.len())
        .position(|window| window == BODY_MAGIC)
        .ok_or_else(|| "Corps JSON de sauvegarde absent.".to_string())?;
    let tail = &jsav[start..];
    let end = tail.iter().position(|byte| *byte == 0).unwrap_or(tail.len());
    serde_json::from_slice(&tail[..end]).map_err(|_| "Corps JSON de sauvegarde invalide.".to_string())
}

fn section<'a>(root: &'a Value, hash: &str) -> Option<&'a Value> {
    for block in root.get("CodeSaveBlocks")?.as_array()? {
        if let Some(wrapper) = block.get(CODE) {
            if let Some(section) = wrapper.get(hash) {
                return Some(section);
            }
        }
    }
    None
}

fn values(value: &Value) -> &[Value] {
    if let Some(array) = value.as_array() {
        array
    } else if let Some(array) = value.get("$data").and_then(Value::as_array) {
        array
    } else {
        &[]
    }
}

fn table(section: &Value, key: &str) -> Vec<u32> {
    values(section.get(key).unwrap_or(&Value::Null))
        .iter()
        .filter_map(Value::as_u64)
        .map(|value| value as u32)
        .collect()
}

struct Stats {
    rows: HashMap<(u32, u32, u32), f64>,
}

impl Stats {
    fn parse(root: &Value) -> Option<Self> {
        let section = section(root, STATS)?;
        let bases = table(section, "$0x50983a95");
        let quals = table(section, "$0x592f1d24");
        let owners = table(section, "$0xe93457ea");
        if bases.is_empty() || quals.is_empty() || owners.is_empty() {
            return None;
        }
        let mut rows = HashMap::new();
        for group in [
            "$0x085ee24c",
            "$0x0d49085d",
            "$0x77096582",
            "$0x21b27639",
            "$0x456ae73c",
            "$0xa17a2c2b",
            "$0x40ee3695",
            "$0x97232209",
            "$0x35e4daa8",
        ] {
            let Some(data) = section.get(group).and_then(Value::as_object) else { continue };
            let base = values(data.get("$0x92f37a48").unwrap_or(&Value::Null));
            let qual = values(data.get("$0x4d20ff5b").unwrap_or(&Value::Null));
            let owner = values(data.get("$0x46be9d78").unwrap_or(&Value::Null));
            let value = values(data.get("$0x450ce2f0").unwrap_or(&Value::Null));
            if base.len() != qual.len() || base.len() != owner.len() || base.len() != value.len() {
                continue;
            }
            for index in 0..base.len() {
                let Some(base_index) = base[index].as_u64() else { continue };
                let Some(qual_index) = qual[index].as_u64() else { continue };
                let Some(owner_index) = owner[index].as_u64() else { continue };
                let Some(number) = value[index].as_f64() else { continue };
                let Some(base_hash) = bases.get(base_index as usize) else { continue };
                let Some(qual_hash) = quals.get(qual_index as usize) else { continue };
                let Some(owner_hash) = owners.get(owner_index as usize) else { continue };
                rows.insert((*base_hash, *qual_hash, *owner_hash), number);
            }
        }
        Some(Self { rows })
    }

    fn get(&self, base: u32, qual: u32, owner: u32) -> Option<f64> {
        self.rows.get(&(base, qual, owner)).copied()
    }
}

fn parse_awards(root: &Value) -> Option<Vec<(u32, bool)>> {
    let section = section(root, CHALLENGES)?;
    let mut result = None;
    for set in section.get("$0x0d01aa6b")?.as_array()? {
        let id = set.get("$0xe3232852")?.get("$data")?.as_str()?;
        let id = u32::from_str_radix(id.trim_start_matches("0x"), 16).ok()?;
        if id != AWARD_SET {
            continue;
        }
        let records = set.get("$0x272d68ad")?.as_array()?;
        // Save Garage's challenges.read_awards validates the complete set.
        // A truncated list, duplicate or missing flag cannot prove a lock.
        if records.len() != 54 || result.is_some() {
            return None;
        }
        let mut ids = HashSet::with_capacity(records.len());
        let mut awards = Vec::with_capacity(records.len());
        for record in records {
            let raw = record.get("$0xb96168ee")?.get("$data")?.as_str()?;
            let id = u32::from_str_radix(raw.trim_start_matches("0x"), 16).ok()?;
            if !ids.insert(id) {
                return None;
            }
            let done = record.get("$0x5b6d61b8")?.as_bool()?;
            awards.push((id, done));
        }
        result = Some(awards);
    }
    result
}

struct LineDef {
    key: &'static str,
    label: &'static str,
    section: &'static str,
    qual: u32,
    of: Option<f64>,
    weight: u32,
    counter: Option<(u32, u32, u32)>,
    unit: &'static str,
}

const LINES: &[LineDef] = &[
    LineDef { key: "story", label: "Progression de l’histoire", section: "Histoire et tâches", qual: 0xae6e_9c22, of: None, weight: 50, counter: None, unit: "percent" },
    LineDef { key: "optionaltasks", label: "Tâches optionnelles terminées", section: "Histoire et tâches", qual: 0x9cf7_e52d, of: Some(100.0), weight: 6, counter: Some((0x2494_118a, 0, STORY)), unit: "count" },
    LineDef { key: "gangs", label: "Opérations de gang terminées", section: "Histoire et tâches", qual: 0x3361_65a1, of: Some(39.0), weight: 3, counter: Some((0x66c8_3505, 0x3361_65a1, STORY)), unit: "count" },
    LineDef { key: "bankjobs", label: "Braquages de banque terminés", section: "Histoire et tâches", qual: 0xff8e_60ab, of: Some(22.0), weight: 2, counter: Some((0x8520_9c63, 0xff8e_60ab, STORY)), unit: "count" },
    LineDef { key: "paydayloans", label: "Braquages de bureau de prêt terminés", section: "Histoire et tâches", qual: 0x394a_10cc, of: Some(7.0), weight: 2, counter: Some((0x8520_9c63, 0x394a_10cc, STORY)), unit: "count" },
    LineDef { key: "smashngrabs", label: "Cambriolages par véhicule bélier terminés", section: "Histoire et tâches", qual: 0x03db_1ca3, of: Some(34.0), weight: 2, counter: Some((0x8520_9c63, 0x03db_1ca3, STORY)), unit: "count" },
    LineDef { key: "stickups", label: "Braquages de commerce terminés", section: "Histoire et tâches", qual: 0x9fd5_c77f, of: Some(50.0), weight: 2, counter: Some((0x8520_9c63, 0x9fd5_c77f, STORY)), unit: "count" },
    LineDef { key: "narcotics", label: "Stupéfiants écoulés", section: "Histoire et tâches", qual: 0x986f_9d9b, of: Some(100000.0), weight: 2, counter: Some((0xd518_8146, 0x986f_9d9b, STORY)), unit: "dollars" },
    LineDef { key: "jewelry", label: "Bijoux écoulés", section: "Histoire et tâches", qual: 0x830d_57d1, of: Some(100000.0), weight: 2, counter: Some((0xd518_8146, 0x830d_57d1, STORY)), unit: "dollars" },
    LineDef { key: "markedbills", label: "Billets marqués blanchis", section: "Histoire et tâches", qual: 0xf210_0f6e, of: Some(250000.0), weight: 2, counter: Some((0xd518_8146, 0xf210_0f6e, STORY)), unit: "dollars" },
    LineDef { key: "vaults", label: "Coffres-forts forcés", section: "Histoire et tâches", qual: 0x7aee_1fa5, of: Some(8.0), weight: 2, counter: Some((0x0690_7d0c, 0, STORY)), unit: "count" },
    LineDef { key: "vehiclesfenced", label: "Véhicules écoulés", section: "Histoire et tâches", qual: 0x45d2_d4c4, of: Some(200000.0), weight: 2, counter: Some((0xd518_8146, 0x45d2_d4c4, STORY)), unit: "dollars" },
    LineDef { key: "kenton", label: "Ensembles de Kenton complétés", section: "Exploration et activités", qual: 0x064b_814a, of: Some(5.0), weight: 1, counter: Some((0x845a_cae3, 0xdc34_099e, STORY)), unit: "count" },
    LineDef { key: "cardsets", label: "Sets de cartes à collectionner trouvés", section: "Exploration et activités", qual: 0x0905_5145, of: Some(15.0), weight: 1, counter: None, unit: "percent" },
    LineDef { key: "waink", label: "Lieux WAiNK scannés", section: "Exploration et activités", qual: 0x3854_e2d1, of: Some(100.0), weight: 1, counter: None, unit: "percent" },
    LineDef { key: "underwater", label: "Découvertes sous-marines trouvées", section: "Exploration et activités", qual: 0x3c1f_f692, of: Some(33.0), weight: 1, counter: None, unit: "percent" },
    LineDef { key: "magazines", label: "Magazines, livres et comics trouvés", section: "Exploration et activités", qual: 0xa224_761e, of: Some(30.0), weight: 1, counter: None, unit: "percent" },
    LineDef { key: "meditation", label: "Spots de méditation complétés", section: "Exploration et activités", qual: 0xe07d_ddc2, of: Some(15.0), weight: 1, counter: Some((0xe07d_ddc2, 0, STORY)), unit: "count" },
    LineDef { key: "flamingos_or_playlists_1", label: "Flamants en plastique détruits ou playlists uniques terminées", section: "Exploration et activités", qual: 0x66d7_b9dd, of: None, weight: 1, counter: None, unit: "percent" },
    LineDef { key: "flamingos_or_playlists_2", label: "Flamants en plastique détruits ou playlists uniques terminées", section: "Exploration et activités", qual: 0x69ed_6abb, of: None, weight: 1, counter: None, unit: "percent" },
    LineDef { key: "styles", label: "Styles découverts", section: "Exploration et activités", qual: 0x8b41_af94, of: Some(70.0), weight: 1, counter: None, unit: "percent" },
    LineDef { key: "races", label: "Courses uniques gagnées", section: "Exploration et activités", qual: 0xd70b_b3fc, of: Some(30.0), weight: 1, counter: Some((0xd70b_b3fc, 0, STORY)), unit: "count" },
    LineDef { key: "racechallenges", label: "Médailles d’or des défis de course", section: "Exploration et activités", qual: 0x785b_43aa, of: Some(10.0), weight: 1, counter: Some((0x523f_038c, 0x785b_43aa, STORY)), unit: "count" },
    LineDef { key: "shootingranges", label: "Médailles d’or des stands de tir", section: "Exploration et activités", qual: 0x3568_f5fe, of: Some(42.0), weight: 1, counter: Some((0x3568_f5fe, 0, STORY)), unit: "count" },
    LineDef { key: "videogames", label: "Jeux d’arcade joués", section: "Exploration et activités", qual: 0xe922_06e3, of: Some(4.0), weight: 1, counter: Some((0x40af_8eca, 0, 0xe922_06e3)), unit: "count" },
    LineDef { key: "pool", label: "Adversaires de billard battus", section: "Exploration et activités", qual: 0xda95_6bab, of: Some(5.0), weight: 1, counter: Some((0xe635_46fd, 0xda95_6bab, STORY)), unit: "count" },
    LineDef { key: "minigolf", label: "Terrains de minigolf joués", section: "Exploration et activités", qual: 0xef2d_00a2, of: Some(2.0), weight: 1, counter: Some((0xef2d_00a2, 0, STORY)), unit: "count" },
    LineDef { key: "hoops", label: "Paniers de basket marqués", section: "Exploration et activités", qual: 0x5768_2bab, of: Some(90.0), weight: 1, counter: Some((0x41f1_4d28, 0x5768_2bab, STORY)), unit: "count" },
    LineDef { key: "drones", label: "Contre-la-montre de drones terminés", section: "Exploration et activités", qual: 0xed95_c41d, of: Some(42.0), weight: 1, counter: Some((0xed95_c41d, 0, STORY)), unit: "count" },
    LineDef { key: "stunts", label: "Cascades réalisées", section: "Exploration et activités", qual: 0x0a1a_8fe7, of: Some(300.0), weight: 1, counter: Some((0x44c9_b543, 0x0a1a_8fe7, STORY)), unit: "count" },
    LineDef { key: "challenges", label: "Défis complétés", section: "Exploration et activités", qual: 0xa1a4_b648, of: Some(70.0), weight: 1, counter: Some((0xa1a4_b648, 0, STORY)), unit: "count" },
    LineDef { key: "bret", label: "Cibles de Bret", section: "Exploration et activités", qual: 0xa49f_352b, of: Some(15.0), weight: 1, counter: Some((0xa49f_352b, 0xd116_4ed2, STORY)), unit: "count" },
    LineDef { key: "vehicles", label: "Modèles de véhicules de base", section: "Découverte", qual: 0x7fda_f325, of: Some(200.0), weight: 1, counter: Some((0x7afe_7032, 0x2b12_592f, STORY)), unit: "count" },
    LineDef { key: "weapons", label: "Armes de série", section: "Découverte", qual: 0x7f85_cc27, of: Some(50.0), weight: 1, counter: Some((0x7afe_7032, 0x8dc8_c123, STORY)), unit: "count" },
    LineDef { key: "animals", label: "Animaux", section: "Découverte", qual: 0xe759_c3f0, of: Some(100.0), weight: 1, counter: Some((0x7afe_7032, 0x75fa_4d0c, STORY)), unit: "count" },
];

fn completion_lines(stats: &Stats) -> Vec<CompletionLine> {
    LINES
        .iter()
        .map(|line| {
            let percent = stats.get(TP, line.qual, STORY).map(|value| value as f32);
            let count = line.counter.and_then(|(base, qual, owner)| stats.get(base, qual, owner));
            let percent = percent.or_else(|| match (count, line.of) {
                (Some(count), Some(of)) if of > 0.0 => Some((count / of * 100.0) as f32),
                _ => None,
            });
            let done = percent.map(|value| value >= 99.999).unwrap_or(false)
                || match (count, line.of) {
                    (Some(count), Some(of)) => count >= of,
                    _ => false,
                };
            CompletionLine {
                key: line.key.to_string(),
                label: line.label.to_string(),
                section: line.section.to_string(),
                percent,
                value: count,
                of: line.of,
                unit: line.unit.to_string(),
                done,
                weight: line.weight,
            }
        })
        .collect()
}

fn from_root(root: &Value) -> DetailedData {
    let Some(stats) = Stats::parse(root) else {
        return DetailedData::unavailable("Section de statistiques absente de la sauvegarde.");
    };
    let playtime_s = stats.get(PLAY_TIME, 0, STORY).map(|ms| (ms / 1000.0) as u64);
    let story_percent = stats.get(TP, 0xae6e_9c22, STORY).map(|value| value as f32);
    let overall_percent = stats.get(TP, 0, STORY).map(|value| value as f32);
    let missions_completed =
        stats.get(MISSIONS, STORY_MISSIONS, STORY).map(|value| value.max(0.0) as u32);
    let awards = parse_awards(root).unwrap_or_default();
    let awards_done = (!awards.is_empty()).then(|| awards.iter().filter(|(_, done)| *done).count() as u32);
    let awards_total = (!awards.is_empty()).then_some(awards.len() as u32);
    let completion = completion_lines(&stats);
    DetailedData {
        detailed: true,
        progress: Default::default(),
        playtime_s,
        story_percent,
        overall_percent,
        missions_completed,
        awards_done,
        awards_total,
        awards,
        completion,
        problem: None,
    }
}

/// Read the detailed statistics of one story save, or return a data set with
/// `detailed: false` and a short reason. Never writes the save.
#[cfg(test)]
pub fn read(path: &Path, key_root: &Path) -> DetailedData {
    read_impl(path, key_root, None)
}

pub(crate) fn read_selected(path: &Path, key_root: &Path, expected_sha: &str) -> DetailedData {
    read_impl(path, key_root, Some(expected_sha))
}

fn read_impl(path: &Path, key_root: &Path, expected_sha: Option<&str>) -> DetailedData {
    let raw = match fs::read(path) {
        Ok(raw) => raw,
        Err(_) => return DetailedData::unavailable("Sauvegarde illisible."),
    };
    if expected_sha.is_some_and(|sha| hex::encode(Sha256::digest(&raw)) != sha) {
        return DetailedData::unavailable("La sauvegarde a changé pendant la lecture.");
    }
    let keys = match load_keys(key_root) {
        Ok(keys) => keys,
        Err(problem) => return DetailedData::unavailable(problem),
    };
    let jsav = match decrypt(&raw, &keys) {
        Ok(jsav) => jsav,
        Err(problem) => return DetailedData::unavailable(problem),
    };
    let parsed = parse_body(&jsav);
    let mut data = match &parsed {
        Ok(root) => from_root(root),
        Err(problem) => DetailedData::unavailable(problem.clone()),
    };
    data.progress = crate::save_progress::read(&jsav);
    let mission_stats = parsed.as_ref().ok().and_then(Stats::parse);
    data.progress.build_missions(|base, owner| mission_stats.as_ref()?.get(base, 0, owner));
    data
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn stats_root() -> Value {
        // A minimal stats section with the same layout as the game: three name
        // tables, one float group and one int32 group.
        json!({
            "CodeSaveBlocks": [{
                CODE: {
                    STATS: {
                        "$0x50983a95": {"$data": [TP, PLAY_TIME, MISSIONS]},
                        "$0x592f1d24": {"$data": [0u32, 0xae6e9c22u32, STORY_MISSIONS]},
                        "$0xe93457ea": {"$data": [STORY]},
                        "$0x0d49085d": {
                            "$0x92f37a48": {"$data": [0, 0]},
                            "$0x4d20ff5b": {"$data": [0, 1]},
                            "$0x46be9d78": {"$data": [0, 0]},
                            "$0x450ce2f0": {"$data": [14.411143, 20.790001]}
                        },
                        "$0x35e4daa8": {
                            "$0x92f37a48": {"$data": [1, 2]},
                            "$0x4d20ff5b": {"$data": [0, 2]},
                            "$0x46be9d78": {"$data": [0, 0]},
                            "$0x450ce2f0": {"$data": [77128310, 19]}
                        }
                    }
                }
            }]
        })
    }

    #[test]
    fn profile_awards_require_54_unique_ids_and_explicit_flags() {
        let mut root = stats_root();
        let records = (0..54).map(|id| json!({
            "$0xb96168ee": {"$data": format!("0x{id:08x}")},
            "$0x5b6d61b8": id < 6,
        })).collect::<Vec<_>>();
        root["CodeSaveBlocks"][0][CODE][CHALLENGES] = json!({"$0x0d01aa6b": [{
            "$0xe3232852": {"$data": "0x348d4be2"},
            "$0x272d68ad": records
        }]});
        let awards = parse_awards(&root).unwrap();
        assert_eq!(awards.len(), 54);
        assert_eq!(awards.iter().filter(|(_, done)| *done).count(), 6);
        assert!(awards.iter().all(|(id, done)| *done == (*id < 6)));
        let path = "/CodeSaveBlocks/0/$0x7a47cb05/$0x3000010d/$0x0d01aa6b/0/$0x272d68ad";
        for bad in [records[0].clone(), json!({"$0xb96168ee": {"$data": "0x1234"}})] {
            let mut corrupted = root.clone();
            corrupted.pointer_mut(path).unwrap()[53] = bad;
            assert_eq!(parse_awards(&corrupted), None);
        }
        root.pointer_mut(path).unwrap().as_array_mut().unwrap().pop();
        assert_eq!(parse_awards(&root), None);
    }

    #[test]
    fn the_stats_section_reads_the_real_keys() {
        let data = from_root(&stats_root());
        assert!(data.detailed);
        assert_eq!(data.playtime_s, Some(77128));
        assert!((data.story_percent.unwrap() - 20.79).abs() < 0.001);
        assert!((data.overall_percent.unwrap() - 14.411143).abs() < 0.001);
        assert_eq!(data.missions_completed, Some(19));
        assert_eq!(data.completion.len(), 35);
        assert!(data.completion.iter().all(|line| line.key != "story" || line.percent.is_some()));
    }

    #[test]
    fn a_missing_section_is_reported_without_failing() {
        let data = from_root(&json!({"CodeSaveBlocks": []}));
        assert!(!data.detailed);
        assert!(data.problem.is_some());
    }

    #[test]
    #[ignore = "requires explicit local copies and an existing authorized key directory"]
    fn inspect_local_copies() {
        let root = PathBuf::from(std::env::var_os("MZZ_SAVE_PROBE_KEYS").expect("local key directory"));
        let copies = PathBuf::from(std::env::var_os("MZZ_SAVE_PROBE_COPIES").expect("isolated save copies"));
        for entry in fs::read_dir(copies).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("asav") {
                continue;
            }
            let data = read(&path, &root);
            assert!(data.detailed, "{:?}: {:?}", path.file_name(), data.problem);
            let observations = &data.progress;
            println!(
                "{:?} chapter={:?} story={:?} missions={:?} vehicles={} weapon_items={} wardrobe_items={} properties={} opening={} breakfast_run={} chapters_completed={:?} dominator={}/{} stanier={}/{} morgan={} girardi={} klose={} paradise={} shore_court={} wyman={:?}",
                path.file_name().unwrap(), observations.chapter, data.story_percent, data.missions_completed,
                observations.vehicles.len(), observations.weapons.len(), observations.wardrobe.len(),
                observations.properties.len(), observations.story_complete(0x03da4607),
                observations.story_complete(0x9b42c930), observations.completed_chapter,
                observations.collection_complete("dominator"), observations.edition_vehicle_present("dominator"),
                observations.collection_complete("stanier"), observations.edition_vehicle_present("stanier"),
                observations.weapons.contains(&0x796a1f2a), observations.weapons.contains(&0x362c337e),
                observations.weapons.contains(&0x5875b5dc), observations.properties.contains(&0x3a65e599),
                observations.properties.contains(&0x6b73f22b), observations.wyman_cars,
            );
            assert!(observations.chapter.is_some(), "indexed ContentTags were not read");
        }
    }

}
