use calcite_data::BlockState;
use calcite_worldgen::template::TemplateLevel;

use crate::place::monument::layout::{
    FACE_DOWN, FACE_EAST, FACE_NORTH, FACE_SOUTH, FACE_UP, FACE_WEST, Layout,
};
use crate::place::monument::{Monument, black, gray, lamp, light};
use calcite_worldgen::state;

fn is_upper(layout: &Layout, room: usize) -> bool {
    layout.rooms[room].index / 25 > 0
}

fn open(layout: &Layout, room: usize, face: usize) -> bool {
    layout.rooms[room].opening[face]
}

fn roofless(layout: &Layout, room: usize) -> bool {
    layout.rooms[room].connections[FACE_UP].is_none()
}

fn openings<L: TemplateLevel>(
    m: &mut Monument<L>,
    layout: &Layout,
    room: usize,
    y: i32,
    offsets: [i32; 2],
    faces: &[usize],
) {
    let [dx, dz] = offsets;
    for &face in faces {
        if !open(layout, room, face) {
            continue;
        }
        let ([x0, z0], [x1, z1]) = match face {
            FACE_SOUTH => ([3 + dx, dz], [4 + dx, dz]),
            FACE_NORTH => ([3 + dx, 7 + dz], [4 + dx, 7 + dz]),
            FACE_WEST => ([dx, 3 + dz], [dx, 4 + dz]),
            _ => ([7 + dx, 3 + dz], [7 + dx, 4 + dz]),
        };
        m.water([x0, y, z0], [x1, y + 1, z1]);
    }
}

pub fn entry<L: TemplateLevel>(m: &mut Monument<L>, layout: &Layout, room: usize) {
    for (from, to) in [
        ([0, 3, 0], [2, 3, 7]),
        ([5, 3, 0], [7, 3, 7]),
        ([0, 2, 0], [1, 2, 7]),
        ([6, 2, 0], [7, 2, 7]),
        ([0, 1, 0], [0, 1, 7]),
        ([7, 1, 0], [7, 1, 7]),
        ([0, 1, 7], [7, 3, 7]),
        ([1, 1, 0], [2, 3, 0]),
        ([5, 1, 0], [6, 3, 0]),
    ] {
        m.fill(from, to, light());
    }
    if open(layout, room, FACE_NORTH) {
        m.water([3, 1, 7], [4, 2, 7]);
    }
    if open(layout, room, FACE_WEST) {
        m.water([0, 1, 3], [1, 2, 4]);
    }
    if open(layout, room, FACE_EAST) {
        m.water([6, 1, 3], [7, 2, 4]);
    }
}

pub fn core<L: TemplateLevel>(m: &mut Monument<L>) {
    m.fill_only([1, 8, 0], [14, 8, 14], gray());
    m.fill([0, 7, 0], [0, 7, 15], light());
    m.fill([15, 7, 0], [15, 7, 15], light());
    m.fill([1, 7, 0], [15, 7, 0], light());
    m.fill([1, 7, 15], [14, 7, 15], light());
    for y in 1..=6 {
        let state = if y == 2 || y == 6 { gray() } else { light() };
        for x in [0, 15] {
            m.fill([x, y, 0], [x, y, 1], state);
            m.fill([x, y, 6], [x, y, 9], state);
            m.fill([x, y, 14], [x, y, 15], state);
        }
        m.fill([1, y, 0], [1, y, 0], state);
        m.fill([6, y, 0], [9, y, 0], state);
        m.fill([14, y, 0], [14, y, 0], state);
        m.fill([1, y, 15], [14, y, 15], state);
    }
    m.fill([6, 3, 6], [9, 6, 9], black());
    m.fill([7, 4, 7], [8, 5, 8], state!("minecraft:gold_block"));
    for y in [3, 6] {
        for x in [6, 9] {
            m.place(lamp(), x, y, 6);
            m.place(lamp(), x, y, 9);
        }
    }
    for (from, to) in [
        ([5, 1, 6], [5, 2, 6]),
        ([5, 1, 9], [5, 2, 9]),
        ([10, 1, 6], [10, 2, 6]),
        ([10, 1, 9], [10, 2, 9]),
        ([6, 1, 5], [6, 2, 5]),
        ([9, 1, 5], [9, 2, 5]),
        ([6, 1, 10], [6, 2, 10]),
        ([9, 1, 10], [9, 2, 10]),
        ([5, 2, 5], [5, 6, 5]),
        ([5, 2, 10], [5, 6, 10]),
        ([10, 2, 5], [10, 6, 5]),
        ([10, 2, 10], [10, 6, 10]),
        ([5, 7, 1], [5, 7, 6]),
        ([10, 7, 1], [10, 7, 6]),
        ([5, 7, 9], [5, 7, 14]),
        ([10, 7, 9], [10, 7, 14]),
        ([1, 7, 5], [6, 7, 5]),
        ([1, 7, 10], [6, 7, 10]),
        ([9, 7, 5], [14, 7, 5]),
        ([9, 7, 10], [14, 7, 10]),
        ([2, 1, 2], [2, 1, 3]),
        ([3, 1, 2], [3, 1, 2]),
        ([13, 1, 2], [13, 1, 3]),
        ([12, 1, 2], [12, 1, 2]),
        ([2, 1, 12], [2, 1, 13]),
        ([3, 1, 13], [3, 1, 13]),
        ([13, 1, 12], [13, 1, 13]),
        ([12, 1, 13], [12, 1, 13]),
    ] {
        m.fill(from, to, light());
    }
}

