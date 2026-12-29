use calcite_codec::{self as codec, DataResult, Either, either};
use calcite_nbt::{Compound, Tag, write_any};
use calcite_protocol::{DecodeError, Reader, write_varint};

use super::shared::{EXACT_COMPONENTS, INT, LENIENT_COMPOUND, STRING, empty_map, holder_set};
use crate::decode::{Context, Stored, decode, identifier, lookup_built_in, map_entries, pair};
use crate::matching::predicate_schema;
use crate::read::{UNBOUNDED, read, tag};
use crate::registries;
use crate::schema::{Custom, Preset, Schema, defaulted, optional};
use crate::to_nbt::{compound, to_nbt};
use crate::value::Value;
use crate::write::write;

pub(crate) const PREDICATE_TYPES: &str = "minecraft:data_component_predicate_type";
const COMPONENT_TYPES: &str = "minecraft:data_component_type";

static COMPONENT_PREDICATES: Schema = Schema::Custom(&ComponentPredicates);
pub(crate) static INT_BOUNDS: Schema = Schema::Custom(&IntBounds);

pub static BLOCK_PREDICATE: Schema = Schema::Record(&[
    optional("blocks", &holder_set("minecraft:block")),
    optional(
        "state",
        &Schema::Map {
            key: &STRING,
            value: &Schema::Either {
                first: &STRING,
                second: &Schema::Record(&[optional("min", &STRING), optional("max", &STRING)]),
                tagged: true,
            },
        },
    ),
    optional("nbt", &LENIENT_COMPOUND),
    defaulted("components", &EXACT_COMPONENTS, Preset::EmptyPatch),
    defaulted(
        "predicates",
        &COMPONENT_PREDICATES,
        Preset::Built(empty_map),
    ),
]);

pub static ADVENTURE_PREDICATE: Schema = Schema::CompactList(crate::schema::ListShape {
    element: &BLOCK_PREDICATE,
    min: 0,
    max: usize::MAX,
    bounds: crate::schema::Bounds::NonEmpty,
    distinct: false,
    counted: true,
});

pub static ITEM_PREDICATE: Schema = Schema::Record(&[
    optional("items", &holder_set("minecraft:item")),
    defaulted("count", &INT_BOUNDS, Preset::Built(any_bounds)),
    defaulted("components", &EXACT_COMPONENTS, Preset::EmptyPatch),
    defaulted(
        "predicates",
        &COMPONENT_PREDICATES,
        Preset::Built(empty_map),
    ),
]);

pub(crate) fn any_bounds() -> Value {
    Value::Record(vec![Value::Absent, Value::Absent])
}

struct IntBounds;

static BOUNDS_FORMS: Schema = Schema::Either {
    first: &BOUNDS_RECORD,
    second: &Schema::Lift {
        inner: &INT,
        into: exactly,
    },
    tagged: false,
};
static BOUNDS_RECORD: Schema = Schema::Record(&[optional("min", &INT), optional("max", &INT)]);

fn exactly(value: Value) -> Result<Value, String> {
    Ok(Value::Record(vec![value.clone(), value]))
}

impl Custom for IntBounds {
    fn decode<'a>(&self, context: &dyn Context, tag: &'a Tag) -> DataResult<'a, Value> {
        decode(context, &BOUNDS_FORMS, tag).flat_map(|bounds| match (bounds.field(0), bounds.field(1)) {
            (Value::Int(min), Value::Int(max)) if min > max => {
                let (min, max) = (*min, *max);
                DataResult::error(move || format!("Swapped bounds in range: Optional[{min}] is higher than Optional[{max}]"))
            }
            _ => DataResult::Success(bounds),
        })
    }

    fn write(&self, value: &Value, out: &mut Vec<u8>) {
        write(&BOUNDS_RECORD, value, out);
    }

    fn read(&self, reader: &mut Reader) -> Result<Value, DecodeError> {
        read(&BOUNDS_RECORD, reader)
    }

    fn to_nbt(&self, value: &Value) -> Tag {
        match (value.field(0), value.field(1)) {
            (Value::Int(min), Value::Int(max)) if min == max => Tag::Int(*min),
            (min, max) => compound(
                [("min", min), ("max", max)]
                    .into_iter()
                    .filter_map(|(key, bound)| match bound {
                        Value::Int(bound) => Some((key.to_owned(), Tag::Int(*bound))),
                        _ => None,
                    })
                    .collect(),
            ),
        }
    }
}

struct ComponentPredicates;

