use crate::place::monument::{Monument, black, gray, lamp, light};
use calcite_worldgen::template::TemplateLevel;

const MIN_WATER_TOP: i32 = 64;
const PILLARS: i32 = 7;

pub fn place<L: TemplateLevel>(m: &mut Monument<L>) {
    let water_height = m.sea_level.max(MIN_WATER_TOP) - m.b.frame.bb.min_y;
    m.water([0, 0, 0], [58, water_height, 58]);
    wing(m, false, 0);
    wing(m, true, 33);
    entrance_archs(m);
    entrance_wall(m);
    roof(m);
    lower_wall(m);
    middle_wall(m);
    upper_wall(m);
    for pillar_x in 0..PILLARS {
        let mut pillar_z = 0;
        while pillar_z < PILLARS {
            if pillar_z == 0 && pillar_x == 3 {
                pillar_z = 6;
            }
            let [bx, bz] = [pillar_x * 9, pillar_z * 9];
            for w in 0..4 {
                for d in 0..4 {
                    m.place(light(), bx + w, 0, bz + d);
                    m.b.fill_column_down(light(), bx + w, -1, bz + d);
                }
            }
            pillar_z += if pillar_x != 0 && pillar_x != 6 { 6 } else { 1 };
        }
    }
    for i in 0..5 {
        m.water([-1 - i, i * 2, -1 - i], [-1 - i, 23, 58 + i]);
        m.water([58 + i, i * 2, -1 - i], [58 + i, 23, 58 + i]);
        m.water([-i, i * 2, -1 - i], [57 + i, 23, -1 - i]);
        m.water([-i, i * 2, 58 + i], [57 + i, 23, 58 + i]);
    }
}

fn wing<L: TemplateLevel>(m: &mut Monument<L>, flipped: bool, x: i32) {
    if !m.chunk_intersects(x, 0, x + 23, 20) {
        return;
    }
    m.fill([x, 0, 0], [x + 24, 0, 20], gray());
    m.water([x, 1, 0], [x + 24, 10, 20]);
    for i in 0..4 {
        m.fill([x + i, i + 1, i], [x + i, i + 1, 20], light());
        m.fill([x + i + 7, i + 5, i + 7], [x + i + 7, i + 5, 20], light());
        m.fill([x + 17 - i, i + 5, i + 7], [x + 17 - i, i + 5, 20], light());
        m.fill([x + 24 - i, i + 1, i], [x + 24 - i, i + 1, 20], light());
        m.fill([x + i + 1, i + 1, i], [x + 23 - i, i + 1, i], light());
        m.fill(
            [x + i + 8, i + 5, i + 7],
            [x + 16 - i, i + 5, i + 7],
            light(),
        );
    }
    m.fill([x + 4, 4, 4], [x + 6, 4, 20], gray());
    m.fill([x + 7, 4, 4], [x + 17, 4, 6], gray());
    m.fill([x + 18, 4, 4], [x + 20, 4, 20], gray());
    m.fill([x + 11, 8, 11], [x + 13, 8, 20], gray());
    for z in [12, 15, 18] {
        m.place(light(), x + 12, 9, z);
    }
    let left = x + if flipped { 19 } else { 5 };
    let right = x + if flipped { 5 } else { 19 };
    for z in (5..=20).rev().step_by(3) {
        m.place(light(), left, 5, z);
    }
    for z in (7..=19).rev().step_by(3) {
        m.place(light(), right, 5, z);
    }
    for i in 0..4 {
        let pos = if flipped {
            x + 24 - (17 - i * 3)
        } else {
            x + 17 - i * 3
        };
        m.place(light(), pos, 5, 5);
    }
    m.place(light(), right, 5, 5);
    m.fill([x + 11, 1, 12], [x + 13, 7, 12], gray());
    m.fill([x + 12, 1, 11], [x + 12, 7, 13], gray());
}

fn entrance_archs<L: TemplateLevel>(m: &mut Monument<L>) {
    if !m.chunk_intersects(22, 5, 35, 17) {
        return;
    }
    m.water([25, 0, 0], [32, 8, 20]);
    for i in 0..4 {
        let z = 5 + i * 4;
        m.fill([24, 2, z], [24, 4, z], light());
        m.fill([22, 4, z], [23, 4, z], light());
        m.place(light(), 25, 5, z);
        m.place(light(), 26, 6, z);
        m.place(lamp(), 26, 5, z);
        m.fill([33, 2, z], [33, 4, z], light());
        m.fill([34, 4, z], [35, 4, z], light());
        m.place(light(), 32, 5, z);
        m.place(light(), 31, 6, z);
        m.place(lamp(), 31, 5, z);
        m.fill([27, 6, z], [30, 6, z], gray());
    }
}