fn layered_walls<L: TemplateLevel>(
    m: &mut Monument<L>,
    [x1, z1]: [i32; 2],
    layers: &[(i32, BlockState)],
) {
    for &(y, state) in layers {
        m.fill([0, y, 0], [0, y, z1], state);
        m.fill([x1, y, 0], [x1, y, z1], state);
        m.fill([1, y, 0], [x1, y, 0], state);
        m.fill([1, y, z1], [x1 - 1, y, z1], state);
    }
}

pub fn double_x<L: TemplateLevel>(m: &mut Monument<L>, layout: &Layout, room: usize) {
    let east = layout.link(room, FACE_EAST);
    let west = room;
    if is_upper(layout, room) {
        m.floor(8, 0, open(layout, east, FACE_DOWN));
        m.floor(0, 0, open(layout, west, FACE_DOWN));
    }
    if roofless(layout, west) {
        m.fill_only([1, 4, 1], [7, 4, 6], gray());
    }
    if roofless(layout, east) {
        m.fill_only([8, 4, 1], [14, 4, 6], gray());
    }
    layered_walls(m, [15, 7], &[(3, light()), (2, gray()), (1, light())]);
    m.fill([5, 1, 0], [10, 1, 4], light());
    m.fill([6, 2, 0], [9, 2, 3], gray());
    m.fill([5, 3, 0], [10, 3, 4], light());
    m.place(lamp(), 6, 2, 3);
    m.place(lamp(), 9, 2, 3);
    openings(
        m,
        layout,
        west,
        1,
        [0, 0],
        &[FACE_SOUTH, FACE_NORTH, FACE_WEST],
    );
    openings(
        m,
        layout,
        east,
        1,
        [8, 0],
        &[FACE_SOUTH, FACE_NORTH, FACE_EAST],
    );
}

pub fn double_xy<L: TemplateLevel>(m: &mut Monument<L>, layout: &Layout, room: usize) {
    let east = layout.link(room, FACE_EAST);
    let west = room;
    let west_up = layout.link(west, FACE_UP);
    let east_up = layout.link(east, FACE_UP);
    if is_upper(layout, room) {
        m.floor(8, 0, open(layout, east, FACE_DOWN));
        m.floor(0, 0, open(layout, west, FACE_DOWN));
    }
    if roofless(layout, west_up) {
        m.fill_only([1, 8, 1], [7, 8, 6], gray());
    }
    if roofless(layout, east_up) {
        m.fill_only([8, 8, 1], [14, 8, 6], gray());
    }
    let layers: Vec<(i32, BlockState)> = (1..=7)
        .map(|y| (y, if y == 2 || y == 6 { gray() } else { light() }))
        .collect();
    layered_walls(m, [15, 7], &layers);
    for (from, to) in [
        ([2, 1, 3], [2, 7, 4]),
        ([3, 1, 2], [4, 7, 2]),
        ([3, 1, 5], [4, 7, 5]),
        ([13, 1, 3], [13, 7, 4]),
        ([11, 1, 2], [12, 7, 2]),
        ([11, 1, 5], [12, 7, 5]),
        ([5, 1, 3], [5, 3, 4]),
        ([10, 1, 3], [10, 3, 4]),
        ([5, 7, 2], [10, 7, 5]),
        ([5, 5, 2], [5, 7, 2]),
        ([10, 5, 2], [10, 7, 2]),
        ([5, 5, 5], [5, 7, 5]),
        ([10, 5, 5], [10, 7, 5]),
    ] {
        m.fill(from, to, light());
    }
    for [x, z] in [[6, 2], [9, 2], [6, 5], [9, 5]] {
        m.place(light(), x, 6, z);
    }
    m.fill([5, 4, 3], [6, 4, 4], light());
    m.fill([9, 4, 3], [10, 4, 4], light());
    for [x, z] in [[5, 2], [5, 5], [10, 2], [10, 5]] {
        m.place(lamp(), x, 4, z);
    }
    openings(
        m,
        layout,
        west,
        1,
        [0, 0],
        &[FACE_SOUTH, FACE_NORTH, FACE_WEST],
    );
    openings(
        m,
        layout,
        east,
        1,
        [8, 0],
        &[FACE_SOUTH, FACE_NORTH, FACE_EAST],
    );
    openings(
        m,
        layout,
        west_up,
        5,
        [0, 0],
        &[FACE_SOUTH, FACE_NORTH, FACE_WEST],
    );
    openings(
        m,
        layout,
        east_up,
        5,
        [8, 0],
        &[FACE_SOUTH, FACE_NORTH, FACE_EAST],
    );
}

