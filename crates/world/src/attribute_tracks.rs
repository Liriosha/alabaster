use calcite_data::{AttributeTrack, Easing, EnvValue};

use crate::attribute_values::{lerp3, lerp4};
use crate::easing::{cubic_bezier, named_ease};
use crate::timeline::lerp;

const KEYFRAME_STEP: f32 = 1.0;

fn lerp_int(alpha: f32, from: i32, to: i32) -> i32 {
    from + calcite_java::mth::floor(f64::from(alpha * (to - from) as f32))
}

fn cross_fade(alpha: f32, from: &EnvValue, to: &EnvValue) -> EnvValue {
    let (EnvValue::Particles(from_list), EnvValue::Particles(to_list)) = (from, to) else {
        panic!("only particle lists cross-fade");
    };
    if alpha == 0.0 {
        return from.clone();
    }
    if alpha == 1.0 {
        return to.clone();
    }
    let faded = from_list
        .iter()
        .map(|(particle, probability)| (particle.clone(), probability * (1.0 - alpha)));
    let rising = to_list
        .iter()
        .map(|(particle, probability)| (particle.clone(), probability * alpha));
    EnvValue::Particles(faded.chain(rising).collect())
}

fn interpolated(alpha: f32, from: &EnvValue, to: &EnvValue) -> Option<EnvValue> {
    Some(match (from, to) {
        (EnvValue::Float(a), EnvValue::Float(b)) => EnvValue::Float(lerp(alpha, *a, *b)),
        (EnvValue::Int(a), EnvValue::Int(b)) => EnvValue::Int(lerp_int(alpha, *a, *b)),
        (EnvValue::Rgb(a), EnvValue::Rgb(b)) => EnvValue::Rgb(lerp3(alpha, *a, *b)),
        (EnvValue::Argb(a), EnvValue::Argb(b)) => EnvValue::Argb(lerp4(alpha, *a, *b)),
        (EnvValue::Particles(_), EnvValue::Particles(_)) => cross_fade(alpha, from, to),
        _ => return None,
    })
}

pub fn keyframe_lerp(alpha: f32, from: &EnvValue, to: &EnvValue) -> EnvValue {
    match (from, to) {
        (EnvValue::FloatAlpha(value, opacity), EnvValue::FloatAlpha(next_value, next_opacity)) => {
            EnvValue::FloatAlpha(
                lerp(alpha, *value, *next_value),
                lerp(alpha, *opacity, *next_opacity),
            )
        }
        (
            EnvValue::GrayBlend(brightness, factor),
            EnvValue::GrayBlend(next_brightness, next_factor),
        ) => EnvValue::GrayBlend(
            lerp(alpha, *brightness, *next_brightness),
            lerp(alpha, *factor, *next_factor),
        ),
        _ => interpolated(alpha, from, to).unwrap_or_else(|| {
            if alpha >= KEYFRAME_STEP {
                to.clone()
            } else {
                from.clone()
            }
        }),
    }
}

pub fn state_change_lerp(alpha: f32, from: &EnvValue, to: &EnvValue) -> EnvValue {
    interpolated(alpha, from, to).unwrap_or_else(|| to.clone())
}

fn ease(easing: Easing, alpha: f32) -> f32 {
    match easing {
        Easing::Named(name) => named_ease(name, alpha),
        Easing::Bezier(controls) => cubic_bezier(controls, alpha),
    }
}

pub fn sample_attribute_track(track: &AttributeTrack, period: Option<i32>, ticks: i64) -> EnvValue {
    let keyframes = &track.keyframes;
    let (Some(first), Some(last)) = (keyframes.first(), keyframes.last()) else {
        unreachable!("a decoded track has keyframes");
    };
    if keyframes.len() == 1 {
        return first.1.clone();
    }
    let mut segments: Vec<(i32, &EnvValue, i32, &EnvValue)> =
        Vec::with_capacity(keyframes.len() + 1);
    if let Some(period) = period {
        segments.push((last.0 - period, &last.1, first.0, &first.1));
    }
    segments.extend(
        keyframes
            .windows(2)
            .map(|pair| (pair[0].0, &pair[0].1, pair[1].0, &pair[1].1)),
    );
    if let Some(period) = period {
        segments.push((last.0, &last.1, first.0 + period, &first.1));
    }
    let ticks = period.map_or(ticks, |period| ticks.rem_euclid(i64::from(period)));
    let &(from, from_value, to, to_value) = segments
        .iter()
        .find(|segment| ticks < i64::from(segment.2))
        .unwrap_or_else(|| segments.last().expect("a track has segments"));
    if ticks <= i64::from(from) {
        return from_value.clone();
    }
    if ticks >= i64::from(to) {
        return to_value.clone();
    }
    let alpha = (ticks - i64::from(from)) as f32 / (to - from) as f32;
    keyframe_lerp(ease(track.easing, alpha), from_value, to_value)
}
