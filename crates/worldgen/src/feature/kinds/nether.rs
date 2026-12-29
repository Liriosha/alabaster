use calcite_data::{BlockState, Direction};
use calcite_random::RandomSource;

use crate::feature::blocks::{block, dist_manhattan, offset};
use crate::feature::defs::{IntDef, NeighborSpreadDef, PatchySquareDef, PillarDef};
use crate::feature::level::FeatureLevel;
use crate::feature::placement::place as place_placed;

const UPDATE_ALL: u32 = 3;
const UPDATE_CLIENTS: u32 = 2;
const CANNOT_REPLACE: [&str; 7] = [
    "minecraft:bedrock",
    "minecraft:nether_bricks",
    "minecraft:nether_brick_fence",
    "minecraft:nether_brick_stairs",
    "minecraft:nether_wart",
    "minecraft:chest",
    "minecraft:spawner",
];

pub fn manhattan_ordered(reach: [i32; 3]) -> Vec<[i32; 3]> {
    let max_depth = reach[0] + reach[1] + reach[2];
    let mut positions = Vec::new();
    for depth in 0..=max_depth {
        let max_x = reach[0].min(depth);
        for x in -max_x..=max_x {
            let max_y = reach[1].min(depth - x.abs());
            for y in -max_y..=max_y {
                let z = depth - x.abs() - y.abs();
                if z <= reach[2] {
                    positions.push([x, y, z]);
                    if z != 0 {
                        positions.push([x, y, -z]);
                    }
                }
            }
        }
    }
    positions
}

pub fn neighbor_spread<L: FeatureLevel>(
    def: &NeighborSpreadDef,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    let state = def.block.state(region, random, origin);
    region.set_block(random, origin, state, UPDATE_CLIENTS);
    let attempts = def.attempts.sample(random);
    for _ in 0..attempts {
        let dx = def.xz_offset.sample(random);
        let dy = def.y_offset.sample(random);
        let dz = def.xz_offset.sample(random);
        let position = offset(origin, dx, dy, dz);
        if !def.can_replace.test(region, position) {
            continue;
        }
        let mut neighbours = 0;
        for direction in Direction::ALL {
            if def
                .accepted
                .contains(region.block(direction.relative(position)))
            {
                neighbours += 1;
            }
            if neighbours > 1 {
                break;
            }
        }
        if neighbours == 1 {
            let state = def.block.state(region, random, position);
            region.set_block(random, position, state, UPDATE_CLIENTS);
        }
    }
    true
}

pub fn pillar<L: FeatureLevel>(
    def: &PillarDef,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    let mut position = origin;
    while def.can_replace.test(region, position)
        && random.next_float() < def.chance
        && !region.is_outside_build_height(position[1])
    {
        let state = def.block.state(region, random, position);
        region.set_block(random, position, state, UPDATE_CLIENTS);
        position = def.direction.relative(position);
    }
    position = def.direction.opposite().relative(position);
    if let Some(cap) = def.cap {
        place_placed(region, random, cap, position, None);
    }
    true
}

pub fn patchy_square<L: FeatureLevel>(
    def: &PatchySquareDef,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    let size = def.size.sample(random);
    let bound = size * size + 1;
    for dx in -size..=size {
        for dz in -size..=size {
            let probability = dx.abs() * dz.abs();
            if random.next_int_bounded(bound) >= bound - probability {
                continue;
            }
            let mut base = offset(origin, dx, 0, dz);
            let mut drop = def.max_projection;
            while def.project_through.test(region, offset(base, 0, -1, 0)) {
                base = offset(base, 0, -1, 0);
                drop -= 1;
                if drop <= 0 {
                    break;
                }
            }
            if let Some(state) = def.block.optional_state(region, random, base) {
                region.set_block(random, base, state, UPDATE_CLIENTS);
            }
        }
    }
    true
}

pub fn replace_blobs<L: FeatureLevel>(
    target: BlockState,
    state: BlockState,
    radius: &IntDef,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    let target = target.block();
    let mut center = [
        origin[0],
        origin[1].clamp(region.min_y() + 1, region.max_y()),
        origin[2],
    ];
    loop {
        if center[1] <= region.min_y() + 1 {
            return false;
        }
        if region.block(center).block() == target {
            break;
        }
        center[1] -= 1;
    }
    let reach = [
        radius.sample(random),
        radius.sample(random),
        radius.sample(random),
    ];
    let maximum = reach[0].max(reach[1].max(reach[2]));
    let mut replaced = false;
    for [dx, dy, dz] in manhattan_ordered(reach) {
        let position = offset(center, dx, dy, dz);
        if dist_manhattan(position, center) > maximum {
            break;
        }
        if region.block(position).block() == target {
            region.set_block(random, position, state, UPDATE_ALL);
            replaced = true;
        }
    }
    replaced
}

fn clear<L: FeatureLevel>(region: &L, contents: BlockState, position: [i32; 3]) -> bool {
    let state = region.block(position);
    if state.block() == contents.block()
        || CANNOT_REPLACE
            .iter()
            .any(|name| state.block() == block(name))
    {
        return false;
    }
    Direction::ALL.iter().all(|&direction| {
        let air = region.block(direction.relative(position)).is_air();
        !(air && direction != Direction::Up || !air && direction == Direction::Up)
    })
}

pub fn delta<L: FeatureLevel>(
    contents: BlockState,
    rim: BlockState,
    size: &IntDef,
    rim_size: &IntDef,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    let mut placed = false;
    let spawn_rim = random.next_double() < 0.9;
    let rim_x = if spawn_rim {
        rim_size.sample(random)
    } else {
        0
    };
    let rim_z = if spawn_rim {
        rim_size.sample(random)
    } else {
        0
    };
    let has_rim = spawn_rim && rim_x != 0 && rim_z != 0;
    let radius_x = size.sample(random);
    let radius_z = size.sample(random);
    let limit = radius_x.max(radius_z);
    for [dx, dy, dz] in manhattan_ordered([radius_x, 0, radius_z]) {
        let position = offset(origin, dx, dy, dz);
        if dist_manhattan(position, origin) > limit {
            break;
        }
        if !clear(region, contents, position) {
            continue;
        }
        if has_rim {
            placed = true;
            region.set_block(random, position, rim, UPDATE_ALL);
        }
        let shifted = offset(position, rim_x, 0, rim_z);
        if clear(region, contents, shifted) {
            placed = true;
            region.set_block(random, shifted, contents, UPDATE_ALL);
        }
    }
    placed
}
