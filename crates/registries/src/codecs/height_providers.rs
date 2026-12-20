use super::checked::Checked;
use super::positions::VERTICAL_ANCHOR;
use crate::schema::{
    Dispatch, Field, INT, Kinds, NON_NEGATIVE_INT, Preset, Schema, case, codec_int_range,
    defaulted, list, required,
};
use crate::value::Value;

pub static HEIGHT_PROVIDER: Schema = Schema::Either(&VERTICAL_ANCHOR, &TYPED);

const INNER: Schema = codec_int_range(1, i32::MAX);
static BIASED: Schema = Schema::Record(&[
    required("min_inclusive", &VERTICAL_ANCHOR),
    required("max_inclusive", &VERTICAL_ANCHOR),
    defaulted("inner", &INNER, Preset::Int(1)),
]);
static ENTRY: Schema = Schema::Record(&[
    required("data", &HEIGHT_PROVIDER),
    required("weight", &NON_NEGATIVE_INT),
]);
static WEIGHTED_FIELDS: [Field; 1] = [required("distribution", &list(&ENTRY))];

fn weighted(value: &Value) -> Option<String> {
    let total: i64 = value
        .at(0)
        .items()
        .iter()
        .map(|entry| i64::from(entry.at(1).int()))
        .sum();
    (total == 0)
        .then(|| "Weighted list must contain at least one entry with non-zero weight".to_owned())
}

static TYPED: Schema = Schema::Dispatch(Dispatch {
    key: "type",
    kinds: Kinds::Registry("minecraft:height_provider_type"),
    cases: &[
        case(
            "minecraft:constant",
            &Schema::Record(&[required("value", &VERTICAL_ANCHOR)]),
        ),
        case(
            "minecraft:uniform",
            &Schema::Record(&[
                required("min_inclusive", &VERTICAL_ANCHOR),
                required("max_inclusive", &VERTICAL_ANCHOR),
            ]),
        ),
        case("minecraft:biased_to_bottom", &BIASED),
        case("minecraft:very_biased_to_bottom", &BIASED),
        case(
            "minecraft:trapezoid",
            &Schema::Record(&[
                required("min_inclusive", &VERTICAL_ANCHOR),
                required("max_inclusive", &VERTICAL_ANCHOR),
                defaulted("plateau", &INT, Preset::Int(0)),
            ]),
        ),
        case(
            "minecraft:weighted_list",
            &Schema::Custom(&Checked {
                fields: &WEIGHTED_FIELDS,
                check: weighted,
            }),
        ),
    ],
});
