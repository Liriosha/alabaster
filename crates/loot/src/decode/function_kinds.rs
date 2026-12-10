use crate::{FunctionKind, ItemFilter};
use calcite_brigadier::{StringReader, SyntaxError};
use calcite_codec::json::{self, Members};
use calcite_codec::{DataResult, Either, Fields, either, json_nbt};
use calcite_java::json::JsonElement;
use calcite_nbt::{Compound, Tag};
use calcite_snbt::Problem;

use super::conditions::entity_target;
use super::functions::{modifier, name_target};
use super::holders::{by_name, element, holder_set, identifier, owned, owned_slice, owned_str};
use super::numbers::int_provider;
use super::predicates::{json_tag, tool_test};
use super::references::References;

const CUSTOM_NAME: &str = "minecraft:custom_name";

const ENCHANTMENTS: &str = "minecraft:enchantment";

pub fn set_enchantments<'a>(
    members: &'a Members,
    references: &References,
) -> DataResult<'a, FunctionKind> {
    let mut fields = Fields::new();
    let enchantments = fields.take(json::optional_field(members, "enchantments", |map| {
        json::map(map).flat_map(|entries| {
            let mut fields = Fields::new();
            let found: Vec<Option<(u32, crate::IntProvider)>> = entries
                .iter()
                .map(|(name, level)| {
                    let id = match calcite_data::identifier::read(name) {
                        Ok(id) => match calcite_data::entry_id(ENCHANTMENTS, &id) {
                            Some(index) => DataResult::Success(index),
                            None => DataResult::error(move || {
                                format!("Failed to get element {id} from registry {ENCHANTMENTS}")
                            }),
                        },
                        Err(message) => {
                            let name = name.clone();
                            DataResult::error(move || {
                                format!("Not a valid resource location: {name} {message}")
                            })
                        }
                    };
                    let id = fields.take(id);
                    let level = fields.take(int_provider(level, references));
                    Some((id?, level?))
                })
                .collect();
            fields.finish(|| found.into_iter().collect::<Option<Vec<_>>>())
        })
    }));
    let add = fields.take(json::optional_field(members, "add", json::boolean));
    fields.finish(|| {
        Some(FunctionKind::SetEnchantments {
            enchantments: owned_slice(enchantments?.unwrap_or_default()),
            add: add?.unwrap_or(false),
        })
    })
}

pub fn text<'a>(input: &'a JsonElement) -> DataResult<'a, Tag> {
    let id = calcite_items::component_id(CUSTOM_NAME).expect("vanilla has custom names");
    if let Err(message) = json_nbt::decode_json(input, |tag| {
        calcite_items::decode_component(&calcite_items::Stored, id, tag)
            .map(|_| ())
            .into_result()
    }) {
        return DataResult::error(move || message);
    }
    let tag = calcite_items::canonical_text(&json_tag(input));
    match calcite_items::decode_component(&calcite_items::Stored, id, &tag).into_result() {
        Ok(calcite_items::Value::Nbt(text)) => DataResult::Success(text),
        Ok(_) => unreachable!("text decodes to NBT"),
        Err(message) => DataResult::error(move || message),
    }
}

pub fn resolvable(tag: &Tag) -> bool {
    match tag {
        Tag::Compound(compound) => compound
            .iter()
            .any(|(key, value)| matches!(key, "score" | "selector" | "nbt") || resolvable(value)),
        Tag::List(list) => list.iter().any(resolvable),
        _ => false,
    }
}

pub fn set_name<'a>(members: &'a Members, references: &References) -> DataResult<'a, FunctionKind> {
    let mut fields = Fields::new();
    let name = fields.take(json::optional_field(members, "name", text));
    let entity = fields.take(json::optional_field(members, "entity", entity_target));
    let target = fields.take(json::optional_field(members, "target", name_target));
    fields
        .finish(|| Some((name?, entity?, target?)))
        .map(|(name, entity, target)| {
            let lines = name.iter().cloned().collect::<Box<[Tag]>>();
            let text = entity_text(entity, lines, references);
            FunctionKind::SetName {
                name,
                target: target.unwrap_or(crate::NameTarget::CustomName),
                entity,
                text,
            }
        })
}

