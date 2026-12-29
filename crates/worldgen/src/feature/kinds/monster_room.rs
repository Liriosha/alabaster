use std::sync::OnceLock;

use calcite_data::{Block, BlockState, Direction};
use calcite_random::RandomSource;

use crate::feature::level::FeatureLevel;
use crate::feature::traits::is_solid;
use crate::tags::BlockTag;

const HORIZONTAL: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];
const MOBS: [&str; 4] = [
    "minecraft:skeleton",
    "minecraft:zombie",
    "minecraft:zombie",
    "minecraft:spider",
];
const LOOT_TABLE: &str = "minecraft:chests/simple_dungeon";

struct Known {
    cannot_replace: BlockTag,
    cave_air: BlockState,
    mossy_cobblestone: BlockState,
    cobblestone: BlockState,
    chest: BlockState,
    spawner: BlockState,
}

fn known() -> &'static Known {
    static KNOWN: OnceLock<Known> = OnceLock::new();
    KNOWN.get_or_init(|| {
        let state = |name: &str| {
            Block::from_name(name)
                .unwrap_or_else(|| panic!("{name} is a block"))
                .default_state()
        };
        Known {
            cannot_replace: BlockTag::load("minecraft:features_cannot_replace"),
            cave_air: state("minecraft:cave_air"),
            mossy_cobblestone: state("minecraft:mossy_cobblestone"),
            cobblestone: state("minecraft:cobblestone"),
            chest: state("minecraft:chest"),
            spawner: state("minecraft:spawner"),
        }
    })
}

pub fn place<L: FeatureLevel>(region: &mut L, random: &mut L::Random, origin: [i32; 3]) -> bool {
    let known = known();
    let replaceable = |state: BlockState| !known.cannot_replace.contains(state.block());
    let at = |dx: i32, dy: i32, dz: i32| [origin[0] + dx, origin[1] + dy, origin[2] + dz];
    let x_radius = random.next_int_bounded(2) + 2;
    let (min_x, max_x) = (-x_radius - 1, x_radius + 1);
    let z_radius = random.next_int_bounded(2) + 2;
    let (min_z, max_z) = (-z_radius - 1, z_radius + 1);
    let mut holes = 0;
    for dx in min_x..=max_x {
        for dy in -1..=4 {
            for dz in min_z..=max_z {
                let position = at(dx, dy, dz);
                let solid = is_solid(region.block(position));
                if (dy == -1 || dy == 4) && !solid {
                    return false;
                }
                let wall = dx == min_x || dx == max_x || dz == min_z || dz == max_z;
                if wall
                    && dy == 0
                    && region.is_empty_block(position)
                    && region.is_empty_block(at(dx, dy + 1, dz))
                {
                    holes += 1;
                }
            }
        }
    }
    if !(1..=5).contains(&holes) {
        return false;
    }
    for dx in min_x..=max_x {
        for dy in (-1..=3).rev() {
            for dz in min_z..=max_z {
                let position = at(dx, dy, dz);
                let state = region.block(position);
                let block = state.block();
                if dx == min_x || dy == -1 || dz == min_z || dx == max_x || dz == max_z {
                    if position[1] >= region.min_y() && !is_solid(region.block(at(dx, dy - 1, dz)))
                    {
                        region.set_block(random, position, known.cave_air, 2);
                    } else if is_solid(state) && block != known.chest.block() {
                        let wall = if dy == -1 && random.next_int_bounded(4) != 0 {
                            known.mossy_cobblestone
                        } else {
                            known.cobblestone
                        };
                        region.safe_set_block(random, position, wall, replaceable);
                    }
                } else if block != known.chest.block() && block != known.spawner.block() {
                    region.safe_set_block(random, position, known.cave_air, replaceable);
                }
            }
        }
    }
    for _ in 0..2 {
        for _ in 0..3 {
            let x = origin[0] + random.next_int_bounded(x_radius * 2 + 1) - x_radius;
            let z = origin[2] + random.next_int_bounded(z_radius * 2 + 1) - z_radius;
            let position = [x, origin[1], z];
            if !region.is_empty_block(position) {
                continue;
            }
            let walls = HORIZONTAL
                .iter()
                .filter(|direction| is_solid(region.block(direction.relative(position))))
                .count();
            if walls == 1 {
                let chest = reorient(region, position, known.chest);
                region.safe_set_block(random, position, chest, replaceable);
                region.set_loot_table(position, LOOT_TABLE, &mut || random.next_long());
                break;
            }
        }
    }
    region.safe_set_block(random, origin, known.spawner, replaceable);
    if !region.set_spawner_entity(random, origin, |random| {
        MOBS[random.next_int_bounded(MOBS.len() as i32) as usize]
    }) {
        let [x, y, z] = origin;
        region.log_error(format!(
            "Failed to fetch mob spawner entity at ({x}, {y}, {z})"
        ));
    }
    true
}

fn reorient<L: FeatureLevel>(region: &L, position: [i32; 3], chest: BlockState) -> BlockState {
    let mut solid_neighbor = None;
    for direction in HORIZONTAL {
        let state = region.block(direction.relative(position));
        if state.block() == chest.block() {
            return chest;
        }
        if state.is_solid_render() {
            if solid_neighbor.is_some() {
                solid_neighbor = None;
                break;
            }
            solid_neighbor = Some(direction);
        }
    }
    let facing = |direction: Direction| {
        chest
            .with_named("facing", direction.name())
            .expect("a chest faces horizontally")
    };
    if let Some(direction) = solid_neighbor {
        return facing(direction.opposite());
    }
    let mut lock = Direction::North;
    if region.block(lock.relative(position)).is_solid_render() {
        lock = lock.opposite();
    }
    if region.block(lock.relative(position)).is_solid_render() {
        lock = lock.clockwise();
    }
    if region.block(lock.relative(position)).is_solid_render() {
        lock = lock.opposite();
    }
    facing(lock)
}
