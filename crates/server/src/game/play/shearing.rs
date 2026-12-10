use crate::outbox::Outbox;
use calcite_data::is_plant_head;
use calcite_items::{EquipmentSlot, ItemStack};
use calcite_protocol::play::BlockHit;

use super::PlayListener;
use super::block_item::Used;
use super::scores::Scores;
use super::wear::Wear;
use crate::game::Shared;
use crate::game::sounds::sound_id;
use crate::world::blocks::UPDATE_ALL;
use crate::world::game_events::{BLOCK_CHANGE, Context};
use crate::world::interaction::{value, with};

const AGE: &str = "age";
const MAX_AGE: &str = "25";
const CROP_SOUND: &str = "minecraft:block.growing_plant.crop";

impl PlayListener {
    pub(super) fn shear_plant(
        &mut self,
        stack: &mut ItemStack,
        hit: BlockHit,
        slot: EquipmentSlot,
        commands: &Outbox,
        shared: &mut Shared,
        scores: &mut Scores,
    ) -> Option<Used> {
        let pos = hit.pos;
        let state = shared.world.levels[self.level].block(pos);
        if !is_plant_head(state.block()) || value(state, AGE) == Some(MAX_AGE) {
            return None;
        }
        self.item_used_on_block(pos, stack, commands, shared, scores.board);
        let source = self.vibration_source();
        let level = &mut shared.world.levels[self.level];
        let mut effects = vec![level.sound_effect(sound_id(CROP_SOUND), pos, 1.0, 1.0)];
        let trimmed = with(state, AGE, MAX_AGE);
        level.set_block(pos, trimmed, UPDATE_ALL);
        level.block_game_event(BLOCK_CHANGE, pos, Context::of(Some(source), Some(trimmed)));
        level.drain_events(&mut effects);
        self.apply_effects(commands, effects);
        self.hurt_and_break(
            stack,
            1,
            slot,
            &mut Wear {
                shared,
                commands,
                scores,
            },
        );
        Some(Used::Success { to_self: false })
    }
}
