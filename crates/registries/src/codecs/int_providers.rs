use calcite_codec::{DataResult, Either, either, json};
use calcite_java::json::JsonElement;
use calcite_nbt::Tag;
use calcite_random::IntProvider as Provider;

use crate::decode::{Decoding, decode};
use crate::encode::encode;
use crate::schema::{
    Custom, Dispatch, FLOAT, INT, Kinds, NON_NEGATIVE_INT, Schema, case, list, required,
};
use crate::value::Value;

const CONSTANT: u16 = 0;
const UNIFORM: u16 = 1;
const BIASED: u16 = 2;
const VERY_BIASED: u16 = 3;
const CLAMPED: u16 = 4;
const WEIGHTED: u16 = 5;
const CLAMPED_NORMAL: u16 = 6;
const TRAPEZOID: u16 = 7;

const MIN_MAX: Schema = Schema::Record(&[
    required("min_inclusive", &INT),
    required("max_inclusive", &INT),
]);
static WEIGHTED_ENTRY: Schema = Schema::Record(&[
    required("data", &INT_PROVIDER),
    required("weight", &NON_NEGATIVE_INT),
]);
static DISTRIBUTION: Schema = list(&WEIGHTED_ENTRY);

static DISPATCHED: Schema = Schema::Dispatch(Dispatch {
    key: "type",
    kinds: Kinds::Registry("minecraft:int_provider_type"),
    cases: &[
        case(
            "minecraft:constant",
            &Schema::Record(&[required("value", &INT)]),
        ),
        case("minecraft:uniform", &MIN_MAX),
        case("minecraft:biased_to_bottom", &MIN_MAX),
        case("minecraft:very_biased_to_bottom", &MIN_MAX),
        case(
            "minecraft:clamped",
            &Schema::Record(&[
                required("source", &INT_PROVIDER),
                required("min_inclusive", &INT),
                required("max_inclusive", &INT),
            ]),
        ),
        case(
            "minecraft:weighted_list",
            &Schema::Record(&[required("distribution", &DISTRIBUTION)]),
        ),
        case(
            "minecraft:clamped_normal",
            &Schema::Record(&[
                required("mean", &FLOAT),
                required("deviation", &FLOAT),
                required("min_inclusive", &INT),
                required("max_inclusive", &INT),
            ]),
        ),
        case(
            "minecraft:trapezoid",
            &Schema::Record(&[
                required("min", &INT),
                required("max", &INT),
                required("plateau", &INT),
            ]),
        ),
    ],
});

pub struct IntProvider {
    min: i32,
    max: i32,
}

impl IntProvider {
    pub const fn within(min: i32, max: i32) -> IntProvider {
        IntProvider { min, max }
    }
}

pub static INT_PROVIDER: Schema = Schema::Custom(&IntProvider {
    min: i32::MIN,
    max: i32::MAX,
});
pub const NON_NEGATIVE_INT_PROVIDER: Schema = Schema::Custom(&IntProvider {
    min: 0,
    max: i32::MAX,
});
pub const POSITIVE_INT_PROVIDER: Schema = Schema::Custom(&IntProvider {
    min: 1,
    max: i32::MAX,
});

pub const LIGHT_LEVEL_PROVIDER: Schema = Schema::Custom(&IntProvider { min: 0, max: 15 });

pub fn bounds(value: &Value) -> (i32, i32) {
    let (kind, body) = value.case();
    match kind {
        CONSTANT => (body.at(0).int(), body.at(0).int()),
        CLAMPED => {
            let (low, high) = bounds(body.at(0));
            (body.at(1).int().max(low), body.at(2).int().min(high))
        }
        WEIGHTED => body
            .at(0)
            .items()
            .iter()
            .map(|entry| bounds(entry.at(0)))
            .fold((i32::MAX, i32::MIN), |(low, high), (min, max)| {
                (low.min(min), high.max(max))
            }),
        CLAMPED_NORMAL => (body.at(2).int(), body.at(3).int()),
        _ => (body.at(0).int(), body.at(1).int()),
    }
}

