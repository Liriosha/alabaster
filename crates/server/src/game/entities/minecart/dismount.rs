use super::state;
use crate::game::entities::dismount::{Alighting, Dismounted, can_dismount_to, offsets};
use crate::game::entities::entity::Entity;
use crate::physics::{Aabb, ceiling_from, standing_floor_height};
use crate::world::World;

const STANDING_HEIGHTS: [i32; 3] = [0, 1, -1];
const SWIMMING_HEIGHTS: [i32; 2] = [0, 1];
const QUARTER_TURN: f64 = 90.0;
const HALF_TURN: usize = 2;
const CLOCKWISE: usize = 1;
const SWIMMING_POSE: usize = 2;

pub fn dismount_location<P: Copy>(
    world: &World,
    level: usize,
    vehicle: &Entity,
    rider: &Alighting<P>,
) -> Dismounted<P> {
    let forward = motion_direction(vehicle);
    let [x, y, z] = vehicle.body.block_position();
    for (index, &(pose, size)) in rider.poses.iter().enumerate() {
        let reach = f64::from(size.width.min(1.0)) / 2.0;
        let heights: &[i32] = if index == SWIMMING_POSE {
            &SWIMMING_HEIGHTS
        } else {
            &STANDING_HEIGHTS
        };
        for &rise in heights {
            for [dx, dz] in offsets(forward) {
                let block = [x + dx, y + rise, z + dz];
                let floor = standing_floor_height(world, level, block);
                if floor.is_infinite() || floor >= 1.0 {
                    continue;
                }
                let location = [
                    f64::from(block[0]) + 0.5,
                    f64::from(block[1]) + floor,
                    f64::from(block[2]) + 0.5,
                ];
                let area = Aabb::new(
                    [location[0] - reach, location[1], location[2] - reach],
                    [
                        location[0] + reach,
                        location[1] + f64::from(size.height),
                        location[2] + reach,
                    ],
                );
                if can_dismount_to(world, level, &rider.context, area) {
                    return Dismounted {
                        position: location,
                        pose: Some(pose),
                    };
                }
            }
        }
    }
    let top = vehicle.bounding_box().max[1];
    let mut pose = None;
    let block_y = top.floor() as i32;
    for &(candidate, size) in rider.poses {
        let height = f64::from(size.height);
        let coverage = (top - f64::from(block_y) + height).ceil() as i32;
        if top + height <= ceiling_from(world, level, [x, block_y, z], coverage) {
            pose = Some(candidate);
            break;
        }
    }
    let [vx, _, vz] = vehicle.body.position;
    Dismounted {
        position: [vx, top, vz],
        pose,
    }
}

fn motion_direction(vehicle: &Entity) -> usize {
    let facing =
        (((f64::from(vehicle.body.rotation[0]) / QUARTER_TURN + 0.5).floor() as i32) & 3) as usize;
    let flipped = state(vehicle).is_some_and(|cart| cart.flipped);
    let base = if flipped {
        (facing + HALF_TURN) & 3
    } else {
        facing
    };
    (base + CLOCKWISE) & 3
}
