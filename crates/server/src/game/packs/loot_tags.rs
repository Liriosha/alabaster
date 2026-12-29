use std::collections::BTreeMap;

use calcite_loot::LootTags;
use calcite_loot::decode::LootDecoder;

use super::resources::Resources;
use super::tags::{build_tags, load_tags, tags_dir};

const TAGGED: [&str; 7] = [
    "minecraft:loot_table",
    "minecraft:recipe",
    "minecraft:predicate",
    "minecraft:item_modifier",
    "minecraft:slot_source",
    "minecraft:context_int_provider",
    "minecraft:context_float_provider",
];

pub fn load_loot_tags(
    resources: &Resources,
    listed: &BTreeMap<&str, Vec<String>>,
    decoder: &LootDecoder,
    thread: &str,
) -> LootTags {
    let mut tags = LootTags::new();
    for registry in TAGGED {
        let elements = listed.get(registry).map_or(&[][..], Vec::as_slice);
        let builders = load_tags(resources, &tags_dir(registry), thread);
        let element = |id: &str, required: bool| {
            if required {
                decoder.mention(registry, id);
                return Some(id.to_owned());
            }
            elements
                .iter()
                .any(|known| known == id)
                .then(|| id.to_owned())
        };
        let built = build_tags(&builders, element, thread);
        tags.extend(
            built
                .into_iter()
                .map(|(name, entries)| ((registry, name), entries)),
        );
    }
    tags
}
