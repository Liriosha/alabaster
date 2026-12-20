use calcite_random::RandomSource;
use calcite_worldgen::template::TemplateLevel;

use crate::place::monument::layout::{
    FACE_DOWN, FACE_EAST, FACE_NORTH, FACE_SOUTH, FACE_UP, FACE_WEST, Layout,
};
use crate::place::monument::{Monument, black, gray, lamp, light, spawn_elder};
use calcite_worldgen::state;
use calcite_worldgen::template::Spawning;

fn floor_and_roof<L: TemplateLevel>(m: &mut Monument<L>, layout: &Layout, room: usize) {
    let definition = &layout.rooms[room];
    if definition.index / 25 > 0 {
        m.floor(0, 0, definition.opening[FACE_DOWN]);
    }
    if definition.connections[FACE_UP].is_none() {
        m.fill_only([1, 4, 1], [6, 4, 6], gray());
    }
}

fn banded_walls<L: TemplateLevel>(m: &mut Monument<L>) {
    for (y, state) in [(1, light()), (2, black()), (3, light())] {
        m.fill([0, y, 0], [0, y, 7], state);
        m.fill([7, y, 0], [7, y, 7], state);
        m.fill([1, y, 0], [6, y, 0], state);
        m.fill([1, y, 7], [6, y, 7], state);
    }
    m.fill([0, 1, 3], [0, 2, 4], black());
    m.fill([7, 1, 3], [7, 2, 4], black());
    m.fill([3, 1, 0], [4, 2, 0], black());
    m.fill([3, 1, 7], [4, 2, 7], black());
}

pub fn simple<L: TemplateLevel>(m: &mut Monument<L>, layout: &Layout, room: usize, design: i32) {
    floor_and_roof(m, layout, room);
    let definition = &layout.rooms[room];
    let open = definition.opening;
    let center_pillar = design != 0
        && m.b.random.next_boolean()
        && !open[FACE_DOWN]
        && !open[FACE_UP]
        && open.iter().filter(|&&opening| opening).count() > 1;
    match design {
        0 => corner_pillars(m, open),
        1 => {
            for [x, z] in [[2, 2], [2, 5], [5, 5], [5, 2]] {
                m.fill([x, 1, z], [x, 3, z], light());
            }
            for [x, z] in [[2, 2], [2, 5], [5, 5], [5, 2]] {
                m.place(lamp(), x, 2, z);
            }
            for (from, to) in [
                ([0, 1, 0], [1, 3, 0]),
                ([0, 1, 1], [0, 3, 1]),
                ([0, 1, 7], [1, 3, 7]),
                ([0, 1, 6], [0, 3, 6]),
                ([6, 1, 7], [7, 3, 7]),
                ([7, 1, 6], [7, 3, 6]),
                ([6, 1, 0], [7, 3, 0]),
                ([7, 1, 1], [7, 3, 1]),
            ] {
                m.fill(from, to, light());
            }
            for [x, z] in [
                [1, 0],
                [0, 1],
                [1, 7],
                [0, 6],
                [6, 7],
                [7, 6],
                [6, 0],
                [7, 1],
            ] {
                m.place(gray(), x, 2, z);
            }
            for (face, [x0, z0], [x1, z1]) in [
                (FACE_SOUTH, [1, 0], [6, 0]),
                (FACE_NORTH, [1, 7], [6, 7]),
                (FACE_WEST, [0, 1], [0, 6]),
                (FACE_EAST, [7, 1], [7, 6]),
            ] {
                if !open[face] {
                    m.fill([x0, 3, z0], [x1, 3, z1], light());
                    m.fill([x0, 2, z0], [x1, 2, z1], gray());
                    m.fill([x0, 1, z0], [x1, 1, z1], light());
                }
            }
        }
        2 => {
            banded_walls(m);
            for (face, from, to) in [
                (FACE_SOUTH, [3, 1, 0], [4, 2, 0]),
                (FACE_NORTH, [3, 1, 7], [4, 2, 7]),
                (FACE_WEST, [0, 1, 3], [0, 2, 4]),
                (FACE_EAST, [7, 1, 3], [7, 2, 4]),
            ] {
                if open[face] {
                    m.water(from, to);
                }
            }
        }
        _ => {}
    }
    if center_pillar {
        m.fill([3, 1, 3], [4, 1, 4], light());
        m.fill([3, 2, 3], [4, 2, 4], gray());
        m.fill([3, 3, 3], [4, 3, 4], light());
    }
}

