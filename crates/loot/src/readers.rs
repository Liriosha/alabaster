use crate::{ScoreHolder, StoredNumber};
use calcite_nbt::Tag;

use crate::context::LootContext;
use crate::random::LootRandom;

pub fn score<R: LootRandom>(
    holder: &ScoreHolder,
    objective: &str,
    context: &LootContext<'_, R>,
) -> Option<i32> {
    let name = match holder {
        ScoreHolder::Fixed(name) => name,
        ScoreHolder::Context(target) => context
            .params
            .entity
            .and_then(|entity| entity.target(*target))?
            .score_name
            .as_str(),
    };
    context.params.level.score(name, objective)
}

pub fn stored_int<R: LootRandom>(
    access: &StoredNumber,
    context: &LootContext<'_, R>,
) -> Option<i32> {
    Some(match context.params.level.stored_number(access)? {
        Tag::Byte(value) => i32::from(value),
        Tag::Short(value) => i32::from(value),
        Tag::Int(value) => value,
        Tag::Long(value) => value as i32,
        Tag::Float(value) => value as i32,
        Tag::Double(value) => value as i32,
        _ => return None,
    })
}

pub fn stored_float<R: LootRandom>(
    access: &StoredNumber,
    context: &LootContext<'_, R>,
) -> Option<f32> {
    context.params.level.stored_number(access)?.float_value()
}

pub fn environment_attribute<R: LootRandom>(
    attribute: usize,
    context: &LootContext<'_, R>,
) -> calcite_data::EnvValue {
    let level = context.params.level;
    if calcite_data::environment_attributes()[attribute].positional {
        level.attribute_at(attribute, context.params.origin)
    } else {
        level.dimension_attribute(attribute)
    }
}
