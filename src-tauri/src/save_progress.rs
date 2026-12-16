use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Read-only observations from the JSAV section directory. The format facts
/// were cross-checked against Save Garage v1.61.0 (money, tasks, socialposts
/// and garage). No editor code or asset tables are used here.
#[derive(Clone, Debug, Default)]
pub(crate) struct Progress {
    pub chapter: Option<u32>,
    pub completed_chapter: Option<u32>,
    completions: Option<BTreeMap<u32, u32>>,
    pub vehicles: BTreeSet<u32>,
    pub weapons: BTreeSet<u32>,
    pub wardrobe: BTreeSet<u32>,
    pub properties: BTreeSet<u32>,
    pub wyman_cars: Option<u8>,
    delivered: BTreeSet<&'static str>,
}

impl Progress {
    pub fn story_complete(&self, id: u32) -> bool {
        matches!(
            self.completions
                .as_ref()
                .and_then(|records| records.get(&id)),
            Some(1 | 3)
        )
    }

    pub fn collection_complete(&self, reward: &str) -> bool {
        let id = match reward {
            "dominator" => 0x2590efe8,
            "stanier" => 0x2007429b,
            _ => return false,
        };
        matches!(
            self.completions
                .as_ref()
                .and_then(|records| records.get(&id)),
            Some(2 | 3)
        )
    }

    pub fn edition_vehicle_present(&self, reward: &str) -> bool {
        self.delivered.contains(reward)
    }
}

fn word(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn section(bytes: &[u8], section_id: usize) -> Option<Value> {
    if !bytes.starts_with(b"JSAV") {
        return None;
    }
    let count = word(bytes, 8)?.checked_add(word(bytes, 12)?)?;
    let table_end = 16usize.checked_add(20usize.checked_mul(count)?)?;
    let table = bytes.get(16..table_end)?;
    let mut matching = table
        .chunks_exact(20)
        .filter(|row| word(row, 0) == Some(section_id));
    let entry = matching.next()?;
    if matching.next().is_some() {
        return None;
    }
    let start = word(entry, 12)?;
    let end = start.checked_add(word(entry, 16)?)?;
    if start < table_end {
        return None;
    }
    serde_json::from_slice(bytes.get(start..end)?).ok()
}

fn number(value: &Value) -> Option<u32> {
    if let Some(hex) = value.get("$data").and_then(Value::as_str) {
        return u32::from_str_radix(hex.strip_prefix("0x")?, 16).ok();
    }
    if let Some(unsigned) = value.as_u64() {
        return u32::try_from(unsigned).ok();
    }
    i32::try_from(value.as_i64()?)
        .ok()
        .map(|signed| signed as u32)
}

fn column<'a>(list: &'a Value, key: &str) -> Option<&'a [Value]> {
    let value = list.get(key)?;
    value
        .as_array()
        .or_else(|| value.get("$data")?.as_array())
        .map(Vec::as_slice)
}

fn chapter_tags(document: &Value) -> (Option<u32>, Option<u32>) {
    let Some(tags) = document
        .pointer("/$0x7a47cb05/$0x8496351d/$0x87fcfc4b")
        .and_then(Value::as_array)
    else {
        return (None, None);
    };
    let ids: BTreeSet<_> = tags
        .iter()
        .filter_map(|row| number(row.get("$0x964561c1")?))
        .collect();
    let highest = |chapters: &[u32]| {
        chapters
            .iter()
            .rposition(|tag| ids.contains(tag))
            .map(|index| index as u32 + 1)
    };
    (
        highest(&[0x01612dbb, 0x63f7f2eb, 0x35c1167e, 0x47b03a5c, 0x98175b29]),
        highest(&[0xb09393b7, 0xb3156907, 0xcc9b51b9, 0x009dfbed]),
    )
}

fn completions(document: &Value) -> Option<BTreeMap<u32, u32>> {
    let records = document
        .pointer("/$0x24d043f2/$0x5299e475/$0x45a134ec/$0x7ed0c5af")?
        .as_array()?;
    let mut entries = BTreeMap::new();
    for row in records {
        let id = number(row.get("$0xea0ddfb4")?)?;
        let kind = number(row.get("$0x56a4ee91")?)?;
        if entries
            .insert(id, kind)
            .is_some_and(|previous| previous != kind)
        {
            return None;
        }
    }
    Some(entries)
}

