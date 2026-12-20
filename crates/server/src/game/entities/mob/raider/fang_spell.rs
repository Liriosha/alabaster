use calcite_data::Direction;
use calcite_java::mth::{atan2, cos, floor, sin};
use calcite_physics::{CollisionContext, SupportType, collision_shape};
use calcite_worldgen::feature::LevelReader;

use crate::physics::LevelView;
use crate::world::World;

const CLOSE_SQR: f64 = 9.0;
const RING: i32 = 5;
const RING_RADIUS: f64 = 1.5;
const OUTER_RING: i32 = 8;
const OUTER_RADIUS: f64 = 2.5;
const OUTER_DELAY: i32 = 3;
const LINE: i32 = 16;
const LINE_STEP: f64 = 1.25;
const HEADROOM: f64 = 1.0;
const PI: f32 = std::f32::consts::PI;
const ROUND: f32 = 0.4;
const OUTER_TURN: f64 = std::f64::consts::PI * 2.0 / 5.0;
const Y: usize = 1;

pub struct Fang {
    pub position: [f64; 3],
    pub yaw_radians: f32,
    pub delay: i32,
}

pub struct FangVolley {
    pub fangs: Vec<Fang>,
}

fn place_fang(
    view: &LevelView,
    (x, z): (f64, f64),
    (min_y, max_y): (f64, f64),
    angle: f32,
    delay: i32,
) -> Option<Fang> {
    let mut pos = [floor(x), floor(max_y), floor(z)];
    let lowest = floor(min_y) - 1;
    loop {
        let below = [pos[0], pos[1] - 1, pos[2]];
        let ground = view.world.block_state(view.level, below);
        if view.world.levels[view.level].face_sturdy(
            ground,
            below,
            Direction::Up,
            SupportType::Full,
        ) {
            let state = view.world.block_state(view.level, pos);
            let mut top = 0.0;
            if !state.is_air() {
                let shape = collision_shape(state, view, pos, &CollisionContext::empty());
                if !shape.is_empty() {
                    top = shape.max(Y);
                }
            }
            return Some(Fang {
                position: [x, f64::from(pos[1]) + top, z],
                yaw_radians: angle,
                delay,
            });
        }
        pos = below;
        if pos[1] < lowest {
            return None;
        }
    }
}

pub fn fang_volley(world: &World, level: usize, caster: [f64; 3], target: [f64; 3]) -> FangVolley {
    let view = LevelView { world, level };
    let heights = (
        target[1].min(caster[1]),
        target[1].max(caster[1]) + HEADROOM,
    );
    let toward = atan2(target[2] - caster[2], target[0] - caster[0]) as f32;
    let distance_sqr = (0..3)
        .map(|axis| (target[axis] - caster[axis]).powi(2))
        .sum::<f64>();
    let mut fangs = Vec::new();
    let mut add = |x: f64, z: f64, angle: f32, delay: i32| {
        fangs.extend(place_fang(&view, (x, z), heights, angle, delay));
    };
    if distance_sqr < CLOSE_SQR {
        for i in 0..RING {
            let angle = toward + i as f32 * PI * ROUND;
            add(
                caster[0] + f64::from(cos(f64::from(angle))) * RING_RADIUS,
                caster[2] + f64::from(sin(f64::from(angle))) * RING_RADIUS,
                angle,
                0,
            );
        }
        for i in 0..OUTER_RING {
            let angle = toward + i as f32 * PI * 2.0 / OUTER_RING as f32 + OUTER_TURN as f32;
            add(
                caster[0] + f64::from(cos(f64::from(angle))) * OUTER_RADIUS,
                caster[2] + f64::from(sin(f64::from(angle))) * OUTER_RADIUS,
                angle,
                OUTER_DELAY,
            );
        }
    } else {
        for i in 0..LINE {
            let reach = LINE_STEP * f64::from(i + 1);
            add(
                caster[0] + f64::from(cos(f64::from(toward))) * reach,
                caster[2] + f64::from(sin(f64::from(toward))) * reach,
                toward,
                i,
            );
        }
    }
    FangVolley { fangs }
}
