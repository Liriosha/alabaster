use calcite_worldgen::biome::Biome;
use calcite_worldgen::tables::tables;

pub use calcite_worldgen::feature::defs::HeightDef;
pub use calcite_worldgen::names::NameId;
pub use calcite_worldgen::structure_defs::*;
pub use calcite_worldgen::template::TemplateId;

const STRUCTURE_REGISTRY: &str = "minecraft:worldgen/structure";
const BIOME_REGISTRY: &str = "minecraft:worldgen/biome";
const STRUCTURE_SET_REGISTRY: &str = "minecraft:worldgen/structure_set";

pub fn structures() -> &'static [StructureDef] {
    &tables().structures.structures
}

pub fn structure_sets() -> &'static [StructureSetDef] {
    &tables().structures.sets
}

pub fn structure_index(name: &str) -> Option<usize> {
    structures()
        .iter()
        .position(|structure| structure.name == name)
}

pub fn set_index(name: &str) -> Option<usize> {
    structure_sets().iter().position(|set| set.name == name)
}

pub fn pool(id: PoolId) -> Option<&'static PoolDef> {
    let tables = &tables().structures;
    tables
        .pool_index
        .get(&id)
        .map(|&index| &tables.pools[index])
}

pub fn pools() -> &'static [PoolDef] {
    &tables().structures.pools
}

pub fn pool_names() -> &'static [PoolId] {
    &tables().structures.pool_names
}

pub fn empty_pool() -> PoolId {
    calcite_worldgen::names::empty()
}

pub fn biome_tag(name: &str) -> Vec<Biome> {
    calcite_data::tags()
        .get(BIOME_REGISTRY, name)
        .unwrap_or(&[])
        .iter()
        .map(|&id| id as Biome)
        .collect()
}

pub fn structure_tag(name: &str) -> Option<Vec<u16>> {
    calcite_data::tags()
        .get(STRUCTURE_REGISTRY, name)
        .map(|members| members.iter().map(|&id| id as u16).collect())
}

pub fn structure_set_tag(name: &str) -> Option<Vec<usize>> {
    calcite_data::tags()
        .get(STRUCTURE_SET_REGISTRY, name)
        .map(|members| members.iter().map(|&id| id as usize).collect())
}

pub fn structure_tag_names() -> Vec<String> {
    calcite_data::tags()
        .names(STRUCTURE_REGISTRY)
        .map(str::to_owned)
        .collect()
}
