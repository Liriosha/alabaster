use calcite_data::BlockState;

pub const SUPPORT_OFFSET: f32 = 1.0e-5;
pub const AFFECTING_OFFSET: f32 = 0.500_001;

pub fn on_pos_below(
    position: [f64; 3],
    support: Option<[i32; 3]>,
    offset: f32,
    block: impl FnOnce([i32; 3]) -> BlockState,
) -> [i32; 3] {
    let below = (position[1] - f64::from(offset)).floor() as i32;
    let Some(support) = support else {
        return [
            position[0].floor() as i32,
            below,
            position[2].floor() as i32,
        ];
    };
    if offset <= SUPPORT_OFFSET {
        return support;
    }
    let state = block(support);
    if offset <= 0.5 && state.is_fence() || state.is_wall_or_fence_gate() {
        support
    } else {
        [support[0], below, support[2]]
    }
}
