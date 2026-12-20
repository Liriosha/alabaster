use calcite_data::BlockState;
use calcite_random::{LegacyRandom, RandomSource};
use calcite_worldgen::template::TemplateLevel;

use crate::legacy::LegacyData;
use crate::piece::{Piece, PieceData};
use crate::place::Placing;
use crate::place::builder::Builder;
use crate::place::fortress_castle::{
    castle_entrance, corridor_stairs, corridor_t_balcony, monster_throne, stalk_room,
};
use crate::place::frame::Frame;
use crate::place::tuning::placement;
use crate::tuning::FortressPiece;
use calcite_worldgen::state;

pub fn bricks() -> BlockState {
    state!("minecraft:nether_bricks")
}

pub fn fence(sides: &str) -> BlockState {
    match sides {
        "ns" => state!("minecraft:nether_brick_fence[north=true,south=true]"),
        "we" => state!("minecraft:nether_brick_fence[west=true,east=true]"),
        "nse" => state!("minecraft:nether_brick_fence[north=true,south=true,east=true]"),
        "nsw" => state!("minecraft:nether_brick_fence[north=true,south=true,west=true]"),
        "ne" => state!("minecraft:nether_brick_fence[north=true,east=true]"),
        "nw" => state!("minecraft:nether_brick_fence[north=true,west=true]"),
        "se" => state!("minecraft:nether_brick_fence[south=true,east=true]"),
        "sw" => state!("minecraft:nether_brick_fence[south=true,west=true]"),
        "e" => state!("minecraft:nether_brick_fence[east=true]"),
        "w" => state!("minecraft:nether_brick_fence[west=true]"),
        "" => state!("minecraft:nether_brick_fence"),
        _ => panic!("no nether brick fence with sides {sides}"),
    }
}

pub fn columns_down<L: TemplateLevel>(
    b: &mut Builder<L>,
    xs: std::ops::RangeInclusive<i32>,
    zs: std::ops::RangeInclusive<i32>,
) {
    for x in xs {
        for z in zs.clone() {
            b.fill_column_down(bricks(), x, -1, z);
        }
    }
}

pub fn post_process<L: TemplateLevel>(piece: &mut Piece, placing: &mut Placing<L>) {
    let frame = Frame::new(piece.bb, piece.orientation);
    let PieceData::Legacy(LegacyData::Fortress(data)) = &mut piece.data else {
        panic!("{} is not a fortress piece", piece.kind.id());
    };
    let mut b = Builder::new(
        &mut *placing.level,
        &mut *placing.random,
        placing.chunk_bb,
        frame,
    );
    let chest = &placement().loot.nether_bridge;
    match data.piece {
        FortressPiece::BridgeCrossing => bridge_crossing(&mut b),
        FortressPiece::BridgeEndFiller => bridge_end_filler(&mut b, data.self_seed),
        FortressPiece::BridgeStraight => bridge_straight(&mut b),
        FortressPiece::CorridorStairs => corridor_stairs(&mut b),
        FortressPiece::CorridorTBalcony => corridor_t_balcony(&mut b),
        FortressPiece::CastleEntrance => castle_entrance(&mut b),
        FortressPiece::SmallCorridorCrossing => small_corridor_crossing(&mut b),
        FortressPiece::SmallCorridorLeftTurn => {
            small_corridor_turn(&mut b, true);
            if data.needs_chest && b.chunk.is_inside(b.pos(3, 2, 3)) {
                data.needs_chest = false;
                b.chest(3, 2, 3, chest);
            }
            small_corridor_roof(&mut b);
        }
        FortressPiece::SmallCorridor => small_corridor(&mut b),
        FortressPiece::SmallCorridorRightTurn => {
            small_corridor_turn(&mut b, false);
            if data.needs_chest && b.chunk.is_inside(b.pos(1, 2, 3)) {
                data.needs_chest = false;
                b.chest(1, 2, 3, chest);
            }
            small_corridor_roof(&mut b);
        }
        FortressPiece::StalkRoom => stalk_room(&mut b),
        FortressPiece::MonsterThrone => monster_throne(&mut b, &mut data.placed_spawner),
        FortressPiece::RoomCrossing => room_crossing(&mut b),
        FortressPiece::StairsRoom => stairs_room(&mut b),
    }
}

