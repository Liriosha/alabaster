mod area;
mod canyon;
mod cave;
mod mask;
mod starts;

use crate::providers::Generation;

pub use mask::CarvingMask;
pub use starts::CarverBiomes;
pub(crate) use starts::NearStarts;

const RANGE: i32 = 8;
pub(crate) const PROTECTED_BLOCKS_ON_TOP: i32 = 7;

pub(crate) fn carve(
    generation: &Generation,
    [min_y, max_y]: [i32; 2],
    near: &NearStarts,
    chunk: [i32; 2],
) -> CarvingMask {
    let mut mask = CarvingMask::new(min_y, max_y);
    for (source, starts) in near.iter() {
        let offset = [chunk[0] - source[0], chunk[1] - source[1]];
        for start in starts {
            start.carve(generation, chunk, offset, &mut mask);
        }
    }
    mask
}
