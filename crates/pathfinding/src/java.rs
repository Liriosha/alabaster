pub fn max_f32(first: f32, second: f32) -> f32 {
    if first.is_nan() {
        return first;
    }
    if first == 0.0 && second == 0.0 && first.is_sign_negative() {
        return second;
    }
    if first >= second { first } else { second }
}

pub fn min_f32(first: f32, second: f32) -> f32 {
    if first.is_nan() {
        return first;
    }
    if first == 0.0 && second == 0.0 && second.is_sign_negative() {
        return second;
    }
    if first <= second { first } else { second }
}

pub fn max_f64(first: f64, second: f64) -> f64 {
    if first.is_nan() {
        return first;
    }
    if first == 0.0 && second == 0.0 && first.is_sign_negative() {
        return second;
    }
    if first >= second { first } else { second }
}

pub fn floor_f32(value: f32) -> i32 {
    let truncated = value as i32;
    if value < truncated as f32 {
        truncated - 1
    } else {
        truncated
    }
}
