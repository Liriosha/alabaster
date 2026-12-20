use calcite_data::attribute_ids::ATTACK_DAMAGE;
use calcite_items::{EquipmentSlot, ItemStack};

use super::super::PlayListener;
use super::super::combat::Arena;
use crate::game::entities::Member;

#[derive(Clone, Copy)]
pub struct KineticTick {
    pub ticks_used: i32,
    pub slot: EquipmentSlot,
}

#[derive(Clone, Copy)]
struct Stabbed {
    target: Member,
    living: bool,
    at: i64,
}

#[derive(Default)]
pub struct KineticEnemies {
    stabbed: Vec<Stabbed>,
}

impl KineticEnemies {
    pub fn was_recently_stabbed(&self, target: Member, allowed: i32, now: i64) -> bool {
        self.stabbed
            .iter()
            .find(|entry| entry.target == target)
            .is_some_and(|entry| now - entry.at < i64::from(allowed))
    }

    pub fn remember(&mut self, target: Member, living: bool, now: i64) {
        match self.stabbed.iter_mut().find(|entry| entry.target == target) {
            Some(entry) => entry.at = now,
            None => self.stabbed.push(Stabbed {
                target,
                living,
                at: now,
            }),
        }
    }

    fn living(&self) -> i32 {
        self.stabbed.iter().filter(|entry| entry.living).count() as i32
    }
}

impl PlayListener {
    pub fn take_kinetic_tick(&mut self) -> Option<KineticTick> {
        self.item_use.kinetic_tick.take()
    }

    pub fn base_attack_damage(&self) -> f64 {
        self.attributes.base(ATTACK_DAMAGE)
    }

    pub fn held_by_slot(&self, slot: EquipmentSlot) -> ItemStack {
        self.inventory
            .item_by_slot(slot)
            .cloned()
            .unwrap_or_else(|| ItemStack::new(0, 0, calcite_items::Patch::default()))
    }

    pub fn kinetic_enemies_mut(&mut self) -> Option<&mut KineticEnemies> {
        self.item_use.stabbed.as_mut()
    }

    pub fn trigger_spear_mobs(&mut self, arena: &mut Arena) {
        let count = self
            .item_use
            .stabbed
            .as_ref()
            .map_or(0, KineticEnemies::living);
        self.trigger(arena, |advancements, rewards| {
            advancements.spear_mobs(count, rewards)
        });
    }
}