pub fn double_y<L: TemplateLevel>(m: &mut Monument<L>, layout: &Layout, room: usize) {
    if is_upper(layout, room) {
        m.floor(0, 0, open(layout, room, FACE_DOWN));
    }
    let above = layout.link(room, FACE_UP);
    if roofless(layout, above) {
        m.fill_only([1, 8, 1], [6, 8, 6], gray());
    }
    for (from, to) in [
        ([0, 4, 0], [0, 4, 7]),
        ([7, 4, 0], [7, 4, 7]),
        ([1, 4, 0], [6, 4, 0]),
        ([1, 4, 7], [6, 4, 7]),
        ([2, 4, 1], [2, 4, 2]),
        ([1, 4, 2], [1, 4, 2]),
        ([5, 4, 1], [5, 4, 2]),
        ([6, 4, 2], [6, 4, 2]),
        ([2, 4, 5], [2, 4, 6]),
        ([1, 4, 5], [1, 4, 5]),
        ([5, 4, 5], [5, 4, 6]),
        ([6, 4, 5], [6, 4, 5]),
    ] {
        m.fill(from, to, light());
    }
    let mut definition = room;
    for y in [1, 5] {
        for face in [FACE_SOUTH, FACE_NORTH, FACE_WEST, FACE_EAST] {
            let along_x = face == FACE_SOUTH || face == FACE_NORTH;
            let fixed = if face == FACE_SOUTH || face == FACE_WEST {
                0
            } else {
                7
            };
            let at = |a: i32, b: i32| {
                if along_x {
                    [a, b, fixed]
                } else {
                    [fixed, b, a]
                }
            };
            if open(layout, definition, face) {
                m.fill(at(2, y), at(2, y + 2), light());
                m.fill(at(5, y), at(5, y + 2), light());
                m.fill(at(3, y + 2), at(4, y + 2), light());
            } else {
                m.fill(at(0, y), at(7, y + 2), light());
                m.fill(at(0, y + 1), at(7, y + 1), gray());
            }
        }
        definition = above;
    }
}

