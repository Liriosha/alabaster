use crate::generated::{POI_TYPE_BY_STATE, POI_TYPES, PROFESSIONS, VILLAGER_TYPE_BY_BIOME};

pub struct PoiTypeData {
    pub name: &'static str,
    pub max_tickets: i32,
    pub valid_range: i32,
}

pub struct ProfessionData {
    pub name: &'static str,
    pub held_job_site: &'static [u16],
    pub acquirable_job_site: &'static [u16],
    pub acquires_any_job_site: bool,
    pub requested_items: &'static [u32],
    pub secondary_poi: &'static [u32],
    pub work_sound: Option<u32>,
    pub trade_sets: [Option<&'static str>; 5],
}

pub fn poi_types() -> &'static [PoiTypeData] {
    &POI_TYPES
}

pub fn poi_type_of_state(state: u32) -> Option<u16> {
    POI_TYPE_BY_STATE
        .get(state as usize)
        .filter(|&&id| id != u8::MAX)
        .map(|&id| u16::from(id))
}

pub fn professions() -> &'static [ProfessionData] {
    &PROFESSIONS
}

pub fn villager_type_of_biome(biome: &str) -> Option<&'static str> {
    VILLAGER_TYPE_BY_BIOME
        .iter()
        .find(|(name, _)| *name == biome)
        .map(|(_, kind)| *kind)
}
