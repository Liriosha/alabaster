use calcite_data::{BlockState, Direction};
use calcite_physics::SupportType;
use calcite_random::RandomSource;

use crate::chunk::HeightmapKind;
use crate::feature::blocks::{block, offset, tag, with};
use crate::feature::defs::{PredicateDef, ProviderDef, StateId};
use crate::feature::level::FeatureLevel;

const UPDATE_ALL: u32 = 3;
const UPDATE_CLIENTS: u32 = 2;
const PILE_FLAGS: u32 = 260;

fn bamboo(leaves: &str, stage: &str) -> BlockState {
    let trunk = with(
        with(block("minecraft:bamboo").default_state(), "age", "1"),
        "leaves",
        leaves,
    );
    with(trunk, "stage", stage)
}

pub fn place_bamboo<L: FeatureLevel>(
    probability: f32,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    if !region.is_empty_block(origin) {
        return false;
    }
    if tag("minecraft:supports_bamboo").contains(region.block(offset(origin, 0, -1, 0)).block()) {
        let height = random.next_int_bounded(12) + 5;
        if random.next_float() < probability {
            let radius = random.next_int_bounded(4) + 1;
            let replaceable = tag("minecraft:beneath_bamboo_podzol_replaceable");
            let podzol = block("minecraft:podzol").default_state();
            for x in origin[0] - radius..=origin[0] + radius {
                for z in origin[2] - radius..=origin[2] + radius {
                    let (dx, dz) = (x - origin[0], z - origin[2]);
                    if dx * dx + dz * dz <= radius * radius {
                        let ground = [x, region.height(HeightmapKind::WorldSurface, x, z) - 1, z];
                        if replaceable.contains(region.block(ground).block()) {
                            region.set_block(random, ground, podzol, UPDATE_CLIENTS);
                        }
                    }
                }
            }
        }
        let mut position = origin;
        let mut placed = 0;
        while placed < height && region.is_empty_block(position) {
            region.set_block(random, position, bamboo("none", "0"), UPDATE_CLIENTS);
            position = offset(position, 0, 1, 0);
            placed += 1;
        }
        if position[1] - origin[1] >= 3 {
            region.set_block(random, position, bamboo("large", "1"), UPDATE_CLIENTS);
            region.set_block(
                random,
                offset(position, 0, -1, 0),
                bamboo("large", "0"),
                UPDATE_CLIENTS,
            );
            region.set_block(
                random,
                offset(position, 0, -2, 0),
                bamboo("small", "0"),
                UPDATE_CLIENTS,
            );
        }
    }
    true
}

pub fn place_pile<L: FeatureLevel>(
    provider: &ProviderDef,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    if origin[1] < region.min_y() + 5 {
        return false;
    }
    let x_radius = 2 + random.next_int_bounded(2);
    let z_radius = 2 + random.next_int_bounded(2);
    for z in -z_radius..=z_radius {
        for y in 0..=1 {
            for x in -x_radius..=x_radius {
                let position = offset(origin, x, y, z);
                let distance = (x * x + z * z) as f32;
                let near = distance <= random.next_float() * 10.0 - random.next_float() * 6.0;
                if near || f64::from(random.next_float()) < 0.031 {
                    try_pile_block(provider, region, random, position);
                }
            }
        }
    }
    true
}

fn try_pile_block<L: FeatureLevel>(
    provider: &ProviderDef,
    region: &mut L,
    random: &mut L::Random,
    position: [i32; 3],
) {
    if !region.is_empty_block(position) {
        return;
    }
    let below = offset(position, 0, -1, 0);
    let ground = region.block(below);
    let supported = if ground.block() == block("minecraft:dirt_path") {
        random.next_boolean()
    } else {
        region.face_sturdy(ground, below, Direction::Up, SupportType::Full)
    };
    if supported {
        let state = provider.state(region, random, position);
        region.set_block(random, position, state, PILE_FLAGS);
    }
}

pub fn place_blob<L: FeatureLevel>(
    state: StateId,
    can_place_on: &PredicateDef,
    region: &mut L,
    random: &mut L::Random,
    mut origin: [i32; 3],
) -> bool {
    while origin[1] > region.min_y() + 3 && !can_place_on.test(region, offset(origin, 0, -1, 0)) {
        origin = offset(origin, 0, -1, 0);
    }
    if origin[1] <= region.min_y() + 3 {
        return false;
    }
    for _ in 0..3 {
        let x_radius = random.next_int_bounded(2);
        let y_radius = random.next_int_bounded(2);
        let z_radius = random.next_int_bounded(2);
        let reach = (x_radius + y_radius + z_radius) as f32 * 0.333 + 0.5;
        let limit = f64::from(reach * reach);
        for z in -z_radius..=z_radius {
            for y in -y_radius..=y_radius {
                for x in -x_radius..=x_radius {
                    if f64::from(x * x + y * y + z * z) <= limit {
                        region.set_block(random, offset(origin, x, y, z), state.get(), UPDATE_ALL);
                    }
                }
            }
        }
        let dx = -1 + random.next_int_bounded(2);
        let dy = -random.next_int_bounded(2);
        let dz = -1 + random.next_int_bounded(2);
        origin = offset(origin, dx, dy, dz);
    }
    true
}