fn item_ids(list: &Value) -> impl Iterator<Item = u32> + '_ {
    column(list, "$0xbe8e255c")
        .into_iter()
        .flatten()
        .filter_map(number)
        .filter(|id| *id != 0)
}

fn owned_properties(main: &Value) -> impl Iterator<Item = u32> + '_ {
    let items = column(main, "$0xbe8e255c").unwrap_or_default();
    let slots = column(main, "$0x12ae4287").unwrap_or_default();
    items.iter().zip(slots).filter_map(move |(item, slot)| {
        if items.len() != slots.len() || number(slot) != Some(0xe99f1e83) {
            return None;
        }
        number(item).filter(|id| *id != 0)
    })
}

fn read_inventory(progress: &mut Progress, document: &Value) {
    let Some(inventories) = document
        .pointer("/$0x7a47cb05/$0xd3f59a5e/$0x789bdd41")
        .and_then(Value::as_array)
    else {
        return;
    };
    for inventory in inventories {
        if !matches!(
            inventory.get("$0x3e226822").and_then(number),
            Some(0xc0000002 | 0xc0000003)
        ) {
            continue;
        }
        let vehicles = &inventory["$0x6ebbccb1"];
        let main = &inventory["$0xfc8f2620"];
        progress.vehicles.extend(item_ids(vehicles));
        progress.weapons.extend(item_ids(&inventory["$0xc500ddf4"]));
        progress
            .wardrobe
            .extend(item_ids(&inventory["$0x9098d12e"]));
        progress.properties.extend(owned_properties(main));
        for (reward, item, slot, serial, property, delivered_bit) in [
            (
                "dominator",
                0x8c1c772f,
                0x8963c745,
                0xfbc312fd,
                0x3a65e599,
                64,
            ),
            (
                "stanier", 0x381809f8, 0x15fb6b1f, 0x58aa0cbe, 0x6b73f22b, 32,
            ),
        ] {
            let columns = [
                "$0xbe8e255c",
                "$0x12ae4287",
                "$0x851442d9",
                "$0xb4ca9f4d",
                "$0x28ce0fff",
                "$0xd65b1f97",
            ];
            let Some([items, slots, serials, properties, flags, keys]) = columns
                .map(|key| column(vehicles, key))
                .into_iter()
                .collect::<Option<Vec<_>>>()
                .and_then(|columns| <[_; 6]>::try_from(columns).ok())
            else {
                continue;
            };
            if [slots, serials, properties, flags, keys]
                .iter()
                .any(|col| col.len() != items.len())
            {
                continue;
            }
            if (0..items.len()).any(|i| {
                number(&items[i]) == Some(item)
                    && number(&slots[i]) == Some(slot)
                    && number(&serials[i]) == Some(serial)
                    && number(&properties[i]) == Some(property)
                    && number(&flags[i]).is_some_and(|bits| bits & delivered_bit != 0)
                    && number(&keys[i]).is_some_and(|key| key != 0)
            }) {
                progress.delivered.insert(reward);
            }
        }
    }
}

fn wyman_cars(document: &Value) -> Option<u8> {
    let list = document.pointer("/$0x7a47cb05/$0xe4fcc5fa/$0xbc515b02")?;
    let keys = column(list, "$0x2c99b768")?;
    let flags = column(list, "$0xcab27d5f")?;
    let times = column(list, "$0xa7cc5745")?;
    if keys.len() != flags.len() || keys.len() != times.len() {
        return None;
    }
    // Game identifiers of Wyman's five collected cars, not the shell scans.
    let cars = [0x5e4079bb, 0xcc5a1921, 0xd2ab4b7d, 0x252dbd4a, 0x64cc6f26];
    let mut collected = 0;
    for id in cars {
        let mut rows = keys
            .iter()
            .enumerate()
            .filter(|(_, key)| number(key) == Some(id));
        let (index, _) = rows.next()?;
        if rows.next().is_some() {
            return None;
        }
        // Five was observed on an organically collected car. Keep atypical
        // flags and zero timestamps out of the verified count.
        if number(&flags[index]) == Some(5) && number(&times[index]).is_some_and(|time| time > 0) {
            collected += 1;
        }
    }
    Some(collected)
}

