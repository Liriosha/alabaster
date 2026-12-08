const STEP_THRESHOLD: f32 = 1.0;

pub fn lerp(alpha: f32, from: f32, to: f32) -> f32 {
    from + alpha * (to - from)
}

pub fn step<T>(alpha: f32, from: T, to: T) -> T {
    if alpha >= STEP_THRESHOLD { to } else { from }
}

pub fn sample_track<T: Copy>(
    keyframes: &[(i32, T)],
    period: Option<i32>,
    ticks: i64,
    lerp: fn(f32, T, T) -> T,
) -> T {
    sample_eased_track(keyframes, period, ticks, |alpha| alpha, lerp)
}

pub fn sample_eased_track<T: Copy>(
    keyframes: &[(i32, T)],
    period: Option<i32>,
    ticks: i64,
    ease: impl Fn(f32) -> f32,
    lerp: fn(f32, T, T) -> T,
) -> T {
    let (Some(&first), Some(&last)) = (keyframes.first(), keyframes.last()) else {
        unreachable!("only tracks with keyframes are sampled");
    };
    if keyframes.len() == 1 {
        return first.1;
    }
    let mut segments = Vec::with_capacity(keyframes.len() + 1);
    if let Some(period) = period {
        segments.push((last.0 - period, last.1, first.0, first.1));
    }
    segments.extend(
        keyframes
            .windows(2)
            .map(|pair| (pair[0].0, pair[0].1, pair[1].0, pair[1].1)),
    );
    if let Some(period) = period {
        segments.push((last.0, last.1, first.0 + period, first.1));
    }
    let ticks = period.map_or(ticks, |period| ticks.rem_euclid(i64::from(period)));
    let &(from, from_value, to, to_value) = segments
        .iter()
        .find(|segment| ticks < i64::from(segment.2))
        .unwrap_or_else(|| segments.last().expect("a track has segments"));
    if ticks <= i64::from(from) {
        return from_value;
    }
    if ticks >= i64::from(to) {
        return to_value;
    }
    let alpha = (ticks - i64::from(from)) as f32 / (to - from) as f32;
    lerp(ease(alpha), from_value, to_value)
}