impl Custom for ComponentPredicates {
    fn decode<'a>(&self, context: &dyn Context, tag: &'a Tag) -> DataResult<'a, Value> {
        codec::map(tag).flat_map(|entries| {
            map_entries(
                entries,
                |key, value| predicate_entry(context, key, value),
                describe_kind,
            )
            .map(Value::Map)
        })
    }

    fn write(&self, value: &Value, out: &mut Vec<u8>) {
        let predicates = predicates(value);
        write_varint(out, predicates.len() as i32);
        for (kind, data) in predicates {
            let (side, id) = kind_of(kind);
            out.push(u8::from(side == 0));
            write_varint(out, id as i32);
            write_any(Some(&data_tag(kind, data)), out);
        }
    }

    fn to_nbt(&self, value: &Value) -> Tag {
        compound(
            predicates(value)
                .iter()
                .map(|(kind, data)| {
                    let (side, id) = kind_of(kind);
                    let registry = if side == 0 {
                        PREDICATE_TYPES
                    } else {
                        COMPONENT_TYPES
                    };
                    (
                        registries::name_of(registry, id).to_owned(),
                        data_tag(kind, data),
                    )
                })
                .collect(),
        )
    }

    fn hash(&self, value: &Value) -> u32 {
        crate::hash::map(
            predicates(value)
                .iter()
                .map(|(kind, data)| {
                    let hashed = match data_schema(kind) {
                        Some(schema) => crate::hash::hash(schema, data),
                        None => crate::hash::map(Vec::new()),
                    };
                    (crate::hash::string(&describe_kind(kind)), hashed)
                })
                .collect(),
        )
    }

    fn read(&self, reader: &mut Reader) -> Result<Value, DecodeError> {
        let count = reader.length(UNBOUNDED)?;
        let mut predicates = Vec::with_capacity(count);
        for _ in 0..count {
            let side = u16::from(!reader.bool()?);
            let registry = if side == 0 {
                PREDICATE_TYPES
            } else {
                COMPONENT_TYPES
            };
            let id = u32::try_from(reader.varint()?)
                .ok()
                .filter(|id| registries::contains(registry, *id))
                .ok_or(DecodeError::BadEnum)?;
            let data = tag(reader)?;
            let value = if side == 0 {
                let schema = predicate_schema(registries::name_of(registry, id))
                    .ok_or(DecodeError::BadEnum)?;
                decode(&Stored, schema, &data)
                    .into_result()
                    .map_err(|_| DecodeError::BadNbt)?
            } else {
                Value::Unit
            };
            predicates.push((Value::Choice(side, Box::new(Value::Reference(id))), value));
        }
        Ok(Value::Map(predicates))
    }
}

fn predicate_entry<'a>(
    context: &dyn Context,
    key: &'a str,
    value: &'a Tag,
) -> DataResult<'a, (Value, Value)> {
    let key_tag = Tag::String(key.to_owned());
    let kind = either(
        identifier(&key_tag).flat_map(|name| lookup_built_in(PREDICATE_TYPES, name)),
        || identifier(&key_tag).flat_map(|name| lookup_built_in(COMPONENT_TYPES, name)),
    )
    .detach();
    match kind {
        DataResult::Success(Either::Left(id)) => pair(
            DataResult::Success(Value::Choice(0, Box::new(Value::Reference(id)))),
            decode(
                context,
                predicate_schema(registries::name_of(PREDICATE_TYPES, id))
                    .expect("every predicate type has a codec"),
                value,
            ),
        ),
        DataResult::Success(Either::Right(id)) => pair(
            DataResult::Success(Value::Choice(1, Box::new(Value::Reference(id)))),
            codec::map(value).map(|_| Value::Unit),
        ),
        DataResult::Error(message, _) => {
            let text = message.render();
            DataResult::error(move || format!("{text}; {text}"))
        }
    }
}

fn describe_kind(kind: &Value) -> String {
    let (side, id) = kind_of(kind);
    let registry = if side == 0 {
        PREDICATE_TYPES
    } else {
        COMPONENT_TYPES
    };
    registries::name_of(registry, id).to_owned()
}

fn predicates(value: &Value) -> &[(Value, Value)] {
    match value {
        Value::Map(entries) => entries,
        _ => unreachable!("component predicates are a map"),
    }
}

pub(crate) fn kind_of(kind: &Value) -> (u16, u32) {
    match kind {
        Value::Choice(side, id) => match **id {
            Value::Reference(id) => (*side, id),
            _ => unreachable!("a predicate kind names a registry entry"),
        },
        _ => unreachable!("a predicate kind is a choice"),
    }
}

fn data_schema(kind: &Value) -> Option<&'static Schema> {
    let (side, id) = kind_of(kind);
    if side != 0 {
        return None;
    }
    predicate_schema(registries::name_of(PREDICATE_TYPES, id))
}

fn data_tag(kind: &Value, data: &Value) -> Tag {
    match data_schema(kind) {
        Some(schema) => to_nbt(schema, data),
        None => Tag::Compound(Compound::new()),
    }
}
