use crate::definition::{PlacementKind, structure_sets};
use crate::placement::potential_chunk;

pub fn locate_pos(set: usize, [x, z]: [i32; 2]) -> [i32; 3] {
    let [offset_x, offset_y, offset_z] = structure_sets()[set].placement.locate_offset;
    [
        (x << 4).wrapping_add(offset_x),
        offset_y,
        (z << 4).wrapping_add(offset_z),
    ]
}

pub fn is_random_spread(set: usize) -> bool {
    matches!(
        structure_sets()[set].placement.kind,
        PlacementKind::RandomSpread { .. }
    )
}

pub fn ring_candidates(
    set: usize,
    seed: i64,
    [origin_x, origin_z]: [i32; 2],
    radius: i32,
) -> impl Iterator<Item = [i32; 2]> {
    let placement = &structure_sets()[set].placement;
    let PlacementKind::RandomSpread { spacing, .. } = placement.kind else {
        panic!("only random spread placements are searched in rings");
    };
    (-radius..=radius).flat_map(move |x| {
        let x_edge = x == -radius || x == radius;
        (-radius..=radius)
            .filter(move |&z| x_edge || z == -radius || z == radius)
            .map(move |z| {
                let sector_x = origin_x.wrapping_add(spacing.wrapping_mul(x));
                let sector_z = origin_z.wrapping_add(spacing.wrapping_mul(z));
                potential_chunk(placement, seed, sector_x, sector_z)
            })
    })
}
