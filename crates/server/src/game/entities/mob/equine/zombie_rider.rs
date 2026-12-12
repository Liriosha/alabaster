use calcite_data::entity_type_id;
use calcite_items::EquipmentSlot;
use calcite_random::RandomSource;

use super::super::mob_mut;
use super::super::spawn::{Circumstances, Jockey, SpawnHost, SpawnReason, finalize_spawn_in};
use crate::game::entities::default_stack;
use crate::game::entities::entity::Entity;

const ZOMBIE: &str = "minecraft:zombie";
const IRON_SPEAR: &str = "minecraft:iron_spear";
pub const FRESH_STEED_VIEW: [f32; 2] = [0.0, 0.0];

pub fn seat_rider(
    horse: &Entity,
    spawn: &Circumstances,
    random: &mut impl RandomSource,
    host: &mut dyn SpawnHost,
) {
    if spawn.reason != SpawnReason::Natural {
        return;
    }
    let Some(mut rider) = entity_type_id(ZOMBIE).and_then(|kind| host.create(kind)) else {
        return;
    };
    rider.body.rotation = [horse.body.rotation[0], 0.0];
    rider.snap_to(horse.body.position);
    finalize_spawn_in(&mut rider, spawn, random, &mut None, host);
    mob_mut(&mut rider.behavior)
        .equipment
        .set(EquipmentSlot::MainHand, default_stack(IRON_SPEAR));
    rider.body.rotation = FRESH_STEED_VIEW;
    let left = host.dismount().map(Box::new);
    host.mount(Jockey::Rider {
        rider: Box::new(rider),
        left,
    });
}
