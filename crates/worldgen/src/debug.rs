use std::sync::LazyLock;

use calcite_data::BlockState;

use crate::providers::GeneratorShape;

pub const DEBUG_SHAPE: GeneratorShape = GeneratorShape {
    min_y: 0,
    height: 384,
    sea_level: 63,
    legacy_random_source: false,
};
pub const BARRIER_HEIGHT: i32 = 60;
pub const STATE_HEIGHT: i32 = 70;

static GRID: LazyLock<(i32, i32)> = LazyLock::new(|| {
    let count = BlockState::count() as f32;
    let width = count.sqrt().ceil() as i32;
    let height = (count / width as f32).ceil() as i32;
    (width, height)
});

pub fn debug_state(x: i32, z: i32) -> BlockState {
    if x <= 0 || z <= 0 || x % 2 == 0 || z % 2 == 0 {
        return BlockState::AIR;
    }
    let (width, height) = *GRID;
    let (x, z) = (x / 2, z / 2);
    if x > width || z > height {
        return BlockState::AIR;
    }
    let index = x.wrapping_mul(width).wrapping_add(z).unsigned_abs();
    u16::try_from(index)
        .ok()
        .and_then(BlockState::from_id)
        .unwrap_or(BlockState::AIR)
}