fn bridge_crossing<L: TemplateLevel>(b: &mut Builder<L>) {
    let air = BlockState::AIR;
    b.fill_with([7, 3, 0], [11, 4, 18], bricks());
    b.fill_with([0, 3, 7], [18, 4, 11], bricks());
    b.fill_with([8, 5, 0], [10, 7, 18], air);
    b.fill_with([0, 5, 8], [18, 7, 10], air);
    for [from, to] in [
        [[7, 5, 0], [7, 5, 7]],
        [[7, 5, 11], [7, 5, 18]],
        [[11, 5, 0], [11, 5, 7]],
        [[11, 5, 11], [11, 5, 18]],
        [[0, 5, 7], [7, 5, 7]],
        [[11, 5, 7], [18, 5, 7]],
        [[0, 5, 11], [7, 5, 11]],
        [[11, 5, 11], [18, 5, 11]],
        [[7, 2, 0], [11, 2, 5]],
        [[7, 2, 13], [11, 2, 18]],
        [[7, 0, 0], [11, 1, 3]],
        [[7, 0, 15], [11, 1, 18]],
    ] {
        b.fill_with(from, to, bricks());
    }
    for x in 7..=11 {
        for z in 0..=2 {
            b.fill_column_down(bricks(), x, -1, z);
            b.fill_column_down(bricks(), x, -1, 18 - z);
        }
    }
    b.fill_with([0, 2, 7], [5, 2, 11], bricks());
    b.fill_with([13, 2, 7], [18, 2, 11], bricks());
    b.fill_with([0, 0, 7], [3, 1, 11], bricks());
    b.fill_with([15, 0, 7], [18, 1, 11], bricks());
    for x in 0..=2 {
        for z in 7..=11 {
            b.fill_column_down(bricks(), x, -1, z);
            b.fill_column_down(bricks(), 18 - x, -1, z);
        }
    }
}

fn bridge_end_filler<L: TemplateLevel>(b: &mut Builder<L>, seed: i32) {
    let mut random = LegacyRandom::new(i64::from(seed));
    for x in 0..=4 {
        for y in 3..=4 {
            let z = random.next_int_bounded(8);
            b.fill_with([x, y, 0], [x, y, z], bricks());
        }
    }
    let z = random.next_int_bounded(8);
    b.fill_with([0, 5, 0], [0, 5, z], bricks());
    let z = random.next_int_bounded(8);
    b.fill_with([4, 5, 0], [4, 5, z], bricks());
    for x in 0..=4 {
        let z = random.next_int_bounded(5);
        b.fill_with([x, 2, 0], [x, 2, z], bricks());
    }
    for x in 0..=4 {
        for y in 0..=1 {
            let z = random.next_int_bounded(3);
            b.fill_with([x, y, 0], [x, y, z], bricks());
        }
    }
}

fn bridge_straight<L: TemplateLevel>(b: &mut Builder<L>) {
    b.fill_with([0, 3, 0], [4, 4, 18], bricks());
    b.fill_with([1, 5, 0], [3, 7, 18], BlockState::AIR);
    b.fill_with([0, 5, 0], [0, 5, 18], bricks());
    b.fill_with([4, 5, 0], [4, 5, 18], bricks());
    b.fill_with([0, 2, 0], [4, 2, 5], bricks());
    b.fill_with([0, 2, 13], [4, 2, 18], bricks());
    b.fill_with([0, 0, 0], [4, 1, 3], bricks());
    b.fill_with([0, 0, 15], [4, 1, 18], bricks());
    for x in 0..=4 {
        for z in 0..=2 {
            b.fill_column_down(bricks(), x, -1, z);
            b.fill_column_down(bricks(), x, -1, 18 - z);
        }
    }
    let [east, west] = [fence("nse"), fence("nsw")];
    for (state, x) in [(east, 0), (west, 4)] {
        b.fill_with([x, 1, 1], [x, 4, 1], state);
        b.fill_with([x, 3, 4], [x, 4, 4], state);
        b.fill_with([x, 3, 14], [x, 4, 14], state);
        b.fill_with([x, 1, 17], [x, 4, 17], state);
    }
}

fn corridor_base<L: TemplateLevel>(b: &mut Builder<L>) {
    b.fill_with([0, 0, 0], [4, 1, 4], bricks());
    b.fill_with([0, 2, 0], [4, 5, 4], BlockState::AIR);
}

fn small_corridor_crossing<L: TemplateLevel>(b: &mut Builder<L>) {
    corridor_base(b);
    b.fill_with([0, 2, 0], [0, 5, 0], bricks());
    b.fill_with([4, 2, 0], [4, 5, 0], bricks());
    b.fill_with([0, 2, 4], [0, 5, 4], bricks());
    b.fill_with([4, 2, 4], [4, 5, 4], bricks());
    b.fill_with([0, 6, 0], [4, 6, 4], bricks());
    columns_down(b, 0..=4, 0..=4);
}