fn corner_pillars<L: TemplateLevel>(m: &mut Monument<L>, open: [bool; 6]) {
    for ([x0, z0], [x1, z1], [gx, gz], [rx0, rz0], [rx1, rz1], [lx, lz]) in [
        ([0, 0], [2, 2], [0, 0], [1, 0], [2, 0], [1, 1]),
        ([5, 0], [7, 2], [7, 0], [5, 0], [6, 0], [6, 1]),
        ([0, 5], [2, 7], [0, 5], [1, 7], [2, 7], [1, 6]),
        ([5, 5], [7, 7], [7, 5], [5, 7], [6, 7], [6, 6]),
    ] {
        m.fill([x0, 1, z0], [x1, 1, z1], light());
        m.fill([x0, 3, z0], [x1, 3, z1], light());
        m.fill([gx, 2, gz], [gx, 2, gz + 2], gray());
        m.fill([rx0, 2, rz0], [rx1, 2, rz1], gray());
        m.place(lamp(), lx, 2, lz);
    }
    for (face, opened, closed) in [
        (
            FACE_SOUTH,
            [[3, 3, 0], [4, 3, 0]],
            [
                [[3, 3, 0], [4, 3, 1]],
                [[3, 2, 0], [4, 2, 0]],
                [[3, 1, 0], [4, 1, 1]],
            ],
        ),
        (
            FACE_NORTH,
            [[3, 3, 7], [4, 3, 7]],
            [
                [[3, 3, 6], [4, 3, 7]],
                [[3, 2, 7], [4, 2, 7]],
                [[3, 1, 6], [4, 1, 7]],
            ],
        ),
        (
            FACE_WEST,
            [[0, 3, 3], [0, 3, 4]],
            [
                [[0, 3, 3], [1, 3, 4]],
                [[0, 2, 3], [0, 2, 4]],
                [[0, 1, 3], [1, 1, 4]],
            ],
        ),
        (
            FACE_EAST,
            [[7, 3, 3], [7, 3, 4]],
            [
                [[6, 3, 3], [7, 3, 4]],
                [[7, 2, 3], [7, 2, 4]],
                [[6, 1, 3], [7, 1, 4]],
            ],
        ),
    ] {
        if open[face] {
            m.fill(opened[0], opened[1], light());
        } else {
            m.fill(closed[0][0], closed[0][1], light());
            m.fill(closed[1][0], closed[1][1], gray());
            m.fill(closed[2][0], closed[2][1], light());
        }
    }
}

pub fn simple_top<L: TemplateLevel>(m: &mut Monument<L>, layout: &Layout, room: usize) {
    floor_and_roof(m, layout, room);
    for x in 1..=6 {
        for z in 1..=6 {
            if m.b.random.next_int_bounded(3) != 0 {
                let y0 = 2 + if m.b.random.next_int_bounded(4) == 0 {
                    0
                } else {
                    1
                };
                m.fill([x, y0, z], [x, 3, z], state!("minecraft:wet_sponge"));
            }
        }
    }
    banded_walls(m);
    if layout.rooms[room].opening[FACE_SOUTH] {
        m.water([3, 1, 0], [4, 2, 0]);
    }
}

