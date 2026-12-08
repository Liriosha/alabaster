use crate::entity_types::{entity_type_id, entity_types};
use crate::generated::{
    FORTRESS_ENEMIES, MOB_CATEGORIES, MONSTER_SPAWN_LIGHT, SPAWN_TYPES, VALID_SPAWN,
};

const MISC: &str = "misc";
const MISC_STAND_IN: &str = "minecraft:pig";

#[derive(Debug)]
pub struct MobCategory {
    pub name: &'static str,
    pub max: i32,
    pub friendly: bool,
    pub persistent: bool,
    pub despawn_distance: i32,
    pub no_despawn_distance: i32,
}

pub type SpawnCount = calcite_random::IntProvider;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spawner {
    pub entity_type: u16,
    pub count: SpawnCount,
    pub weight: i32,
}

impl Spawner {
    pub fn new(entity_type: u16, count: SpawnCount, weight: i32) -> Spawner {
        let listed = &entity_types()[usize::from(entity_type)];
        let entity_type = match listed.category == MISC {
            true => entity_type_id(MISC_STAND_IN).expect("vanilla has pigs") as u16,
            false => entity_type,
        };
        Spawner {
            entity_type,
            count,
            weight,
        }
    }

    pub fn same_data(&self, other: &Spawner) -> bool {
        self.entity_type == other.entity_type && self.count == other.count
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpawnCost {
    pub entity_type: u16,
    pub energy_budget: f64,
    pub charge: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    NoRestrictions,
    InWater,
    InLava,
    OnGround,
}

#[derive(Debug)]
pub struct SpawnType {
    pub registered: bool,
    pub placement: Placement,
    pub heightmap: &'static str,
    pub far_from_player: bool,
    pub scale: f32,
    pub immune_to: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValidSpawn {
    Default,
    Never,
    Always,
    Only(&'static [u16]),
}

#[derive(Debug)]
pub struct MonsterSpawnLight {
    pub dimension_type: &'static str,
    pub block_light_limit: i32,
    pub light_level: SpawnCount,
}

pub fn mob_categories() -> &'static [MobCategory] {
    MOB_CATEGORIES
}

pub fn mob_category(name: &str) -> Option<usize> {
    MOB_CATEGORIES
        .iter()
        .position(|category| category.name == name)
}

pub fn spawn_type(entity_type: usize) -> &'static SpawnType {
    &SPAWN_TYPES[entity_type]
}

pub fn valid_spawn(block: u16) -> ValidSpawn {
    VALID_SPAWN[block as usize]
}

pub fn fortress_enemies() -> &'static [Spawner] {
    FORTRESS_ENEMIES
}

pub fn monster_spawn_light(dimension_type: &str) -> Option<&'static MonsterSpawnLight> {
    MONSTER_SPAWN_LIGHT
        .iter()
        .find(|light| light.dimension_type == dimension_type)
}
