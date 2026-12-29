use std::sync::Arc;

use crate::{FloatExpr, IntExpr, IntProvider, LootCondition, LootFloat};
use calcite_codec::json::{self, Members};
use calcite_codec::{DataResult, Either, Fields, either};
use calcite_java::json::JsonElement;
use calcite_registries::codecs::level_values::decode_level_value;

use super::conditions::condition;
use super::holders::{
    dispatch, identifier, owned, owned_slice, owned_str, tag_references, unported,
};
use super::readers;
use super::references::References;

const INT_TYPES: &str = "minecraft:context_int_provider_type";
const FLOAT_TYPES: &str = "minecraft:context_float_provider_type";
pub const INT_PROVIDERS: &str = "minecraft:context_int_provider";
pub const FLOAT_PROVIDERS: &str = "minecraft:context_float_provider";

const INTEGER_KINDS: &[&str] = &["minecraft:integer"];
const FLOAT_KINDS: &[&str] = &[
    "minecraft:float",
    "minecraft:angle_degrees",
    "minecraft:integer",
];

fn attribute_with<'a>(
    input: &'a JsonElement,
    kinds: &'static [&'static str],
    shown: &'static str,
) -> DataResult<'a, usize> {
    calcite_registries::decode_attribute(input).flat_map(move |attribute| {
        let data = &calcite_data::environment_attributes()[attribute];
        if kinds.contains(&data.kind) {
            DataResult::Success(attribute)
        } else {
            DataResult::error(move || format!("{} cannot be converted to {shown}", data.name))
        }
    })
}

pub trait Number: Clone + 'static {
    const TYPES: &'static str;
    const REGISTRY: &'static str;
    fn constant(input: &JsonElement) -> DataResult<'_, Self>;
    fn reference(name: Box<str>) -> Self;
    fn zero() -> Self;
    fn typed<'a>(kind: &str, members: &'a Members, references: &References)
    -> DataResult<'a, Self>;
}

pub fn provider<'a, T: Number>(
    input: &'a JsonElement,
    references: &References,
) -> DataResult<'a, T> {
    if let DataResult::Success(id) = identifier(input) {
        return references
            .refer(T::REGISTRY, &id)
            .map(|()| T::reference(owned_str(&id)));
    }
    direct(input, references)
}

pub fn direct<'a, T: Number>(input: &'a JsonElement, references: &References) -> DataResult<'a, T> {
    either(T::constant(input), || {
        dispatch(T::TYPES, input, |kind, members| {
            T::typed(kind, members, references)
        })
    })
    .map(|found| match found {
        Either::Left(value) | Either::Right(value) => value,
    })
}

pub fn int_provider<'a>(
    input: &'a JsonElement,
    references: &References,
) -> DataResult<'a, IntProvider> {
    provider(input, references)
}

pub fn float_provider<'a>(
    input: &'a JsonElement,
    references: &References,
) -> DataResult<'a, LootFloat> {
    provider(input, references)
}

fn field<'a, T: Number>(
    members: &'a Members,
    name: &'static str,
    references: &References,
    fields: &mut Fields<'a>,
) -> Option<T> {
    fields.take(json::field(members, name, |value| {
        provider(value, references)
    }))
}

pub(super) fn defaulted<'a, T: Number>(
    members: &'a Members,
    name: &'static str,
    references: &References,
    fields: &mut Fields<'a>,
) -> Option<T> {
    fields
        .take(json::optional_field(members, name, |value| {
            provider(value, references)
        }))
        .map(|value| value.unwrap_or_else(T::zero))
}

fn unary<'a, T: Number, U: Number>(
    members: &'a Members,
    references: &References,
    build: impl FnOnce(U) -> T,
) -> DataResult<'a, T> {
    json::field(members, "input", |value| provider(value, references)).map(build)
}

fn binary<'a, T: Number>(
    members: &'a Members,
    names: [&'static str; 2],
    references: &References,
    build: impl FnOnce(T, T) -> T,
) -> DataResult<'a, T> {
    let mut fields = Fields::new();
    let left = field(members, names[0], references, &mut fields);
    let right = field(members, names[1], references, &mut fields);
    fields.finish(|| Some(build(left?, right?)))
}

fn aggregate<'a, T: Number>(
    members: &'a Members,
    references: &References,
    build: impl FnOnce(Box<[T]>) -> T,
) -> DataResult<'a, T> {
    json::field(members, "inputs", |inputs| match inputs {
        JsonElement::String(text) if text.starts_with('#') => {
            tag_references(T::REGISTRY, inputs, references, T::reference)
        }
        JsonElement::Array(_) => json::list(inputs, |input| provider(input, references)),
        single => provider(single, references).map(|value| vec![value]),
    })
    .map(|inputs| build(owned_slice(inputs)))
}

type Branches<T> = (Box<LootCondition>, T, T);

fn conditional<'a, T: Number>(
    members: &'a Members,
    references: &References,
) -> DataResult<'a, Branches<T>> {
    let mut fields = Fields::new();
    let test = fields.take(json::field(members, "condition", |value| {
        condition(value, references)
    }));
    let on_true = field(members, "on_true", references, &mut fields);
    let on_false = defaulted(members, "on_false", references, &mut fields);
    fields.finish(|| Some((owned(test?), on_true?, on_false?)))
}

