use calcite_random::RandomSource;

use crate::feature::blocks::{dist_manhattan, offset};
use crate::feature::defs::ColumnsDef;
use crate::feature::level::FeatureLevel;

const UPDATE_ALL: u32 = 3;

fn can_place_at<L: FeatureLevel>(def: &ColumnsDef, region: &L, position: [i32; 3]) -> bool {
    if !def.can_replace.test(region, position) {
        return false;
    }
    let below = region.block(offset(position, 0, -1, 0));
    !below.is_air() && !def.cannot_place_on.contains(below)
}

pub fn columns<L: FeatureLevel>(
    def: &ColumnsDef,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    if !can_place_at(def, region, origin) {
        return false;
    }
    let height = def.height.sample(random);
    let reach = height.min(def.cluster_reach.sample(random));
    let count = def.column_count.sample(random);
    let mut placed = false;
    let width = 2 * reach + 1;
    for _ in 0..count {
        let x = origin[0] - reach + random.next_int_bounded(width);
        let y = origin[1] + random.next_int_bounded(1);
        let z = origin[2] - reach + random.next_int_bounded(width);
        let position = [x, y, z];
        let blocks = height - dist_manhattan(position, origin);
        if blocks >= 0 {
            let column_reach = def.column_reach.sample(random);
            placed |= column(def, region, random, position, blocks, column_reach);
        }
    }
    placed
}

fn column<L: FeatureLevel>(
    def: &ColumnsDef,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
    height: i32,
    reach: i32,
) -> bool {
    let mut placed = false;
    for dz in -reach..=reach {
        for dx in -reach..=reach {
            let position = offset(origin, dx, 0, dz);
            let limit = dist_manhattan(position, origin);
            let start = if def.can_replace.test(region, position) {
                surface(def, region, position, limit)
            } else {
                air(def, region, position, limit)
            };
            let Some(mut cursor) = start else {
                continue;
            };
            let mut remaining = height - limit / 2;
            while remaining >= 0 {
                if def.can_replace.test(region, cursor) {
                    let state = def.block.state(region, random, cursor);
                    region.set_block(random, cursor, state, UPDATE_ALL);
                    cursor = offset(cursor, 0, 1, 0);
                    placed = true;
                } else {
                    if !def.continue_through.test(region, cursor) {
                        break;
                    }
                    cursor = offset(cursor, 0, 1, 0);
                }
                remaining -= 1;
            }
        }
    }
    placed
}

fn surface<L: FeatureLevel>(
    def: &ColumnsDef,
    region: &L,
    mut cursor: [i32; 3],
    mut limit: i32,
) -> Option<[i32; 3]> {
    while cursor[1] > region.min_y() + 1 && limit > 0 {
        limit -= 1;
        if can_place_at(def, region, cursor) {
            return Some(cursor);
        }
        cursor = offset(cursor, 0, -1, 0);
    }
    None
}

fn air<L: FeatureLevel>(
    def: &ColumnsDef,
    region: &L,
    mut cursor: [i32; 3],
    mut limit: i32,
) -> Option<[i32; 3]> {
    while cursor[1] <= region.max_y() && limit > 0 {
        limit -= 1;
        let state = region.block(cursor);
        if def.cannot_place_on.contains(state) {
            return None;
        }
        if state.is_air() {
            return Some(cursor);
        }
        cursor = offset(cursor, 0, 1, 0);
    }
    None
}