pub fn entity_text(
    entity: Option<crate::EntityTarget>,
    lines: Box<[Tag]>,
    references: &References,
) -> Option<crate::SharedText> {
    let entity = entity?;
    lines
        .iter()
        .any(resolvable)
        .then(|| references.entity_text(entity, lines))
}

pub fn set_stew_effect<'a>(
    members: &'a Members,
    references: &References,
) -> DataResult<'a, FunctionKind> {
    json::optional_field(members, "effects", |list| {
        json::list(list, |entry| {
            json::map(entry).flat_map(|effect| {
                let mut fields = Fields::new();
                let kind = fields.take(json::field(effect, "type", |kind| {
                    by_name("minecraft:mob_effect", kind)
                }));
                let duration = fields.take(json::field(effect, "duration", |value| {
                    int_provider(value, references)
                }));
                fields.finish(|| Some((kind?, duration?)))
            })
        })
    })
    .map(|effects| FunctionKind::SetStewEffect(owned_slice(effects.unwrap_or_default())))
}

pub fn filtered<'a>(members: &'a Members, references: &References) -> DataResult<'a, FunctionKind> {
    let mut fields = Fields::new();
    let filter = fields.take(json::field(members, "item_filter", |filter| {
        json::map(filter).flat_map(move |members| {
            let only_map_id = members.len() == 1
                && json::get(members, "predicates")
                    .and_then(JsonElement::members)
                    .is_some_and(|predicates| {
                        predicates.len() == 1
                            && json::get(predicates, "minecraft:map_id")
                                .and_then(JsonElement::members)
                                .is_some_and(<[_]>::is_empty)
                    });
            if only_map_id {
                DataResult::Success(ItemFilter::MapId)
            } else {
                tool_test(filter).map(ItemFilter::Test)
            }
        })
    }));
    let on_pass = fields.take(json::optional_field(members, "on_pass", |function| {
        modifier(function, references)
    }));
    let on_fail = fields.take(json::optional_field(members, "on_fail", |function| {
        modifier(function, references)
    }));
    fields.finish(|| {
        Some(FunctionKind::Filtered {
            filter: filter?,
            on_pass: on_pass?.map(owned),
            on_fail: on_fail?.map(owned),
        })
    })
}

pub fn custom_data(input: &JsonElement) -> DataResult<'_, calcite_nbt::Compound> {
    either(flattened(input), || compound_tag(input)).map(|found| match found {
        Either::Left(compound) | Either::Right(compound) => compound,
    })
}

fn flattened(input: &JsonElement) -> DataResult<'_, calcite_nbt::Compound> {
    json::string(input).flat_map(|text| match parse_fully(text) {
        Ok(Tag::Compound(compound)) => DataResult::Success(compound),
        Ok(other) => DataResult::error(move || format!("Expected compound tag, got {other}")),
        Err(message) => DataResult::error(move || message),
    })
}

fn compound_tag(input: &JsonElement) -> DataResult<'_, calcite_nbt::Compound> {
    match converted(input) {
        Tag::Compound(compound) => DataResult::Success(compound),
        other => DataResult::error(move || format!("Not a compound tag: {other}")),
    }
}

fn converted(value: &JsonElement) -> Tag {
    match value {
        JsonElement::Null => Tag::Compound(Compound::new()),
        JsonElement::Bool(flag) => Tag::Byte(i8::from(*flag)),
        JsonElement::Number(text) => converted_number(text),
        JsonElement::String(text) => Tag::String(text.clone()),
        JsonElement::Array(elements) => Tag::List(elements.iter().map(converted).collect()),
        JsonElement::Object(members) => {
            let mut compound = Compound::new();
            for (key, value) in members {
                compound.insert(key.clone(), converted(value));
            }
            Tag::Compound(compound)
        }
    }
}

fn converted_number(text: &str) -> Tag {
    match exact_long(text) {
        Some(long) if long as i8 as i64 == long => Tag::Byte(long as i8),
        Some(long) if long as i16 as i64 == long => Tag::Short(long as i16),
        Some(long) if long as i32 as i64 == long => Tag::Int(long as i32),
        Some(long) => Tag::Long(long),
        None => {
            let double = text.parse::<f64>().unwrap_or(0.0);
            if double as f32 as f64 == double {
                Tag::Float(double as f32)
            } else {
                Tag::Double(double)
            }
        }
    }
}

