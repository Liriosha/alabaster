pub type Vec3 = [f64; 3];

const NORMALIZE_EPSILON: f32 = 1.0e-5;

pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale(a: Vec3, factor: f64) -> Vec3 {
    [a[0] * factor, a[1] * factor, a[2] * factor]
}

pub fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn length_squared(a: Vec3) -> f64 {
    a[0] * a[0] + a[1] * a[1] + a[2] * a[2]
}

pub fn length(a: Vec3) -> f64 {
    length_squared(a).sqrt()
}

pub fn horizontal(a: Vec3) -> Vec3 {
    [a[0], 0.0, a[2]]
}

pub fn horizontal_squared(a: Vec3) -> f64 {
    a[0] * a[0] + a[2] * a[2]
}

pub fn horizontal_distance(a: Vec3) -> f64 {
    horizontal_squared(a).sqrt()
}

pub fn distance_squared(a: Vec3, b: Vec3) -> f64 {
    length_squared(sub(a, b))
}

pub fn distance(a: Vec3, b: Vec3) -> f64 {
    distance_squared(a, b).sqrt()
}

pub fn normalize(a: Vec3) -> Vec3 {
    let length = length(a);
    if length < f64::from(NORMALIZE_EPSILON) {
        [0.0; 3]
    } else {
        [a[0] / length, a[1] / length, a[2] / length]
    }
}

pub fn of_ints([x, y, z]: [i32; 3]) -> Vec3 {
    [f64::from(x), f64::from(y), f64::from(z)]
}

pub fn bottom_center([x, y, z]: [i32; 3]) -> Vec3 {
    [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]
}

pub fn degrees_of(z: f64, x: f64) -> f32 {
    calcite_java::mth::rad_to_deg_double_pi(calcite_math::atan2(z, x)) as f32
}
