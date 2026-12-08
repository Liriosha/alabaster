use calcite_data::damage_type_ids::DROWN;

use super::super::hurt::{Place, hurt};
use super::super::living::health;
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;
use crate::game::play::DamageSource;

const WATER_AIR: i32 = 300;
const DROWNED_AIR: i32 = -20;
const DROWN_DAMAGE: f32 = 2.0;

pub fn handle_air_supply(
    entity: &mut Entity,
    before: i32,
    place: &Place,
    effects: &mut Vec<Effect>,
) {
    if !super::lives_in_water(entity) || super::breathes_air(entity) {
        return;
    }
    let alive = !entity.removed && health(&entity.data) > 0.0;
    if !alive || entity.in_water() {
        entity.data.set_air(WATER_AIR);
        return;
    }
    entity.data.set_air(before - 1);
    if entity.data.air() <= DROWNED_AIR {
        entity.data.set_air(0);
        hurt(
            entity,
            &DamageSource::of(DROWN.get()),
            DROWN_DAMAGE,
            place,
            effects,
        );
    }
}
