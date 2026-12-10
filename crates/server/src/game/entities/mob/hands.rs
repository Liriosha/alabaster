use calcite_ai::{Hand, ItemHands};
use calcite_items::EquipmentSlot;
use calcite_protocol::play::EntityValue;

use super::using::{FLAGS_SLOT, flags, is_using, start_using, stop_using, ticks_using};
use super::view::MobCtx;
use crate::game::entities::tick::Effect;
use crate::game::play::vibrations::{ITEM_INTERACT_FINISH, ITEM_INTERACT_START};

pub fn hand_slot(hand: Hand) -> EquipmentSlot {
    match hand {
        Hand::Main => EquipmentSlot::MainHand,
        Hand::Off => EquipmentSlot::OffHand,
    }
}

impl MobCtx<'_> {
    pub(super) fn living_flags(&self) -> u8 {
        match self
            .synched
            .iter()
            .rev()
            .find(|(slot, _)| *slot == FLAGS_SLOT)
        {
            Some((_, EntityValue::Byte(flags))) => *flags,
            _ => flags(self.data),
        }
    }
}

impl MobCtx<'_> {
    pub(super) fn item_in(&self, slot: EquipmentSlot) -> Option<&calcite_items::ItemStack> {
        match (&self.held, slot) {
            (Some(held), EquipmentSlot::MainHand) => held.as_ref(),
            _ => self.equipment.get(slot),
        }
    }

    pub(super) fn active_item(&self) -> Option<&calcite_items::ItemStack> {
        match &self.me.living.using {
            Some(use_of) if is_using(self.living_flags()) => Some(&use_of.item),
            _ => self.item_in(EquipmentSlot::MainHand),
        }
    }
}

impl ItemHands for MobCtx<'_> {
    fn using_item(&self) -> bool {
        is_using(self.living_flags())
    }

    fn start_using_item(&mut self, hand: Hand) {
        let mut flags = self.living_flags();
        let slot = hand_slot(hand);
        let stack = self.item_in(slot).cloned();
        if let Some(started) = start_using(
            &mut self.me.living.using,
            &mut flags,
            (self.id, stack.as_ref()),
            slot,
        ) {
            self.effects.push(Effect::ToTrackers(started.packet));
            self.synched.push((FLAGS_SLOT, EntityValue::Byte(flags)));
            if started.vibrates {
                self.own_event(ITEM_INTERACT_START);
            }
        }
    }

    fn stop_using_item(&mut self) {
        let mut flags = self.living_flags();
        let vibrates = stop_using(&mut self.me.living.using, &mut flags);
        self.synched.push((FLAGS_SLOT, EntityValue::Byte(flags)));
        if vibrates {
            self.own_event(ITEM_INTERACT_FINISH);
        }
    }

    fn ticks_using_item(&self) -> i32 {
        ticks_using(&self.me.living.using, self.living_flags())
    }
}