pub fn wing<L: TemplateLevel>(m: &mut Monument<L>, design: i32, entities: &mut Spawning) {
    if design == 0 {
        for i in 0..4 {
            m.fill([10 - i, 3 - i, 20 - i], [12 + i, 3 - i, 20], light());
        }
        for (from, to) in [
            ([7, 0, 6], [15, 0, 16]),
            ([6, 0, 6], [6, 3, 20]),
            ([16, 0, 6], [16, 3, 20]),
            ([7, 1, 7], [7, 1, 20]),
            ([15, 1, 7], [15, 1, 20]),
            ([7, 1, 6], [9, 3, 6]),
            ([13, 1, 6], [15, 3, 6]),
            ([8, 1, 7], [9, 1, 7]),
            ([13, 1, 7], [14, 1, 7]),
            ([9, 0, 5], [13, 0, 5]),
        ] {
            m.fill(from, to, light());
        }
        m.fill([10, 0, 7], [12, 0, 7], black());
        m.fill([8, 0, 10], [8, 0, 12], black());
        m.fill([14, 0, 10], [14, 0, 12], black());
        for z in (7..=18).rev().step_by(3) {
            m.place(lamp(), 6, 3, z);
            m.place(lamp(), 16, 3, z);
        }
        for [x, y, z] in [
            [10, 0, 10],
            [12, 0, 10],
            [10, 0, 12],
            [12, 0, 12],
            [8, 3, 6],
            [14, 3, 6],
        ] {
            m.place(lamp(), x, y, z);
        }
        for [x, z] in [[4, 4], [18, 4], [4, 18], [18, 18]] {
            m.place(light(), x, 2, z);
            m.place(lamp(), x, 1, z);
            m.place(light(), x, 0, z);
        }
        m.place(light(), 9, 7, 20);
        m.place(light(), 13, 7, 20);
        m.fill([6, 0, 21], [7, 4, 21], light());
        m.fill([15, 0, 21], [16, 4, 21], light());
        spawn_elder(m.b, entities, 11, 2, 16);
    } else if design == 1 {
        m.fill([9, 3, 18], [13, 3, 20], light());
        m.fill([9, 0, 18], [9, 2, 18], light());
        m.fill([13, 0, 18], [13, 2, 18], light());
        for x in [9, 13] {
            m.place(light(), x, 6, 20);
            m.place(lamp(), x, 5, 20);
            m.place(light(), x, 4, 20);
        }
        m.fill([7, 3, 7], [15, 3, 14], light());
        for x in [10, 12] {
            m.fill([x, 0, 10], [x, 6, 10], light());
            m.fill([x, 0, 12], [x, 6, 12], light());
            m.place(lamp(), x, 0, 10);
            m.place(lamp(), x, 0, 12);
            m.place(lamp(), x, 4, 10);
            m.place(lamp(), x, 4, 12);
        }
        for x in [8, 14] {
            m.fill([x, 0, 7], [x, 2, 7], light());
            m.fill([x, 0, 14], [x, 2, 14], light());
        }
        m.fill([8, 3, 8], [8, 3, 13], black());
        m.fill([14, 3, 8], [14, 3, 13], black());
        spawn_elder(m.b, entities, 11, 5, 13);
    }
}

pub fn penthouse<L: TemplateLevel>(m: &mut Monument<L>, entities: &mut Spawning) {
    m.fill([2, -1, 2], [11, -1, 11], light());
    m.fill([0, -1, 0], [1, -1, 11], gray());
    m.fill([12, -1, 0], [13, -1, 11], gray());
    m.fill([2, -1, 0], [11, -1, 1], gray());
    m.fill([2, -1, 12], [11, -1, 13], gray());
    m.fill([0, 0, 0], [0, 0, 13], light());
    m.fill([13, 0, 0], [13, 0, 13], light());
    m.fill([1, 0, 0], [12, 0, 0], light());
    m.fill([1, 0, 13], [12, 0, 13], light());
    for i in (2..=11).step_by(3) {
        m.place(lamp(), 0, 0, i);
        m.place(lamp(), 13, 0, i);
        m.place(lamp(), i, 0, 0);
    }
    m.fill([2, 0, 3], [4, 0, 9], light());
    m.fill([9, 0, 3], [11, 0, 9], light());
    m.fill([4, 0, 9], [9, 0, 11], light());
    for [x, z] in [[5, 8], [8, 8], [10, 10], [3, 10]] {
        m.place(light(), x, 0, z);
    }
    m.fill([3, 0, 3], [3, 0, 7], black());
    m.fill([10, 0, 3], [10, 0, 7], black());
    m.fill([6, 0, 10], [7, 0, 10], black());
    for x in [3, 10] {
        for z in (2..=8).step_by(3) {
            m.fill([x, 0, z], [x, 2, z], light());
        }
    }
    m.fill([5, 0, 10], [5, 2, 10], light());
    m.fill([8, 0, 10], [8, 2, 10], light());
    m.fill([6, -1, 7], [7, -1, 8], black());
    m.water([6, -1, 3], [7, -1, 4]);
    spawn_elder(m.b, entities, 6, 1, 6);
}
