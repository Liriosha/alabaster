use std::fmt::Write;
use std::path::Path;

use serde_json::Value;

use crate::extractor::Extraction;

pub const EXTRACTION: Extraction = Extraction {
    source: "build/VillagerData.java",
    outputs: &["villager_data.json"],
};

fn ids(value: &Value, what: &str) -> String {
    let list: Vec<String> = value
        .as_array()
        .unwrap_or_else(|| panic!("{what} is not a list"))
        .iter()
        .map(|id| {
            id.as_u64()
                .unwrap_or_else(|| panic!("{what} holds a non-id"))
                .to_string()
        })
        .collect();
    format!("&[{}]", list.join(","))
}

pub fn generate(state_count: usize, out_dir: &Path, out: &mut String) {
    let extracted = out_dir.join(EXTRACTION.outputs[0]);
    let text = std::fs::read_to_string(&extracted).expect("the extractor wrote its output");
    let data: Value = serde_json::from_str(&text).expect("extracted villager data is JSON");
    let pois = data["poi_types"].as_array().expect("poi types are a list");
    assert!(
        pois.len() < usize::from(u8::MAX),
        "poi type ids fit in a byte"
    );
    let mut by_state = vec![u8::MAX; state_count];
    let mut types = String::new();
    for (id, poi) in pois.iter().enumerate() {
        let name = poi["name"].as_str().expect("poi types are named");
        let tickets = poi["max_tickets"]
            .as_i64()
            .expect("max tickets is a number");
        let range = poi["valid_range"]
            .as_i64()
            .expect("valid range is a number");
        write!(
            types,
            "PoiTypeData {{ name: {name:?}, max_tickets: {tickets}, valid_range: {range} }},"
        )
        .expect("writing to a string");
        for state in poi["states"].as_array().expect("poi states are a list") {
            let state = state.as_u64().expect("states are ids") as usize;
            assert_eq!(by_state[state], u8::MAX, "a state belongs to one poi type");
            by_state[state] = id as u8;
        }
    }
    writeln!(
        out,
        "pub static POI_TYPES: [PoiTypeData; {}] = [{types}];",
        pois.len()
    )
    .expect("writing to a string");
    let states: Vec<String> = by_state.iter().map(u8::to_string).collect();
    writeln!(
        out,
        "pub static POI_TYPE_BY_STATE: [u8; {state_count}] = [{}];",
        states.join(",")
    )
    .expect("writing to a string");
    let professions = data["professions"]
        .as_array()
        .expect("professions are a list");
    let mut table = String::new();
    for profession in professions {
        let name = profession["name"].as_str().expect("professions are named");
        let sound = profession["work_sound"]
            .as_i64()
            .expect("work sound is an id");
        let sound = if sound < 0 {
            "None".to_string()
        } else {
            format!("Some({sound})")
        };
        let trades: Vec<String> = profession["trade_sets"]
            .as_array()
            .expect("trade sets are a list")
            .iter()
            .map(|set| match set.as_str().expect("trade sets are named") {
                "" => "None".to_string(),
                set => format!("Some({set:?})"),
            })
            .collect();
        write!(
            table,
            "ProfessionData {{ name: {name:?}, held_job_site: {}, acquirable_job_site: {}, acquires_any_job_site: {}, requested_items: {}, secondary_poi: {}, work_sound: {sound}, trade_sets: [{}] }},",
            ids(&profession["held_job_site"], name),
            ids(&profession["acquirable_job_site"], name),
            profession["acquires_any_job_site"].as_bool().expect("a flag"),
            ids(&profession["requested_items"], name),
            ids(&profession["secondary_poi"], name),
            trades.join(","),
        )
        .expect("writing to a string");
    }
    writeln!(
        out,
        "pub static PROFESSIONS: [ProfessionData; {}] = [{table}];",
        professions.len()
    )
    .expect("writing to a string");
    let biomes: Vec<String> = data["villager_type_by_biome"]
        .as_object()
        .expect("villager types by biome are a map")
        .iter()
        .map(|(biome, kind)| {
            format!(
                "({biome:?}, {:?})",
                kind.as_str().expect("villager types are named")
            )
        })
        .collect();
    writeln!(
        out,
        "pub static VILLAGER_TYPE_BY_BIOME: [(&str, &str); {}] = [{}];",
        biomes.len(),
        biomes.join(",")
    )
    .expect("writing to a string");
}