fn small_corridor<L: TemplateLevel>(b: &mut Builder<L>) {
    corridor_base(b);
    let north_south = fence("ns");
    b.fill_with([0, 2, 0], [0, 5, 4], bricks());
    b.fill_with([4, 2, 0], [4, 5, 4], bricks());
    for x in [0, 4] {
        b.fill_with([x, 3, 1], [x, 4, 1], north_south);
        b.fill_with([x, 3, 3], [x, 4, 3], north_south);
    }
    b.fill_with([0, 6, 0], [4, 6, 4], bricks());
    columns_down(b, 0..=4, 0..=4);
}

fn small_corridor_turn<L: TemplateLevel>(b: &mut Builder<L>, left: bool) {
    corridor_base(b);
    let [west_east, north_south] = [fence("we"), fence("ns")];
    let side = if left { 4 } else { 0 };
    b.fill_with([side, 2, 0], [side, 5, 4], bricks());
    b.fill_with([side, 3, 1], [side, 4, 1], north_south);
    b.fill_with([side, 3, 3], [side, 4, 3], north_south);
    if left {
        b.fill_with([0, 2, 0], [0, 5, 0], bricks());
        b.fill_with([0, 2, 4], [3, 5, 4], bricks());
    } else {
        b.fill_with([4, 2, 0], [4, 5, 0], bricks());
        b.fill_with([1, 2, 4], [4, 5, 4], bricks());
    }
    b.fill_with([1, 3, 4], [1, 4, 4], west_east);
    b.fill_with([3, 3, 4], [3, 4, 4], west_east);
}

fn small_corridor_roof<L: TemplateLevel>(b: &mut Builder<L>) {
    b.fill_with([0, 6, 0], [4, 6, 4], bricks());
    columns_down(b, 0..=4, 0..=4);
}

fn room_crossing<L: TemplateLevel>(b: &mut Builder<L>) {
    b.fill_with([0, 0, 0], [6, 1, 6], bricks());
    b.fill_with([0, 2, 0], [6, 7, 6], BlockState::AIR);
    for [from, to] in [
        [[0, 2, 0], [1, 6, 0]],
        [[0, 2, 6], [1, 6, 6]],
        [[5, 2, 0], [6, 6, 0]],
        [[5, 2, 6], [6, 6, 6]],
        [[0, 2, 0], [0, 6, 1]],
        [[0, 2, 5], [0, 6, 6]],
        [[6, 2, 0], [6, 6, 1]],
        [[6, 2, 5], [6, 6, 6]],
    ] {
        b.fill_with(from, to, bricks());
    }
    let [west_east, north_south] = [fence("we"), fence("ns")];
    b.fill_with([2, 6, 0], [4, 6, 0], bricks());
    b.fill_with([2, 5, 0], [4, 5, 0], west_east);
    b.fill_with([2, 6, 6], [4, 6, 6], bricks());
    b.fill_with([2, 5, 6], [4, 5, 6], west_east);
    b.fill_with([0, 6, 2], [0, 6, 4], bricks());
    b.fill_with([0, 5, 2], [0, 5, 4], north_south);
    b.fill_with([6, 6, 2], [6, 6, 4], bricks());
    b.fill_with([6, 5, 2], [6, 5, 4], north_south);
    columns_down(b, 0..=6, 0..=6);
}

fn stairs_room<L: TemplateLevel>(b: &mut Builder<L>) {
    b.fill_with([0, 0, 0], [6, 1, 6], bricks());
    b.fill_with([0, 2, 0], [6, 10, 6], BlockState::AIR);
    b.fill_with([0, 2, 0], [1, 8, 0], bricks());
    b.fill_with([5, 2, 0], [6, 8, 0], bricks());
    b.fill_with([0, 2, 1], [0, 8, 6], bricks());
    b.fill_with([6, 2, 1], [6, 8, 6], bricks());
    b.fill_with([1, 2, 6], [5, 8, 6], bricks());
    let [west_east, north_south] = [fence("we"), fence("ns")];
    b.fill_with([0, 3, 2], [0, 5, 4], north_south);
    b.fill_with([6, 3, 2], [6, 5, 2], north_south);
    b.fill_with([6, 3, 4], [6, 5, 4], north_south);
    b.place(bricks(), 5, 2, 5);
    b.fill_with([4, 2, 5], [4, 3, 5], bricks());
    b.fill_with([3, 2, 5], [3, 4, 5], bricks());
    b.fill_with([2, 2, 5], [2, 5, 5], bricks());
    b.fill_with([1, 2, 5], [1, 6, 5], bricks());
    b.fill_with([1, 7, 1], [5, 7, 4], bricks());
    b.fill_with([6, 8, 2], [6, 8, 4], BlockState::AIR);
    b.fill_with([2, 6, 0], [4, 8, 0], bricks());
    b.fill_with([2, 5, 0], [4, 5, 0], west_east);
    columns_down(b, 0..=6, 0..=6);
}