fn exact_long(text: &str) -> Option<i64> {
    let (mantissa, exponent) = match text.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, exponent.parse::<i64>().ok()?),
        None => (text, 0),
    };
    let (negative, mantissa) = match mantissa.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, mantissa),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let mut digits: String = format!("{whole}{fraction}")
        .trim_start_matches('0')
        .to_owned();
    let mut scale = fraction.len() as i64 - exponent;
    while scale > 0 && digits.ends_with('0') {
        digits.pop();
        scale -= 1;
    }
    if digits.is_empty() {
        return Some(0);
    }
    if scale > 0 || digits.len() as i64 - scale > 19 {
        return None;
    }
    digits.extend(std::iter::repeat_n('0', (-scale) as usize));
    let magnitude = digits.parse::<i128>().ok()?;
    i64::try_from(if negative { -magnitude } else { magnitude }).ok()
}

fn parse_fully(text: &str) -> Result<Tag, String> {
    let mut reader = StringReader::new(text);
    let tag = calcite_snbt::parse::<Problem>(&mut reader).map_err(syntax_text)?;
    reader.skip_whitespace();
    if reader.can_read() {
        return Err(syntax_text(SyntaxError::at(
            Problem::Plain("argument.nbt.trailing"),
            &reader,
        )));
    }
    Ok(tag)
}

fn syntax_text(error: SyntaxError<Problem>) -> String {
    let (key, arguments) = match &error.message {
        Problem::Literal(chars) => (
            "argument.literal.incorrect",
            vec![Tag::String(Problem::expected(chars))],
        ),
        Problem::Plain(key) => (*key, Vec::new()),
        Problem::With(key, argument) => (*key, vec![Tag::String(argument.clone())]),
        other => return format!("Calcite has not ported the SNBT error text for {other:?} yet"),
    };
    let mut message = Compound::new();
    message.insert("translate".to_owned(), Tag::String(key.to_owned()));
    message.insert("with".to_owned(), Tag::List(arguments));
    let text = calcite_protocol::plain_text(&Tag::Compound(message));
    match &error.context {
        Some(context) => text + &context.position_text(),
        None => text,
    }
}

pub fn set_components(members: &Members) -> DataResult<'_, FunctionKind> {
    json::field(members, "components", |components| {
        calcite_codec::json_nbt::decode_json(components, |tag| {
            calcite_items::decode_patch(&calcite_items::Stored, tag).detach()
        })
        .map(FunctionKind::SetComponents)
    })
}

pub fn exploration_map(members: &Members) -> DataResult<'_, FunctionKind> {
    const STRUCTURES: &str = "minecraft:worldgen/structure";
    let mut fields = Fields::new();
    let destination = fields.take(json::field(members, "destination", |destination| {
        holder_set(STRUCTURES, destination, |structure| {
            element(STRUCTURES, structure)
        })
        .map(|structures| {
            owned_slice(
                structures
                    .into_iter()
                    .map(|structure| structure as u16)
                    .collect(),
            )
        })
    }));
    let decoration = fields.take(json::optional_field(members, "decoration", |decoration| {
        by_name("minecraft:map_decoration_type", decoration)
            .flat_map(move |_| identifier(decoration).map(|id| owned_str(&id)))
    }));
    let zoom = fields.take(json::optional_field(members, "zoom", json::int));
    let radius = fields.take(json::optional_field(members, "search_radius", json::int));
    let skip = fields.take(json::optional_field(
        members,
        "skip_existing_chunks",
        json::boolean,
    ));
    fields.finish(|| {
        Some(FunctionKind::ExplorationMap {
            destination: destination?,
            decoration: decoration?.unwrap_or_else(|| "minecraft:mansion".into()),
            zoom: i32::from(zoom?.unwrap_or(2) as i8),
            search_radius: radius?.unwrap_or(50),
            skip_existing_chunks: skip?.unwrap_or(true),
        })
    })
}