type Cases<T> = (Box<[(LootCondition, T)]>, T);

fn dispatcher<'a, T: Number>(
    members: &'a Members,
    references: &References,
) -> DataResult<'a, Cases<T>> {
    let mut fields = Fields::new();
    let cases = fields.take(json::field(members, "cases", |list| {
        json::list(list, |case| {
            json::map(case).flat_map(|case| {
                let mut fields = Fields::new();
                let test = fields.take(json::field(case, "condition", |value| {
                    condition(value, references)
                }));
                let value = field(case, "value", references, &mut fields);
                fields.finish(|| Some((test?, value?)))
            })
        })
    }));
    let default = defaulted(members, "default", references, &mut fields);
    fields.finish(|| Some((owned_slice(cases?), default?)))
}

fn weight(input: &JsonElement) -> DataResult<'_, i32> {
    json::int(input).flat_map(|weight| {
        if weight >= 0 {
            DataResult::Success(weight)
        } else {
            DataResult::error(move || format!("Value must be non-negative: {weight}"))
        }
    })
}

fn distribution<'a, T: Number>(
    members: &'a Members,
    references: &References,
) -> DataResult<'a, Box<[(T, i32)]>> {
    json::field(members, "distribution", |list| {
        json::list(list, |entry| {
            json::map(entry).flat_map(|entry| {
                let mut fields = Fields::new();
                let value = field(entry, "data", references, &mut fields);
                let weight = fields.take(json::field(entry, "weight", weight));
                fields.finish(|| Some((value?, weight?)))
            })
        })
        .flat_map(|entries| {
            if entries.is_empty() {
                DataResult::fixed("List must have contents")
            } else {
                DataResult::Success(entries)
            }
        })
    })
    .map(owned_slice)
}

fn int_expr(expr: IntExpr) -> IntProvider {
    match expr {
        IntExpr::Uniform(IntProvider::Constant(min), IntProvider::Constant(max)) => {
            IntProvider::Uniform(min, max)
        }
        IntExpr::Binomial(IntProvider::Constant(trials), LootFloat::Constant(chance)) => {
            IntProvider::Binomial(trials, chance)
        }
        other => IntProvider::Expr(Arc::new(other)),
    }
}

fn float_expr(expr: FloatExpr) -> LootFloat {
    match expr {
        FloatExpr::Uniform(LootFloat::Constant(min), LootFloat::Constant(max)) => {
            LootFloat::Uniform(min, max)
        }
        other => LootFloat::Expr(Arc::new(other)),
    }
}

impl Number for IntProvider {
    const TYPES: &'static str = INT_TYPES;
    const REGISTRY: &'static str = INT_PROVIDERS;

    fn constant(input: &JsonElement) -> DataResult<'_, Self> {
        json::int(input).map(IntProvider::Constant)
    }

    fn reference(name: Box<str>) -> Self {
        IntProvider::Expr(Arc::new(IntExpr::Reference(name)))
    }

    fn zero() -> Self {
        IntProvider::Constant(0)
    }

    fn typed<'a>(
        kind: &str,
        members: &'a Members,
        references: &References,
    ) -> DataResult<'a, Self> {
        let pair = |names, build: fn(IntProvider, IntProvider) -> IntExpr| {
            binary(members, names, references, |left, right| {
                int_expr(build(left, right))
            })
        };
        let single = |build: fn(IntProvider) -> IntExpr| {
            unary(members, references, move |input| int_expr(build(input)))
        };
        let many = |build: fn(Box<[IntProvider]>) -> IntExpr| {
            aggregate(members, references, move |inputs| int_expr(build(inputs)))
        };
        match kind {
            "minecraft:constant" => {
                json::field(members, "value", json::int).map(IntProvider::Constant)
            }
            "minecraft:uniform" => pair(["min", "max"], IntExpr::Uniform),
            "minecraft:binomial" => {
                let mut fields = Fields::new();
                let trials: Option<IntProvider> = field(members, "n", references, &mut fields);
                let chance: Option<LootFloat> = field(members, "p", references, &mut fields);
                fields.finish(|| Some(int_expr(IntExpr::Binomial(trials?, chance?))))
            }
            "minecraft:abs" => single(IntExpr::Abs),
            "minecraft:negate" => single(IntExpr::Negate),
            "minecraft:from_float" => unary(members, references, |input| {
                int_expr(IntExpr::FromFloat(input))
            }),
            "minecraft:avg" => many(IntExpr::Average),
            "minecraft:max" => many(IntExpr::Max),
            "minecraft:min" => many(IntExpr::Min),
            "minecraft:mul" => many(IntExpr::Product),
            "minecraft:add" => many(IntExpr::Sum),
            "minecraft:sub" => pair(["left", "right"], IntExpr::Difference),
            "minecraft:floor_mod" => pair(["left", "right"], IntExpr::FloorMod),
            "minecraft:floor_div" => pair(["left", "right"], IntExpr::FloorDiv),
            "minecraft:mod" => pair(["left", "right"], IntExpr::Mod),
            "minecraft:div" => pair(["left", "right"], IntExpr::Quotient),
            "minecraft:pow" => pair(["base", "exponent"], IntExpr::Power),
            "minecraft:conditional" => {
                conditional(members, references).map(|(condition, on_true, on_false)| {
                    int_expr(IntExpr::Conditional {
                        condition,
                        on_true,
                        on_false,
                    })
                })
            }
            "minecraft:number_dispatcher" => dispatcher(members, references)
                .map(|(cases, default)| int_expr(IntExpr::Dispatch { cases, default })),
            "minecraft:weighted_list" => distribution(members, references)
                .map(|entries| int_expr(IntExpr::Weighted(entries))),
            "minecraft:score" => readers::score(members, references).map(int_expr),
            "minecraft:storage" => readers::storage(members, references)
                .map(|(access, fallback)| int_expr(IntExpr::Storage { access, fallback })),
            "minecraft:environment_attribute" => json::field(members, "attribute", |input| {
                attribute_with(input, INTEGER_KINDS, "an integer")
            })
            .map(|attribute| int_expr(IntExpr::EnvironmentAttribute(attribute))),
            other => unported("context int provider", other),
        }
    }
}

