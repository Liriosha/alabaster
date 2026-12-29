use crate::outbox::Outbox;
use calcite_data::waxed_block;
use calcite_items::ItemStack;
use calcite_protocol::play::BlockHit;

use super::PlayListener;
use super::block_item::Used;
use super::transforming::{WAX_ON_EVENT, chest_partner, wax_event};
use crate::game::Shared;
use crate::game::scoreboard::Scoreboard;
use crate::game::sounds::sound_id;
use crate::world::blocks::UPDATE_ALL_IMMEDIATE;
use crate::world::game_events::{BLOCK_CHANGE, Context};

const WAX_ON_SOUND: &str = "minecraft:item.honeycomb.wax_on";

impl PlayListener {
    pub(super) fn wax_block(
        &mut self,
        stack: &mut ItemStack,
        hit: BlockHit,
        commands: &Outbox,
        shared: &mut Shared,
        board: &Scoreboard,
    ) -> Used {
        let pos = hit.pos;
        let old = shared.world.levels[self.level].block(pos);
        let Some(waxed) =
            waxed_block(old.block()).map(|block| block.default_state().with_properties_of(old))
        else {
            return Used::Pass;
        };
        self.item_used_on_block(pos, stack, commands, shared, board);
        let level = &mut shared.world.levels[self.level];
        stack.count -= 1;
        let mut effects = Vec::new();
        level.set_block(pos, waxed, UPDATE_ALL_IMMEDIATE);
        let source = Some(self.vibration_source());
        level.block_game_event(BLOCK_CHANGE, pos, Context::of(source, Some(waxed)));
        level.drain_events(&mut effects);
        let sound = sound_id(WAX_ON_SOUND);
        effects.push(wax_event(WAX_ON_EVENT, pos));
        effects.push(level.sound_effect(sound, pos, 1.0, 1.0));
        if let Some(partner) = chest_partner(old, pos) {
            let changed = level.block(partner);
            level.block_game_event(BLOCK_CHANGE, partner, Context::of(source, Some(changed)));
            effects.push(wax_event(WAX_ON_EVENT, partner));
            effects.push(level.sound_effect(sound, pos, 1.0, 1.0));
        }
        self.apply_effects(commands, effects);
        Used::Success { to_self: false }
    }
}