fn entrance_wall<L: TemplateLevel>(m: &mut Monument<L>) {
    if !m.chunk_intersects(15, 20, 42, 21) {
        return;
    }
    m.fill([15, 0, 21], [42, 0, 21], gray());
    m.water([26, 1, 21], [31, 3, 21]);
    for [x0, y, x1] in [[21, 12, 36], [17, 11, 40], [16, 10, 41]] {
        m.fill([x0, y, 21], [x1, y, 21], gray());
    }
    m.fill([15, 7, 21], [42, 9, 21], gray());
    for [x0, y, x1] in [
        [16, 6, 41],
        [17, 5, 40],
        [21, 4, 36],
        [22, 3, 26],
        [31, 3, 35],
        [23, 2, 25],
        [32, 2, 34],
    ] {
        m.fill([x0, y, 21], [x1, y, 21], gray());
    }
    m.fill([28, 4, 20], [29, 4, 21], light());
    for [x, y] in [[27, 3], [30, 3], [26, 2], [31, 2], [25, 1], [32, 1]] {
        m.place(light(), x, y, 21);
    }
    for i in 0..7 {
        m.place(black(), 28 - i, 6 + i, 21);
        m.place(black(), 29 + i, 6 + i, 21);
    }
    for i in 0..4 {
        m.place(black(), 28 - i, 9 + i, 21);
        m.place(black(), 29 + i, 9 + i, 21);
    }
    m.place(black(), 28, 12, 21);
    m.place(black(), 29, 12, 21);
    for i in 0..3 {
        m.place(black(), 22 - i * 2, 8, 21);
        m.place(black(), 22 - i * 2, 9, 21);
        m.place(black(), 35 + i * 2, 8, 21);
        m.place(black(), 35 + i * 2, 9, 21);
    }
    for [x0, y0, x1, y1] in [
        [15, 13, 42, 15],
        [15, 1, 15, 6],
        [16, 1, 16, 5],
        [17, 1, 20, 4],
        [21, 1, 21, 3],
        [22, 1, 22, 2],
        [23, 1, 24, 1],
        [42, 1, 42, 6],
        [41, 1, 41, 5],
        [37, 1, 40, 4],
        [36, 1, 36, 3],
        [33, 1, 34, 1],
        [35, 1, 35, 2],
    ] {
        m.water([x0, y0, 21], [x1, y1, 21]);
    }
}

fn roof<L: TemplateLevel>(m: &mut Monument<L>) {
    if !m.chunk_intersects(21, 21, 36, 36) {
        return;
    }
    m.fill([21, 0, 22], [36, 0, 36], gray());
    m.water([21, 1, 22], [36, 23, 36]);
    for i in 0..4 {
        m.fill([21 + i, 13 + i, 21 + i], [36 - i, 13 + i, 21 + i], light());
        m.fill([21 + i, 13 + i, 36 - i], [36 - i, 13 + i, 36 - i], light());
        m.fill([21 + i, 13 + i, 22 + i], [21 + i, 13 + i, 35 - i], light());
        m.fill([36 - i, 13 + i, 22 + i], [36 - i, 13 + i, 35 - i], light());
    }
    m.fill([25, 16, 25], [32, 16, 32], gray());
    for [x, z] in [[25, 25], [32, 25], [25, 32], [32, 32]] {
        m.fill([x, 17, z], [x, 19, z], light());
    }
    for [[x0, z0], [x1, z1], [x2, z2]] in [
        [[26, 26], [27, 27], [27, 27]],
        [[26, 31], [27, 30], [27, 30]],
        [[31, 31], [30, 30], [30, 30]],
        [[31, 26], [30, 27], [30, 27]],
    ] {
        m.place(light(), x0, 20, z0);
        m.place(light(), x1, 21, z1);
        m.place(lamp(), x2, 20, z2);
    }
    m.fill([28, 21, 27], [29, 21, 27], gray());
    m.fill([27, 21, 28], [27, 21, 29], gray());
    m.fill([28, 21, 30], [29, 21, 30], gray());
    m.fill([30, 21, 28], [30, 21, 29], gray());
}

