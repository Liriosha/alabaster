use std::sync::{Arc, LazyLock};

use calcite_data::{SpawnSettings, Spawner, env_ids, fortress_enemies, mob_category, tags};
use calcite_random::RandomSource;
use calcite_structures::definition::structures;

use super::tuning::tuning;
use crate::world::{Inside, Level};

const BIOME_REGISTRY: &str = "minecraft:worldgen/biome";
const REDUCED_WATER_AMBIENT: &str = "minecraft:reduced_water_ambient_spawns";
const NETHER_BRICKS: &str = "minecraft:nether_bricks";
const FORTRESS: &str = "minecraft:fortress";
const MONSTER: &str = "monster";
const WATER_AMBIENT: &str = "water_ambient";

struct Categories {
    monster: usize,
    water_ambient: usize,
    fortress: Option<usize>,
}

static CATEGORIES: LazyLock<Categories> = LazyLock::new(|| Categories {
    monster: mob_category(MONSTER).expect("vanilla has monsters"),
    water_ambient: mob_category(WATER_AMBIENT).expect("vanilla has water ambient mobs"),
    fortress: structures()
        .iter()
        .position(|structure| structure.name == FORTRESS),
});

fn in_nether_fortress(level: &Level, category: usize, [x, y, z]: [i32; 3]) -> bool {
    category == CATEGORIES.monster
        && level.block([x, y - 1, z]).block().name() == NETHER_BRICKS
        && CATEGORIES
            .fortress
            .is_some_and(|fortress| level.inside_structure([x, y, z], fortress, Inside::Start))
}

fn structure_override(level: &Level, category: usize, pos: [i32; 3]) -> Option<&'static [Spawner]> {
    level.structures_at(pos).into_iter().find_map(|structure| {
        let found = structures()[structure]
            .spawn_overrides
            .iter()
            .find(|entry| entry.category == category)?;
        let inside = if found.pieces {
            Inside::Piece
        } else {
            Inside::Start
        };
        level
            .inside_structure(pos, structure, inside)
            .then_some(found.spawns)
    })
}

pub enum MobList {
    Fixed(&'static [Spawner]),
    Settings(Arc<SpawnSettings>, usize),
}

impl MobList {
    pub fn spawners(&self) -> &[Spawner] {
        match self {
            MobList::Fixed(spawners) => spawners,
            MobList::Settings(settings, category) => settings.spawners(*category),
        }
    }
}

pub fn mobs_at(level: &Level, category: usize, pos: [i32; 3]) -> MobList {
    if in_nether_fortress(level, category, pos) {
        return MobList::Fixed(fortress_enemies());
    }
    if let Some(spawns) = structure_override(level, category, pos) {
        return MobList::Fixed(spawns);
    }
    MobList::Settings(
        Arc::clone(
            level
                .block_attribute(env_ids::NATURAL_MOB_SPAWNS, pos)
                .spawns(),
        ),
        category,
    )
}

pub fn total_weight(spawners: &[Spawner]) -> i32 {
    spawners.iter().map(|spawner| spawner.weight).sum()
}

pub fn pick(spawners: &[Spawner], random: &mut impl RandomSource) -> Option<Spawner> {
    let total = total_weight(spawners);
    if total == 0 {
        return None;
    }
    let mut selection = random.next_int_bounded(total);
    for spawner in spawners {
        if selection < spawner.weight {
            return Some(*spawner);
        }
        selection -= spawner.weight;
    }
    None
}

fn reduces_water_ambient(level: &Level, pos: [i32; 3]) -> bool {
    level.biome_id(pos).is_some_and(|biome| {
        tags()
            .get(BIOME_REGISTRY, REDUCED_WATER_AMBIENT)
            .is_some_and(|biomes| biomes.contains(&biome))
    })
}

pub fn random_spawn_at(level: &mut Level, category: usize, pos: [i32; 3]) -> Option<Spawner> {
    if category == CATEGORIES.water_ambient
        && reduces_water_ambient(level, pos)
        && level.random.next_float() < tuning().natural.reduced_water_ambient_chance
    {
        return None;
    }
    let mobs = mobs_at(level, category, pos);
    pick(mobs.spawners(), &mut level.random)
}

pub fn can_spawn_at(level: &Level, category: usize, spawner: &Spawner, pos: [i32; 3]) -> bool {
    mobs_at(level, category, pos)
        .spawners()
        .iter()
        .any(|each| each.same_data(spawner))
}
