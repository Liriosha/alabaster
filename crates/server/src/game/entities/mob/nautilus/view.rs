use calcite_ai::brain::behaviors::ChargeView;
use calcite_ai::brain::mobs::nautilus::{NautilusView, set_anger_target, update_activity};
use calcite_ai::brain::{BrainMob, Seer};
use calcite_ai::{CombatTargeting, CombatView, Home, TamableView};
use calcite_data::attribute_ids::ATTACK_DAMAGE;
use calcite_data::damage_type_ids::MOB_ATTACK;
use calcite_items::EquipmentSlot;
use calcite_java::mth;

use super::super::Ram;
use super::super::hurt::in_entity_tag;
use super::super::view::MobCtx;
use crate::game::entities::tick::Effect;

const HOSTILES: &str = "minecraft:nautilus_hostiles";
const SMALL_RESTRICTION: i32 = 16;
const LARGE_RESTRICTION: i32 = 32;
const RESTRICTION_BUFFER: i32 = 8;
const SOUND_VOLUME: f32 = 1.0;
const SOUND_PITCH: f32 = 1.0;
const RECOIL: [f64; 3] = [0.6, 1.0, 0.6];

impl MobCtx<'_> {
    fn nautilus_chargeable(&mut self, target: i32) -> bool {
        let Some(living) = Seer::living(self, target) else {
            return false;
        };
        let Some(combatant) = CombatView::combatant(self, target) else {
            return false;
        };
        let selected = self.chargeable(&living);
        CombatTargeting::new().test(self, &combatant, |_| selected)
    }

    fn uuid_of_attacker(&self, id: i32) -> Option<u128> {
        match self.players.iter().find(|player| player.glimpse.id == id) {
            Some(player) => Some(player.uuid),
            None => self.store.get(id).map(|entity| entity.uuid),
        }
    }

    fn restriction_radius(&self) -> i32 {
        if !self.baby && self.equipment.get(EquipmentSlot::Saddle).is_none() {
            LARGE_RESTRICTION
        } else {
            SMALL_RESTRICTION
        }
    }

    fn check_restriction(&mut self) {
        let leashed = self
            .leash
            .as_ref()
            .is_some_and(|leash| leash.holder().is_some());
        if leashed || self.carrying || !TamableView::tame(self) {
            return;
        }
        let radius = self.restriction_radius();
        let block = self.me.body.position.map(|axis| axis.floor() as i32);
        let reach = f64::from(radius + RESTRICTION_BUFFER);
        let close = |home: &Home| {
            let distance: f64 = (0..3)
                .map(|axis| f64::from(home.center[axis] - block[axis]).powi(2))
                .sum();
            distance < reach * reach
        };
        if self
            .home
            .is_none_or(|home| !close(&home) || home.radius != radius)
        {
            self.home = Some(Home {
                center: block,
                radius,
            });
        }
    }
}

impl ChargeView for MobCtx<'_> {
    fn tame(&self) -> bool {
        TamableView::tame(self)
    }

    fn charge_targets(&mut self) -> Vec<i32> {
        let candidates = self.living_near(0.0);
        candidates
            .into_iter()
            .filter(|&id| self.nautilus_chargeable(id))
            .collect()
    }

    fn set_delta_movement(&mut self, delta: [f64; 3]) {
        self.me.body.delta = delta;
    }

    fn play_charge_sound(&mut self, sound: &'static str) {
        self.entity_sound(sound, SOUND_VOLUME, SOUND_PITCH);
    }

    fn charge(&mut self, target: i32, knockback: f32) {
        let damage = self.me.living.attributes.value(ATTACK_DAMAGE) as f32;
        let radians = f64::from(self.me.body.rotation[0] * mth::DEG_TO_RAD);
        let direction = [
            f64::from(mth::sin(radians)),
            0.0,
            f64::from(-mth::cos(radians)),
        ];
        let power = if knockback > 0.0 {
            f64::from(knockback)
        } else {
            0.0
        };
        self.strike(Effect::Ram(Box::new(Ram {
            target,
            kind: MOB_ATTACK.get(),
            damage,
            power,
            direction,
            shield_check: false,
            position: self.me.body.position,
        })));
        if knockback > 0.0 {
            let delta = self.me.body.delta;
            self.me.body.delta = [0, 1, 2].map(|axis| delta[axis] * RECOIL[axis]);
        }
    }
}

impl NautilusView for MobCtx<'_> {
    fn living_in_water(&self, id: i32) -> bool {
        CombatView::combatant(self, id).is_some_and(|combatant| combatant.in_water)
    }

    fn hostile_to_nautiluses(&self, kind: u32) -> bool {
        in_entity_tag(kind as usize, HOSTILES)
    }
}

pub fn hurt_by(ctx: &mut MobCtx<'_>, attacker: i32) {
    if ctx.nautilus.is_some()
        && let Some(uuid) = ctx.uuid_of_attacker(attacker)
    {
        set_anger_target(ctx, (attacker, uuid));
    }
}

pub fn after_brain(ctx: &mut MobCtx<'_>) {
    update_activity(ctx);
    ctx.check_restriction();
}
