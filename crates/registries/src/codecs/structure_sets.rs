use super::checked::Checked;
use super::positions::{OFFSET_16, ZERO};
use super::structures::{BIOMES, STRUCTURE};
use crate::schema::{
    Dispatch, Field, Kinds, NON_NEGATIVE_INT, POSITIVE_INT, Preset, Schema, case,
    codec_float_range, codec_int_range, defaulted, inline, list, optional, reference, required,
};
use crate::value::Value;

pub const STRUCTURE_SET_REGISTRY: &str = "minecraft:worldgen/structure_set";

static SELECTION: Schema = Schema::Record(&[
    required("structure", &STRUCTURE),
    required("weight", &POSITIVE_INT),
]);

static EXCLUSION_ZONE: Schema = Schema::Record(&[
    required("other_set", &reference(STRUCTURE_SET_REGISTRY)),
    required("chunk_count", &codec_int_range(1, 16)),
]);

static SPREADING: Schema = Schema::Record(&[
    defaulted("locate_offset", &OFFSET_16, ZERO),
    defaulted(
        "frequency_reduction_method",
        &Schema::Enum(&["default", "legacy_type_1", "legacy_type_2", "legacy_type_3"]),
        Preset::Str("default"),
    ),
    defaulted(
        "frequency",
        &codec_float_range(0.0, 1.0),
        Preset::Float(1.0),
    ),
    required("salt", &NON_NEGATIVE_INT),
    optional("exclusion_zone", &EXCLUSION_ZONE),
]);

static RANDOM_SPREAD_FIELDS: [Field; 4] = [
    inline(&SPREADING),
    required("spacing", &codec_int_range(0, 4096)),
    required("separation", &codec_int_range(0, 4096)),
    defaulted(
        "spread_type",
        &Schema::Enum(&["linear", "triangular"]),
        Preset::Str("linear"),
    ),
];

fn spacing_above_separation(value: &Value) -> Option<String> {
    (value.at(1).int() <= value.at(2).int())
        .then(|| "Spacing has to be larger than separation".to_owned())
}

pub static STRUCTURE_PLACEMENT: Schema = Schema::Dispatch(Dispatch {
    key: "type",
    kinds: Kinds::Registry("minecraft:worldgen/structure_placement"),
    cases: &[
        case(
            "minecraft:concentric_rings",
            &Schema::Record(&[
                inline(&SPREADING),
                required("distance", &codec_int_range(0, 1023)),
                required("spread", &codec_int_range(0, 1023)),
                required("count", &codec_int_range(1, 4095)),
                required("preferred_biomes", &BIOMES),
            ]),
        ),
        case("minecraft:dimension_origin", &Schema::Unit),
        case(
            "minecraft:random_spread",
            &Schema::Custom(&Checked {
                fields: &RANDOM_SPREAD_FIELDS,
                check: spacing_above_separation,
            }),
        ),
    ],
});

pub static STRUCTURE_SET_DIRECT: Schema = Schema::Record(&[
    required("structures", &list(&SELECTION)),
    required("placement", &STRUCTURE_PLACEMENT),
]);
