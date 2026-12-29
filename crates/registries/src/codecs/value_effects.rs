use super::level_values::LEVEL_BASED_VALUE;
use crate::schema::{Dispatch, Kinds, Schema, case, list, required};

static VALUE_EFFECTS: Schema = list(&VALUE_EFFECT);

pub static VALUE_EFFECT: Schema = Schema::Dispatch(Dispatch {
    key: "type",
    kinds: Kinds::Registry("minecraft:enchantment_value_effect_type"),
    cases: &[
        case(
            "minecraft:add",
            &Schema::Record(&[required("value", &LEVEL_BASED_VALUE)]),
        ),
        case(
            "minecraft:all_of",
            &Schema::Record(&[required("effects", &VALUE_EFFECTS)]),
        ),
        case(
            "minecraft:multiply",
            &Schema::Record(&[required("factor", &LEVEL_BASED_VALUE)]),
        ),
        case(
            "minecraft:remove_binomial",
            &Schema::Record(&[required("chance", &LEVEL_BASED_VALUE)]),
        ),
        case(
            "minecraft:exponential",
            &Schema::Record(&[
                required("base", &LEVEL_BASED_VALUE),
                required("exponent", &LEVEL_BASED_VALUE),
            ]),
        ),
        case(
            "minecraft:set",
            &Schema::Record(&[required("value", &LEVEL_BASED_VALUE)]),
        ),
    ],
});
