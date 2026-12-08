use calcite_data::attribute_ids::MOVEMENT_SPEED;
use calcite_data::damage_type_ids::FREEZE;
use calcite_protocol::play::EntityValue;

use super::hurt::{Place as HurtPlace, hurt};
use super::mob_mut;
use crate::game::entities::data::TICKS_FROZEN;
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;
use crate::game::play::DamageSource;
use crate::game::play::attributes::Attributes;
use crate::game::play::body::Place;

const POWDER_SNOW_SLOWDOWN: &str = "minecraft:powder_snow";
const THAW: i32 = 2;
const TICKS_TO_FREEZE: i32 = 140;
const SLOW_AMOUNT: f32 = -0.05;
const ADD_VALUE: u8 = 0;
const LEGACY_OFFSET: f32 = 0.2;
const FREEZE_PERIOD: i32 = 40;
const FREEZE_DAMAGE: f32 = 1.0;

pub fn update_frost_slowdown(attributes: &mut Attributes, standing: bool, frozen: i32) {
    attributes.ensure(MOVEMENT_SPEED);
    attributes.remove_modifier(MOVEMENT_SPEED, POWDER_SNOW_SLOWDOWN);
    if standing && frozen > 0 {
        let percent = frozen.min(TICKS_TO_FREEZE) as f32 / TICKS_TO_FREEZE as f32;
        attributes.replace_modifier(
            MOVEMENT_SPEED,
            POWDER_SNOW_SLOWDOWN,
            f64::from(SLOW_AMOUNT * percent),
            ADD_VALUE,
        );
    }
}

pub fn tick_freezing(entity: &mut Entity, place: &HurtPlace, effects: &mut Vec<Effect>) {
    if !entity.in_powder_snow || !entity.can_freeze() {
        let frozen = entity.data.int(TICKS_FROZEN);
        entity
            .data
            .set(TICKS_FROZEN, EntityValue::Int((frozen - THAW).max(0)));
    }
    let frozen = entity.data.int(TICKS_FROZEN);
    let size = entity.size();
    let on = entity.body.on_pos_below(
        &Place {
            world: place.world,
            level: place.level,
            size,
        },
        LEGACY_OFFSET,
    );
    let standing = !place.world.block_state(place.level, on).is_air();
    update_frost_slowdown(
        &mut mob_mut(&mut entity.behavior).living.attributes,
        standing,
        frozen,
    );
    if entity.tick_count % FREEZE_PERIOD == 0 && frozen >= TICKS_TO_FREEZE && entity.can_freeze() {
        hurt(
            entity,
            &DamageSource::of(FREEZE.get()),
            FREEZE_DAMAGE,
            place,
            effects,
        );
    }
}
