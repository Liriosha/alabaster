use calcite_random::{LegacyRandom, RandomSource};

use crate::definition::{PlacementDef, PlacementKind, ReductionMethod, structure_sets};
use crate::random::{set_large_feature_seed, set_large_feature_with_salt};
use crate::state::StructureState;

const LEGACY_TYPE_2_SALT: i32 = 10_387_320;

pub fn is_structure_chunk(state: &StructureState, set: usize, x: i32, z: i32) -> bool {
    let placement = &structure_sets()[set].placement;
    if matches!(placement.kind, PlacementKind::DimensionOrigin) {
        return state.origin() == [x, z];
    }
    is_placement_chunk(state, set, placement, x, z)
        && passes_frequency(placement, state.seed(), x, z)
        && passes_exclusion(state, placement, x, z)
}

fn is_placement_chunk(
    state: &StructureState,
    set: usize,
    placement: &PlacementDef,
    x: i32,
    z: i32,
) -> bool {
    match placement.kind {
        PlacementKind::RandomSpread { .. } => {
            potential_chunk(placement, state.seed(), x, z) == [x, z]
        }
        PlacementKind::ConcentricRings { .. } => state.is_ring_chunk(set, x, z),
        PlacementKind::DimensionOrigin => state.origin() == [x, z],
    }
}

pub fn potential_chunk(placement: &PlacementDef, seed: i64, x: i32, z: i32) -> [i32; 2] {
    let PlacementKind::RandomSpread {
        spacing,
        separation,
        triangular,
    } = placement.kind
    else {
        panic!("only random spread placements have potential chunks");
    };
    let grid_x = x.div_euclid(spacing);
    let grid_z = z.div_euclid(spacing);
    let mut random = LegacyRandom::new(0);
    set_large_feature_with_salt(&mut random, seed, grid_x, grid_z, placement.salt);
    let limit = spacing - separation;
    let mut spread = || {
        if triangular {
            (random.next_int_bounded(limit) + random.next_int_bounded(limit)) / 2
        } else {
            random.next_int_bounded(limit)
        }
    };
    let spread_x = spread();
    let spread_z = spread();
    [grid_x * spacing + spread_x, grid_z * spacing + spread_z]
}

pub fn passes_frequency(placement: &PlacementDef, seed: i64, x: i32, z: i32) -> bool {
    let probability = placement.frequency;
    if probability >= 1.0 {
        return true;
    }
    let mut random = LegacyRandom::new(0);
    match placement.reduction {
        ReductionMethod::Default => {
            set_large_feature_with_salt(&mut random, seed, placement.salt, x, z);
            random.next_float() < probability
        }
        ReductionMethod::LegacyType1 => {
            let chunk_x = x >> 4;
            let chunk_z = z >> 4;
            random.set_seed(i64::from(chunk_x ^ (chunk_z << 4)) ^ seed);
            random.next_int();
            random.next_int_bounded((1.0 / probability) as i32) == 0
        }
        ReductionMethod::LegacyType2 => {
            set_large_feature_with_salt(&mut random, seed, x, z, LEGACY_TYPE_2_SALT);
            random.next_float() < probability
        }
        ReductionMethod::LegacyType3 => {
            set_large_feature_seed(&mut random, seed, [x, z]);
            random.next_double() < f64::from(probability)
        }
    }
}

fn passes_exclusion(state: &StructureState, placement: &PlacementDef, x: i32, z: i32) -> bool {
    let Some(zone) = &placement.exclusion else {
        return true;
    };
    let other = usize::from(zone.other_set);
    let range = zone.chunk_count;
    for test_x in x - range..=x + range {
        for test_z in z - range..=z + range {
            if is_structure_chunk(state, other, test_x, test_z) {
                return false;
            }
        }
    }
    true
}
