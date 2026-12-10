use calcite_data::BlockState;
use calcite_random::RandomSource;
use calcite_worldgen::template::TemplateLevel;

use crate::legacy::stronghold::SmallDoor;
use crate::place::builder::Builder;
use crate::place::stronghold::{cave_air, small_door, walls};
use crate::place::tuning::placement;
use calcite_worldgen::state;

const LIBRARY_COBWEB_CHANCE: f32 = 0.07;
const EYE_CHANCE: f32 = 0.9;
const TALL_LIBRARY_HEIGHT: i32 = 11;
const LOW_LIBRARY_HEIGHT: i32 = 6;

pub fn five_crossing<L: TemplateLevel>(
    b: &mut Builder<L>,
    door: SmallDoor,
    [left_low, left_high, right_low, right_high]: [bool; 4],
) {
    walls(b, [0, 0, 0], [9, 8, 10], true);
    small_door(b, door, [4, 3, 0]);
    if left_low {
        cave_air(b, [0, 3, 1], [0, 5, 3]);
    }
    if right_low {
        cave_air(b, [9, 3, 1], [9, 5, 3]);
    }
    if left_high {
        cave_air(b, [0, 5, 7], [0, 7, 9]);
    }
    if right_high {
        cave_air(b, [9, 5, 7], [9, 7, 9]);
    }
    cave_air(b, [5, 1, 10], [7, 3, 10]);
    walls(b, [1, 2, 1], [8, 2, 6], false);
    walls(b, [4, 1, 5], [4, 4, 9], false);
    walls(b, [8, 1, 5], [8, 4, 9], false);
    walls(b, [1, 4, 7], [3, 4, 9], false);
    walls(b, [1, 3, 5], [3, 3, 6], false);
    let slab = state!("minecraft:smooth_stone_slab");
    b.fill_with([1, 3, 4], [3, 3, 4], slab);
    b.fill_with([1, 4, 6], [3, 4, 6], slab);
    walls(b, [5, 1, 7], [7, 1, 8], false);
    b.fill_with([5, 1, 9], [7, 1, 9], slab);
    b.fill_with([5, 2, 7], [7, 2, 7], slab);
    b.fill_with([4, 5, 7], [4, 5, 9], slab);
    b.fill_with([8, 5, 7], [8, 5, 9], slab);
    b.fill_with(
        [5, 5, 7],
        [7, 5, 9],
        state!("minecraft:smooth_stone_slab[type=double]"),
    );
    b.place(state!("minecraft:wall_torch[facing=south]"), 6, 5, 6);
}

pub fn library<L: TemplateLevel>(b: &mut Builder<L>, door: SmallDoor, tall: bool) {
    let height = if tall {
        TALL_LIBRARY_HEIGHT
    } else {
        LOW_LIBRARY_HEIGHT
    };
    walls(b, [0, 0, 0], [13, height - 1, 14], true);
    small_door(b, door, [4, 1, 0]);
    let cobweb = state!("minecraft:cobweb");
    b.maybe_fill(
        LIBRARY_COBWEB_CHANCE,
        [2, 1, 1],
        [11, 4, 13],
        cobweb,
        cobweb,
        false,
        false,
    );
    let planks = state!("minecraft:oak_planks");
    let shelf = state!("minecraft:bookshelf");
    for d in 1..=13 {
        let state = if (d - 1) % 4 == 0 { planks } else { shelf };
        b.fill_with([1, 1, d], [1, 4, d], state);
        b.fill_with([12, 1, d], [12, 4, d], state);
        if state == planks {
            b.place(state!("minecraft:wall_torch[facing=east]"), 2, 3, d);
            b.place(state!("minecraft:wall_torch[facing=west]"), 11, 3, d);
        }
        if tall {
            b.fill_with([1, 6, d], [1, 9, d], state);
            b.fill_with([12, 6, d], [12, 9, d], state);
        }
    }
    for d in (3..12).step_by(2) {
        b.fill_with([3, 1, d], [4, 3, d], shelf);
        b.fill_with([6, 1, d], [7, 3, d], shelf);
        b.fill_with([9, 1, d], [10, 3, d], shelf);
    }
    if tall {
        library_gallery(b);
    }
    let loot = &placement().loot.stronghold_library;
    b.chest(3, 3, 5, loot);
    if tall {
        b.place(state!("minecraft:cave_air"), 12, 9, 1);
        b.chest(12, 8, 1, loot);
    }
}

