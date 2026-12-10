const NORMALIZE_EPSILON: f64 = 1.0e-5f32 as f64;

pub fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn subtract(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale(a: [f64; 3], factor: f64) -> [f64; 3] {
    a.map(|axis| axis * factor)
}

pub fn length_sqr([x, y, z]: [f64; 3]) -> f64 {
    x * x + y * y + z * z
}

pub fn length(a: [f64; 3]) -> f64 {
    length_sqr(a).sqrt()
}

pub fn normalize(a: [f64; 3]) -> [f64; 3] {
    let length = length(a);
    if length < NORMALIZE_EPSILON {
        [0.0; 3]
    } else {
        a.map(|axis| axis / length)
    }
}

pub fn block_of(a: [f64; 3]) -> [i32; 3] {
    a.map(|axis| axis.floor() as i32)
}
