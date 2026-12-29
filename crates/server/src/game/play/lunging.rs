use calcite_protocol::play;

use super::PlayListener;

pub const IMPULSE_GRACE: i32 = 10;

fn half_turn(angle: f32) -> (f32, f32) {
    let sin = calcite_math::sin(f64::from(angle * 0.5)) as f32;
    (sin, calcite_math::cos_from_sin(sin, angle * 0.5))
}

fn look_quaternion(x_rot: f32, y_rot: f32) -> [f32; 4] {
    let (y_sin, y_cos) = half_turn(-y_rot * calcite_java::mth::DEG_TO_RAD);
    let (x_sin, x_cos) = half_turn(x_rot * calcite_java::mth::DEG_TO_RAD);
    let (x, y, z, w) = (0.0f32, y_sin, 0.0f32, y_cos);
    [
        w * x_sin + x * x_cos,
        y * x_cos + z * x_sin,
        z * x_cos - y * x_sin,
        w * x_cos - x * x_sin,
    ]
}

pub fn look_transform(rotation: [f32; 2], [vx, vy, vz]: [f64; 3]) -> [f64; 3] {
    let [x, y, z, w] = look_quaternion(rotation[1], rotation[0]);
    let (xx, yy, zz, ww) = (x * x, y * y, z * z, w * w);
    let (xy, xz, yz, xw, zw, yw) = (x * y, x * z, y * z, x * w, z * w, y * w);
    let k = 1.0 / (xx + yy + zz + ww);
    let term = |factor: f32, value: f64| f64::from(factor) * value;
    [
        term((xx - yy - zz + ww) * k, vx)
            + (term(2.0 * (xy - zw) * k, vy) + f64::from(2.0 * (xz + yw) * k) * vz),
        term(2.0 * (xy + zw) * k, vx)
            + (term((yy - xx - zz + ww) * k, vy) + f64::from(2.0 * (yz - xw) * k) * vz),
        term(2.0 * (xz - yw) * k, vx)
            + (term(2.0 * (yz + xw) * k, vy) + f64::from((zz - xx - yy + ww) * k) * vz),
    ]
}

impl PlayListener {
    pub fn impulse(&mut self, push: [f64; 3]) -> Vec<u8> {
        let body = &mut self.movement.body;
        body.delta = [0, 1, 2].map(|axis| body.delta[axis] + push[axis]);
        self.combat.sync_velocity = false;
        self.timers.impulse_grace = self.timers.impulse_grace.max(IMPULSE_GRACE);
        play::set_entity_motion(self.entity_id, self.movement.body.delta)
    }

    pub fn exhaust(&mut self, amount: f32) {
        self.food
            .cause_exhaustion(amount, self.abilities.invulnerable());
    }

    pub fn food_level(&self) -> i32 {
        self.food.level()
    }

    pub fn fall_flying(&self) -> bool {
        self.entity_data.fall_flying()
    }
}
