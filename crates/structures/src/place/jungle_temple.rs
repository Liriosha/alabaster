use calcite_data::{BlockState, Direction};
use calcite_random::RandomSource;
use calcite_worldgen::template::TemplateLevel;

use crate::legacy::{FIRST_TRAP, HIDDEN_CHEST, MAIN_CHEST, SECOND_TRAP};
use crate::piece::Piece;
use crate::place::Placing;
use crate::place::builder::{BlockSelector, Builder};
use crate::place::frame::Frame;
use crate::place::scattered::{data, update_average_ground_height};
use crate::place::tuning::placement;
use calcite_worldgen::state;
use calcite_worldgen::template::states::with;

const COBBLESTONE_CHANCE: f32 = 0.4;

struct MossStone;

impl BlockSelector for MossStone {
    fn next(
        &mut self,
        random: &mut impl RandomSource,
        _: i32,
        _: i32,
        _: i32,
        _: bool,
    ) -> BlockState {
        if random.next_float() < COBBLESTONE_CHANCE {
            state!("minecraft:cobblestone")
        } else {
            state!("minecraft:mossy_cobblestone")
        }
    }
}

fn stone<L: TemplateLevel>(b: &mut Builder<L>, from: [i32; 3], to: [i32; 3]) {
    b.select(from, to, false, &mut MossStone);
}

fn wire(sides: &[(&str, &str)]) -> BlockState {
    sides
        .iter()
        .fold(state!("minecraft:redstone_wire"), |state, (side, value)| {
            with(state, side, value)
        })
}

