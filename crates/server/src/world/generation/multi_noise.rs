use calcite_nbt::{Compound, Tag};
use calcite_registries::codecs::presets::PARAMETER_LIST_REGISTRY;
use calcite_registries::elements;
use calcite_worldgen::biome::biome_names;
use calcite_worldgen::climate::{Space, quantize};
use calcite_worldgen::{Biome, ParameterList};

const DIMENSIONS: [&str; 6] = [
    "temperature",
    "humidity",
    "continentalness",
    "erosion",
    "depth",
    "weirdness",
];
const OFFSET: &str = "offset";

fn number(tag: &Tag) -> Option<f32> {
    match tag {
        Tag::Float(value) => Some(*value),
        Tag::Double(value) => Some(*value as f32),
        other => other.int_value().map(|value| value as f32),
    }
}

fn parameter(tag: &Tag) -> Option<[i64; 2]> {
    let [min, max] = match tag {
        Tag::List(bounds) if bounds.len() == 2 => [number(&bounds[0])?, number(&bounds[1])?],
        Tag::Compound(bounds) => [number(bounds.get("min")?)?, number(bounds.get("max")?)?],
        point => [number(point)?; 2],
    };
    Some([quantize(min), quantize(max)])
}

fn entry(tag: &Tag) -> Option<(Space, Biome)> {
    let Tag::Compound(entry) = tag else {
        return None;
    };
    let parameters = entry.compound("parameters")?;
    let mut space = [[0; 2]; 7];
    for (index, name) in DIMENSIONS.iter().enumerate() {
        space[index] = parameter(parameters.get(name)?)?;
    }
    let offset = quantize(number(parameters.get(OFFSET)?)?);
    space[6] = [offset, offset];
    let name = entry.string("biome")?;
    let biome = biome_names().iter().position(|known| *known == name)?;
    Some((space, biome as Biome))
}

fn preset_name(preset: &Tag) -> Option<String> {
    match preset {
        Tag::String(id) => {
            let (_, value) = elements(PARAMETER_LIST_REGISTRY)
                .iter()
                .find(|(known, _)| known == id)?;
            Some(value.at(0).text().to_owned())
        }
        Tag::Compound(inline) => inline.string("preset").map(str::to_owned),
        _ => None,
    }
}

pub fn parameter_list(source: &Compound) -> Result<ParameterList, String> {
    if let Some(preset) = source.get("preset") {
        let name = preset_name(preset).ok_or_else(|| format!("unknown biome preset {preset}"))?;
        return ParameterList::preset(&name).ok_or_else(|| format!("unknown biome preset {name}"));
    }
    let entries: Vec<(Space, Biome)> = source
        .list("biomes")
        .unwrap_or_default()
        .iter()
        .map(entry)
        .collect::<Option<_>>()
        .ok_or("a multi-noise biome source has a bad entry")?;
    if entries.is_empty() {
        return Err("a multi-noise biome source has no biomes".to_owned());
    }
    Ok(ParameterList::new(entries))
}
