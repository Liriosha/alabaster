use std::fmt::Write;
use std::path::Path;

use serde_json::Value;

use crate::extractor::Extraction;

pub const EXTRACTION: Extraction = Extraction {
    source: "build/SlotRanges.java",
    outputs: &["slot_ranges.json"],
};

pub fn generate(out_dir: &Path, out: &mut String) {
    let extracted = out_dir.join(EXTRACTION.outputs[0]);
    let text = std::fs::read_to_string(&extracted).expect("the extractor wrote its output");
    let ranges: Vec<Value> = serde_json::from_str(&text).expect("extracted slot ranges are JSON");
    let mut table = String::new();
    for range in &ranges {
        let name = range["name"].as_str().expect("slot range names are text");
        let slots: Vec<String> = range["slots"]
            .as_array()
            .expect("slot range slots are a list")
            .iter()
            .map(|slot| slot.as_i64().expect("slots are numbers").to_string())
            .collect();
        write!(
            table,
            "SlotRangeData {{ name: {name:?}, slots: &[{}] }},",
            slots.join(",")
        )
        .expect("writing to a string");
    }
    writeln!(
        out,
        "pub static SLOT_RANGES: [SlotRangeData; {}] = [{table}];",
        ranges.len()
    )
    .expect("writing to a string");
}