pub(crate) fn read(bytes: &[u8]) -> Progress {
    let (chapter, completed_chapter) = section(bytes, 0x8496351d)
        .as_ref()
        .map(chapter_tags)
        .unwrap_or_default();
    let mut result = Progress {
        chapter,
        completed_chapter,
        wyman_cars: section(bytes, 0xe4fcc5fa).as_ref().and_then(wyman_cars),
        completions: section(bytes, 0x5299e475).as_ref().and_then(completions),
        ..Progress::default()
    };
    if let Some(inventory) = section(bytes, 0xd3f59a5e) {
        read_inventory(&mut result, &inventory);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn jsav(id: u32, document: Value) -> Vec<u8> {
        let data = serde_json::to_vec(&document).unwrap();
        let mut bytes = vec![0; 36];
        bytes[..4].copy_from_slice(b"JSAV");
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes[16..20].copy_from_slice(&id.to_le_bytes());
        bytes[28..32].copy_from_slice(&36u32.to_le_bytes());
        bytes[32..36].copy_from_slice(&(data.len() as u32).to_le_bytes());
        bytes.extend(data);
        bytes
    }

    #[test]
    fn extracts_the_chapter_from_an_indexed_section_and_rejects_bad_offsets() {
        let mut bytes = jsav(
            0x8496351d,
            json!({
                "$0x7a47cb05": {"$0x8496351d": {"$0x87fcfc4b": [{"$0x964561c1": {"$data": "0x35c1167e"}}]}}
            }),
        );
        assert_eq!(read(&bytes).chapter, Some(3));
        bytes[28..32].copy_from_slice(&16u32.to_le_bytes());
        assert_eq!(read(&bytes).chapter, None);
    }

    #[test]
    fn a_completed_collection_does_not_prove_a_vehicle_is_present() {
        let bytes = jsav(
            0x5299e475,
            json!({
                "$0x24d043f2": {"$0x5299e475": {"$0x45a134ec": {"$0x7ed0c5af": [
                    {"$0xea0ddfb4": {"$data": "0x2007429b"}, "$0x56a4ee91": 2},
                    {"$0xea0ddfb4": 0x03da4607u32, "$0x56a4ee91": 1}
                ]}}}
            }),
        );
        let evidence = read(&bytes);
        assert!(evidence.story_complete(0x03da4607));
        assert!(evidence.collection_complete("stanier"));
        assert!(!evidence.edition_vehicle_present("stanier"));
    }

    #[test]
    fn a_matching_model_alone_does_not_prove_edition_delivery() {
        let mut inventory = json!({
            "$0x7a47cb05": {"$0xd3f59a5e": {"$0x789bdd41": [{
                "$0x3e226822": 0xc0000002u32,
                "$0x6ebbccb1": {
                    "$0xbe8e255c": {"$data": [0x381809f8u32]}, "$0x12ae4287": [0x15fb6b1fu32],
                    "$0x851442d9": [0x58aa0cbeu32], "$0xb4ca9f4d": [0x6b73f22bu32],
                    "$0x28ce0fff": [0], "$0xd65b1f97": [123]
                }
            }]}}
        });
        let evidence = read(&jsav(0xd3f59a5e, inventory.clone()));
        assert!(evidence.vehicles.contains(&0x381809f8));
        assert!(!evidence.edition_vehicle_present("stanier"));
        *inventory
            .pointer_mut("/$0x7a47cb05/$0xd3f59a5e/$0x789bdd41/0/$0x6ebbccb1/$0x28ce0fff/0")
            .unwrap() = json!(32);
        let evidence = read(&jsav(0xd3f59a5e, inventory));
        assert!(evidence.edition_vehicle_present("stanier"));
        assert!(!evidence.collection_complete("stanier"));
    }
    #[test]
    fn wyman_only_counts_collected_cars_with_their_own_records() {
        let mut doc = json!({
            "$0x7a47cb05":{"$0xe4fcc5fa":{"$0xbc515b02":{
                "$0x2c99b768":{"$data":[0x5e4079bbu32,0xcc5a1921u32,0xd2ab4b7du32,0x252dbd4au32,0x64cc6f26u32,0x459290fbu32]},
                "$0xcab27d5f":{"$data":[5,7,5,0,0,5]},
                "$0xa7cc5745":{"$data":[1,1,0,0,0,1]}
            }}}
        });
        assert_eq!(wyman_cars(&doc), Some(1));
        doc.pointer_mut("/$0x7a47cb05/$0xe4fcc5fa/$0xbc515b02/$0xcab27d5f/$data")
            .unwrap()
            .as_array_mut()
            .unwrap()
            .pop();
        assert_eq!(wyman_cars(&doc), None);
    }
}