impl Number for LootFloat {
    const TYPES: &'static str = FLOAT_TYPES;
    const REGISTRY: &'static str = FLOAT_PROVIDERS;

    fn constant(input: &JsonElement) -> DataResult<'_, Self> {
        json::float(input).map(LootFloat::Constant)
    }

    fn reference(name: Box<str>) -> Self {
        LootFloat::Expr(Arc::new(FloatExpr::Reference(name)))
    }

    fn zero() -> Self {
        LootFloat::Constant(0.0)
    }

    fn typed<'a>(
        kind: &str,
        members: &'a Members,
        references: &References,
    ) -> DataResult<'a, Self> {
        let pair = |names, build: fn(LootFloat, LootFloat) -> FloatExpr| {
            binary(members, names, references, |left, right| {
                float_expr(build(left, right))
            })
        };
        let single = |build: fn(LootFloat) -> FloatExpr| {
            unary(members, references, move |input| float_expr(build(input)))
        };
        let many = |build: fn(Box<[LootFloat]>) -> FloatExpr| {
            aggregate(members, references, move |inputs| float_expr(build(inputs)))
        };
        match kind {
            "minecraft:constant" => {
                json::field(members, "value", json::float).map(LootFloat::Constant)
            }
            "minecraft:uniform" => pair(["min", "max"], FloatExpr::Uniform),
            "minecraft:abs" => single(FloatExpr::Abs),
            "minecraft:ceil" => single(FloatExpr::Ceil),
            "minecraft:cos" => single(FloatExpr::Cos),
            "minecraft:floor" => single(FloatExpr::Floor),
            "minecraft:negate" => single(FloatExpr::Negate),
            "minecraft:round" => single(FloatExpr::Round),
            "minecraft:sin" => single(FloatExpr::Sin),
            "minecraft:sqrt" => single(FloatExpr::Sqrt),
            "minecraft:truncate" => single(FloatExpr::Truncate),
            "minecraft:from_int" => unary(members, references, |input| {
                float_expr(FloatExpr::FromInt(input))
            }),
            "minecraft:avg" => many(FloatExpr::Average),
            "minecraft:length" => many(FloatExpr::Length),
            "minecraft:max" => many(FloatExpr::Max),
            "minecraft:min" => many(FloatExpr::Min),
            "minecraft:mul" => many(FloatExpr::Product),
            "minecraft:add" => many(FloatExpr::Sum),
            "minecraft:sub" => pair(["left", "right"], FloatExpr::Difference),
            "minecraft:mod" => pair(["left", "right"], FloatExpr::Mod),
            "minecraft:div" => pair(["left", "right"], FloatExpr::Quotient),
            "minecraft:pow" => pair(["base", "exponent"], FloatExpr::Power),
            "minecraft:conditional" => {
                conditional(members, references).map(|(condition, on_true, on_false)| {
                    float_expr(FloatExpr::Conditional {
                        condition,
                        on_true,
                        on_false,
                    })
                })
            }
            "minecraft:number_dispatcher" => dispatcher(members, references)
                .map(|(cases, default)| float_expr(FloatExpr::Dispatch { cases, default })),
            "minecraft:weighted_list" => distribution(members, references)
                .map(|entries| float_expr(FloatExpr::Weighted(entries))),
            "minecraft:storage" => readers::storage(members, references)
                .map(|(access, fallback)| float_expr(FloatExpr::Storage { access, fallback })),
            "minecraft:enchantment_level" => json::field(members, "amount", decode_level_value)
                .map(|amount| float_expr(FloatExpr::EnchantmentLevel(amount))),
            "minecraft:environment_attribute" => json::field(members, "attribute", |input| {
                attribute_with(input, FLOAT_KINDS, "a float")
            })
            .map(|attribute| float_expr(FloatExpr::EnvironmentAttribute(attribute))),
            other => unported("context float provider", other),
        }
    }
}
