use crate::SoundRef;
use crate::stack::ItemStack;
use crate::uses::{float, int, optional_sound};
use crate::value::Value;

const KINETIC_WEAPON: &str = "minecraft:kinetic_weapon";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KineticCondition {
    pub max_duration_ticks: i32,
    pub min_speed: f32,
    pub min_relative_speed: f32,
}

impl KineticCondition {
    fn of(value: &Value) -> Option<KineticCondition> {
        if value.is_absent() {
            return None;
        }
        Some(KineticCondition {
            max_duration_ticks: int(value.field(0)),
            min_speed: float(value.field(1)),
            min_relative_speed: float(value.field(2)),
        })
    }

    pub fn test(
        &self,
        ticks_used: i32,
        attacker_speed: f64,
        relative_speed: f64,
        factor: f64,
    ) -> bool {
        ticks_used <= self.max_duration_ticks
            && attacker_speed >= f64::from(self.min_speed) * factor
            && relative_speed >= f64::from(self.min_relative_speed) * factor
    }
}

pub struct KineticWeapon<'a> {
    pub contact_cooldown_ticks: i32,
    pub delay_ticks: i32,
    pub dismount: Option<KineticCondition>,
    pub knockback: Option<KineticCondition>,
    pub damage: Option<KineticCondition>,
    pub forward_movement: f32,
    pub damage_multiplier: f32,
    pub sound: Option<SoundRef<'a>>,
    pub hit_sound: Option<SoundRef<'a>>,
}

impl ItemStack {
    pub fn kinetic_weapon(&self) -> Option<KineticWeapon<'_>> {
        let value = self.component(KINETIC_WEAPON)?;
        Some(KineticWeapon {
            contact_cooldown_ticks: int(value.field(0)),
            delay_ticks: int(value.field(1)),
            dismount: KineticCondition::of(value.field(2)),
            knockback: KineticCondition::of(value.field(3)),
            damage: KineticCondition::of(value.field(4)),
            forward_movement: float(value.field(5)),
            damage_multiplier: float(value.field(6)),
            sound: optional_sound(value.field(7)),
            hit_sound: optional_sound(value.field(8)),
        })
    }
}
