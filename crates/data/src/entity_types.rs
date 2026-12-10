use crate::generated::ENTITY_TYPES;
use crate::tag_flags::{
    BURN_IN_DAYLIGHT, ENTITY_TYPE_FLAGS, FREEZE_IMMUNE, ILLAGER_FRIENDS, POWDER_SNOW_WALKABLE,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestRule {
    Ignores,
    Blocks,
    WhenAngry,
}

pub struct EntityTypeDefinition {
    pub name: &'static str,
    pub description: &'static str,
    pub tracking_range: i32,
    pub update_interval: i32,
    pub track_deltas: bool,
    pub summon: bool,
    pub serialize: bool,
    pub fire_immune: bool,
    pub peaceful: bool,
    pub op_nbt: bool,
    pub width: f32,
    pub height: f32,
    pub eye_height: f32,
    pub fixed: bool,
    pub passengers: &'static [[f64; 3]],
    pub vehicle: &'static [[f64; 3]],
    pub category: &'static str,
    pub despawn_distance: i32,
    pub no_despawn_distance: i32,
    pub rest: RestRule,
    pub mob: bool,
    pub loot_table: Option<&'static str>,
}

pub fn walks_on_powder_snow(kind: usize) -> bool {
    ENTITY_TYPE_FLAGS.has(kind, POWDER_SNOW_WALKABLE)
}

pub fn freeze_immune(kind: usize) -> bool {
    ENTITY_TYPE_FLAGS.has(kind, FREEZE_IMMUNE)
}

pub fn burns_in_daylight(kind: usize) -> bool {
    ENTITY_TYPE_FLAGS.has(kind, BURN_IN_DAYLIGHT)
}

pub fn illager_friend(kind: usize) -> bool {
    ENTITY_TYPE_FLAGS.has(kind, ILLAGER_FRIENDS)
}

pub fn entity_types() -> &'static [EntityTypeDefinition] {
    &ENTITY_TYPES
}

pub fn entity_type_id(name: &str) -> Option<usize> {
    crate::memo::remembered(
        crate::memo::ENTITY_TYPE_NAMES,
        name,
        |guess| {
            ENTITY_TYPES
                .get(guess)
                .is_some_and(|kind| kind.name == name)
        },
        || ENTITY_TYPES.iter().position(|kind| kind.name == name),
    )
}
