use calcite_data::Direction;

use crate::feature::blocks::{leaf_distance, with};
use crate::feature::edges::{Bounds, VoxelShape};
use crate::feature::java_set::PosSet;
use crate::feature::level::FeatureLevel;

const MAX_DISTANCE: usize = 7;
const DISTANCES: [&str; MAX_DISTANCE] = ["0", "1", "2", "3", "4", "5", "6"];

pub fn update_leaves<L: FeatureLevel>(
    level: &mut L,
    random: &mut L::Random,
    bounds: &Bounds,
    logs: &PosSet,
    decorations: &PosSet,
    roots: &PosSet,
) -> VoxelShape {
    let mut shape = VoxelShape::new(bounds.size());
    for position in decorations.iter().chain(roots.iter()) {
        if bounds.contains(position) {
            shape.fill(bounds.local(position));
        }
    }
    let mut to_check: [PosSet; MAX_DISTANCE] = Default::default();
    for position in logs.iter() {
        to_check[0].insert(position);
    }
    let mut smallest = 0;
    loop {
        while smallest >= MAX_DISTANCE || !to_check[smallest].is_empty() {
            if smallest >= MAX_DISTANCE {
                return shape;
            }
            let position = to_check[smallest].pop_first().expect("the set isn't empty");
            if !bounds.contains(position) {
                continue;
            }
            if smallest != 0 {
                let state = level.block(position);
                level.set_block(
                    random,
                    position,
                    with(state, "distance", DISTANCES[smallest]),
                    19,
                );
            }
            shape.fill(bounds.local(position));
            for direction in Direction::ALL {
                let neighbor = direction.relative(position);
                if !bounds.contains(neighbor) || shape.is_full(bounds.local(neighbor)) {
                    continue;
                }
                if let Some(distance) = leaf_distance(level.block(neighbor)) {
                    let distance = distance.min(smallest as i32 + 1) as usize;
                    if distance < MAX_DISTANCE {
                        to_check[distance].insert(neighbor);
                        smallest = smallest.min(distance);
                    }
                }
            }
        }
        smallest += 1;
    }
}