pub fn post_process<L: TemplateLevel>(piece: &mut Piece, placing: &mut Placing<L>) {
    if !update_average_ground_height(piece, &*placing.level, &placing.chunk_bb, 0) {
        return;
    }
    let frame = Frame::new(piece.bb, piece.orientation);
    let (_, scattered) = data(piece);
    let (width, depth) = (scattered.width, scattered.depth);
    let mut b = Builder::new(
        &mut *placing.level,
        &mut *placing.random,
        placing.chunk_bb,
        frame,
    );
    let air = BlockState::AIR;
    stone(&mut b, [0, -4, 0], [width - 1, 0, depth - 1]);
    for [from, to] in [
        [[2, 1, 2], [9, 2, 2]],
        [[2, 1, 12], [9, 2, 12]],
        [[2, 1, 3], [2, 2, 11]],
        [[9, 1, 3], [9, 2, 11]],
        [[1, 3, 1], [10, 6, 1]],
        [[1, 3, 13], [10, 6, 13]],
        [[1, 3, 2], [1, 6, 12]],
        [[10, 3, 2], [10, 6, 12]],
        [[2, 3, 2], [9, 3, 12]],
        [[2, 6, 2], [9, 6, 12]],
        [[3, 7, 3], [8, 7, 11]],
        [[4, 8, 4], [7, 8, 10]],
    ] {
        stone(&mut b, from, to);
    }
    for [from, to] in [
        [[3, 1, 3], [8, 2, 11]],
        [[4, 3, 6], [7, 3, 9]],
        [[2, 4, 2], [9, 5, 12]],
        [[4, 6, 5], [7, 6, 9]],
        [[5, 7, 6], [6, 7, 8]],
        [[5, 1, 2], [6, 2, 2]],
        [[5, 2, 12], [6, 2, 12]],
        [[5, 5, 1], [6, 5, 1]],
        [[5, 5, 13], [6, 5, 13]],
    ] {
        b.air_box(from, to);
    }
    b.place(air, 1, 5, 5);
    b.place(air, 10, 5, 5);
    b.place(air, 1, 5, 9);
    b.place(air, 10, 5, 9);
    for z in [0, 14] {
        for x in [2, 4, 7, 9] {
            stone(&mut b, [x, 4, z], [x, 5, z]);
        }
    }
    stone(&mut b, [5, 6, 0], [6, 6, 0]);
    for x in [0, 11] {
        for z in (2..=12).step_by(2) {
            stone(&mut b, [x, 4, z], [x, 5, z]);
        }
        stone(&mut b, [x, 6, 5], [x, 6, 5]);
        stone(&mut b, [x, 6, 9], [x, 6, 9]);
    }
    for [from, to] in [
        [[2, 7, 2], [2, 9, 2]],
        [[9, 7, 2], [9, 9, 2]],
        [[2, 7, 12], [2, 9, 12]],
        [[9, 7, 12], [9, 9, 12]],
        [[4, 9, 4], [4, 9, 4]],
        [[7, 9, 4], [7, 9, 4]],
        [[4, 9, 10], [4, 9, 10]],
        [[7, 9, 10], [7, 9, 10]],
        [[5, 9, 7], [6, 9, 7]],
    ] {
        stone(&mut b, from, to);
    }
    let stairs = |facing: &str| with(state!("minecraft:cobblestone_stairs"), "facing", facing);
    let [east, west, south, north] = [
        stairs("east"),
        stairs("west"),
        stairs("south"),
        stairs("north"),
    ];
    for [x, y, z] in [[5, 9, 6], [6, 9, 6]] {
        b.place(north, x, y, z);
    }
    for [x, y, z] in [[5, 9, 8], [6, 9, 8]] {
        b.place(south, x, y, z);
    }
    for [x, y, z] in [
        [4, 0, 0],
        [5, 0, 0],
        [6, 0, 0],
        [7, 0, 0],
        [4, 1, 8],
        [4, 2, 9],
        [4, 3, 10],
        [7, 1, 8],
        [7, 2, 9],
        [7, 3, 10],
    ] {
        b.place(north, x, y, z);
    }
    stone(&mut b, [4, 1, 9], [4, 1, 9]);
    stone(&mut b, [7, 1, 9], [7, 1, 9]);
    stone(&mut b, [4, 1, 10], [7, 2, 10]);
    stone(&mut b, [5, 4, 5], [6, 4, 5]);
    b.place(east, 4, 4, 5);
    b.place(west, 7, 4, 5);
    for i in 0..4 {
        b.place(south, 5, -i, 6 + i);
        b.place(south, 6, -i, 6 + i);
        b.air_box([5, -i, 7 + i], [6, -i, 9 + i]);
    }
    b.air_box([1, -3, 12], [10, -1, 13]);
    b.air_box([1, -3, 1], [3, -1, 13]);
    b.air_box([1, -3, 1], [9, -1, 5]);
    for z in (1..=13).step_by(2) {
        stone(&mut b, [1, -3, z], [1, -2, z]);
    }
    for z in (2..=12).step_by(2) {
        stone(&mut b, [1, -1, z], [3, -1, z]);
    }
    stone(&mut b, [2, -2, 1], [5, -2, 1]);
    stone(&mut b, [7, -2, 1], [9, -2, 1]);
    stone(&mut b, [6, -3, 1], [6, -3, 1]);
    stone(&mut b, [6, -1, 1], [6, -1, 1]);
    let hook = |facing: &str| {
        with(
            with(state!("minecraft:tripwire_hook"), "facing", facing),
            "attached",
            "true",
        )
    };
    let tripwire = |a: &str, c: &str| {
        with(
            with(with(state!("minecraft:tripwire"), a, "true"), c, "true"),
            "attached",
            "true",
        )
    };
    b.place(hook("east"), 1, -3, 8);
    b.place(hook("west"), 4, -3, 8);
    b.place(tripwire("east", "west"), 2, -3, 8);
    b.place(tripwire("east", "west"), 3, -3, 8);
    let wire_ns = wire(&[("north", "side"), ("south", "side")]);
    for z in (2..=7).rev() {
        b.place(wire_ns, 5, -3, z);
    }
    b.place(wire(&[("north", "side"), ("west", "side")]), 5, -3, 1);
    b.place(wire(&[("east", "side"), ("west", "side")]), 4, -3, 1);
    let mossy = state!("minecraft:mossy_cobblestone");
    b.place(mossy, 3, -3, 1);
    let dispenser_loot = &placement().loot.jungle_temple_dispenser;
    if !scattered.placed[FIRST_TRAP] {
        scattered.placed[FIRST_TRAP] = b.dispenser(3, -2, 1, Direction::North, dispenser_loot);
    }
    b.place(with(state!("minecraft:vine"), "south", "true"), 3, -2, 2);
    b.place(hook("north"), 7, -3, 1);
    b.place(hook("south"), 7, -3, 5);
    for z in 2..=4 {
        b.place(tripwire("north", "south"), 7, -3, z);
    }
    b.place(wire(&[("east", "side"), ("west", "side")]), 8, -3, 6);
    b.place(wire(&[("west", "side"), ("south", "side")]), 9, -3, 6);
    b.place(wire(&[("north", "side"), ("south", "up")]), 9, -3, 5);
    b.place(mossy, 9, -3, 4);
    b.place(wire_ns, 9, -2, 4);
    if !scattered.placed[SECOND_TRAP] {
        scattered.placed[SECOND_TRAP] = b.dispenser(9, -2, 3, Direction::West, dispenser_loot);
    }
    let east_vine = with(state!("minecraft:vine"), "east", "true");
    b.place(east_vine, 8, -1, 3);
    b.place(east_vine, 8, -2, 3);
    let chest_loot = &placement().loot.jungle_temple;
    if !scattered.placed[MAIN_CHEST] {
        scattered.placed[MAIN_CHEST] = b.chest(8, -3, 3, chest_loot);
    }
    for [x, y, z] in [
        [9, -3, 2],
        [8, -3, 1],
        [4, -3, 5],
        [5, -2, 5],
        [5, -1, 5],
        [6, -3, 5],
        [7, -2, 5],
        [7, -1, 5],
        [8, -3, 5],
    ] {
        b.place(mossy, x, y, z);
    }
    stone(&mut b, [9, -1, 1], [9, -1, 5]);
    b.air_box([8, -3, 8], [10, -1, 10]);
    for x in 8..=10 {
        b.place(state!("minecraft:chiseled_stone_bricks"), x, -2, 11);
    }
    let lever = with(
        with(state!("minecraft:lever"), "facing", "north"),
        "face",
        "wall",
    );
    for x in 8..=10 {
        b.place(lever, x, -2, 12);
    }
    stone(&mut b, [8, -3, 8], [8, -3, 10]);
    stone(&mut b, [10, -3, 8], [10, -3, 10]);
    b.place(mossy, 10, -2, 9);
    b.place(wire_ns, 8, -2, 9);
    b.place(wire_ns, 8, -2, 10);
    let cross = wire(&[
        ("north", "side"),
        ("south", "side"),
        ("east", "side"),
        ("west", "side"),
    ]);
    b.place(cross, 10, -1, 9);
    let piston = |facing: &str| with(state!("minecraft:sticky_piston"), "facing", facing);
    b.place(piston("up"), 9, -2, 8);
    b.place(piston("west"), 10, -2, 8);
    b.place(piston("west"), 10, -1, 8);
    b.place(
        with(state!("minecraft:repeater"), "facing", "north"),
        10,
        -2,
        10,
    );
    if !scattered.placed[HIDDEN_CHEST] {
        scattered.placed[HIDDEN_CHEST] = b.chest(9, -3, 10, chest_loot);
    }
}