fn checked<'a>(value: Value) -> DataResult<'a, Value> {
    let (kind, body) = value.case();
    let int = |index: usize| body.at(index).int();
    let message = match kind {
        UNIFORM | BIASED | VERY_BIASED | CLAMPED
            if int(kind_max(kind)) < int(kind_max(kind) - 1) =>
        {
            let (min, max) = (int(kind_max(kind) - 1), int(kind_max(kind)));
            Some(format!(
                "Max must be at least min, min_inclusive: {min}, max_inclusive: {max}"
            ))
        }
        WEIGHTED
            if body
                .at(0)
                .items()
                .iter()
                .map(|entry| i64::from(entry.at(1).int()))
                .sum::<i64>()
                == 0 =>
        {
            Some("Weighted list must contain at least one entry with non-zero weight".to_owned())
        }
        CLAMPED_NORMAL if int(3) < int(2) => Some(format!(
            "Max must be larger than min: [{}, {}]",
            int(2),
            int(3)
        )),
        TRAPEZOID if int(1) < int(0) => Some(format!(
            "Max must be larger than min: [{}, {}]",
            int(0),
            int(1)
        )),
        TRAPEZOID if int(2) > int(1) - int(0) => Some(format!(
            "Plateau can at most be the full span: [{}, {}]",
            int(0),
            int(1)
        )),
        _ => None,
    };
    match message {
        Some(message) => DataResult::error(move || message),
        None => DataResult::Success(value),
    }
}

fn kind_max(kind: u16) -> usize {
    if kind == CLAMPED { 2 } else { 1 }
}

impl IntProvider {
    fn in_range<'a>(&self, value: Value) -> DataResult<'a, Value> {
        let (low, high) = bounds(&value);
        let (min, max) = (self.min, self.max);
        if low < min {
            return DataResult::error(move || {
                format!("Value provider too low: {min} [{low}-{high}]")
            });
        }
        if high > max {
            return DataResult::error(move || {
                format!("Value provider too high: {max} [{low}-{high}]")
            });
        }
        DataResult::Success(value)
    }
}

impl Custom for IntProvider {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        let constant = json::int(input).map(|value| {
            Value::Case(
                CONSTANT,
                Box::new(Value::Record(vec![Some(Value::Int(value))])),
            )
        });
        let dispatched = || decode(decoding, &DISPATCHED, input).flat_map(checked);
        either(constant, dispatched)
            .map(Either::unwrap)
            .flat_map(|value| self.in_range(value))
    }

    fn encode(&self, value: &Value) -> Tag {
        match value.case() {
            (CONSTANT, body) => Tag::Int(body.at(0).int()),
            _ => encode(&DISPATCHED, value),
        }
    }
}

pub fn int_provider(value: &Value) -> Provider {
    let (kind, body) = value.case();
    let int = |index: usize| body.at(index).int();
    match kind {
        CONSTANT => Provider::Constant(int(0)),
        UNIFORM => Provider::Uniform {
            min: int(0),
            max: int(1),
        },
        BIASED => Provider::BiasedToBottom {
            min: int(0),
            max: int(1),
        },
        VERY_BIASED => Provider::VeryBiasedToBottom {
            min: int(0),
            max: int(1),
        },
        CLAMPED => Provider::Clamped {
            source: Box::leak(Box::new(int_provider(body.at(0)))),
            min: int(1),
            max: int(2),
        },
        WEIGHTED => {
            let entries: Vec<(Provider, i32)> = body
                .at(0)
                .items()
                .iter()
                .map(|entry| (int_provider(entry.at(0)), entry.at(1).int()))
                .collect();
            let total = entries.iter().map(|(_, weight)| weight).sum();
            Provider::WeightedList {
                entries: entries.leak(),
                total,
            }
        }
        CLAMPED_NORMAL => Provider::ClampedNormal {
            mean: body.at(0).float(),
            deviation: body.at(1).float(),
            min: int(2),
            max: int(3),
        },
        _ => Provider::Trapezoid {
            min: int(0),
            max: int(1),
            plateau: int(2),
        },
    }
}
