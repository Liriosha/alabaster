use calcite_data::Block;
use calcite_items::ItemStack;

use super::super::Level;
use super::super::blocks::{UPDATE_ALL, item_named};
use super::super::game_events::{BLOCK_PLACE, Context};
use super::super::interaction::{segment_of_direction, with};
use super::Source;

const WITHER_SKULL: &str = "minecraft:wither_skeleton_skull";
const ROTATION: &str = "rotation";

pub fn is_wither_skull(stack: &ItemStack) -> bool {
    stack.item == item_named(WITHER_SKULL)
}

impl Level {
    pub fn dispense_wither_skull(
        &mut self,
        source: Source,
        stack: &ItemStack,
        peaceful: bool,
    ) -> Option<ItemStack> {
        let target = source.target();
        if !self.is_empty_block(target) || !self.can_spawn_wither(target, peaceful) {
            return None;
        }
        let skull = Block::from_name(WITHER_SKULL)
            .expect("vanilla has wither skeleton skulls")
            .default_state();
        let state = with(
            skull,
            ROTATION,
            &segment_of_direction(source.facing).to_string(),
        );
        self.set_block(target, state, UPDATE_ALL);
        self.block_game_event(BLOCK_PLACE, target, Context::default());
        self.wither_skull_placed(target, peaceful);
        let mut kept = stack.clone();
        kept.count -= 1;
        Some(kept)
    }
}
