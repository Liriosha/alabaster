use std::fmt::Write;
use std::path::Path;

use serde_json::Value;

use crate::extractor::Extraction;

pub const EXTRACTION: Extraction = Extraction {
    source: "build/EntityTypeDefinitions.java",
    outputs: &["entity_types.json"],
};

pub fn generate(out_dir: &Path, out: &mut String) {
    let extracted = out_dir.join(EXTRACTION.outputs[0]);
    let text = std::fs::read_to_string(&extracted).expect("the extractor wrote its output");
    let types: Vec<Value> = serde_json::from_str(&text).expect("extracted entity types are JSON");
    let float = |entry: &Value, key: &str| -> String {
        let bits: i64 = entry[key]
            .as_str()
            .and_then(|bits| bits.parse().ok())
            .unwrap_or_else(|| panic!("entity type {entry} lacks {key}"));
        format!("f32::from_bits({}u32)", bits as u32)
    };
    let flag = |entry: &Value, key: &str| {
        entry[key]
            .as_bool()
            .unwrap_or_else(|| panic!("entity type {entry} lacks {key}"))
    };
    let points = |entry: &Value, key: &str| -> String {
        let list = entry[key]
            .as_array()
            .unwrap_or_else(|| panic!("entity type {entry} lacks {key}"));
        assert!(
            !list.is_empty(),
            "entity type {entry} has a fallback {key} point"
        );
        let rendered: Vec<String> = list
            .iter()
            .map(|point| {
                let coordinates: Vec<String> = point
                    .as_array()
                    .expect("a point is a list")
                    .iter()
                    .map(|bits| {
                        let bits: i64 = bits
                            .as_str()
                            .and_then(|bits| bits.parse().ok())
                            .expect("double bits are text");
                        format!("f64::from_bits({:#x})", bits as u64)
                    })
                    .collect();
                format!("[{}]", coordinates.join(","))
            })
            .collect();
        format!("&[{}]", rendered.join(","))
    };
    let number = |entry: &Value, key: &str| {
        entry[key]
            .as_i64()
            .unwrap_or_else(|| panic!("entity type {entry} lacks {key}"))
    };
    let mut table = String::new();
    for entry in &types {
        write!(
            table,
            "EntityTypeDefinition {{ name: {:?}, description: {:?}, tracking_range: {}, update_interval: {}, track_deltas: {}, summon: {}, serialize: {}, fire_immune: {}, peaceful: {}, op_nbt: {}, width: {}, height: {}, eye_height: {}, fixed: {}, passengers: {}, vehicle: {}, category: {:?}, despawn_distance: {}, no_despawn_distance: {}, rest: RestRule::{}, mob: {}, loot_table: {} }},",
            entry["id"].as_str().expect("entity type ids are text"),
            entry["description"].as_str().expect("descriptions are text"),
            number(entry, "tracking_range"),
            number(entry, "update_interval"),
            flag(entry, "track_deltas"),
            flag(entry, "summon"),
            flag(entry, "serialize"),
            flag(entry, "fire_immune"),
            flag(entry, "peaceful"),
            flag(entry, "op_nbt"),
            float(entry, "width"),
            float(entry, "height"),
            float(entry, "eye_height"),
            flag(entry, "fixed"),
            points(entry, "passengers"),
            points(entry, "vehicle"),
            entry["category"].as_str().expect("categories are text"),
            number(entry, "despawn_distance"),
            number(entry, "no_despawn_distance"),
            match entry["rest"].as_str().expect("rest rules are text") {
                "ignores" => "Ignores",
                "blocks" => "Blocks",
                "ZombifiedPiglin" => "WhenAngry",
                other => panic!("{other} overrides isPreventingPlayerRest in a way that isn't ported"),
            },
            flag(entry, "mob"),
            match entry["loot_table"].as_str() {
                Some(table) => format!("Some({table:?})"),
                None => "None".to_owned(),
            },
        )
        .expect("writing to a string");
    }
    writeln!(
        out,
        "pub static ENTITY_TYPES: [EntityTypeDefinition; {}] = [{table}];",
        types.len()
    )
    .expect("writing to a string");
}
