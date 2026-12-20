use crate::feature::defs::DiskDef;
use crate::feature::level::FeatureLevel;

pub fn place<L: FeatureLevel>(
    def: &DiskDef,
    region: &mut L,
    random: &mut L::Random,
    [x, y, z]: [i32; 3],
) -> bool {
    let top = y + def.half_height;
    let bottom = y - def.half_height - 1;
    let radius = def.radius.sample(random);
    let mut placed_any = false;
    for column_z in z - radius..=z + radius {
        for column_x in x - radius..=x + radius {
            let (dx, dz) = (column_x - x, column_z - z);
            if dx * dx + dz * dz > radius * radius {
                continue;
            }
            let mut placed_above = false;
            for column_y in (bottom + 1..=top).rev() {
                let position = [column_x, column_y, column_z];
                if !def.target.test(region, position) {
                    placed_above = false;
                    continue;
                }
                if let Some(state) = def.state.optional_state(region, random, position) {
                    region.set_block(random, position, state, 2);
                    if !placed_above {
                        region.mark_above_for_post_processing(position);
                    }
                    placed_any = true;
                    placed_above = true;
                }
            }
        }
    }
    placed_any
}