fn lower_wall<L: TemplateLevel>(m: &mut Monument<L>) {
    if m.chunk_intersects(0, 21, 6, 58) {
        m.fill([0, 0, 21], [6, 0, 57], gray());
        m.water([0, 1, 21], [6, 7, 57]);
        m.fill([4, 4, 21], [6, 4, 53], gray());
        for i in 0..4 {
            m.fill([i, i + 1, 21], [i, i + 1, 57 - i], light());
        }
        for z in (23..53).step_by(3) {
            m.place(light(), 5, 5, z);
        }
        m.place(light(), 5, 5, 52);
        for i in 0..4 {
            m.fill([i, i + 1, 21], [i, i + 1, 57 - i], light());
        }
        m.fill([4, 1, 52], [6, 3, 52], gray());
        m.fill([5, 1, 51], [5, 3, 53], gray());
    }
    if m.chunk_intersects(51, 21, 58, 58) {
        m.fill([51, 0, 21], [57, 0, 57], gray());
        m.water([51, 1, 21], [57, 7, 57]);
        m.fill([51, 4, 21], [53, 4, 53], gray());
        for i in 0..4 {
            m.fill([57 - i, i + 1, 21], [57 - i, i + 1, 57 - i], light());
        }
        for z in (23..53).step_by(3) {
            m.place(light(), 52, 5, z);
        }
        m.place(light(), 52, 5, 52);
        m.fill([51, 1, 52], [53, 3, 52], gray());
        m.fill([52, 1, 51], [52, 3, 53], gray());
    }
    if m.chunk_intersects(0, 51, 57, 57) {
        m.fill([7, 0, 51], [50, 0, 57], gray());
        m.water([7, 1, 51], [50, 10, 57]);
        for i in 0..4 {
            m.fill([i + 1, i + 1, 57 - i], [56 - i, i + 1, 57 - i], light());
        }
    }
}

fn middle_wall<L: TemplateLevel>(m: &mut Monument<L>) {
    if m.chunk_intersects(7, 21, 13, 50) {
        m.fill([7, 0, 21], [13, 0, 50], gray());
        m.water([7, 1, 21], [13, 10, 50]);
        m.fill([11, 8, 21], [13, 8, 53], gray());
        for i in 0..4 {
            m.fill([i + 7, i + 5, 21], [i + 7, i + 5, 54], light());
        }
        for z in (21..=45).step_by(3) {
            m.place(light(), 12, 9, z);
        }
    }
    if m.chunk_intersects(44, 21, 50, 54) {
        m.fill([44, 0, 21], [50, 0, 50], gray());
        m.water([44, 1, 21], [50, 10, 50]);
        m.fill([44, 8, 21], [46, 8, 53], gray());
        for i in 0..4 {
            m.fill([50 - i, i + 5, 21], [50 - i, i + 5, 54], light());
        }
        for z in (21..=45).step_by(3) {
            m.place(light(), 45, 9, z);
        }
    }
    if m.chunk_intersects(8, 44, 49, 54) {
        m.fill([14, 0, 44], [43, 0, 50], gray());
        m.water([14, 1, 44], [43, 10, 50]);
        for x in (12..=45).step_by(3) {
            m.place(light(), x, 9, 45);
            m.place(light(), x, 9, 52);
            if [12, 18, 24, 33, 39, 45].contains(&x) {
                for [y, z] in [
                    [9, 47],
                    [9, 50],
                    [10, 45],
                    [10, 46],
                    [10, 51],
                    [10, 52],
                    [11, 47],
                    [11, 50],
                    [12, 48],
                    [12, 49],
                ] {
                    m.place(light(), x, y, z);
                }
            }
        }
        for i in 0..3 {
            m.fill([8 + i, 5 + i, 54], [49 - i, 5 + i, 54], gray());
        }
        m.fill([11, 8, 54], [46, 8, 54], light());
        m.fill([14, 8, 44], [43, 8, 53], gray());
    }
}

fn upper_wall<L: TemplateLevel>(m: &mut Monument<L>) {
    if m.chunk_intersects(14, 21, 20, 43) {
        m.fill([14, 0, 21], [20, 0, 43], gray());
        m.water([14, 1, 22], [20, 14, 43]);
        m.fill([18, 12, 22], [20, 12, 39], gray());
        m.fill([18, 12, 21], [20, 12, 21], light());
        for i in 0..4 {
            m.fill([i + 14, i + 9, 21], [i + 14, i + 9, 43 - i], light());
        }
        for z in (23..=39).step_by(3) {
            m.place(light(), 19, 13, z);
        }
    }
    if m.chunk_intersects(37, 21, 43, 43) {
        m.fill([37, 0, 21], [43, 0, 43], gray());
        m.water([37, 1, 22], [43, 14, 43]);
        m.fill([37, 12, 22], [39, 12, 39], gray());
        m.fill([37, 12, 21], [39, 12, 21], light());
        for i in 0..4 {
            m.fill([43 - i, i + 9, 21], [43 - i, i + 9, 43 - i], light());
        }
        for z in (23..=39).step_by(3) {
            m.place(light(), 38, 13, z);
        }
    }
    if m.chunk_intersects(15, 37, 42, 43) {
        m.fill([21, 0, 37], [36, 0, 43], gray());
        m.water([21, 1, 37], [36, 14, 43]);
        m.fill([21, 12, 37], [36, 12, 39], gray());
        for i in 0..4 {
            m.fill([15 + i, i + 9, 43 - i], [42 - i, i + 9, 43 - i], light());
        }
        for x in (21..=36).step_by(3) {
            m.place(light(), x, 13, 38);
        }
    }
}
