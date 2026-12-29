use super::super::falling::{RiderFall, fall_damage_of, play_block_fall_sound};
use super::super::hurt::{Place, hurt};
use super::super::state;
use super::steps::land_sound;
use crate::game::entities::data::SILENT;
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;
use crate::game::fall_rules::Impact;
use crate::game::play::DamageSource;

const LLAMA_HURT_DISTANCE: f64 = 6.0;

fn llama_fall_damage(
    entity: &mut Entity,
    impact: &Impact,
    place: &Place,
    effects: &mut Vec<Effect>,
) -> bool {
    let damage = fall_damage_of(entity, impact);
    if damage <= 0 {
        return false;
    }
    if impact.distance >= LLAMA_HURT_DISTANCE {
        hurt(
            entity,
            &DamageSource::of(impact.source),
            damage as f32,
            place,
            effects,
        );
        for rider in entity.passengers.clone() {
            effects.push(Effect::RiderFall(Box::new(RiderFall {
                rider,
                impact: *impact,
            })));
        }
    }
    play_block_fall_sound(entity, place, effects);
    true
}

pub fn cause_fall_damage(
    entity: &mut Entity,
    impact: &Impact,
    place: &Place,
    effects: &mut Vec<Effect>,
) -> bool {
    if super::breed_of(entity).llama() {
        return llama_fall_damage(entity, impact, place, effects);
    }
    if let Some(sound) =
        land_sound(entity, impact.distance).filter(|_| !entity.data.boolean(SILENT))
    {
        let source = state(entity).expect("horses are mobs").sound_source();
        effects.push(Effect::Sound(sound, source));
    }
    let damage = fall_damage_of(entity, impact);
    if damage <= 0 {
        return false;
    }
    hurt(
        entity,
        &DamageSource::of(impact.source),
        damage as f32,
        place,
        effects,
    );
    for rider in entity.passengers.clone() {
        effects.push(Effect::RiderFall(Box::new(RiderFall {
            rider,
            impact: *impact,
        })));
    }
    play_block_fall_sound(entity, place, effects);
    true
}
