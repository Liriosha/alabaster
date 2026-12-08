use std::fs;
use std::path::Path;

use calcite_nbt::{Compound, Tag};
use calcite_world::{ChunkStorage, LevelData};

const REGIONS: &str = "world/dimensions/minecraft/overworld/region";
const CHEST: &str = "minecraft:chest";
const LOOT_TABLE: &str = "minecraft:chests/spawn_bonus_chest";
const ENTITIES: &str = "world/dimensions/minecraft/overworld/entities";
const RANDOM_SEQUENCES: &str = "world/data/minecraft/random_sequences.dat";
const BLOCK_LOOT: &str = "minecraft:blocks/";

pub fn has_bonus_chest(args: &[&str]) -> bool {
    args.contains(&"--bonusChest") || args.contains(&"--demo")
}

pub fn forget_drops(root: &Path) {
    let _ = fs::remove_dir_all(root.join(ENTITIES));
    super::edit_saved_data(&root.join(RANDOM_SEQUENCES), |data| {
        if let Some(Tag::Compound(sequences)) = data.get_mut("sequences") {
            sequences.retain(|name, _| !name.starts_with(BLOCK_LOOT));
        }
    });
}

pub fn compare(vanilla: &Path, ours: &Path) -> Vec<String> {
    let (left, right) = (bonus_chests(vanilla), bonus_chests(ours));
    if left == 1 && right == 1 {
        return Vec::new();
    }
    vec![format!(
        "the spawn chunk holds {left} bonus chests in vanilla and {right} in ours"
    )]
}

fn bonus_chests(root: &Path) -> usize {
    let spawn = LevelData::load(&root.join("world"))
        .expect("the server wrote level.dat")
        .spawn;
    let mut storage = ChunkStorage::new(root.join(REGIONS));
    let Ok(Some(chunk)) = storage.read(spawn.x >> 4, spawn.z >> 4) else {
        return 0;
    };
    chunk
        .list("block_entities")
        .unwrap_or_default()
        .iter()
        .filter(|entity| is_bonus_chest(entity))
        .count()
}

fn is_bonus_chest(entity: &Tag) -> bool {
    let Tag::Compound(entity): &Tag = entity else {
        return false;
    };
    let entity: &Compound = entity;
    entity.string("id") == Some(CHEST)
        && entity.string("LootTable") == Some(LOOT_TABLE)
        && entity.long("LootTableSeed").is_some()
}
