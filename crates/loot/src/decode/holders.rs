use calcite_codec::json::{self, Members};
use calcite_codec::{DataResult, Either, either};
use calcite_data::identifier;
use calcite_java::json::JsonElement;

const ROOT: &str = "minecraft:root";

pub fn owned_slice<T>(values: Vec<T>) -> Box<[T]> {
    values.into_boxed_slice()
}

pub fn owned<T>(value: T) -> Box<T> {
    Box::new(value)
}

pub fn owned_str(text: &str) -> Box<str> {
    text.into()
}

pub fn identifier(input: &JsonElement) -> DataResult<'_, String> {
    json::string(input).flat_map(|text| match identifier::read(text) {
        Ok(id) => DataResult::Success(id),
        Err(message) => {
            DataResult::error(move || format!("Not a valid resource location: {text} {message}"))
        }
    })
}

pub fn by_name<'a>(registry: &'static str, input: &'a JsonElement) -> DataResult<'a, u32> {
    identifier(input).flat_map(move |id| {
        match calcite_data::registry(registry).and_then(|entries| entries.id_of(&id)) {
            Some(index) => DataResult::Success(index as u32),
            None => DataResult::error(move || {
                format!("Unknown registry key in ResourceKey[{ROOT} / {registry}]: {id}")
            }),
        }
    })
}

pub fn item<'a>(input: &'a JsonElement) -> DataResult<'a, u32> {
    by_name("minecraft:item", input).flat_map(|item| {
        if item == 0 {
            DataResult::fixed("Item must not be minecraft:air")
        } else {
            DataResult::Success(item)
        }
    })
}

pub fn element<'a>(registry: &'static str, input: &'a JsonElement) -> DataResult<'a, u32> {
    identifier(input).flat_map(move |id| match calcite_data::entry_id(registry, &id) {
        Some(index) => DataResult::Success(index),
        None => DataResult::error(move || {
            format!("Failed to get element {id} from registry {registry}")
        }),
    })
}

pub fn tag_key(input: &JsonElement) -> DataResult<'_, String> {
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
    registry: &'static str,
    input: &'a JsonElement,
    element: impl Fn(&'a JsonElement) -> DataResult<'a, u32> + Copy + 'a,
) -> DataResult<'a, Vec<u32>> {
    let direct = || {
        either(json::list(input, element), || element(input)).map(|found| match found {
            Either::Left(list) => list,
            Either::Right(single) => vec![single],
        })
    };
    either(tag_key(input), direct).flat_map(move |found| match found {
        Either::Left(tag) => match calcite_data::tags().get(registry, &tag) {
            Some(entries) => DataResult::Success(entries.to_vec()),
            None => DataResult::error(move || format!("Missing tag: '{tag}' in '{registry}'")),
        },
        Either::Right(values) => DataResult::Success(values),
    })
}

pub fn dispatch<'a, T>(
    kind_registry: &'static str,
    input: &'a JsonElement,
    decode: impl FnOnce(&str, &'a Members) -> DataResult<'a, T>,
) -> DataResult<'a, T> {
    json::map(input).flat_map(move |members| match json::get(members, "type") {
        None => DataResult::error(move || {
            format!("No key type in MapLike[{}]", json::object_text(members))
        }),
        Some(kind) => identifier(kind).flat_map(move |kind| {
            if calcite_data::registry(kind_registry)
                .and_then(|kinds| kinds.id_of(&kind))
                .is_none()
            {
                return DataResult::error(move || {
                    format!("Unknown registry key in ResourceKey[{ROOT} / {kind_registry}]: {kind}")
                });
            }
            decode(&kind, members)
        }),
    })
}

pub fn unported<'a, T>(what: &'static str, kind: &str) -> DataResult<'a, T> {
    let kind = kind.to_owned();
    DataResult::error(move || format!("Calcite has not ported the {what} {kind} yet"))
}

pub fn tag_references<'a, T>(
    registry: &'static str,
    input: &'a JsonElement,
    references: &super::references::References,
    reference: impl Fn(Box<str>) -> T,
) -> DataResult<'a, Vec<T>> {
    tag_key(input)
        .flat_map(|tag| references.tag_members(registry, &tag))
        .map(|names| {
            names
                .iter()
                .map(|name| {
                    references.mention(registry, name);
                    reference(owned_str(name))
                })
                .collect()
        })
}
