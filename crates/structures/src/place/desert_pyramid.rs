use calcite_worldgen::template::TemplateLevel;
use std::collections::BTreeSet;

use calcite_data::BlockState;
use calcite_random::{LegacyRandom, PositionalRandomFactory, RandomSource};

use crate::geometry::{HORIZONTAL, Rotation, data_2d, shuffle};
use crate::kind::PieceKind;
use crate::legacy::{LegacyData, ScatteredData};
use crate::piece::{Piece, PieceData, bounding_box};
use crate::place::Placing;
use crate::place::builder::{Builder, UPDATE_CLIENTS};
use crate::place::frame::Frame;
use crate::place::scattered::{data, update_height_position_to_lowest_ground_height};
use crate::place::tuning::placement;
use calcite_worldgen::state;
use calcite_worldgen::template::states::rotate;

const CELLAR: [i32; 3] = [16, -4, 13];
const ROOF_SANDSTONE_CHANCE: f32 = 0.33;
const MIN_SUSPICIOUS_SAND: i32 = 5;
const SUSPICIOUS_SAND_RANGE: i32 = 3;

struct Palette {
    sandstone: BlockState,
    cut: BlockState,
    chiseled: BlockState,
    orange: BlockState,
    air: BlockState,
}

fn palette() -> Palette {
    Palette {
        sandstone: state!("minecraft:sandstone"),
        cut: state!("minecraft:cut_sandstone"),
        chiseled: state!("minecraft:chiseled_sandstone"),
        orange: state!("minecraft:orange_terracotta"),
        air: BlockState::AIR,
    }
}

