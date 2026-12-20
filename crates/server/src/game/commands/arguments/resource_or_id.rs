use calcite_brigadier::StringReader;
use calcite_nbt::Tag;
use calcite_registries::codecs::features::FEATURE_DIRECT;
use calcite_registries::decode_installed_tag;
use calcite_registries::value::Value as Feature;
use calcite_worldgen::feature::defs::feature_names;

use super::super::message::{CommandError, Message, failure_at, string as string_tag};
use super::read_identifier;

const FEATURES: &str = "minecraft:worldgen/feature";

pub enum ResourceOrId<T = Tag, F = ()> {
    Id(String, F),
    Inline(T),
}

pub fn parse_decoded<T, F>(
    reader: &mut StringReader,
    registry: &str,
    find: impl FnOnce(&str) -> Option<F>,
    decode: impl FnOnce(&Tag) -> Result<T, String>,
) -> Result<ResourceOrId<T, F>, CommandError> {
    reader.skip_whitespace();
    let mark = reader.cursor();
    if let Ok(id) = read_identifier(reader)
        && reader.cursor() > mark
    {
        if let Some(found) = find(&id) {
            return Ok(ResourceOrId::Id(id, found));
        }
        return Err(failure_at(
            "argument.resource_or_id.no_such_element",
            vec![string_tag(&id), string_tag(registry)],
            reader,
        ));
    }
    reader.set_cursor(mark);
    let tag = calcite_snbt::parse::<Message>(reader)?;
    match decode(&tag) {
        Ok(decoded) => Ok(ResourceOrId::Inline(decoded)),
        Err(message) => Err(failure_at(
            "argument.resource_or_id.failed_to_parse",
            vec![string_tag(&message)],
            reader,
        )),
    }
}

pub fn parse_feature(reader: &mut StringReader) -> Result<ResourceOrId<Feature>, CommandError> {
    parse_decoded(
        reader,
        FEATURES,
        |id| feature_names().contains(&id).then_some(()),
        |tag| decode_installed_tag(&FEATURE_DIRECT, tag),
    )
}

pub fn parse_resource_or_id(
    reader: &mut StringReader,
    registry: &str,
    exists: impl Fn(&str) -> bool,
) -> Result<ResourceOrId, CommandError> {
    parse_decoded(
        reader,
        registry,
        |id| exists(id).then_some(()),
        |tag| calcite_registries::decode_inline(registry, tag),
    )
}
