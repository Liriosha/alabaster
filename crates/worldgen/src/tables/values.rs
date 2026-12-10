use calcite_registries::codecs::int_providers::int_provider;
use calcite_registries::value::Value;

use crate::feature::defs::{FloatDef, HeightDef, IntDef, Weighted};
use crate::tables::leak;
use crate::tables::materials::anchor;

pub fn int_def(value: &Value) -> IntDef {
    int_provider(value)
}

pub fn float_def(value: &Value) -> FloatDef {
    let (kind, body) = value.case();
    let float = |index: usize| body.at(index).float();
    match kind {
        0 => FloatDef::Constant(float(0)),
        1 => FloatDef::Uniform {
            min: float(0),
            max: float(1),
        },
        2 => FloatDef::ClampedNormal {
            mean: float(0),
            deviation: float(1),
            min: float(2),
            max: float(3),
        },
        _ => FloatDef::Trapezoid {
            min: float(0),
            max: float(1),
            plateau: float(2),
        },
    }
}

pub fn height_def(value: &Value) -> HeightDef {
    let (kind, body) = match value {
        Value::First(anchor_value) => return HeightDef::Constant(anchor(anchor_value)),
        Value::Second(typed) => typed.case(),
        other => panic!("a height provider is an anchor or typed, not {other:?}"),
    };
    let bound = |index: usize| anchor(body.at(index));
    match kind {
        0 => HeightDef::Constant(bound(0)),
        1 => HeightDef::Uniform {
            min: bound(0),
            max: bound(1),
        },
        2 => HeightDef::BiasedToBottom {
            min: bound(0),
            max: bound(1),
            inner: body.at(2).int(),
        },
        3 => HeightDef::VeryBiasedToBottom {
            min: bound(0),
            max: bound(1),
            inner: body.at(2).int(),
        },
        4 => HeightDef::Trapezoid {
            min: bound(0),
            max: bound(1),
            plateau: body.at(2).int(),
        },
        _ => HeightDef::WeightedList(weighted(body.at(0), height_def)),
    }
}

pub fn weighted<T: 'static>(list: &Value, convert: impl Fn(&Value) -> T) -> Weighted<T> {
    let entries: Vec<(T, i32)> = list
        .items()
        .iter()
        .map(|entry| (convert(entry.at(0)), entry.at(1).int()))
        .collect();
    let total = entries.iter().map(|(_, weight)| weight).sum();
    Weighted {
        entries: leak::slice(entries),
        total,
    }
}
