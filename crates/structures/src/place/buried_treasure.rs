use calcite_data::{BlockState, Direction};
use calcite_worldgen::HeightmapKind;
use calcite_worldgen::template::TemplateLevel;

use crate::geometry::BoundingBox;
use crate::piece::Piece;
use crate::place::Placing;
use crate::place::builder::UPDATE_ALL;
use crate::place::frame::Frame;
use crate::place::tuning::placement;
use calcite_worldgen::{block, state};

fn is_floor(state: BlockState) -> bool {
    let block = state.block();
    block == block!("minecraft:sandstone")
        || block == block!("minecraft:stone")
        || block == block!("minecraft:andesite")
        || block == block!("minecraft:granite")
        || block == block!("minecraft:diorite")
}

fn is_liquid(state: BlockState) -> bool {
    let block = state.block();
    block == block!("minecraft:water") || block == block!("minecraft:lava")
}

fn open(state: BlockState) -> bool {
    state.is_air() || is_liquid(state)
}

pub fn post_process<L: TemplateLevel>(piece: &mut Piece, placing: &mut Placing<L>) {
    let [x, z] = [piece.bb.min_x, piece.bb.min_z];
    let mut pos = [
        x,
        placing.level.height(HeightmapKind::OceanFloorWg, x, z),
        z,
    ];
    while pos[1] > placing.level.min_y() {
        let current = placing.level.block(pos);
        let below = placing.level.block([pos[0], pos[1] - 1, pos[2]]);
        if is_floor(below) {
            let soft = if open(current) {
                state!("minecraft:sand")
            } else {
                current
            };
            for direction in Direction::ALL {
                let relative = direction.relative(pos);
                if !open(placing.level.block(relative)) {
                    continue;
                }
                let below_relative =
                    placing
                        .level
                        .block([relative[0], relative[1] - 1, relative[2]]);
                let state = if open(below_relative) && direction != Direction::Up {
                    below
                } else {
                    soft
                };
                placing.set_block(relative, state, UPDATE_ALL);
            }
            piece.bb = BoundingBox::at(pos);
            let mut builder = placing.builder(Frame::new(piece.bb, piece.orientation));
            builder.chest_at(pos, &placement().loot.buried_treasure, None);
            return;
        }
        pos[1] -= 1;
    }
}
