use calcite_java::json::parse_strict;
use calcite_nbt::{Compound, Tag};
use calcite_registries::codecs::presets::FLAT_SETTINGS;
use calcite_registries::{decode_installed, encode};

use crate::log;

const PLAINS: &str = "minecraft:plains";
const BIOME: &str = "biome";
const BIOME_FIELD: usize = 4;

pub fn parse(text: &str, thread: &str) -> Option<Compound> {
    let json = parse_strict(if text.is_empty() { "{}" } else { text }).ok()?;
    let (value, error) = decode_installed(&FLAT_SETTINGS, &json);
    if value
        .as_ref()
        .is_some_and(|value| value.field(BIOME_FIELD).is_none())
    {
        log::error_from(thread, "Unknown biome, defaulting to plains");
    }
    if let Some(error) = error {
        log::error_from(thread, &error);
    }
    let Tag::Compound(mut settings) = encode(&FLAT_SETTINGS, &value?) else {
        return None;
    };
    if !settings.contains_key(BIOME) {
        settings.insert(BIOME.to_owned(), Tag::String(PLAINS.to_owned()));
    }
    Some(settings)
}
