mod evaluate;
mod filters;
mod options;
mod parser;
mod suggestions;

use calcite_nbt::Compound;

use crate::game::scoreboard::HashedName;
use crate::physics::Aabb;

use super::bounds::Bounds;
pub use parser::SelectorParser;

pub const ENTITY_TYPES: &str = "minecraft:entity_type";
pub const PLAYER_TYPE: &str = "minecraft:player";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Arbitrary,
    Nearest,
    Furthest,
    Random,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expectation {
    Done(bool),
    Criteria(Vec<(String, bool)>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Filter {
    Alive,
    Name { name: String, inverted: bool },
    GameMode { mode: u8, inverted: bool },
    Team { name: String, inverted: bool },
    Type { id: String, inverted: bool },
    TypeTag { tag: String, inverted: bool },
    Tag { tag: String, inverted: bool },
    Nbt { tag: Compound, inverted: bool },
    Scores(Vec<(HashedName, Bounds<i32>)>),
    Advancements(Vec<(String, Expectation)>),
    Predicate { id: String, inverted: bool },
    Rotation { pitch: bool, min: f32, max: f32 },
    Level(Bounds<i32>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct EntitySelector {
    pub max_results: i32,
    pub includes_entities: bool,
    pub current_entity: bool,
    world_limited: bool,
    filters: Vec<Filter>,
    range: Option<Bounds<f64>>,
    position: [Option<f64>; 3],
    area: Option<Aabb>,
    order: Order,
    player_name: Option<String>,
    entity_uuid: Option<u128>,
    entity_type: Option<String>,
    uses_selector: bool,
}
