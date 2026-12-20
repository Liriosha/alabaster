use calcite_codec::{DataResult, Either, either, json};
use calcite_data::environment_attribute;
use calcite_java::json::JsonElement;
use calcite_nbt::Tag;

use super::attributes::attribute;
use super::level_values::LEVEL_BASED_VALUE;
use super::loot_conditions::LOOT_CONDITION;
use crate::decode::{Decoding, decode};
use crate::encode::encode;
use crate::references::identifier;
use crate::schema::{
    Custom, Dispatch, FLOAT, HolderSetShape, INT, Kinds, NON_NEGATIVE_INT, Preset, Schema, case,
    defaulted, holder, list, required,
};
use crate::value::Value;

const FLOAT_REGISTRY: &str = "minecraft:context_float_provider";
const INT_REGISTRY: &str = "minecraft:context_int_provider";

pub struct Number {
    typed: &'static Schema,
    constant: usize,
    float: bool,
}

pub static FLOAT_DIRECT: Schema = Schema::Custom(&Number {
    typed: &FLOAT_TYPED,
    constant: 4,
    float: true,
});
pub static INT_DIRECT: Schema = Schema::Custom(&Number {
    typed: &INT_TYPED,
    constant: 4,
    float: false,
});
pub static CONTEXT_FLOAT: Schema = holder(FLOAT_REGISTRY, &FLOAT_DIRECT);
pub static CONTEXT_INT: Schema = holder(INT_REGISTRY, &INT_DIRECT);
static FLOAT_LIST: Schema = Schema::Holders(HolderSetShape {
    registry: FLOAT_REGISTRY,
    inline: &FLOAT_DIRECT,
    always_list: false,
});
static INT_LIST: Schema = Schema::Holders(HolderSetShape {
    registry: INT_REGISTRY,
    inline: &INT_DIRECT,
    always_list: false,
});

const FLOAT_ZERO: Preset = Preset::Built(|| Value::Inline(Box::new(Value::Float(0.0))));
const INT_ZERO: Preset = Preset::Built(|| Value::Inline(Box::new(Value::Int(0))));

