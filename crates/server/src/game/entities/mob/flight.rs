use crate::game::entities::entity::Entity;
use crate::game::play::body::{Physique, Place};

const FLUID_SPEED: f32 = 0.02;
const WATER_DRAG: f64 = 0.8_f32 as f64;
const LAVA_DRAG: f64 = 0.5;
const AIR_DRAG: f64 = 0.91_f32 as f64;

pub fn travel_flying(
    entity: &mut Entity,
    place: &Place,
    physique: &Physique,
    input: [f32; 3],
    air_speed: f32,
) {
    travel_flying_at(
        entity,
        place,
        physique,
        input,
        [FLUID_SPEED, FLUID_SPEED, air_speed],
    );
}

pub fn travel_flying_at(
    entity: &mut Entity,
    place: &Place,
    physique: &Physique,
    input: [f32; 3],
    [water_speed, lava_speed, air_speed]: [f32; 3],
) {
    let (speed, drag) = if entity.in_water() {
        (water_speed, WATER_DRAG)
    } else if entity.in_lava() {
        (lava_speed, LAVA_DRAG)
    } else {
        (air_speed, AIR_DRAG)
    };
    let body = &mut entity.body;
    body.move_relative(speed, input);
    let delta = body.delta;
    body.move_by(place, physique, delta);
    body.delta = body.delta.map(|axis| axis * drag);
}
