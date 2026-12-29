use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::Path;

use crate::json::Json;
use crate::numbers::float;
use crate::registry_files;

const DIMENSIONS: [&str; 6] = [
    "temperature",
    "humidity",
    "continentalness",
    "erosion",
    "depth",
    "weirdness",
];
const QUANTIZATION_FACTOR: f32 = 10000.0;

pub fn generate(dir: &Path, out: &mut String) {
    let presets: Vec<(String, Json)> = registry_files(dir)
        .into_iter()
        .map(|(name, path)| (name, Json::read(&path)))
        .collect();
    let mut biomes = BTreeSet::new();
    for (name, json) in &presets {
        for entry in entries(json, name) {
            biomes.insert(biome(entry, name).to_owned());
        }
    }
    let biomes: Vec<String> = biomes.into_iter().collect();
    let mut sources = Vec::new();
    for (name, json) in &presets {
        let rows: Vec<String> = entries(json, name)
            .iter()
            .map(|entry| {
                let parameters = entry
                    .get("parameters")
                    .unwrap_or_else(|| panic!("{name} has an entry without parameters"));
                let mut space: Vec<String> = DIMENSIONS
                    .iter()
                    .map(|key| {
                        let [min, max] = parameter(parameters.get(key), name, key);
                        format!("[{},{}]", quantize(min), quantize(max))
                    })
                    .collect();
                let offset = parameters
                    .get("offset")
                    .map(float)
                    .unwrap_or_else(|| panic!("{name} has an entry without an offset"));
                assert!(
                    (0.0..=1.0).contains(&offset),
                    "{name} has the offset {offset} outside [0, 1]"
                );
                space.push(format!("[{0},{0}]", quantize(offset)));
                let index = biomes
                    .binary_search_by(|known| known.as_str().cmp(biome(entry, name)))
                    .expect("every biome is collected");
                format!(
                    "ClimateEntry {{ space: [{}], biome: {index} }},",
                    space.join(",")
                )
            })
            .collect();
        sources.push(format!(
            "ClimatePreset {{ name: {name:?}, entries: &[{}] }},",
            rows.join("")
        ));
    }
    writeln!(
        out,
        "pub static CLIMATE_BIOMES: [&str; {}] = {biomes:?};",
        biomes.len()
    )
    .unwrap();
    writeln!(
        out,
        "pub static CLIMATE_PRESETS: [ClimatePreset; {}] = [{}];",
        sources.len(),
        sources.join("")
    )
    .unwrap();
}

fn entries<'a>(json: &'a Json, name: &str) -> &'a [Json] {
    match json.get("biomes") {
        Some(Json::Array(entries)) if !entries.is_empty() => entries,
        _ => panic!("{name} has no list of biomes"),
    }
}

fn biome<'a>(entry: &'a Json, name: &str) -> &'a str {
    match entry.get("biome") {
        Some(Json::Text(biome)) => biome,
        _ => panic!("{name} has an entry without a biome"),
    }
}

fn parameter(json: Option<&Json>, name: &str, key: &str) -> [f32; 2] {
    let [min, max] = match json {
        Some(Json::Array(bounds)) if bounds.len() == 2 => [float(&bounds[0]), float(&bounds[1])],
        Some(json @ Json::Number(_)) => [float(json); 2],
        _ => panic!("{name} has an entry whose {key} isn't a number or a pair"),
    };
    assert!(
        (-2.0..=2.0).contains(&min) && (-2.0..=2.0).contains(&max),
        "{name} has a {key} outside [-2, 2]"
    );
    assert!(min <= max, "{name} has a {key} whose min is above its max");
    [min, max]
}

fn quantize(value: f32) -> i64 {
    (value * QUANTIZATION_FACTOR) as i64
}
