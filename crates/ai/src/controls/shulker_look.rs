use calcite_java::mth::{atan2, rad_to_deg};

const NEAR: f32 = 1.0e-5;
const PI: f32 = std::f32::consts::PI;
const HALF_PI: f32 = std::f32::consts::FRAC_PI_2;
const UNITS: [[f32; 3]; 6] = [
    [0.0, -1.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, -1.0],
    [0.0, 0.0, 1.0],
    [-1.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
];

fn half_turn(angle: f32) -> (f32, f32) {
    let half = angle * 0.5;
    let sin = calcite_math::sin(f64::from(half)) as f32;
    (sin, calcite_math::cos_from_sin(sin, half))
}

fn rotation_x(angle: f32) -> [f32; 4] {
    let (sin, cos) = half_turn(angle);
    [sin, 0.0, 0.0, cos]
}

fn rotation_xyz(angle_x: f32, angle_y: f32, angle_z: f32) -> [f32; 4] {
    let (sx, cx) = half_turn(angle_x);
    let (sy, cy) = half_turn(angle_y);
    let (sz, cz) = half_turn(angle_z);
    let (cycz, sysz, sycz, cysz) = (cy * cz, sy * sz, sy * cz, cy * sz);
    [
        sx * cycz + cx * sysz,
        cx * sycz - sx * cysz,
        cx * cysz + sx * sycz,
        cx * cycz - sx * sysz,
    ]
}

fn rotation(direction: u8) -> [f32; 4] {
    match direction {
        0 => rotation_x(PI),
        1 => [0.0, 0.0, 0.0, 1.0],
        2 => rotation_xyz(HALF_PI, 0.0, PI),
        3 => rotation_x(HALF_PI),
        4 => rotation_xyz(HALF_PI, 0.0, HALF_PI),
        _ => rotation_xyz(HALF_PI, 0.0, -HALF_PI),
    }
}

fn forward(direction: u8) -> [f32; 3] {
    let [x, y, z, w] = rotation(direction);
    let (xx, yy, zz, ww) = (x * x, y * y, z * z, w * w);
    let (xz, yz, xw, yw) = (x * z, y * z, x * w, y * w);
    let k = 1.0 / (xx + yy + zz + ww);
    [
        2.0 * (xz + yw) * k,
        2.0 * (yz - xw) * k,
        (zz - xx - yy + ww) * k,
    ]
}

fn cross([x, y, z]: [f32; 3], [vx, vy, vz]: [f32; 3]) -> [f32; 3] {
    [y * vz + -(z * vy), z * vx + -(x * vz), x * vy + -(y * vx)]
}

fn dot([x, y, z]: [f32; 3], [vx, vy, vz]: [f32; 3]) -> f32 {
    x * vx + (y * vy + z * vz)
}

pub fn y_rot_d(up: u8, out: [f64; 3]) -> Option<f32> {
    let forward = forward(up);
    let right = cross(UNITS[usize::from(up)], forward);
    let out = out.map(|axis| axis as f32);
    let (delta_right, delta_forward) = (dot(right, out), dot(forward, out));
    if delta_right.abs() <= NEAR && delta_forward.abs() <= NEAR {
        return None;
    }
    Some(rad_to_deg(atan2(f64::from(-delta_right), f64::from(delta_forward))) as f32)
}

#[cfg(test)]
mod tests {
    use super::y_rot_d;

    fn near(found: Option<f32>, wanted: f32) -> bool {
        found.is_some_and(|found| (found - wanted).abs() < 1.0e-3)
    }

    #[test]
    fn a_floor_shulker_turns_like_any_mob() {
        assert!(near(y_rot_d(1, [0.0, 0.0, 1.0]), 0.0));
        assert!(near(y_rot_d(1, [1.0, 0.0, 0.0]), -90.0));
        assert_eq!(y_rot_d(1, [0.0, 3.0, 0.0]), None);
    }

    #[test]
    fn a_wall_shulker_turns_in_the_wall_plane() {
        let up = y_rot_d(5, [0.0, 1.0, 0.0]).expect("up is in the plane of an east-facing shulker");
        let down =
            y_rot_d(5, [0.0, -1.0, 0.0]).expect("down is in the plane of an east-facing shulker");
        assert!((up - down).abs() > 179.0);
        assert_eq!(y_rot_d(5, [2.0, 0.0, 0.0]), None);
    }
}
