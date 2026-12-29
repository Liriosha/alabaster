use std::fmt::Write;
use std::path::Path;

use serde_json::{Map, Value};

use crate::extractor::Extraction;
use crate::wire::{id, registry_ids};

pub const EXTRACTION: Extraction = Extraction {
    source: "build/CraftingData.java",
    outputs: &["crafting_data.json"],
};

pub fn generate(registries: &Map<String, Value>, out_dir: &Path, out: &mut String) {
    let extracted = out_dir.join(EXTRACTION.outputs[0]);
    let text = std::fs::read_to_string(&extracted).expect("the extractor wrote its output");
    let data: Value = serde_json::from_str(&text).expect("extracted crafting data is JSON");
    let items = registry_ids(registries, "minecraft:item");
    let mut remainders: Vec<(u32, u32, i64)> = data["remainders"]
        .as_array()
        .expect("remainders are a list")
        .iter()
        .map(|entry| {
            let name = entry["item"].as_str().expect("remainders name their item");
            assert!(
                entry["plain"]
                    .as_bool()
                    .expect("remainders say if they have components"),
                "the crafting remainder of {name} has components"
            );
            (
                id(&items, name),
                id(
                    &items,
                    entry["remainder"]
                        .as_str()
                        .expect("remainders name their result"),
                ),
                entry["count"]
                    .as_i64()
                    .expect("remainder counts are numbers"),
            )
        })
        .collect();
    remainders.sort_unstable();
    let table: Vec<String> = remainders
        .iter()
        .map(|(item, remainder, count)| format!("({item}, {remainder}, {count})"))
        .collect();
    writeln!(
        out,
        "pub static CRAFTING_REMAINDERS: [(u32, u32, i32); {}] = [{}];",
        table.len(),
        table.join(", ")
    )
    .expect("writing to a string");
    let dyes: Vec<String> = data["dyes"]
        .as_array()
        .expect("dye colors are a list")
        .iter()
        .map(|color| (color.as_i64().expect("dye colors are numbers") as i32).to_string())
        .collect();
    writeln!(
        out,
        "pub static DYE_DIFFUSE_COLORS: [i32; {}] = [{}];",
        dyes.len(),
        dyes.join(", ")
    )
    .expect("writing to a string");
    let fireworks: Vec<String> = data["fireworks"]
        .as_array()
        .expect("firework colors are a list")
        .iter()
        .map(|color| (color.as_i64().expect("firework colors are numbers") as i32).to_string())
        .collect();
    writeln!(
        out,
        "pub static FIREWORK_COLORS: [i32; {}] = [{}];",
        fireworks.len(),
        fireworks.join(", ")
    )
    .expect("writing to a string");
    let mut banners: Vec<(u32, i64)> = data["banners"]
        .as_array()
        .expect("banners are a list")
        .iter()
        .map(|entry| {
            let item = id(
                &items,
                entry["item"].as_str().expect("banners name their item"),
            );
            (
                item,
                entry["color"].as_i64().expect("banner colors are numbers"),
            )
        })
        .collect();
    banners.sort_unstable();
    let banners: Vec<String> = banners
        .iter()
        .map(|(item, color)| format!("({item}, {color})"))
        .collect();
    writeln!(
        out,
        "pub static BANNER_COLORS: [(u32, u16); {}] = [{}];",
        banners.len(),
        banners.join(", ")
    )
    .expect("writing to a string");
}
