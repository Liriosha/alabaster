use calcite_ai::{PandaGene, PandaView};
use calcite_data::entity_data_ids::{
    PANDA_DATA_ID_FLAGS, PANDA_EAT_COUNTER, PANDA_UNHAPPY_COUNTER,
};
use calcite_items::EquipmentSlot;
use calcite_protocol::play::EntityValue;

use super::super::ageable::in_item_tag;
use super::super::view::MobCtx;
use super::panda::{self, EATS_FROM_GROUND};
use crate::game::entities::entity::Behavior;

const BAMBOO: &str = "minecraft:bamboo";

impl MobCtx<'_> {
    pub fn pause_panda_controls(&mut self) {
        if self.panda.is_some() {
            self.controls.move_paused = !self.can_perform_action();
        }
    }

    pub fn panda_bites(&mut self) {
        let aggressive = self.panda.is_some() && self.panda_variant() == PandaGene::Aggressive;
        if let Some(mind) = self.panda.as_deref_mut()
            && !aggressive
        {
            mind.did_bite = true;
        }
    }

    pub fn aggressive_panda(&self, other: i32) -> bool {
        self.store.get(other).is_some_and(|entity| {
            super::panda_life::is_panda(entity)
                && panda::variant(&entity.data) == PandaGene::Aggressive
        })
    }

    pub(in crate::game::entities::mob) fn pending_int(&self, slot: u8) -> i32 {
        match self.pending(slot) {
            EntityValue::Int(value) => *value,
            _ => 0,
        }
    }
}

impl PandaView for MobCtx<'_> {
    fn panda_flags(&self) -> u8 {
        match self.pending(PANDA_DATA_ID_FLAGS) {
            EntityValue::Byte(flags) => *flags,
            _ => 0,
        }
    }

    fn set_panda_flag(&mut self, flag: u8, on: bool) {
        let flags = self.panda_flags();
        self.synched.push(panda::flag_value(flags, flag, on));
    }

    fn panda_variant(&self) -> PandaGene {
        panda::variant(self.data)
    }

    fn unhappy_counter(&self) -> i32 {
        self.pending_int(PANDA_UNHAPPY_COUNTER)
    }

    fn set_unhappy_counter(&mut self, ticks: i32) {
        self.synched.push(panda::unhappy_value(ticks));
    }

    fn eating(&self) -> bool {
        self.pending_int(PANDA_EAT_COUNTER) > 0
    }

    fn thundering(&self) -> bool {
        self.me.world.levels[self.me.level].is_thundering()
    }

    fn holding_item(&self) -> bool {
        let dropped = self.panda.as_deref().is_some_and(|mind| mind.drops_held);
        !dropped
            && self
                .equipment
                .get(EquipmentSlot::MainHand)
                .is_some_and(|stack| !stack.is_empty())
    }

    fn edible_items(&self, inflate: f64) -> Vec<i32> {
        let area = self.nearby_box([inflate; 3]);
        self.store
            .search(&area)
            .into_iter()
            .filter(|&id| {
                self.store
                    .get(id)
                    .is_some_and(|entity| match &entity.behavior {
                        Behavior::Item(item) => {
                            !entity.removed
                                && item.pickup_delay == 0
                                && in_item_tag(item.stack.item, EATS_FROM_GROUND)
                                && entity.bounding_box().intersects(&area)
                        }
                        _ => false,
                    })
            })
            .collect()
    }

    fn drop_held_item(&mut self) {
        if let Some(mind) = self.panda.as_deref_mut() {
            mind.drops_held = true;
        }
    }

    fn is_bamboo(&self, block: [i32; 3]) -> bool {
        self.me.world.levels[self.me.level]
            .block(block)
            .block()
            .name()
            == BAMBOO
    }

    fn is_air(&self, block: [i32; 3]) -> bool {
        self.me.world.levels[self.me.level].block(block).is_air()
    }

    fn panda_look_at(&self) -> Option<i32> {
        self.panda.as_deref().and_then(|mind| mind.look_at)
    }

    fn set_panda_look_at(&mut self, look_at: Option<i32>) {
        if let Some(mind) = self.panda.as_deref_mut() {
            mind.look_at = look_at;
        }
    }

    fn got_bamboo_or_bit(&self) -> bool {
        self.panda
            .as_deref()
            .is_some_and(|mind| mind.got_bamboo || mind.did_bite)
    }
}
