use super::int_providers::INT_PROVIDER;
use crate::schema::{Dispatch, Kinds, Schema, case, codec_int_range, reference, required};

pub const BY_COST: u16 = 0;
pub const BY_COST_WITH_DIFFICULTY: u16 = 1;
pub const SINGLE: u16 = 2;

const ENCHANTMENTS: &str = "minecraft:enchantment";
const MAX_COST_PART: i32 = 10000;

static ENCHANTMENT: Schema = reference(ENCHANTMENTS);
static MIN_COST: Schema = codec_int_range(1, MAX_COST_PART);
static MAX_COST_SPAN: Schema = codec_int_range(0, MAX_COST_PART);

pub static ENCHANTMENT_PROVIDER: Schema = Schema::Dispatch(Dispatch {
    key: "type",
    kinds: Kinds::Registry("minecraft:enchantment_provider_type"),
    cases: &[
        case(
            "minecraft:by_cost",
            &Schema::Record(&[
                required("enchantments", &Schema::HolderSet(ENCHANTMENTS)),
                required("cost", &INT_PROVIDER),
            ]),
        ),
        case(
            "minecraft:by_cost_with_difficulty",
            &Schema::Record(&[
                required("enchantments", &Schema::HolderSet(ENCHANTMENTS)),
                required("min_cost", &MIN_COST),
                required("max_cost_span", &MAX_COST_SPAN),
            ]),
        ),
        case(
            "minecraft:single",
            &Schema::Record(&[
                required("enchantment", &ENCHANTMENT),
                required("level", &INT_PROVIDER),
            ]),
        ),
    ],
});
