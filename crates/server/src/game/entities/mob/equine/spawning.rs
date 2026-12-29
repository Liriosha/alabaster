use calcite_data::attribute_ids::{JUMP_STRENGTH, MAX_HEALTH, MOVEMENT_SPEED};
use calcite_data::entity_data_ids::HORSE_DATA_ID_TYPE_VARIANT;
use calcite_protocol::play::EntityValue;
use calcite_random::RandomSource;

use super::super::mob_mut;
use super::super::spawn::{Circumstances, SpawnGroup, SpawnHost, finalize_mob};
use super::coat::{COATS, MARKINGS, variant_and_markings};
use super::{Breed, breed_of, stats};
use crate::game::entities::entity::Entity;

const BABY_START_AGE: i32 = -24000;
const BABY_CHANCE: f32 = 0.05;
const GROUP_BABY_CHANCE: f32 = 0.2;

fn randomize_attributes(entity: &mut Entity, random: &mut impl RandomSource) {
    let attributes = &mut mob_mut(&mut entity.behavior).living.attributes;
    attributes.set_base(
        MAX_HEALTH,
        f64::from(stats::max_health(|bound| random.next_int_bounded(bound))),
    );
    attributes.set_base(MOVEMENT_SPEED, stats::speed(|| random.next_double()));
    attributes.set_base(JUMP_STRENGTH, stats::jump_strength(|| random.next_double()));
}

fn age_in_herd(entity: &mut Entity, random: &mut impl RandomSource, size: &mut i32) {
    if *size > 0
        && random.next_float() <= BABY_CHANCE
        && let Some(ageable) = mob_mut(&mut entity.behavior).kind.ageable_mut()
    {
        ageable.set_age(&mut entity.data, BABY_START_AGE);
    }
    *size += 1;
}

fn age_in_group(
    entity: &mut Entity,
    random: &mut impl RandomSource,
    group: &mut Option<SpawnGroup>,
) {
    let ageable = mob_mut(&mut entity.behavior).kind.ageable_mut();
    if let Some(ageable) = ageable
        && let SpawnGroup::Ageable {
            size,
            babies,
            baby_chance,
        } = group.get_or_insert(SpawnGroup::Ageable {
            size: 0,
            babies: true,
            baby_chance: GROUP_BABY_CHANCE,
        })
    {
        if *babies && *size > 0 && random.next_float() <= *baby_chance {
            ageable.set_age(&mut entity.data, BABY_START_AGE);
        }
        *size += 1;
    }
}

fn set_base(entity: &mut Entity, attribute: usize, value: f64) {
    mob_mut(&mut entity.behavior)
        .living
        .attributes
        .set_base(attribute, value);
}

pub fn finalize(
    entity: &mut Entity,
    spawn: &Circumstances,
    random: &mut impl RandomSource,
    group: &mut Option<SpawnGroup>,
    host: &mut dyn SpawnHost,
) {
    match breed_of(entity) {
        Breed::Horse => {
            let (variant, mut size) = match group {
                Some(SpawnGroup::Herd { variant, size }) => (*variant, *size),
                _ => (random.next_int_bounded(COATS.len() as i32), 0),
            };
            let markings = random.next_int_bounded(MARKINGS);
            entity.data.set(
                HORSE_DATA_ID_TYPE_VARIANT,
                EntityValue::Int(variant_and_markings(variant, markings)),
            );
            randomize_attributes(entity, random);
            age_in_herd(entity, random, &mut size);
            *group = Some(SpawnGroup::Herd { variant, size });
        }
        Breed::Donkey | Breed::Mule => {
            let health = stats::max_health(|bound| random.next_int_bounded(bound));
            mob_mut(&mut entity.behavior)
                .living
                .attributes
                .set_base(MAX_HEALTH, f64::from(health));
            age_in_group(entity, random, group);
        }
        Breed::Skeleton => {
            set_base(
                entity,
                JUMP_STRENGTH,
                stats::jump_strength(|| random.next_double()),
            );
            age_in_group(entity, random, group);
        }
        Breed::Llama | Breed::TraderLlama => super::llama::finalize(entity, random, group),
        Breed::Camel | Breed::CamelHusk => {
            super::camel::finalize(entity, spawn.spot.game_time);
            age_in_group(entity, random, group);
        }
        Breed::Zombie => {
            super::zombie_rider::seat_rider(entity, spawn, random, host);
            set_base(
                entity,
                JUMP_STRENGTH,
                stats::zombie_jump_strength(|| random.next_double()),
            );
            set_base(
                entity,
                MOVEMENT_SPEED,
                stats::zombie_speed(|| random.next_double()),
            );
            age_in_group(entity, random, group);
        }
    }
    finalize_mob(entity, random);
}