pub fn post_process<L: TemplateLevel>(piece: &mut Piece, placing: &mut Placing<L>) {
    let offset = -placing.random.next_int_bounded(3);
    if !update_height_position_to_lowest_ground_height(piece, &*placing.level, offset) {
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
    build_body(&mut b, scattered.width, scattered.depth);
    for direction in HORIZONTAL {
        let index = data_2d(direction) as usize;
        if !scattered.placed[index] {
            let [step_x, _, step_z] = direction.offset();
            let loot = &placement().loot.desert_pyramid;
            scattered.placed[index] = b.chest(10 + step_x * 2, -11, 10 + step_z * 2, loot);
        }
    }
    add_cellar_stairs(&mut b);
    add_cellar_room(&mut b, placing.seed, scattered);
}

fn build_body<L: TemplateLevel>(b: &mut Builder<L>, width: i32, depth: i32) {
    let p = palette();
    let stairs = |facing: &str| {
        calcite_worldgen::template::states::with(
            state!("minecraft:sandstone_stairs"),
            "facing",
            facing,
        )
    };
    let [north, south, east, west] = [
        stairs("north"),
        stairs("south"),
        stairs("east"),
        stairs("west"),
    ];
    b.fill_with([0, -4, 0], [width - 1, 0, depth - 1], p.sandstone);
    for pos in 1..=9 {
        b.fill_with(
            [pos, pos, pos],
            [width - 1 - pos, pos, depth - 1 - pos],
            p.sandstone,
        );
        b.fill_with(
            [pos + 1, pos, pos + 1],
            [width - 2 - pos, pos, depth - 2 - pos],
            p.air,
        );
    }
    for x in 0..width {
        for z in 0..depth {
            b.fill_column_down(p.sandstone, x, -5, z);
        }
    }
    b.fill([0, 0, 0], [4, 9, 4], p.sandstone, p.air, false);
    b.fill_with([1, 10, 1], [3, 10, 3], p.sandstone);
    b.place(north, 2, 10, 0);
    b.place(south, 2, 10, 4);
    b.place(east, 0, 10, 2);
    b.place(west, 4, 10, 2);
    b.fill(
        [width - 5, 0, 0],
        [width - 1, 9, 4],
        p.sandstone,
        p.air,
        false,
    );
    b.fill_with([width - 4, 10, 1], [width - 2, 10, 3], p.sandstone);
    b.place(north, width - 3, 10, 0);
    b.place(south, width - 3, 10, 4);
    b.place(east, width - 5, 10, 2);
    b.place(west, width - 1, 10, 2);
    b.fill([8, 0, 0], [12, 4, 4], p.sandstone, p.air, false);
    b.fill_with([9, 1, 0], [11, 3, 4], p.air);
    for [x, y] in [[9, 1], [9, 2], [9, 3], [10, 3], [11, 3], [11, 2], [11, 1]] {
        b.place(p.cut, x, y, 1);
    }
    b.fill([4, 1, 1], [8, 3, 3], p.sandstone, p.air, false);
    b.fill_with([4, 1, 2], [8, 2, 2], p.air);
    b.fill([12, 1, 1], [16, 3, 3], p.sandstone, p.air, false);
    b.fill_with([12, 1, 2], [16, 2, 2], p.air);
    b.fill_with([5, 4, 5], [width - 6, 4, depth - 6], p.sandstone);
    b.fill_with([9, 4, 9], [11, 4, 11], p.air);
    for [x, z] in [[8, 8], [12, 8], [8, 12], [12, 12]] {
        b.fill_with([x, 1, z], [x, 3, z], p.cut);
    }
    b.fill_with([1, 1, 5], [4, 4, 11], p.sandstone);
    b.fill_with([width - 5, 1, 5], [width - 2, 4, 11], p.sandstone);
    b.fill_with([6, 7, 9], [6, 7, 11], p.sandstone);
    b.fill_with([width - 7, 7, 9], [width - 7, 7, 11], p.sandstone);
    b.fill_with([5, 5, 9], [5, 7, 11], p.cut);
    b.fill_with([width - 6, 5, 9], [width - 6, 7, 11], p.cut);
    b.place(p.air, 5, 5, 10);
    b.place(p.air, 5, 6, 10);
    b.place(p.air, 6, 6, 10);
    b.place(p.air, width - 6, 5, 10);
    b.place(p.air, width - 6, 6, 10);
    b.place(p.air, width - 7, 6, 10);
    b.fill_with([2, 4, 4], [2, 6, 4], p.air);
    b.fill_with([width - 3, 4, 4], [width - 3, 6, 4], p.air);
    b.place(north, 2, 4, 5);
    b.place(north, 2, 3, 4);
    b.place(north, width - 3, 4, 5);
    b.place(north, width - 3, 3, 4);
    b.fill_with([1, 1, 3], [2, 2, 3], p.sandstone);
    b.fill_with([width - 3, 1, 3], [width - 2, 2, 3], p.sandstone);
    b.place(p.sandstone, 1, 1, 2);
    b.place(p.sandstone, width - 2, 1, 2);
    b.place(state!("minecraft:sandstone_slab"), 1, 2, 2);
    b.place(state!("minecraft:sandstone_slab"), width - 2, 2, 2);
    b.place(west, 2, 1, 2);
    b.place(east, width - 3, 1, 2);
    b.fill_with([4, 3, 5], [4, 3, 17], p.sandstone);
    b.fill_with([width - 5, 3, 5], [width - 5, 3, 17], p.sandstone);
    b.fill_with([3, 1, 5], [4, 2, 16], p.air);
    b.fill_with([width - 6, 1, 5], [width - 5, 2, 16], p.air);
    for z in (5..=17).step_by(2) {
        b.place(p.cut, 4, 1, z);
        b.place(p.chiseled, 4, 2, z);
        b.place(p.cut, width - 5, 1, z);
        b.place(p.chiseled, width - 5, 2, z);
    }
    for [x, z] in [
        [10, 7],
        [10, 8],
        [9, 9],
        [11, 9],
        [8, 10],
        [12, 10],
        [7, 10],
        [13, 10],
        [9, 11],
        [11, 11],
        [10, 12],
        [10, 13],
    ] {
        b.place(p.orange, x, 0, z);
    }
    b.place(state!("minecraft:blue_terracotta"), 10, 0, 10);
    build_towers(b, width, &p);
    build_entrance_and_trap(b, &p);
}

fn build_towers<L: TemplateLevel>(b: &mut Builder<L>, width: i32, p: &Palette) {
    let column = [
        [p.cut, p.orange, p.cut],
        [p.cut, p.orange, p.cut],
        [p.orange, p.chiseled, p.orange],
        [p.cut, p.orange, p.cut],
        [p.orange, p.chiseled, p.orange],
        [p.orange, p.orange, p.orange],
        [p.cut, p.cut, p.cut],
    ];
    let mut x = 0;
    while x < width {
        for (row, states) in column.iter().enumerate() {
            for (index, state) in states.iter().enumerate() {
                b.place(*state, x, row as i32 + 2, index as i32 + 1);
            }
        }
        x += width - 1;
    }
    let mut x = 2;
    while x <= width - 3 {
        for (row, states) in column.iter().enumerate() {
            for (index, state) in states.iter().enumerate() {
                b.place(*state, x + index as i32 - 1, row as i32 + 2, 0);
            }
        }
        x += width - 3 - 2;
    }
}

fn build_entrance_and_trap<L: TemplateLevel>(b: &mut Builder<L>, p: &Palette) {
    b.fill_with([8, 4, 0], [12, 6, 0], p.cut);
    b.place(p.air, 8, 6, 0);
    b.place(p.air, 12, 6, 0);
    b.place(p.orange, 9, 5, 0);
    b.place(p.chiseled, 10, 5, 0);
    b.place(p.orange, 11, 5, 0);
    b.fill_with([8, -14, 8], [12, -11, 12], p.cut);
    b.fill_with([8, -10, 8], [12, -10, 12], p.chiseled);
    b.fill_with([8, -9, 8], [12, -9, 12], p.cut);
    b.fill_with([8, -8, 8], [12, -1, 12], p.sandstone);
    b.fill_with([9, -11, 9], [11, -1, 11], p.air);
    b.place(state!("minecraft:stone_pressure_plate"), 10, -11, 10);
    b.fill(
        [9, -13, 9],
        [11, -13, 11],
        state!("minecraft:tnt"),
        p.air,
        false,
    );
    for [x, z, outer_x, outer_z] in [
        [8, 10, 7, 10],
        [12, 10, 13, 10],
        [10, 8, 10, 7],
        [10, 12, 10, 13],
    ] {
        b.place(p.air, x, -11, z);
        b.place(p.air, x, -10, z);
        b.place(p.chiseled, outer_x, -10, outer_z);
        b.place(p.cut, outer_x, -11, outer_z);
    }
}

fn add_cellar_stairs<L: TemplateLevel>(b: &mut Builder<L>) {
    let [x, y, z] = CELLAR;
    let stairs = rotate(
        state!("minecraft:sandstone_stairs"),
        Rotation::CounterClockwise90,
    );
    b.place(stairs, 13, -1, 17);
    b.place(stairs, 14, -2, 17);
    b.place(stairs, 15, -3, 17);
    let sand = state!("minecraft:sand");
    let sandstone = state!("minecraft:sandstone");
    let variant = b.level_random(|random| random.next_boolean());
    for dx in -4..=0 {
        b.place(sand, x + dx, y + 4, z + 4);
    }
    b.place(sand, x - 2, y + 3, z + 4);
    b.place(if variant { sand } else { sandstone }, x - 1, y + 3, z + 4);
    b.place(if variant { sandstone } else { sand }, x, y + 3, z + 4);
    b.place(sand, x - 1, y + 2, z + 4);
    b.place(sandstone, x, y + 2, z + 4);
    b.place(sand, x, y + 1, z + 4);
}

fn add_cellar_room<L: TemplateLevel>(b: &mut Builder<L>, seed: i64, scattered: &mut ScatteredData) {
    let p = palette();
    let [x, y, z] = CELLAR;
    for (layer, state) in [(y + 1, p.cut), (y + 2, p.chiseled), (-1, p.cut)] {
        b.fill(
            [x - 3, layer, z - 3],
            [x - 3, layer, z + 2],
            state,
            state,
            true,
        );
        b.fill(
            [x + 3, layer, z - 3],
            [x + 3, layer, z + 2],
            state,
            state,
            true,
        );
        b.fill(
            [x - 3, layer, z - 3],
            [x + 3, layer, z - 2],
            state,
            state,
            true,
        );
        b.fill(
            [x - 3, layer, z + 3],
            [x + 3, layer, z + 3],
            state,
            state,
            true,
        );
    }
    for sy in y + 1..=y + 3 {
        for sx in x - 2..=x + 2 {
            for sz in z - 2..=z + 2 {
                scattered.sand.push(b.pos(sx, sy, sz));
            }
        }
    }
    place_collapsed_roof(b, seed, scattered, [x - 2, y + 4, z - 2], [x + 2, z + 2]);
    b.place(state!("minecraft:blue_terracotta"), x, y, z);
    for [dx, dz] in [
        [1, -1],
        [1, 1],
        [-1, -1],
        [-1, 1],
        [2, 0],
        [-2, 0],
        [0, 2],
        [0, -2],
    ] {
        b.place(p.orange, x + dx, y, z + dz);
    }
    let mut sand =
        |b: &Builder<L>, sx: i32, sy: i32, sz: i32| scattered.sand.push(b.pos(sx, sy, sz));
    b.place(p.orange, x + 3, y, z);
    sand(b, x + 3, y + 1, z);
    sand(b, x + 3, y + 2, z);
    b.place(p.cut, x + 4, y + 1, z);
    b.place(p.chiseled, x + 4, y + 2, z);
    b.place(p.orange, x - 3, y, z);
    sand(b, x - 3, y + 1, z);
    sand(b, x - 3, y + 2, z);
    b.place(p.cut, x - 4, y + 1, z);
    b.place(p.chiseled, x - 4, y + 2, z);
    b.place(p.orange, x, y, z + 3);
    sand(b, x, y + 1, z + 3);
    sand(b, x, y + 2, z + 3);
    b.place(p.orange, x, y, z - 3);
    sand(b, x, y + 1, z - 3);
    sand(b, x, y + 2, z - 3);
    b.place(p.cut, x, y + 1, z - 4);
    b.place(p.chiseled, x, -2, z - 4);
}

fn place_collapsed_roof<L: TemplateLevel>(
    b: &mut Builder<L>,
    seed: i64,
    scattered: &mut ScatteredData,
    [x0, y0, z0]: [i32; 3],
    [x1, z1]: [i32; 2],
) {
    for x in x0..=x1 {
        for z in z0..=z1 {
            let state = if b.level_random(|random| random.next_float()) < ROOF_SANDSTONE_CHANCE {
                state!("minecraft:sandstone")
            } else {
                state!("minecraft:sand")
            };
            b.place(state, x, y0, z);
        }
    }
    let [wx, wy, wz] = b.pos(x0, y0, z0);
    let mut random = LegacyRandom::new(seed).fork_positional().at(wx, wy, wz);
    let roof_x = x0 + random.next_int_bounded(x1 - x0 + 1);
    let roof_z = z0 + random.next_int_bounded(z1 - z0 + 1);
    scattered.roof = Some(b.pos(roof_x, y0, roof_z));
}

fn block_pos_key([x, y, z]: [i32; 3]) -> i64 {
    ((i64::from(x) & 0x3FF_FFFF) << 38)
        | (i64::from(y) & 0xFFF)
        | ((i64::from(z) & 0x3FF_FFFF) << 12)
}

fn place_suspicious_sand<L: TemplateLevel>(placing: &mut Placing<L>, pos: [i32; 3]) {
    if !placing.chunk_bb.is_inside(pos) {
        return;
    }
    placing.set_block(pos, state!("minecraft:suspicious_sand"), UPDATE_CLIENTS);
    let table = placement().loot.desert_pyramid_archaeology.as_str();
    placing
        .level
        .set_loot_table(pos, table, &mut || block_pos_key(pos));
}

pub fn after_place<L: TemplateLevel>(pieces: &[Piece], placing: &mut Placing<L>) {
    let mut unique = BTreeSet::new();
    for piece in pieces {
        if piece.kind != PieceKind::DesertPyramidPiece {
            continue;
        }
        let PieceData::Legacy(LegacyData::Scattered(scattered)) = &piece.data else {
            continue;
        };
        unique.extend(scattered.sand.iter().map(|&[x, y, z]| (y, z, x)));
        if let Some(roof) = scattered.roof {
            place_suspicious_sand(placing, roof);
        }
    }
    let mut shuffled: Vec<[i32; 3]> = unique.iter().map(|&(y, z, x)| [x, y, z]).collect();
    let [cx, cy, cz] = bounding_box(pieces).center();
    let mut random = LegacyRandom::new(placing.seed)
        .fork_positional()
        .at(cx, cy, cz);
    shuffle(&mut shuffled, &mut random);
    let mut remaining = (unique.len() as i32)
        .min(MIN_SUSPICIOUS_SAND + random.next_int_bounded(SUSPICIOUS_SAND_RANGE));
    for pos in shuffled {
        if remaining > 0 {
            remaining -= 1;
            place_suspicious_sand(placing, pos);
        } else if placing.chunk_bb.is_inside(pos) {
            placing.set_block(pos, state!("minecraft:sand"), UPDATE_CLIENTS);
        }
    }
}
