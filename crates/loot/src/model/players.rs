use std::collections::{BTreeMap, BTreeSet};

use calcite_data::{DoubleBounds, IntBounds};

use super::tables::EntityPredicate;
use crate::EntityFacts;

pub const INPUT_KEYS: usize = 7;

pub struct PlayerTest {
    pub level: IntBounds,
    pub food: IntBounds,
    pub saturation: DoubleBounds,
    pub game_modes: Option<Box<[u8]>>,
    pub stats: Box<[StatTest]>,
    pub recipes: Box<[(Box<str>, bool)]>,
    pub advancements: Box<[(Box<str>, AdvancementTest)]>,
    pub looking_at: Option<Box<EntityPredicate>>,
    pub input: Option<[Option<bool>; INPUT_KEYS]>,
}

pub struct StatTest {
    pub kind: usize,
    pub value: usize,
    pub range: IntBounds,
}

pub enum AdvancementTest {
    Done(bool),
    Criteria(Box<[(Box<str>, bool)]>),
}

pub struct LightningTest {
    pub fire: IntBounds,
    pub struck: Option<Box<EntityPredicate>>,
}

#[derive(Clone, Debug, Default)]
pub struct PlayerFacts {
    pub level: i32,
    pub food: i32,
    pub saturation: f32,
    pub game_mode: u8,
    pub stats: Vec<((usize, usize), i32)>,
    pub recipes: Vec<Box<str>>,
    pub advancements: Vec<(Box<str>, AdvancementFacts)>,
    pub looking_at: Option<Box<EntityFacts>>,
    pub input: u8,
}

#[derive(Clone, Debug, Default)]
pub struct AdvancementFacts {
    pub done: bool,
    pub criteria: Vec<(Box<str>, bool)>,
}

#[derive(Clone, Debug, Default)]
pub struct LightningFacts {
    pub fire: i32,
    pub struck: Vec<EntityFacts>,
}

#[derive(Clone, Debug, Default)]
pub struct PlayerQueries {
    pub stats: BTreeSet<(usize, usize)>,
    pub recipes: BTreeSet<String>,
    pub advancements: BTreeMap<String, BTreeSet<String>>,
}

impl PlayerQueries {
    pub const NONE: PlayerQueries = PlayerQueries {
        stats: BTreeSet::new(),
        recipes: BTreeSet::new(),
        advancements: BTreeMap::new(),
    };

    pub fn add(&mut self, other: &PlayerQueries) {
        self.stats.extend(other.stats.iter().copied());
        self.recipes.extend(other.recipes.iter().cloned());
        for (advancement, criteria) in &other.advancements {
            self.advancements
                .entry(advancement.clone())
                .or_default()
                .extend(criteria.iter().cloned());
        }
    }
}
