use std::sync::OnceLock;

use calcite_data::{Block, BlockState, Direction};
use calcite_random::RandomSource;

use crate::feature::level::FeatureLevel;
use crate::feature::traits::occludes_face;

const HORIZONTAL: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];

struct Known {
    water: Block,
    magma: BlockState,
}

fn known() -> &'static Known {
    static KNOWN: OnceLock<Known> = OnceLock::new();
    KNOWN.get_or_init(|| {
        let block =
            |name: &str| Block::from_name(name).unwrap_or_else(|| panic!("{name} is a block"));
        Known {
            water: block("minecraft:water"),
            magma: block("minecraft:magma_block").default_state(),
        }
    })
}

pub fn place<L: FeatureLevel>(
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
    search: i32,
    radius: i32,
    probability: f32,
) -> bool {
    let Some(floor) = floor(region, origin, search) else {
        return false;
    };
    let magma = known().magma;
    let mut placed = 0;
    for z in origin[2] - radius..=origin[2] + radius {
        for y in floor - radius..=floor + radius {
            for x in origin[0] - radius..=origin[0] + radius {
                if random.next_float() < probability && is_valid(region, [x, y, z]) {
                    region.set_block(random, [x, y, z], magma, 2);
                    placed += 1;
                }
            }
        }
    }
    placed > 0
}

fn floor<L: FeatureLevel>(region: &L, [x, y, z]: [i32; 3], search: i32) -> Option<i32> {
    let water = known().water;
    let inside = |y: i32| region.block([x, y, z]).block() == water;
    if !inside(y) {
        return None;
    }
    let mut floor_y = y;
    let mut step = 1;
    while step < search && inside(floor_y) {
        floor_y -= 1;
        step += 1;
    }
    (!inside(floor_y)).then_some(floor_y)
}

fn is_valid<L: FeatureLevel>(region: &L, [x, y, z]: [i32; 3]) -> bool {
    let state = region.block([x, y, z]);
    if state.block() == known().water || state.is_air() {
        return false;
    }
    if visible(region, [x, y - 1, z], Direction::Up) {
        return false;
    }
    !HORIZONTAL
        .iter()
        .any(|&direction| visible(region, direction.relative([x, y, z]), direction.opposite()))
}

fn visible<L: FeatureLevel>(region: &L, position: [i32; 3], covered: Direction) -> bool {
    !occludes_face(region.block(position), covered)
}
