use calcite_items::{EquipmentSlot, ItemStack};
use calcite_java::mth;

use super::Game;
use super::attacking::{ATTACK_BUFFER, ATTACK_TOLERANCE};
use super::entities::{Behavior, DragonPart};
use super::play::{Blow, DamageSource, PlayListener};
use crate::messages::ConnectionId;
use crate::world::interaction::within_border;

impl Game {
    pub(super) fn attack_part(
        &mut self,
        origin: ConnectionId,
        part: &DragonPart,
        (weapon, eye): (&ItemStack, [f64; 3]),
    ) {
        let Some(player) = self.player(origin) else {
            return;
        };
        let level = player.level_index();
        let block = part.position.map(mth::floor);
        if !within_border(&self.shared.world.levels[level].border, block) {
            return;
        }
        if !player.within_attack_range(weapon, &part.area, eye, ATTACK_BUFFER)
            || PlayListener::pierces(weapon)
            || player.cannot_attack_with(weapon, ATTACK_TOLERANCE)
        {
            return;
        }
        let base_damage = player.attack_damage();
        self.player_attack(
            origin,
            part.id,
            (weapon, EquipmentSlot::MainHand, base_damage),
        );
    }

    pub(super) fn stabbed_living(&self, level: usize, id: i32) -> Option<bool> {
        let store = &self.entities[level];
        match store.get(id) {
            Some(entity) => Some(matches!(entity.behavior, Behavior::Mob(_))),
            None => store.get(store.part_owner(id)?).map(|_| false),
        }
    }

    pub(super) fn stab_part(
        &mut self,
        level: usize,
        part: &DragonPart,
        (source, damage, damages): (&DamageSource, f32, bool),
    ) -> Blow {
        if damages {
            return self.strike_part(level, part, source, damage);
        }
        Blow {
            hurt: false,
            position: part.position,
            height: part.height(),
            dealt: 0.0,
            area: part.area,
            pushes: 0,
        }
    }

    pub(super) fn strike_part(
        &mut self,
        level: usize,
        part: &DragonPart,
        source: &DamageSource,
        damage: f32,
    ) -> Blow {
        let hurt = self
            .hurt_dragon_part(level, part.id, source, damage)
            .unwrap_or(false);
        Blow {
            hurt,
            position: part.position,
            height: part.height(),
            dealt: 0.0,
            area: part.area,
            pushes: 0,
        }
    }
}
