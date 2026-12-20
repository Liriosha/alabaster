use super::super::Ctx;
use super::super::arguments::resource_entries;
use super::super::arguments::{item_predicate, resource_or_tag, slot_source};
use super::super::blocks::loaded_block_pos;
use super::super::item_sources::{source_slot_count, source_slot_items};
use super::super::message::{CommandError, unported};
use super::conditions::{Condition, Conditions, POS};
use crate::game::Game;

const SLOTS: &str = "slots";
const ITEM_PREDICATE: &str = "item_predicate";
const BIOME: &str = "biome";
const BIOMES: &str = "minecraft:worldgen/biome";

struct Items<const BLOCK: bool>;
struct Slots<const BLOCK: bool>;
struct Biome;

impl<const BLOCK: bool> Condition for Items<BLOCK> {
    const COUNTED: bool = true;

    fn count(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
        let items = source_slot_items(game, context, BLOCK, slot_source(context, SLOTS))?;
        let test = item_predicate(context, ITEM_PREDICATE);
        Ok(items
            .iter()
            .flatten()
            .filter(|stack| test.matches(stack))
            .map(|stack| stack.count)
            .sum())
    }
}

impl<const BLOCK: bool> Condition for Slots<BLOCK> {
    const COUNTED: bool = true;

    fn count(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
        Ok(source_slot_count(game, context, BLOCK, slot_source(context, SLOTS))? as i32)
    }
}

impl Condition for Biome {
    const COUNTED: bool = false;

    fn count(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
        let level = context.source.level;
        let pos = loaded_block_pos(game, context, level, POS)?;
        let biome = game.shared.world.levels[level]
            .level_biome(pos)
            .ok_or_else(unported)?;
        let entries = resource_entries(BIOMES).unwrap_or_default();
        Ok(i32::from(
            resource_or_tag(context, BIOME).contains(BIOMES, entries, biome),
        ))
    }
}

pub fn add(conditions: &mut Conditions) {
    conditions.add::<Items<false>>("items entity source slots item_predicate");
    conditions.add::<Items<true>>("items block source slots item_predicate");
    conditions.add::<Slots<false>>("slots entity source slots");
    conditions.add::<Slots<true>>("slots block source slots");
    conditions.add::<Biome>("biome pos biome");
}
