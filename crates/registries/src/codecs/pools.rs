use super::checked::Validated;
use super::features::PLACED_FEATURE;
use super::processors::PROCESSOR_LIST;
use crate::schema::{
    Dispatch, Kinds, NON_NEGATIVE_INT, Schema, case, codec_int_range, holder, list, optional,
    required,
};
use crate::value::Value;

pub const TEMPLATE_POOL_REGISTRY: &str = "minecraft:worldgen/template_pool";
pub const PROJECTION: Schema = Schema::Enum(&["terrain_matching", "rigid"]);
pub const LIQUID_SETTINGS: Schema = Schema::Enum(&["ignore_waterlogging", "apply_waterlogging"]);

pub static TEMPLATE_POOL: Schema = holder(TEMPLATE_POOL_REGISTRY, &TEMPLATE_POOL_DIRECT);
pub static TEMPLATE_POOL_DIRECT: Schema = Schema::Record(&[
    required("fallback", &TEMPLATE_POOL),
    required("elements", &list(&POOL_ENTRY)),
]);

static POOL_ENTRY: Schema = Schema::Record(&[
    required("element", &POOL_ELEMENT),
    required("weight", &codec_int_range(1, 150)),
]);

static SINGLE: Schema = Schema::Record(&[
    required("location", &Schema::Identifier),
    required("processors", &PROCESSOR_LIST),
    required("projection", &PROJECTION),
    optional("override_liquid_settings", &LIQUID_SETTINGS),
]);

pub static POOL_ELEMENT: Schema = Schema::Dispatch(Dispatch {
    key: "element_type",
    kinds: Kinds::Registry("minecraft:worldgen/structure_pool_element"),
    cases: &[
        case("minecraft:empty_pool_element", &Schema::Unit),
        case(
            "minecraft:feature_pool_element",
            &Schema::Record(&[
                required("feature", &PLACED_FEATURE),
                required("projection", &PROJECTION),
            ]),
        ),
        case("minecraft:legacy_single_pool_element", &SINGLE),
        case(
            "minecraft:list_pool_element",
            &Schema::Record(&[
                required("elements", &list(&POOL_ELEMENT)),
                required("projection", &PROJECTION),
            ]),
        ),
        case("minecraft:single_pool_element", &SINGLE),
    ],
});

fn non_empty_weighted(value: &Value) -> Option<String> {
    let total: i64 = value
        .items()
        .iter()
        .map(|entry| i64::from(entry.at(1).int()))
        .sum();
    (total == 0)
        .then(|| "Weighted list must contain at least one entry with non-zero weight".to_owned())
}

static WEIGHTED_POOL: Schema = Schema::Record(&[
    required("data", &Schema::Identifier),
    required("weight", &NON_NEGATIVE_INT),
]);
static WEIGHTED_GROUP: Schema = Schema::Record(&[
    required("data", &list(&POOL_ALIAS)),
    required("weight", &NON_NEGATIVE_INT),
]);
static POOL_TARGETS: Schema = Schema::Custom(&Validated {
    inner: &list(&WEIGHTED_POOL),
    check: non_empty_weighted,
});
static ALIAS_GROUPS: Schema = Schema::Custom(&Validated {
    inner: &list(&WEIGHTED_GROUP),
    check: non_empty_weighted,
});

pub static POOL_ALIAS: Schema = Schema::Dispatch(Dispatch {
    key: "type",
    kinds: Kinds::Registry("minecraft:worldgen/pool_alias_binding"),
    cases: &[
        case(
            "minecraft:direct",
            &Schema::Record(&[
                required("alias", &Schema::Identifier),
                required("target", &Schema::Identifier),
            ]),
        ),
        case(
            "minecraft:random",
            &Schema::Record(&[
                required("alias", &Schema::Identifier),
                required("targets", &POOL_TARGETS),
            ]),
        ),
        case(
            "minecraft:random_group",
            &Schema::Record(&[required("groups", &ALIAS_GROUPS)]),
        ),
    ],
});
