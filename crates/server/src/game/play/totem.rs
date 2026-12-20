use calcite_data::damage_tags::BYPASSES_INVULNERABILITY;
use calcite_items::{EquipmentSlot, ItemStack};
use calcite_protocol::play;

use super::PlayListener;
use super::combat::{Arena, DamageSource};
use super::sight::Signal;
use super::vibrations::ITEM_INTERACT_FINISH;
use crate::game::send;

const HANDS: [EquipmentSlot; 2] = [EquipmentSlot::MainHand, EquipmentSlot::OffHand];
const PROTECTED_EVENT: u8 = 35;
const SAVED_HEALTH: f32 = 1.0;

impl PlayListener {
    pub(super) fn check_totem_death_protection(
        &mut self,
        source: &DamageSource,
        arena: &mut Arena,
    ) -> bool {
        if source.is(BYPASSES_INVULNERABILITY) {
            return false;
        }
        let Some(protection) = self.take_death_protection() else {
            return false;
        };
        let queued = arena.scores.to_others.len();
        self.award_item_used(protection.item, arena.commands, arena.scores);
        self.signal_scores(queued, arena.scores);
        self.trigger(arena, |advancements, rewards| {
            advancements.used_totem(&protection, rewards)
        });
        if protection.interact_vibrations() {
            self.vibrate(ITEM_INTERACT_FINISH);
        }
        self.set_health(SAVED_HEALTH);
        for effect in protection.death_effects().into_iter().flatten() {
            self.apply_consume_effect(effect, arena);
        }
        let packet = play::entity_event(self.entity_id, PROTECTED_EVENT);
        send(arena.commands, packet.clone());
        self.signal(Signal::ToTrackers(packet));
        true
    }

    fn take_death_protection(&mut self) -> Option<ItemStack> {
        for slot in HANDS {
            let Some(stack) = self
                .inventory
                .item_by_slot(slot)
                .filter(|stack| !stack.is_empty() && stack.death_effects().is_some())
            else {
                continue;
            };
            let protection = stack.clone();
            let mut left = protection.clone();
            left.count -= 1;
            self.inventory.set_item_by_slot(slot, Some(left));
            return Some(protection);
        }
        None
    }
}
