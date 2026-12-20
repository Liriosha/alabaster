use calcite_codec::{DataResult, Either, either, json};
use calcite_data::identifier;
use calcite_java::json::JsonElement;

use crate::decode::{Decoding, decode};
use crate::schema::{HolderSetShape, Reference, ReferenceKind};
use crate::value::Value;

const ROOT: &str = "minecraft:root";

pub fn identifier(input: &JsonElement) -> DataResult<'_, String> {
    json::string(input).flat_map(|text| match identifier::read(text) {
        Ok(id) => DataResult::Success(id),
        Err(message) => {
            DataResult::error(move || format!("Not a valid resource location: {text} {message}"))
        }
    })
}

pub fn unported<'a, T>(registry: &'static str, kind: &str) -> DataResult<'a, T> {
    let kind = kind.to_owned();
    DataResult::error(move || format!("Calcite has not ported {kind} from {registry} yet"))
}

fn static_entry(registry: &str, id: &str) -> bool {
    calcite_data::registry(registry).is_some_and(|known| known.id_of(id).is_some())
}

pub fn reference<'a>(
    decoding: &Decoding,
    reference: &'static Reference,
    input: &'a JsonElement,
) -> DataResult<'a, Value> {
    match reference.kind {
        ReferenceKind::ByName => by_name(reference.registry, input),
        ReferenceKind::Fixed => {
            identifier(input).flat_map(|id| bound(decoding, reference.registry, id))
        }
        ReferenceKind::File => match identifier(input) {
            DataResult::Success(id) => bound(decoding, reference.registry, id),
            DataResult::Error(..) => match reference.inline {
                Some(inline) => {
                    decode(decoding, inline, input).map(|value| Value::Inline(Box::new(value)))
                }
                None => DataResult::fixed("Inline definitions not allowed here"),
            },
        },
    }
}

fn by_name<'a>(registry: &'static str, input: &'a JsonElement) -> DataResult<'a, Value> {
    identifier(input).flat_map(move |id| {
        if static_entry(registry, &id) {
            DataResult::Success(Value::Reference(id))
        } else {
            DataResult::error(move || {
                format!("Unknown registry key in ResourceKey[{ROOT} / {registry}]: {id}")
            })
        }
    })
}

fn bound<'a>(decoding: &Decoding, registry: &'static str, id: String) -> DataResult<'a, Value> {
    if (decoding.loading)(registry) {
        decoding
            .references
            .borrow_mut()
            .push((registry, id.clone()));
        return DataResult::Success(Value::Reference(id));
    }
    if crate::catalog::RELOADABLE.contains(&registry) {
        return DataResult::error(move || format!("Registry does not exist: {registry}"));
    }
    if static_entry(registry, &id) || calcite_data::entry_id(registry, &id).is_some() {
        return DataResult::Success(Value::Reference(id));
    }
    if calcite_data::registry(registry).is_none()
        && !calcite_data::registry_names().any(|known| known == registry)
    {
        return DataResult::error(move || format!("Registry does not exist: {registry}"));
    }
    DataResult::error(move || format!("Failed to get element {id} from registry {registry}"))
}

fn tag_key(input: &JsonElement) -> DataResult<'_, String> {
    json::string(input).flat_map(|text| match text.strip_prefix('#') {
        Some(tag) => match identifier::read(tag) {
            Ok(id) => DataResult::Success(id),
            Err(message) => {
                DataResult::error(move || format!("Not a valid resource location: {tag} {message}"))
            }
        },
        None => DataResult::fixed("Not a tag id"),
    })
}

pub fn holder_set<'a>(
    decoding: &Decoding,
    registry: &'static str,
    input: &'a JsonElement,
) -> DataResult<'a, Value> {
    let element =
        |item: &'a JsonElement| identifier(item).flat_map(|id| bound(decoding, registry, id));
    let direct = || {
        either(json::list(input, element), || {
            element(input).map(|value| vec![value])
        })
        .map(Either::unwrap)
    };
    either(tag_key(input), direct).flat_map(move |found| match found {
        Either::Left(tag) => named(decoding, registry, tag),
        Either::Right(values) => DataResult::Success(Value::Direct(values)),
    })
}

fn named<'a>(decoding: &Decoding, registry: &'static str, tag: String) -> DataResult<'a, Value> {
    if (decoding.loading)(registry) {
        decoding.tags.borrow_mut().push((registry, tag.clone()));
        return DataResult::Success(Value::TagSet(tag));
    }
    if (decoding.tag_exists)(registry, &tag) {
        DataResult::Success(Value::TagSet(tag))
    } else {
        DataResult::error(move || format!("Missing tag: '{tag}' in '{registry}'"))
    }
}

pub fn holders<'a>(
    decoding: &Decoding,
    shape: &'static HolderSetShape,
    input: &'a JsonElement,
) -> DataResult<'a, Value> {
    let element = move |item: &'a JsonElement| match identifier(item) {
        DataResult::Success(id) => bound(decoding, shape.registry, id),
        DataResult::Error(..) => {
            decode(decoding, shape.inline, item).map(|value| Value::Inline(Box::new(value)))
        }
    };
    let listed = || json::list(input, element).map(Value::List);
    let direct = || match shape.always_list {
        true => listed(),
        false => either(listed(), || {
            element(input).map(|value| Value::List(vec![value]))
        })
        .map(Either::unwrap),
    };
    either(tag_key(input), direct).flat_map(move |found| match found {
        Either::Left(tag) => named(decoding, shape.registry, tag),
        Either::Right(values) => DataResult::Success(values),
    })
}
