use calcite_data::BlockState;
use calcite_worldgen::feature::traits::FluidKind;
use calcite_worldgen::template::TemplateLevel;

use crate::place::builder::Builder;
use crate::place::fortress::{bricks, columns_down, fence};
use calcite_worldgen::state;

pub fn corridor_stairs<L: TemplateLevel>(b: &mut Builder<L>) {
    let stairs = state!("minecraft:nether_brick_stairs[facing=south]");
    let north_south = fence("ns");
    for step in 0..=9 {
        let floor = 1.max(7 - step);
        let roof = (floor + 5).max(14 - step).min(13);
        let z = step;
        b.fill_with([0, 0, z], [4, floor, z], bricks());
        b.fill_with([1, floor + 1, z], [3, roof - 1, z], BlockState::AIR);
        if step <= 6 {
            b.place(stairs, 1, floor + 1, z);
            b.place(stairs, 2, floor + 1, z);
            b.place(stairs, 3, floor + 1, z);
        }
        b.fill_with([0, roof, z], [4, roof, z], bricks());
        b.fill_with([0, floor + 1, z], [0, roof - 1, z], bricks());
        b.fill_with([4, floor + 1, z], [4, roof - 1, z], bricks());
        if step & 1 == 0 {
            b.fill_with([0, floor + 2, z], [0, floor + 3, z], north_south);
            b.fill_with([4, floor + 2, z], [4, floor + 3, z], north_south);
        }
        for x in 0..=4 {
            b.fill_column_down(bricks(), x, -1, z);
        }
    }
}

pub fn corridor_t_balcony<L: TemplateLevel>(b: &mut Builder<L>) {
    let [north_south, west_east] = [fence("ns"), fence("we")];
    let air = BlockState::AIR;
    b.fill_with([0, 0, 0], [8, 1, 8], bricks());
    b.fill_with([0, 2, 0], [8, 5, 8], air);
    b.fill_with([0, 6, 0], [8, 6, 5], bricks());
    b.fill_with([0, 2, 0], [2, 5, 0], bricks());
    b.fill_with([6, 2, 0], [8, 5, 0], bricks());
    b.fill_with([1, 3, 0], [1, 4, 0], west_east);
    b.fill_with([7, 3, 0], [7, 4, 0], west_east);
    b.fill_with([0, 2, 4], [8, 2, 8], bricks());
    b.fill_with([1, 1, 4], [2, 2, 4], air);
    b.fill_with([6, 1, 4], [7, 2, 4], air);
    b.fill_with([1, 3, 8], [7, 3, 8], west_east);
    b.place(fence("se"), 0, 3, 8);
    b.place(fence("sw"), 8, 3, 8);
    b.fill_with([0, 3, 6], [0, 3, 7], north_south);
    b.fill_with([8, 3, 6], [8, 3, 7], north_south);
    b.fill_with([0, 3, 4], [0, 5, 5], bricks());
    b.fill_with([8, 3, 4], [8, 5, 5], bricks());
    b.fill_with([1, 3, 5], [2, 5, 5], bricks());
    b.fill_with([6, 3, 5], [7, 5, 5], bricks());
    b.fill_with([1, 4, 5], [1, 5, 5], west_east);
    b.fill_with([7, 4, 5], [7, 5, 5], west_east);
    for z in 0..=5 {
        for x in 0..=8 {
            b.fill_column_down(bricks(), x, -1, z);
        }
    }
}

fn castle_hall<L: TemplateLevel>(b: &mut Builder<L>) {
    b.fill_with([0, 3, 0], [12, 4, 12], bricks());
    b.fill_with([0, 5, 0], [12, 13, 12], BlockState::AIR);
    for [from, to] in [
        [[0, 5, 0], [1, 12, 12]],
        [[11, 5, 0], [12, 12, 12]],
        [[2, 5, 11], [4, 12, 12]],
        [[8, 5, 11], [10, 12, 12]],
        [[5, 9, 11], [7, 12, 12]],
        [[2, 5, 0], [4, 12, 1]],
        [[8, 5, 0], [10, 12, 1]],
        [[5, 9, 0], [7, 12, 1]],
        [[2, 11, 2], [10, 12, 10]],
    ] {
        b.fill_with(from, to, bricks());
    }
}

