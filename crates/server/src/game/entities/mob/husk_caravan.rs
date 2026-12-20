use calcite_data::entity_type_id;
use calcite_items::EquipmentSlot;
use calcite_random::RandomSource;

use super::equine::{CAMEL_HUSK, FRESH_STEED_VIEW};
use super::mob_mut;
use super::spawn::{Circumstances, Jockey, SpawnHost, SpawnReason, finalize_spawn_in};
use crate::game::entities::default_stack;
use crate::game::entities::entity::Entity;

const PARCHED: &str = "minecraft:parched";
const IRON_SPEAR: &str = "minecraft:iron_spear";
const CARAVAN_CHANCE: f32 = 0.1;

pub fn ride_camel_husk(
    husk: &mut Entity,
    spawn: &Circumstances,
    random: &mut impl RandomSource,
    host: &mut dyn SpawnHost,
) {
    if spawn.reason != SpawnReason::Natural
        || !spawn.spot.camel_husk_room
        || random.next_float() >= CARAVAN_CHANCE
    {
        return;
    }
    mob_mut(&mut husk.behavior)
        .equipment
        .set(EquipmentSlot::MainHand, default_stack(IRON_SPEAR));
    let Some(mut mount) = entity_type_id(CAMEL_HUSK).and_then(|kind| host.create(kind)) else {
        return;
    };
    mount.snap_to(husk.body.position);
    finalize_spawn_in(&mut mount, spawn, random, &mut None, host);
    husk.body.rotation = FRESH_STEED_VIEW;
    let Some(mut behind) = entity_type_id(PARCHED).and_then(|kind| host.create(kind)) else {
        return;
    };
    behind.snap_to(husk.body.position);
    finalize_spawn_in(&mut behind, spawn, random, &mut None, host);
    behind.body.rotation = FRESH_STEED_VIEW;
    let left = host.dismount().map(Box::new);
    host.mount(Jockey::Caravan {
        left,
        mount: Box::new(mount),
        behind: Box::new(behind),
    });
}
