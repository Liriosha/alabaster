use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use calcite_data::{BlockState, TAGS, registry};

pub const BLOCK_REGISTRY: &str = "minecraft:block";
pub const FLUID_REGISTRY: &str = "minecraft:fluid";

pub struct Tag(Vec<bool>);

impl Tag {
    pub fn load(registry: &str, name: &str) -> Tag {
        let entries = TAGS
            .iter()
            .find(|tags| tags.registry == registry)
            .and_then(|tags| tags.tags.iter().find(|tag| tag.name == name))
            .unwrap_or_else(|| panic!("{name} is a vanilla tag of {registry}"))
            .entries;
        let mut members = vec![false; entries.iter().max().map_or(0, |&id| id as usize + 1)];
        for &id in entries {
            members[id as usize] = true;
        }
        Tag(members)
    }

    fn has(&self, id: usize) -> bool {
        self.0.get(id).copied().unwrap_or(false)
    }

    pub fn contains(&self, state: BlockState) -> bool {
        self.has(usize::from(state.block().id()))
    }

    pub fn contains_fluid(&self, state: BlockState) -> bool {
        let fluid = state.fluid();
        let name = match (fluid.is_water(), fluid.is_lava(), fluid.is_source()) {
            (true, _, true) => "minecraft:water",
            (true, _, false) => "minecraft:flowing_water",
            (_, true, true) => "minecraft:lava",
            (_, true, false) => "minecraft:flowing_lava",
            _ => "minecraft:empty",
        };
        registry(FLUID_REGISTRY)
            .and_then(|fluids| fluids.id_of(name))
            .is_some_and(|id| self.has(id))
    }
}

pub fn block_tag(name: &'static str) -> &'static Tag {
    static TAGS_BY_NAME: LazyLock<Mutex<HashMap<&'static str, &'static Tag>>> =
        LazyLock::new(Mutex::default);
    let mut tags = TAGS_BY_NAME
        .lock()
        .expect("the plant tag cache is never poisoned");
    tags.entry(name)
        .or_insert_with(|| Box::leak(Box::new(Tag::load(BLOCK_REGISTRY, name))))
}

pub const GAME_EVENT_REGISTRY: &str = "minecraft:game_event";

impl Tag {
    pub fn contains_game_event(&self, event: calcite_data::GameEvent) -> bool {
        self.has(usize::from(event.id()))
    }
}

pub fn game_event_tag(name: &'static str) -> &'static Tag {
    static TAGS_BY_NAME: LazyLock<Mutex<HashMap<&'static str, &'static Tag>>> =
        LazyLock::new(Mutex::default);
    let mut tags = TAGS_BY_NAME
        .lock()
        .expect("the game event tag cache is never poisoned");
    tags.entry(name)
        .or_insert_with(|| Box::leak(Box::new(Tag::load(GAME_EVENT_REGISTRY, name))))
}