fn library_gallery<L: TemplateLevel>(b: &mut Builder<L>) {
    let planks = state!("minecraft:oak_planks");
    b.fill_with([1, 5, 1], [3, 5, 13], planks);
    b.fill_with([10, 5, 1], [12, 5, 13], planks);
    b.fill_with([4, 5, 1], [9, 5, 2], planks);
    b.fill_with([4, 5, 12], [9, 5, 13], planks);
    b.place(planks, 9, 5, 11);
    b.place(planks, 8, 5, 11);
    b.place(planks, 9, 5, 10);
    let west_east = state!("minecraft:oak_fence[west=true,east=true]");
    let north_south = state!("minecraft:oak_fence[north=true,south=true]");
    b.fill_with([3, 6, 3], [3, 6, 11], north_south);
    b.fill_with([10, 6, 3], [10, 6, 9], north_south);
    b.fill_with([4, 6, 2], [9, 6, 2], west_east);
    b.fill_with([4, 6, 12], [7, 6, 12], west_east);
    b.place(state!("minecraft:oak_fence[north=true,east=true]"), 3, 6, 2);
    b.place(
        state!("minecraft:oak_fence[south=true,east=true]"),
        3,
        6,
        12,
    );
    b.place(
        state!("minecraft:oak_fence[north=true,west=true]"),
        10,
        6,
        2,
    );
    for i in 0..=2 {
        b.place(
            state!("minecraft:oak_fence[south=true,west=true]"),
            8 + i,
            6,
            12 - i,
        );
        if i != 2 {
            b.place(
                state!("minecraft:oak_fence[north=true,east=true]"),
                8 + i,
                6,
                11 - i,
            );
        }
    }
    let ladder = state!("minecraft:ladder[facing=south]");
    for y in 1..=7 {
        b.place(ladder, 10, y, 13);
    }
    let east = state!("minecraft:oak_fence[east=true]");
    let west = state!("minecraft:oak_fence[west=true]");
    b.place(east, 6, 9, 7);
    b.place(west, 7, 9, 7);
    b.place(east, 6, 8, 7);
    b.place(west, 7, 8, 7);
    let all = state!("minecraft:oak_fence[north=true,south=true,west=true,east=true]");
    b.place(all, 6, 7, 7);
    b.place(all, 7, 7, 7);
    b.place(east, 5, 7, 7);
    b.place(west, 8, 7, 7);
    b.place(state!("minecraft:oak_fence[east=true,north=true]"), 6, 7, 6);
    b.place(state!("minecraft:oak_fence[east=true,south=true]"), 6, 7, 8);
    b.place(state!("minecraft:oak_fence[west=true,north=true]"), 7, 7, 6);
    b.place(state!("minecraft:oak_fence[west=true,south=true]"), 7, 7, 8);
    let torch = state!("minecraft:torch");
    for [x, z] in [[5, 7], [8, 7], [6, 6], [6, 8], [7, 6], [7, 8]] {
        b.place(torch, x, 8, z);
    }
}

pub fn portal_room<L: TemplateLevel>(b: &mut Builder<L>, has_placed_spawner: &mut bool) {
    walls(b, [0, 0, 0], [10, 7, 15], false);
    small_door(b, SmallDoor::Grates, [4, 1, 0]);
    walls(b, [1, 6, 1], [1, 6, 14], false);
    walls(b, [9, 6, 1], [9, 6, 14], false);
    walls(b, [2, 6, 1], [8, 6, 2], false);
    walls(b, [2, 6, 14], [8, 6, 14], false);
    walls(b, [1, 1, 1], [2, 1, 4], false);
    walls(b, [8, 1, 1], [9, 1, 4], false);
    let lava = state!("minecraft:lava");
    b.fill_with([1, 1, 1], [1, 1, 3], lava);
    b.fill_with([9, 1, 1], [9, 1, 3], lava);
    walls(b, [3, 1, 8], [7, 1, 12], false);
    b.fill_with([4, 1, 9], [6, 1, 11], lava);
    let north_south = state!("minecraft:iron_bars[north=true,south=true]");
    let west_east = state!("minecraft:iron_bars[west=true,east=true]");
    for z in (3..14).step_by(2) {
        b.fill_with([0, 3, z], [0, 4, z], north_south);
        b.fill_with([10, 3, z], [10, 4, z], north_south);
    }
    for x in (2..9).step_by(2) {
        b.fill_with([x, 3, 15], [x, 4, 15], west_east);
    }
    let stairs = state!("minecraft:stone_brick_stairs[facing=north]");
    walls(b, [4, 1, 5], [6, 1, 7], false);
    walls(b, [4, 2, 6], [6, 2, 7], false);
    walls(b, [4, 3, 7], [6, 3, 7], false);
    for x in 4..=6 {
        b.place(stairs, x, 1, 4);
        b.place(stairs, x, 2, 5);
        b.place(stairs, x, 3, 6);
    }
    let mut eyes = [false; 12];
    for eye in &mut eyes {
        *eye = b.random.next_float() > EYE_CHANCE;
    }
    let all_eyes = eyes.iter().all(|&eye| eye);
    let frame = |facing: &str, eye: bool| -> BlockState {
        let state = calcite_worldgen::template::states::with(
            state!("minecraft:end_portal_frame"),
            "facing",
            facing,
        );
        calcite_worldgen::template::states::with(state, "eye", if eye { "true" } else { "false" })
    };
    let frames = [
        ("north", [4, 3, 8]),
        ("north", [5, 3, 8]),
        ("north", [6, 3, 8]),
        ("south", [4, 3, 12]),
        ("south", [5, 3, 12]),
        ("south", [6, 3, 12]),
        ("east", [3, 3, 9]),
        ("east", [3, 3, 10]),
        ("east", [3, 3, 11]),
        ("west", [7, 3, 9]),
        ("west", [7, 3, 10]),
        ("west", [7, 3, 11]),
    ];
    for ((facing, [x, y, z]), eye) in frames.into_iter().zip(eyes) {
        b.place(frame(facing, eye), x, y, z);
    }
    if all_eyes {
        let portal = state!("minecraft:end_portal");
        for z in 9..=11 {
            for x in 4..=6 {
                b.place(portal, x, 3, z);
            }
        }
    }
    if *has_placed_spawner {
        return;
    }
    let pos = b.pos(5, 3, 6);
    if b.chunk.is_inside(pos) {
        *has_placed_spawner = true;
        b.spawner(pos, |_| "minecraft:silverfish");
    }
}

