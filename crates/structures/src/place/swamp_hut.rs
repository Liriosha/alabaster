use calcite_worldgen::template::TemplateLevel;

use crate::legacy::{CAT, WITCH};
use crate::piece::Piece;
use crate::place::Placing;
use crate::place::builder::Builder;
use crate::place::frame::Frame;
use crate::place::mobs::spawn_mob;
use crate::place::scattered::{data, update_average_ground_height};
use calcite_worldgen::state;
use calcite_worldgen::template::Spawning;
use calcite_worldgen::template::states::with;

pub fn post_process<L: TemplateLevel>(piece: &mut Piece, placing: &mut Placing<L>) {
    if !update_average_ground_height(piece, &*placing.level, &placing.chunk_bb, 0) {
        return;
    }
    let frame = Frame::new(piece.bb, piece.orientation);
    let (_, scattered) = data(piece);
    let mut b = Builder::new(
        &mut *placing.level,
        &mut *placing.random,
        placing.chunk_bb,
        frame,
    );
    let planks = state!("minecraft:spruce_planks");
    for (from, to) in [
        ([1, 1, 1], [5, 1, 7]),
        ([1, 4, 2], [5, 4, 7]),
        ([2, 1, 0], [4, 1, 0]),
        ([2, 2, 2], [3, 3, 2]),
        ([1, 2, 3], [1, 3, 6]),
        ([5, 2, 3], [5, 3, 6]),
        ([2, 2, 7], [4, 3, 7]),
    ] {
        b.fill_with(from, to, planks);
    }
    let log = state!("minecraft:oak_log");
    for [x, z] in [[1, 2], [5, 2], [1, 7], [5, 7]] {
        b.fill_with([x, 0, z], [x, 3, z], log);
    }
    let fence = state!("minecraft:oak_fence");
    b.place(fence, 2, 3, 2);
    b.place(fence, 3, 3, 7);
    b.place(calcite_data::BlockState::AIR, 1, 3, 4);
    b.place(calcite_data::BlockState::AIR, 5, 3, 4);
    b.place(calcite_data::BlockState::AIR, 5, 3, 5);
    b.place(state!("minecraft:potted_red_mushroom"), 1, 3, 5);
    b.place(state!("minecraft:crafting_table"), 3, 2, 6);
    b.place(state!("minecraft:cauldron"), 4, 2, 6);
    b.place(fence, 1, 2, 1);
    b.place(fence, 5, 2, 1);
    let stairs = |facing: &str| with(state!("minecraft:spruce_stairs"), "facing", facing);
    let [north, east, west, south] = [
        stairs("north"),
        stairs("east"),
        stairs("west"),
        stairs("south"),
    ];
    b.fill_with([0, 4, 1], [6, 4, 1], north);
    b.fill_with([0, 4, 2], [0, 4, 7], east);
    b.fill_with([6, 4, 2], [6, 4, 7], west);
    b.fill_with([0, 4, 8], [6, 4, 8], south);
    b.place(with(north, "shape", "outer_right"), 0, 4, 1);
    b.place(with(north, "shape", "outer_left"), 6, 4, 1);
    b.place(with(south, "shape", "outer_left"), 0, 4, 8);
    b.place(with(south, "shape", "outer_right"), 6, 4, 8);
    for z in [2, 7] {
        for x in [1, 5] {
            b.fill_column_down(log, x, -1, z);
        }
    }
    for (flag, kind) in [(WITCH, "minecraft:witch"), (CAT, "minecraft:cat")] {
        if scattered.placed[flag] {
            continue;
        }
        let pos = b.pos(2, 2, 5);
        if b.chunk.is_inside(pos) {
            scattered.placed[flag] = true;
            let mut spawning = Spawning {
                entities: &mut *placing.entities,
                finalize: placing.finalize,
            };
            spawn_mob(
                (&mut *b.level, &mut *b.random),
                &mut spawning,
                kind,
                pos,
                true,
            );
        }
    }
}