fn castle_battlements<L: TemplateLevel>(b: &mut Builder<L>) {
    let [west_east, north_south] = [fence("we"), fence("ns")];
    for i in (1..=11).step_by(2) {
        b.fill_with([i, 10, 0], [i, 11, 0], west_east);
        b.fill_with([i, 10, 12], [i, 11, 12], west_east);
        b.fill_with([0, 10, i], [0, 11, i], north_south);
        b.fill_with([12, 10, i], [12, 11, i], north_south);
        b.place(bricks(), i, 13, 0);
        b.place(bricks(), i, 13, 12);
        b.place(bricks(), 0, 13, i);
        b.place(bricks(), 12, 13, i);
        if i != 11 {
            b.place(west_east, i + 1, 13, 0);
            b.place(west_east, i + 1, 13, 12);
            b.place(north_south, 0, 13, i + 1);
            b.place(north_south, 12, 13, i + 1);
        }
    }
    b.place(fence("ne"), 0, 13, 0);
    b.place(fence("se"), 0, 13, 12);
    b.place(fence("sw"), 12, 13, 12);
    b.place(fence("nw"), 12, 13, 0);
}

fn castle_footing<L: TemplateLevel>(b: &mut Builder<L>) {
    b.fill_with([4, 2, 0], [8, 2, 12], bricks());
    b.fill_with([0, 2, 4], [12, 2, 8], bricks());
    b.fill_with([4, 0, 0], [8, 1, 3], bricks());
    b.fill_with([4, 0, 9], [8, 1, 12], bricks());
    b.fill_with([0, 0, 4], [3, 1, 8], bricks());
    b.fill_with([9, 0, 4], [12, 1, 8], bricks());
    for x in 4..=8 {
        for z in 0..=2 {
            b.fill_column_down(bricks(), x, -1, z);
            b.fill_column_down(bricks(), x, -1, 12 - z);
        }
    }
    for x in 0..=2 {
        for z in 4..=8 {
            b.fill_column_down(bricks(), x, -1, z);
            b.fill_column_down(bricks(), 12 - x, -1, z);
        }
    }
}

pub fn castle_entrance<L: TemplateLevel>(b: &mut Builder<L>) {
    castle_hall(b);
    b.fill_with([5, 8, 0], [7, 8, 0], fence(""));
    castle_battlements(b);
    let north_south = fence("ns");
    for z in (3..=9).step_by(2) {
        b.fill_with(
            [1, 7, z],
            [1, 8, z],
            calcite_worldgen::template::states::with(north_south, "west", "true"),
        );
        b.fill_with(
            [11, 7, z],
            [11, 8, z],
            calcite_worldgen::template::states::with(north_south, "east", "true"),
        );
    }
    castle_footing(b);
    b.fill_with([5, 5, 5], [7, 5, 7], bricks());
    b.fill_with([6, 1, 6], [6, 4, 6], BlockState::AIR);
    b.place(bricks(), 6, 0, 6);
    b.place(state!("minecraft:lava"), 6, 5, 6);
    let pos = b.pos(6, 5, 6);
    if b.chunk.is_inside(pos) {
        b.level.schedule_fluid_tick(pos, FluidKind::Lava, 0);
    }
}

