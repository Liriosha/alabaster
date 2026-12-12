use std::collections::HashSet;

use calcite_nbt::Tag;

use crate::encode::encode;
use crate::load::LoadedRegistry;
use crate::source::KnownPack;

pub struct PackedRegistry {
    pub name: &'static str,
    pub entries: Vec<(String, Option<Tag>)>,
}

pub fn pack_registries(
    registries: &[LoadedRegistry],
    known: &HashSet<KnownPack>,
) -> Vec<PackedRegistry> {
    registries
        .iter()
        .filter(|registry| registry.data.synced)
        .map(|registry| pack_registry(registry, known))
        .collect()
}

fn pack_registry(registry: &LoadedRegistry, known: &HashSet<KnownPack>) -> PackedRegistry {
    let schema = registry.data.network_schema();
    let entries = registry
        .entries
        .iter()
        .map(|entry| {
            match entry
                .known
                .as_ref()
                .is_some_and(|pack| known.contains(pack))
            {
                true => (entry.id.clone(), None),
                false => (
                    entry.id.clone(),
                    Some(encode(schema, &entry.value).into_java_order()),
                ),
            }
        })
        .collect();
    PackedRegistry {
        name: registry.data.name,
        entries,
    }
}
