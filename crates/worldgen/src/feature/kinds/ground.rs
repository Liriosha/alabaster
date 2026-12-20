use calcite_data::BlockState;

use crate::feature::defs::Replacement;
use crate::feature::level::FeatureLevel;

pub fn fill_layer<L: FeatureLevel>(
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
    height: i32,
    state: BlockState,
) -> bool {
    let y = region.min_y() + height;
    for dx in 0..16 {
        for dz in 0..16 {
            let position = [origin[0] + dx, y, origin[2] + dz];
            if region.block(position).is_air() {
                region.set_block(random, position, state, 2);
            }
        }
    }
    true
}

pub fn replace_single_block<L: FeatureLevel>(
    targets: &[Replacement],
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    let current = region.block(origin);
    if let Some(replacement) = targets
        .iter()
        .find(|replacement| replacement.target.test(current, origin, random))
    {
        region.set_block(random, origin, replacement.state.get(), 2);
    }
    true
}