pub fn stalk_room<L: TemplateLevel>(b: &mut Builder<L>) {
    castle_hall(b);
    castle_battlements(b);
    let [east, west] = [fence("nse"), fence("nsw")];
    for z in (3..=9).step_by(2) {
        b.fill_with([1, 7, z], [1, 8, z], west);
        b.fill_with([11, 7, z], [11, 8, z], east);
    }
    let stairs = state!("minecraft:nether_brick_stairs[facing=north]");
    for i in 0..=6 {
        let z = i + 4;
        for x in 5..=7 {
            b.place(stairs, x, 5 + i, z);
        }
        if (5..=8).contains(&z) {
            b.fill_with([5, 5, z], [7, i + 4, z], bricks());
        } else if (9..=10).contains(&z) {
            b.fill_with([5, 8, z], [7, i + 4, z], bricks());
        }
        if i >= 1 {
            b.fill_with([5, 6 + i, z], [7, 9 + i, z], BlockState::AIR);
        }
    }
    for x in 5..=7 {
        b.place(stairs, x, 12, 11);
    }
    b.fill_with([5, 6, 7], [5, 7, 7], east);
    b.fill_with([7, 6, 7], [7, 7, 7], west);
    b.fill_with([5, 13, 12], [7, 13, 12], BlockState::AIR);
    b.fill_with([2, 5, 2], [3, 5, 3], bricks());
    b.fill_with([2, 5, 9], [3, 5, 10], bricks());
    b.fill_with([2, 5, 4], [2, 5, 8], bricks());
    b.fill_with([9, 5, 2], [10, 5, 3], bricks());
    b.fill_with([9, 5, 9], [10, 5, 10], bricks());
    b.fill_with([10, 5, 4], [10, 5, 8], bricks());
    let east_stairs = state!("minecraft:nether_brick_stairs[facing=east]");
    let west_stairs = state!("minecraft:nether_brick_stairs[facing=west]");
    for z in [2, 3, 9, 10] {
        b.place(west_stairs, 4, 5, z);
    }
    for z in [2, 3, 9, 10] {
        b.place(east_stairs, 8, 5, z);
    }
    let soul_sand = state!("minecraft:soul_sand");
    let wart = state!("minecraft:nether_wart");
    b.fill_with([3, 4, 4], [4, 4, 8], soul_sand);
    b.fill_with([8, 4, 4], [9, 4, 8], soul_sand);
    b.fill_with([3, 5, 4], [4, 5, 8], wart);
    b.fill_with([8, 5, 4], [9, 5, 8], wart);
    castle_footing(b);
}

pub fn monster_throne<L: TemplateLevel>(b: &mut Builder<L>, placed_spawner: &mut bool) {
    b.fill_with([0, 2, 0], [6, 7, 7], BlockState::AIR);
    for [from, to] in [
        [[1, 0, 0], [5, 1, 7]],
        [[1, 2, 1], [5, 2, 7]],
        [[1, 3, 2], [5, 3, 7]],
        [[1, 4, 3], [5, 4, 7]],
        [[1, 2, 0], [1, 4, 2]],
        [[5, 2, 0], [5, 4, 2]],
        [[1, 5, 2], [1, 5, 3]],
        [[5, 5, 2], [5, 5, 3]],
        [[0, 5, 3], [0, 5, 8]],
        [[6, 5, 3], [6, 5, 8]],
        [[1, 5, 8], [5, 5, 8]],
    ] {
        b.fill_with(from, to, bricks());
    }
    let [west_east, north_south] = [fence("we"), fence("ns")];
    b.place(fence("w"), 1, 6, 3);
    b.place(fence("e"), 5, 6, 3);
    b.place(fence("ne"), 0, 6, 3);
    b.place(fence("nw"), 6, 6, 3);
    b.fill_with([0, 6, 4], [0, 6, 7], north_south);
    b.fill_with([6, 6, 4], [6, 6, 7], north_south);
    b.place(fence("se"), 0, 6, 8);
    b.place(fence("sw"), 6, 6, 8);
    b.fill_with([1, 6, 8], [5, 6, 8], west_east);
    b.place(fence("e"), 1, 7, 8);
    b.fill_with([2, 7, 8], [4, 7, 8], west_east);
    b.place(fence("w"), 5, 7, 8);
    b.place(fence("e"), 2, 8, 8);
    b.place(west_east, 3, 8, 8);
    b.place(fence("w"), 4, 8, 8);
    if !*placed_spawner {
        let pos = b.pos(3, 5, 5);
        if b.chunk.is_inside(pos) {
            *placed_spawner = true;
            b.spawner(pos, |_| "minecraft:blaze");
        }
    }
    columns_down(b, 0..=6, 0..=6);
}
