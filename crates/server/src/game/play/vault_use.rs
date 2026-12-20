use crate::outbox::Outbox;
use calcite_data::BlockState;
use calcite_items::{EquipmentSlot, ItemStack};
use calcite_loot::EntityParams;

use super::PlayListener;
use super::scores::Scores;
use crate::game::Shared;
use crate::world::blocks::Pos;
use crate::world::interaction::{BlockUse, Outcome, value};

const STATE: &str = "vault_state";
const ACTIVE: &str = "active";

impl PlayListener {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn use_on_vault(
        &mut self,
        state: BlockState,
        pos: Pos,
        slot: EquipmentSlot,
        mut stack: ItemStack,
        commands: &Outbox,
        shared: &mut Shared,
        scores: &mut Scores,
    ) -> BlockUse {
        if value(state, STATE) != Some(ACTIVE) || !shared.world.levels[self.level].has_vault(pos) {
            return BlockUse::TryEmptyHand;
        }
        let opener = EntityParams {
            luck: self.luck(),
            ..self.loot_user(shared)
        };
        let level = &mut shared.world.levels[self.level];
        let consumed = level.try_insert_vault_key(pos, self.profile.id, &stack, &opener);
        let mut effects = Vec::new();
        level.drain_events(&mut effects);
        if let Some(count) = consumed {
            self.award_item_used(stack.item, commands, scores);
            stack.consume(count, self.has_infinite_materials());
            self.inventory.set_item_by_slot(slot, Some(stack));
        }
        self.apply_effects(commands, effects);
        BlockUse::Used(Outcome {
            server_swing: true,
            ..Outcome::default()
        })
    }
}
