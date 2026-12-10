use calcite_ai::{PlayerGlimpse, view_vector};
use calcite_physics::{ClipBlock, CollisionContext};

use crate::game::play::body::Collider;
use crate::world::Level;
use crate::world::clip::ClipFluid;

const SIGHT_RANGE: f64 = 128.0;

pub struct Gaze {
    pub cone: f64,
    pub adjust_for_distance: bool,
    pub see_through: bool,
}

pub fn normalize([x, y, z]: [f64; 3]) -> [f64; 3] {
    let length = (x * x + y * y + z * z).sqrt();
    if length < f64::from(1.0E-5_f32) {
        [0.0; 3]
    } else {
        [x / length, y / length, z / length]
    }
}

pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn is_looking_at_me(
    level: &Level,
    [x, _, z]: [f64; 3],
    player: &PlayerGlimpse,
    gaze: &Gaze,
    heights: &[f64],
) -> bool {
    let [yaw, pitch] = player.glimpse.rotation;
    let look = normalize(view_vector(pitch, yaw));
    let [px, _, pz] = player.glimpse.position;
    let eye = player.glimpse.eye_y;
    heights.iter().any(|&height| {
        let offset = [x - px, height - eye, z - pz];
        let distance = dot(offset, offset).sqrt();
        let scale = if gaze.adjust_for_distance {
            distance
        } else {
            1.0
        };
        dot(look, normalize(offset)) > 1.0 - gaze.cone / scale
            && sees(level, player, [x, height, z], gaze.see_through)
    })
}

fn looker_context(player: &PlayerGlimpse) -> CollisionContext {
    let collider = Collider {
        living: true,
        player: true,
        descending: player.discrete,
        walks_on_powder_snow: player.walks_on_powder_snow,
        held_item: player.held_item,
        ..Collider::default()
    };
    collider.context(player.fall_distance, player.glimpse.position[1])
}

fn sees(level: &Level, player: &PlayerGlimpse, to: [f64; 3], see_through: bool) -> bool {
    let from = [
        player.glimpse.position[0],
        player.glimpse.eye_y,
        player.glimpse.position[2],
    ];
    let span = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let block = if see_through {
        ClipBlock::Visual
    } else {
        ClipBlock::Collider
    };
    dot(span, span).sqrt() <= SIGHT_RANGE
        && level
            .clip_for(from, to, (block, ClipFluid::None), &looker_context(player))
            .miss
}
