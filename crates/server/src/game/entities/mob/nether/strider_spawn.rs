use calcite_data::entity_type_id;
use calcite_items::EquipmentSlot;
use calcite_random::RandomSource;

use super::super::interact::stack_of;
use super::super::spawn::{
    Circumstances, Jockey, SpawnGroup, SpawnHost, SpawnReason, finalize_spawn_in,
};
use super::super::wearing::set_item_slot;
use super::super::{mob_mut, state_mut};
use super::strider::STRIDER;
use crate::game::entities::dismount::{Alighting, Dismounted, can_dismount_to};
use crate::game::entities::entity::Entity;
use crate::physics::block_floor_height;
use crate::world::World;

const ZOMBIFIED_PIGLIN: &str = "minecraft:zombified_piglin";
const PIGLIN_JOCKEY_ONE_IN: i32 = 30;
const STRIDER_JOCKEY_ONE_IN: i32 = 10;
const BABY_ODDS: f32 = 0.05;
const JOCKEY_AGE: i32 = -24000;
const HERD_BABY_CHANCE: f32 = 0.5;
const JOCKEY_BABY_CHANCE: f32 = 0.0;
const WARPED_FUNGUS_ON_A_STICK: &str = "minecraft:warped_fungus_on_a_stick";
const SADDLE: &str = "minecraft:saddle";
const ESCAPE_TURNS: [f32; 5] = [0.0, -22.5, 22.5, -45.0, 45.0];
const DISMOUNT_DEPTH: f64 = 0.5;

pub fn finalize(
    entity: &mut Entity,
    spawn: &Circumstances,
    random: &mut impl RandomSource,
    group: &mut Option<SpawnGroup>,
    host: &mut dyn SpawnHost,
) {
    if mob_mut(&mut entity.behavior).baby() {
        return;
    }
    let jockey = Circumstances {
        reason: SpawnReason::Jockey,
        ..*spawn
    };
    let baby_chance =
        if random.next_int_bounded(PIGLIN_JOCKEY_ONE_IN) == 0 && spawn.spot.spawning_monsters {
            ride_piglin(entity, &jockey, random, host);
            JOCKEY_BABY_CHANCE
        } else if random.next_int_bounded(STRIDER_JOCKEY_ONE_IN) == 0 {
            ride_baby(entity, &jockey, random, host);
            JOCKEY_BABY_CHANCE
        } else {
            HERD_BABY_CHANCE
        };
    *group = Some(SpawnGroup::Ageable {
        size: 0,
        babies: true,
        baby_chance,
    });
}

fn rider(entity: &Entity, name: &str, host: &mut dyn SpawnHost) -> Option<Entity> {
    let mut rider = entity_type_id(name).and_then(|kind| host.create(kind))?;
    rider.body.rotation = [entity.body.rotation[0], 0.0];
    rider.snap_to(entity.body.position);
    Some(rider)
}

fn ride_piglin(
    entity: &mut Entity,
    spawn: &Circumstances,
    random: &mut impl RandomSource,
    host: &mut dyn SpawnHost,
) {
    let Some(mut piglin) = rider(entity, ZOMBIFIED_PIGLIN, host) else {
        return;
    };
    let baby = random.next_float() < BABY_ODDS;
    finalize_spawn_in(
        &mut piglin,
        spawn,
        random,
        &mut Some(SpawnGroup::Zombie {
            baby,
            jockey: false,
        }),
        host,
    );
    let mut effects = Vec::new();
    set_item_slot(
        &mut piglin,
        EquipmentSlot::MainHand,
        Some(stack_of(WARPED_FUNGUS_ON_A_STICK)),
        &mut effects,
    );
    host.mount(Jockey::Rider {
        rider: Box::new(piglin),
        left: None,
    });
    set_item_slot(
        entity,
        EquipmentSlot::Saddle,
        Some(stack_of(SADDLE)),
        &mut effects,
    );
    if let Some(mob) = state_mut(entity) {
        mob.equipment.set_guaranteed_drop(EquipmentSlot::Saddle);
    }
}

fn ride_baby(
    entity: &Entity,
    spawn: &Circumstances,
    random: &mut impl RandomSource,
    host: &mut dyn SpawnHost,
) {
    let Some(mut baby) = rider(entity, STRIDER, host) else {
        return;
    };
    let Entity { behavior, data, .. } = &mut baby;
    if let Some(ageable) = mob_mut(behavior).kind.ageable_mut() {
        ageable.set_age(data, JOCKEY_AGE);
    }
    finalize_spawn_in(&mut baby, spawn, random, &mut None, host);
    host.mount(Jockey::Rider {
        rider: Box::new(baby),
        left: None,
    });
}

fn escape_blocks(vehicle: &Entity, rider_width: f64, rider_yaw: f32) -> Vec<[i32; 3]> {
    let width = f64::from(vehicle.size().width);
    let area = vehicle.bounding_box();
    let (top, bottom) = (area.max[1], area.min[1] - DISMOUNT_DEPTH);
    let mut blocks: Vec<[i32; 3]> = Vec::new();
    for turn in ESCAPE_TURNS {
        let [dx, _, dz] =
            crate::game::entities::boat::escape_vector(width, rider_width, rider_yaw + turn);
        let [x, z] = [vehicle.body.position[0] + dx, vehicle.body.position[2] + dz];
        let mut block = [x.floor() as i32, top.floor() as i32, z.floor() as i32];
        let mut y = top;
        while y > bottom {
            if !blocks.contains(&block) {
                blocks.push(block);
            }
            block[1] -= 1;
            y -= 1.0;
        }
    }
    blocks
}

pub fn dismount_location<P: Copy>(
    world: &World,
    level: usize,
    vehicle: &Entity,
    rider: &Alighting<P>,
) -> Dismounted<P> {
    for block in escape_blocks(vehicle, f64::from(rider.size.width), rider.yaw) {
        if world.block_state(level, block).fluid().is_lava() {
            continue;
        }
        let floor = block_floor_height(world, level, block);
        if floor.is_infinite() || floor >= 1.0 {
            continue;
        }
        let location = [
            f64::from(block[0]) + 0.5,
            f64::from(block[1]) + floor,
            f64::from(block[2]) + 0.5,
        ];
        for &(pose, size) in rider.poses {
            if can_dismount_to(world, level, &rider.context, size.area(location)) {
                return Dismounted {
                    position: location,
                    pose: Some(pose),
                };
            }
        }
    }
    let [x, _, z] = vehicle.body.position;
    Dismounted {
        position: [x, vehicle.bounding_box().max[1], z],
        pose: None,
    }
}