impl Custom for Number {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        let inline = match self.float {
            true => json::float(input).map(Value::Float),
            false => json::int(input).map(Value::Int),
        };
        let constant = self.constant as u16;
        either(inline, || decode(decoding, self.typed, input)).map(move |found| match found {
            Either::Left(value) => value,
            Either::Right(Value::Case(kind, body)) if kind == constant => body.at(0).clone(),
            Either::Right(typed) => typed,
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        match value {
            Value::Float(number) => Tag::Float(*number),
            Value::Int(number) => Tag::Int(*number),
            typed => encode(self.typed, typed),
        }
    }
}

pub struct Convertible {
    float: bool,
}

impl Custom for Convertible {
    fn decode<'a>(&self, _: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        let float = self.float;
        identifier(input).flat_map(attribute).flat_map(move |data| {
            let kind = data.kind.trim_start_matches("minecraft:");
            let converts = if float {
                matches!(kind, "float" | "angle_degrees" | "integer")
            } else {
                kind == "integer"
            };
            if converts {
                return DataResult::Success(Value::String(data.name.to_owned()));
            }
            let name = data.name;
            match float {
                true => DataResult::error(move || format!("{name} cannot be converted to a float")),
                false => {
                    DataResult::error(move || format!("{name} cannot be converted to an integer"))
                }
            }
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        let name = value.text();
        Tag::String(
            environment_attribute(name)
                .map_or(name, |data| data.name)
                .to_owned(),
        )
    }
}

static FLOAT_ATTRIBUTE: Schema = Schema::Custom(&Convertible { float: true });
static INT_ATTRIBUTE: Schema = Schema::Custom(&Convertible { float: false });

static FLOAT_UNARY: Schema = Schema::Record(&[required("input", &CONTEXT_FLOAT)]);
static INT_UNARY: Schema = Schema::Record(&[required("input", &CONTEXT_INT)]);
static FLOAT_AGGREGATE: Schema = Schema::Record(&[required("inputs", &FLOAT_LIST)]);
static INT_AGGREGATE: Schema = Schema::Record(&[required("inputs", &INT_LIST)]);
static FLOAT_BINARY: Schema = Schema::Record(&[
    required("left", &CONTEXT_FLOAT),
    required("right", &CONTEXT_FLOAT),
]);
static INT_BINARY: Schema = Schema::Record(&[
    required("left", &CONTEXT_INT),
    required("right", &CONTEXT_INT),
]);
static FLOAT_POWER: Schema = Schema::Record(&[
    required("base", &CONTEXT_FLOAT),
    required("exponent", &CONTEXT_FLOAT),
]);
static INT_POWER: Schema = Schema::Record(&[
    required("base", &CONTEXT_INT),
    required("exponent", &CONTEXT_INT),
]);
static FLOAT_RANGE: Schema = Schema::Record(&[
    required("min", &CONTEXT_FLOAT),
    required("max", &CONTEXT_FLOAT),
]);
static INT_RANGE: Schema =
    Schema::Record(&[required("min", &CONTEXT_INT), required("max", &CONTEXT_INT)]);
static FLOAT_CONDITIONAL: Schema = Schema::Record(&[
    required("condition", &LOOT_CONDITION),
    required("on_true", &CONTEXT_FLOAT),
    defaulted("on_false", &CONTEXT_FLOAT, FLOAT_ZERO),
]);
static INT_CONDITIONAL: Schema = Schema::Record(&[
    required("condition", &LOOT_CONDITION),
    required("on_true", &CONTEXT_INT),
    defaulted("on_false", &CONTEXT_INT, INT_ZERO),
]);
static FLOAT_CASE: Schema = Schema::Record(&[
    required("condition", &LOOT_CONDITION),
    required("value", &CONTEXT_FLOAT),
]);
static INT_CASE: Schema = Schema::Record(&[
    required("condition", &LOOT_CONDITION),
    required("value", &CONTEXT_INT),
]);
static FLOAT_CASES: Schema = list(&FLOAT_CASE);
static INT_CASES: Schema = list(&INT_CASE);
static FLOAT_DISPATCHER: Schema = Schema::Record(&[
    required("cases", &FLOAT_CASES),
    defaulted("default", &CONTEXT_FLOAT, FLOAT_ZERO),
]);
static INT_DISPATCHER: Schema = Schema::Record(&[
    required("cases", &INT_CASES),
    defaulted("default", &CONTEXT_INT, INT_ZERO),
]);
static FLOAT_STORAGE: Schema = Schema::Record(&[
    required("storage", &Schema::Identifier),
    required("path", &Schema::String),
    defaulted("fallback", &CONTEXT_FLOAT, FLOAT_ZERO),
]);
static INT_STORAGE: Schema = Schema::Record(&[
    required("storage", &Schema::Identifier),
    required("path", &Schema::String),
    defaulted("fallback", &CONTEXT_INT, INT_ZERO),
]);
static FLOAT_WEIGHTED: Schema = Schema::Record(&[
    required("data", &CONTEXT_FLOAT),
    required("weight", &NON_NEGATIVE_INT),
]);
static INT_WEIGHTED: Schema = Schema::Record(&[
    required("data", &CONTEXT_INT),
    required("weight", &NON_NEGATIVE_INT),
]);
static FLOAT_DISTRIBUTION: Schema = Schema::Record(&[required(
    "distribution",
    &Schema::Custom(&NonEmptyWeights(&FLOAT_WEIGHTED)),
)]);
static INT_DISTRIBUTION: Schema = Schema::Record(&[required(
    "distribution",
    &Schema::Custom(&NonEmptyWeights(&INT_WEIGHTED)),
)]);

pub struct NonEmptyWeights(pub &'static Schema);

impl Custom for NonEmptyWeights {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        let element = self.0;
        json::list(input, |entry| decode(decoding, element, entry)).flat_map(|entries| {
            let weight = element
                .field_index("weight")
                .expect("a weighted entry has a weight");
            if entries.iter().all(|entry| entry.at(weight).int() == 0) {
                return DataResult::fixed(
                    "Weighted list must contain at least one entry with non-zero weight",
                );
            }
            DataResult::Success(Value::List(entries))
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        Tag::List(
            value
                .items()
                .iter()
                .map(|entry| encode(self.0, entry))
                .collect(),
        )
    }
}

pub static FLOAT_TYPED: Schema = Schema::Dispatch(Dispatch {
    key: "type",
    kinds: Kinds::Registry("minecraft:context_float_provider_type"),
    cases: &[
        case("minecraft:abs", &FLOAT_UNARY),
        case("minecraft:avg", &FLOAT_AGGREGATE),
        case("minecraft:ceil", &FLOAT_UNARY),
        case("minecraft:conditional", &FLOAT_CONDITIONAL),
        case(
            "minecraft:constant",
            &Schema::Record(&[required("value", &FLOAT)]),
        ),
        case("minecraft:cos", &FLOAT_UNARY),
        case("minecraft:sub", &FLOAT_BINARY),
        case(
            "minecraft:enchantment_level",
            &Schema::Record(&[required("amount", &LEVEL_BASED_VALUE)]),
        ),
        case(
            "minecraft:environment_attribute",
            &Schema::Record(&[required("attribute", &FLOAT_ATTRIBUTE)]),
        ),
        case("minecraft:floor", &FLOAT_UNARY),
        case("minecraft:from_int", &INT_UNARY),
        case("minecraft:length", &FLOAT_AGGREGATE),
        case("minecraft:max", &FLOAT_AGGREGATE),
        case("minecraft:min", &FLOAT_AGGREGATE),
        case("minecraft:mod", &FLOAT_BINARY),
        case("minecraft:negate", &FLOAT_UNARY),
        case("minecraft:number_dispatcher", &FLOAT_DISPATCHER),
        case("minecraft:pow", &FLOAT_POWER),
        case("minecraft:mul", &FLOAT_AGGREGATE),
        case("minecraft:div", &FLOAT_BINARY),
        case("minecraft:round", &FLOAT_UNARY),
        case("minecraft:sin", &FLOAT_UNARY),
        case("minecraft:sqrt", &FLOAT_UNARY),
        case("minecraft:storage", &FLOAT_STORAGE),
        case("minecraft:add", &FLOAT_AGGREGATE),
        case("minecraft:truncate", &FLOAT_UNARY),
        case("minecraft:uniform", &FLOAT_RANGE),
        case("minecraft:weighted_list", &FLOAT_DISTRIBUTION),
    ],
});

static FIXED_NAME: Schema = Schema::Record(&[required("name", &Schema::String)]);
pub static ENTITY_TARGET: Schema = Schema::Enum(&[
    "this",
    "attacker",
    "direct_attacker",
    "attacking_player",
    "target_entity",
    "interacting_entity",
]);
static SCORE_TYPED: Schema = Schema::Dispatch(Dispatch {
    key: "type",
    kinds: Kinds::Registry("minecraft:loot_score_provider_type"),
    cases: &[
        case("minecraft:fixed", &FIXED_NAME),
        case(
            "minecraft:context",
            &Schema::Record(&[required("target", &ENTITY_TARGET)]),
        ),
    ],
});

pub struct ScoreTarget;

impl Custom for ScoreTarget {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        let inline = decode(decoding, &ENTITY_TARGET, input);
        either(inline, || decode(decoding, &SCORE_TYPED, input)).map(|found| match found {
            Either::Left(target) => target,
            Either::Right(Value::Case(1, body)) => body.at(0).clone(),
            Either::Right(typed) => typed,
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        match value {
            Value::String(target) => Tag::String(target.clone()),
            typed => encode(&SCORE_TYPED, typed),
        }
    }
}

pub static SCORE_TARGET: Schema = Schema::Custom(&ScoreTarget);

pub static INT_TYPED: Schema = Schema::Dispatch(Dispatch {
    key: "type",
    kinds: Kinds::Registry("minecraft:context_int_provider_type"),
    cases: &[
        case("minecraft:abs", &INT_UNARY),
        case("minecraft:avg", &INT_AGGREGATE),
        case(
            "minecraft:binomial",
            &Schema::Record(&[required("n", &CONTEXT_INT), required("p", &CONTEXT_FLOAT)]),
        ),
        case("minecraft:conditional", &INT_CONDITIONAL),
        case(
            "minecraft:constant",
            &Schema::Record(&[required("value", &INT)]),
        ),
        case("minecraft:sub", &INT_BINARY),
        case(
            "minecraft:environment_attribute",
            &Schema::Record(&[required("attribute", &INT_ATTRIBUTE)]),
        ),
        case("minecraft:from_float", &FLOAT_UNARY),
        case("minecraft:max", &INT_AGGREGATE),
        case("minecraft:min", &INT_AGGREGATE),
        case("minecraft:floor_mod", &INT_BINARY),
        case("minecraft:floor_div", &INT_BINARY),
        case("minecraft:mod", &INT_BINARY),
        case("minecraft:div", &INT_BINARY),
        case("minecraft:negate", &INT_UNARY),
        case("minecraft:number_dispatcher", &INT_DISPATCHER),
        case("minecraft:pow", &INT_POWER),
        case("minecraft:mul", &INT_AGGREGATE),
        case(
            "minecraft:score",
            &Schema::Record(&[
                required("target", &SCORE_TARGET),
                required("score", &Schema::String),
                defaulted("fallback", &CONTEXT_INT, INT_ZERO),
            ]),
        ),
        case("minecraft:storage", &INT_STORAGE),
        case("minecraft:add", &INT_AGGREGATE),
        case("minecraft:uniform", &INT_RANGE),
        case("minecraft:weighted_list", &INT_DISTRIBUTION),
    ],
});
