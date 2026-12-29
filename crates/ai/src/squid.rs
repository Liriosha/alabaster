use calcite_java::mth;
use calcite_random::{LegacyRandom, RandomSource};

const FULL_TURN: f64 = std::f64::consts::TAU;
const HALF_TURN: f32 = std::f32::consts::PI;
const SPEED_CHANGE_CHANCE: i32 = 10;
const BASE_TENTACLE_SPEED: f32 = 0.2;
const PUSH_PHASE: f64 = 0.75;
const GLIDE_DRAG: f64 = 0.9;
const TURN_SHARE: f32 = 0.1;
const SINK_SHARE: f32 = 0.02;
const SINK_PITCH: f32 = -90.0;
const LEVITATION_RISE: f64 = 0.05;
const MOVING: f64 = 1.0e-5_f32 as f64;

pub fn tentacle_speed(random: &mut LegacyRandom) -> f32 {
    1.0 / (random.next_float() + 1.0) * BASE_TENTACLE_SPEED
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SquidMotion {
    pub tentacle_movement: f32,
    pub tentacle_speed: f32,
    pub movement_vector: [f64; 3],
    pub x_body_rot: f32,
    pub x_body_rot_o: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Surroundings {
    pub in_water: bool,
    pub levitation: Option<i32>,
    pub gravity: f64,
    pub air_drag: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub pulsed: bool,
    pub y_rot: Option<f32>,
}

impl SquidMotion {
    pub fn new(random: &mut LegacyRandom) -> SquidMotion {
        SquidMotion {
            tentacle_speed: tentacle_speed(random),
            ..SquidMotion::default()
        }
    }

    pub fn moving(&self) -> bool {
        let [x, y, z] = self.movement_vector;
        x * x + y * y + z * z > MOVING
    }

    pub fn step(
        &mut self,
        random: &mut LegacyRandom,
        around: &Surroundings,
        delta: &mut [f64; 3],
        y_body_rot: &mut f32,
    ) -> Stroke {
        self.x_body_rot_o = self.x_body_rot;
        self.tentacle_movement += self.tentacle_speed;
        let mut pulsed = false;
        if f64::from(self.tentacle_movement) > FULL_TURN {
            self.tentacle_movement -= FULL_TURN as f32;
            if random.next_int_bounded(SPEED_CHANGE_CHANCE) == 0 {
                self.tentacle_speed = tentacle_speed(random);
            }
            pulsed = true;
        }
        if !around.in_water {
            let rise = match around.levitation {
                Some(amplifier) => LEVITATION_RISE * f64::from(amplifier + 1),
                None => delta[1] - around.gravity,
            };
            *delta = [0.0, rise * f64::from(around.air_drag), 0.0];
            self.x_body_rot += (SINK_PITCH - self.x_body_rot) * SINK_SHARE;
            return Stroke {
                pulsed,
                y_rot: None,
            };
        }
        if self.tentacle_movement < HALF_TURN {
            let phase = self.tentacle_movement / HALF_TURN;
            if f64::from(phase) > PUSH_PHASE {
                *delta = self.movement_vector;
            }
        } else {
            *delta = delta.map(|axis| axis * GLIDE_DRAG);
        }
        let [x, y, z] = *delta;
        let horizontal = (x * x + z * z).sqrt();
        *y_body_rot += (-(mth::atan2(x, z) as f32) * mth::RAD_TO_DEG - *y_body_rot) * TURN_SHARE;
        self.x_body_rot +=
            (-(mth::atan2(horizontal, y) as f32) * mth::RAD_TO_DEG - self.x_body_rot) * TURN_SHARE;
        Stroke {
            pulsed,
            y_rot: Some(*y_body_rot),
        }
    }
}