pub fn double_yz<L: TemplateLevel>(m: &mut Monument<L>, layout: &Layout, room: usize) {
    let north = layout.link(room, FACE_NORTH);
    let south = room;
    let north_up = layout.link(north, FACE_UP);
    let south_up = layout.link(south, FACE_UP);
    if is_upper(layout, room) {
        m.floor(0, 8, open(layout, north, FACE_DOWN));
        m.floor(0, 0, open(layout, south, FACE_DOWN));
    }
    if roofless(layout, south_up) {
        m.fill_only([1, 8, 1], [6, 8, 7], gray());
    }
    if roofless(layout, north_up) {
        m.fill_only([1, 8, 8], [6, 8, 14], gray());
    }
    for y in 1..=7 {
        let state = if y == 2 || y == 6 { gray() } else { light() };
        m.fill([0, y, 0], [0, y, 15], state);
        m.fill([7, y, 0], [7, y, 15], state);
        m.fill([1, y, 0], [6, y, 0], state);
        m.fill([1, y, 15], [6, y, 15], state);
    }
    for y in 1..=7 {
        let state = if y == 2 || y == 6 { lamp() } else { black() };
        m.fill([3, y, 7], [4, y, 8], state);
    }
    openings(
        m,
        layout,
        south,
        1,
        [0, 0],
        &[FACE_SOUTH, FACE_EAST, FACE_WEST],
    );
    openings(
        m,
        layout,
        north,
        1,
        [0, 8],
        &[FACE_NORTH, FACE_WEST, FACE_EAST],
    );
    if open(layout, south_up, FACE_SOUTH) {
        m.water([3, 5, 0], [4, 6, 0]);
    }
    if open(layout, south_up, FACE_EAST) {
        m.water([7, 5, 3], [7, 6, 4]);
        m.fill([5, 4, 2], [6, 4, 5], light());
        m.fill([6, 1, 2], [6, 3, 2], light());
        m.fill([6, 1, 5], [6, 3, 5], light());
    }
    if open(layout, south_up, FACE_WEST) {
        m.water([0, 5, 3], [0, 6, 4]);
        m.fill([1, 4, 2], [2, 4, 5], light());
        m.fill([1, 1, 2], [1, 3, 2], light());
        m.fill([1, 1, 5], [1, 3, 5], light());
    }
    if open(layout, north_up, FACE_NORTH) {
        m.water([3, 5, 15], [4, 6, 15]);
    }
    if open(layout, north_up, FACE_WEST) {
        m.water([0, 5, 11], [0, 6, 12]);
        m.fill([1, 4, 10], [2, 4, 13], light());
        m.fill([1, 1, 10], [1, 3, 10], light());
        m.fill([1, 1, 13], [1, 3, 13], light());
    }
    if open(layout, north_up, FACE_EAST) {
        m.water([7, 5, 11], [7, 6, 12]);
        m.fill([5, 4, 10], [6, 4, 13], light());
        m.fill([6, 1, 10], [6, 3, 10], light());
        m.fill([6, 1, 13], [6, 3, 13], light());
    }
}

pub fn double_z<L: TemplateLevel>(m: &mut Monument<L>, layout: &Layout, room: usize) {
    let north = layout.link(room, FACE_NORTH);
    let south = room;
    if is_upper(layout, room) {
        m.floor(0, 8, open(layout, north, FACE_DOWN));
        m.floor(0, 0, open(layout, south, FACE_DOWN));
    }
    if roofless(layout, south) {
        m.fill_only([1, 4, 1], [6, 4, 7], gray());
    }
    if roofless(layout, north) {
        m.fill_only([1, 4, 8], [6, 4, 14], gray());
    }
    for (y, state) in [(3, light()), (2, gray()), (1, light())] {
        m.fill([0, y, 0], [0, y, 15], state);
        m.fill([7, y, 0], [7, y, 15], state);
        m.fill([1, y, 0], [7, y, 0], state);
        m.fill([1, y, 15], [6, y, 15], state);
    }
    for (from, to) in [
        ([1, 1, 1], [1, 1, 2]),
        ([6, 1, 1], [6, 1, 2]),
        ([1, 3, 1], [1, 3, 2]),
        ([6, 3, 1], [6, 3, 2]),
        ([1, 1, 13], [1, 1, 14]),
        ([6, 1, 13], [6, 1, 14]),
        ([1, 3, 13], [1, 3, 14]),
        ([6, 3, 13], [6, 3, 14]),
        ([2, 1, 6], [2, 3, 6]),
        ([5, 1, 6], [5, 3, 6]),
        ([2, 1, 9], [2, 3, 9]),
        ([5, 1, 9], [5, 3, 9]),
        ([3, 2, 6], [4, 2, 6]),
        ([3, 2, 9], [4, 2, 9]),
        ([2, 2, 7], [2, 2, 8]),
        ([5, 2, 7], [5, 2, 8]),
    ] {
        m.fill(from, to, light());
    }
    for [x, z] in [[2, 5], [5, 5], [2, 10], [5, 10]] {
        m.place(lamp(), x, 2, z);
    }
    for [x, z] in [[2, 5], [5, 5], [2, 10], [5, 10]] {
        m.place(light(), x, 3, z);
    }
    openings(
        m,
        layout,
        south,
        1,
        [0, 0],
        &[FACE_SOUTH, FACE_EAST, FACE_WEST],
    );
    openings(
        m,
        layout,
        north,
        1,
        [0, 8],
        &[FACE_NORTH, FACE_WEST, FACE_EAST],
    );
}
