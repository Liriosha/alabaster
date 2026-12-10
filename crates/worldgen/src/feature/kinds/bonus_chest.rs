use calcite_data::Direction;
use calcite_physics::{CollisionContext, collision_shape};
use calcite_random::{RandomSource, shuffle};

use crate::chunk::HeightmapKind;
use crate::feature::level::{Blocks, FeatureLevel, LevelReader};
use crate::feature::survive::can_survive;
use crate::state;

const LOOT_TABLE: &str = "minecraft:chests/spawn_bonus_chest";
const UPDATE_CLIENTS: u32 = 2;
const HORIZONTAL: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];
static EMPTY_CONTEXT: CollisionContext = CollisionContext::Empty { fluids: false };

fn has_no_collision<L: LevelReader>(level: &L, pos: [i32; 3]) -> bool {
    collision_shape(level.block(pos), &Blocks(level), pos, &EMPTY_CONTEXT).is_empty()
}

fn shuffled_column(min: i32, random: &mut impl RandomSource) -> Vec<i32> {
    let mut values: Vec<i32> = (min..min + 16).collect();
    shuffle(&mut values, random);
    values
}

pub fn place<L: FeatureLevel>(level: &mut L, random: &mut L::Random, [x, _, z]: [i32; 3]) -> bool {
    let xs = shuffled_column(x & !15, random);
    let zs = shuffled_column(z & !15, random);
    for &column_x in &xs {
        for &column_z in &zs {
            let chest = [
                column_x,
                level.height(HeightmapKind::MotionBlockingNoLeaves, column_x, column_z),
                column_z,
            ];
            if level.is_empty_block(chest) || has_no_collision(level, chest) {
                place_chest(level, random, chest);
                return true;
            }
        }
    }
    false
}

fn place_chest<L: FeatureLevel>(level: &mut L, random: &mut L::Random, chest: [i32; 3]) {
    level.set_block(random, chest, state!("minecraft:chest"), UPDATE_CLIENTS);
    level.set_loot_table(chest, LOOT_TABLE, &mut || random.next_long());
    let torch = state!("minecraft:torch");
    for direction in HORIZONTAL {
        let pos = direction.relative(chest);
        if can_survive(torch, &*level, pos) {
            level.set_block(random, pos, torch, UPDATE_CLIENTS);
        }
    }
}