pub fn room_crossing<L: TemplateLevel>(b: &mut Builder<L>, door: SmallDoor, room: i32) {
    walls(b, [0, 0, 0], [10, 6, 10], true);
    small_door(b, door, [4, 1, 0]);
    cave_air(b, [4, 1, 10], [6, 3, 10]);
    cave_air(b, [0, 1, 4], [0, 3, 6]);
    cave_air(b, [10, 1, 4], [10, 3, 6]);
    let bricks = state!("minecraft:stone_bricks");
    match room {
        0 => {
            b.place(bricks, 5, 1, 5);
            b.place(bricks, 5, 2, 5);
            b.place(bricks, 5, 3, 5);
            b.place(state!("minecraft:wall_torch[facing=west]"), 4, 3, 5);
            b.place(state!("minecraft:wall_torch[facing=east]"), 6, 3, 5);
            b.place(state!("minecraft:wall_torch[facing=south]"), 5, 3, 4);
            b.place(state!("minecraft:wall_torch[facing=north]"), 5, 3, 6);
            let slab = state!("minecraft:smooth_stone_slab");
            for [x, z] in [
                [4, 4],
                [4, 5],
                [4, 6],
                [6, 4],
                [6, 5],
                [6, 6],
                [5, 4],
                [5, 6],
            ] {
                b.place(slab, x, 1, z);
            }
        }
        1 => {
            for i in 0..5 {
                b.place(bricks, 3, 1, 3 + i);
                b.place(bricks, 7, 1, 3 + i);
                b.place(bricks, 3 + i, 1, 3);
                b.place(bricks, 3 + i, 1, 7);
            }
            b.place(bricks, 5, 1, 5);
            b.place(bricks, 5, 2, 5);
            b.place(bricks, 5, 3, 5);
            b.place(state!("minecraft:water"), 5, 4, 5);
        }
        2 => storeroom(b),
        _ => {}
    }
}

fn storeroom<L: TemplateLevel>(b: &mut Builder<L>) {
    let cobblestone = state!("minecraft:cobblestone");
    for z in 1..=9 {
        b.place(cobblestone, 1, 3, z);
        b.place(cobblestone, 9, 3, z);
    }
    for x in 1..=9 {
        b.place(cobblestone, x, 3, 1);
        b.place(cobblestone, x, 3, 9);
    }
    for [x, y, z] in [
        [5, 1, 4],
        [5, 1, 6],
        [5, 3, 4],
        [5, 3, 6],
        [4, 1, 5],
        [6, 1, 5],
        [4, 3, 5],
        [6, 3, 5],
    ] {
        b.place(cobblestone, x, y, z);
    }
    for y in 1..=3 {
        b.place(cobblestone, 4, y, 4);
        b.place(cobblestone, 6, y, 4);
        b.place(cobblestone, 4, y, 6);
        b.place(cobblestone, 6, y, 6);
    }
    b.place(state!("minecraft:wall_torch"), 5, 3, 5);
    let planks = state!("minecraft:oak_planks");
    for z in 2..=8 {
        b.place(planks, 2, 3, z);
        b.place(planks, 3, 3, z);
        if z <= 3 || z >= 7 {
            b.place(planks, 4, 3, z);
            b.place(planks, 5, 3, z);
            b.place(planks, 6, 3, z);
        }
        b.place(planks, 7, 3, z);
        b.place(planks, 8, 3, z);
    }
    let ladder = state!("minecraft:ladder[facing=west]");
    for y in 1..=3 {
        b.place(ladder, 9, y, 3);
    }
    b.chest(3, 4, 8, &placement().loot.stronghold_crossing);
}
