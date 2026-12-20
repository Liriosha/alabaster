use crate::{EntryKind, LootEntry, LootFloat, LootFunction, LootPool, LootTable, NestedTable};
use calcite_codec::json::{self, Members};
use calcite_codec::{DataResult, Fields};
use calcite_java::json::JsonElement;

use super::conditions::condition;
use super::functions::modifier;
use super::holders::{
    dispatch, element, holder_set, identifier, item, owned, owned_slice, owned_str, tag_references,
    unported,
};
use super::numbers::{float_provider, int_provider};
use super::references::References;

const ENTRY_TYPES: &str = "minecraft:loot_pool_entry_type";
const TABLES: &str = "minecraft:loot_table";

pub fn table<'a>(
    name: Box<str>,
    input: &'a JsonElement,
    references: &References,
) -> DataResult<'a, LootTable> {
    json::map(input).flat_map(|members| table_fields(name, members, references))
}

fn table_fields<'a>(
    name: Box<str>,
    members: &'a Members,
    references: &References,
) -> DataResult<'a, LootTable> {
    let mut fields = Fields::new();
    let params = crate::params::table_params(members);
    let sequence = fields.take(json::optional_field(members, "random_sequence", identifier));
    let pools = fields.take(json::optional_field(members, "pools", |list| {
        json::list(list, |pool| self::pool(pool, references))
    }));
    let modifier = fields.take(optional_modifier(members, references));
    fields.finish(|| {
        Some(LootTable {
            name,
            params,
            random_sequence: sequence?.map(|sequence| owned_str(&sequence)),
            pools: owned_slice(pools?.unwrap_or_default()),
            modifier: modifier?,
        })
    })
}

fn optional_modifier<'a>(
    members: &'a Members,
    references: &References,
) -> DataResult<'a, Box<[LootFunction]>> {
    json::optional_field(members, "modifier", |value| modifier(value, references))
        .map(|function| owned_slice(function.into_iter().collect()))
}

fn pool<'a>(input: &'a JsonElement, references: &References) -> DataResult<'a, LootPool> {
    json::map(input).flat_map(|members| {
        let mut fields = Fields::new();
        let entries = fields.take(json::field(members, "entries", |list| {
            json::list(list, |entry| self::entry(entry, references))
        }));
        let condition = fields.take(json::optional_field(members, "condition", |term| {
            condition(term, references)
        }));
        let modifier = fields.take(optional_modifier(members, references));
        let rolls = fields.take(json::field(members, "rolls", |value| {
            int_provider(value, references)
        }));
        let bonus_rolls = fields.take(json::optional_field(members, "bonus_rolls", |value| {
            float_provider(value, references)
        }));
        fields.finish(|| {
            Some(LootPool {
                condition: condition?.map(owned),
                modifier: modifier?,
                rolls: rolls?,
                bonus_rolls: bonus_rolls?.unwrap_or(LootFloat::Constant(0.0)),
                entries: owned_slice(entries?),
            })
        })
    })
}

struct Common {
    weight: i32,
    quality: i32,
    condition: Option<Box<crate::LootCondition>>,
    modifier: Box<[LootFunction]>,
}

fn uniform<'a>(
    members: &'a Members,
    references: &References,
    fields: &mut Fields<'a>,
) -> Option<Common> {
    let weight = fields.take(json::optional_field(members, "weight", json::int));
    let quality = fields.take(json::optional_field(members, "quality", json::int));
    let common = composite(members, references, fields);
    Some(Common {
        weight: weight?.unwrap_or(1),
        quality: quality?.unwrap_or(0),
        ..common?
    })
}

fn composite<'a>(
    members: &'a Members,
    references: &References,
    fields: &mut Fields<'a>,
) -> Option<Common> {
    let condition = fields.take(json::optional_field(members, "condition", |term| {
        condition(term, references)
    }));
    let modifier = fields.take(optional_modifier(members, references));
    Some(Common {
        weight: 1,
        quality: 0,
        condition: condition?.map(owned),
        modifier: modifier?,
    })
}

fn expandable<'a>(members: &'a Members, fields: &mut Fields<'a>) -> Option<bool> {
    fields
        .take(json::optional_field(members, "expand", json::boolean))
        .map(|expand| expand.unwrap_or(false))
}

pub fn entry<'a>(input: &'a JsonElement, references: &References) -> DataResult<'a, LootEntry> {
    dispatch(ENTRY_TYPES, input, |kind, members| {
        let mut fields = Fields::new();
        let built = match kind {
            "minecraft:item" => {
                let item = fields.take(json::field(members, "name", item));
                uniform(members, references, &mut fields).zip(item.map(EntryKind::Item))
            }
            "minecraft:dynamic" => {
                let name = fields.take(json::field(members, "name", identifier));
                uniform(members, references, &mut fields)
                    .zip(name.map(|name| EntryKind::Dynamic(owned_str(&name))))
            }
            "minecraft:empty" => {
                uniform(members, references, &mut fields).map(|common| (common, EntryKind::Empty))
            }
            "minecraft:slots" => {
                let source = fields.take(json::field(members, "slot_source", |source| {
                    super::slots::holder(source, references)
                }));
                uniform(members, references, &mut fields)
                    .zip(source.map(|source| EntryKind::Slots(owned(source))))
            }
            "minecraft:tag" => {
                let items = fields.take(json::field(members, "items", |items| {
                    holder_set("minecraft:item", items, |item| {
                        element("minecraft:item", item)
                    })
                }));
                let expand = expandable(members, &mut fields);
                let common = uniform(members, references, &mut fields);
                common.zip(items.zip(expand).map(|(items, expand)| EntryKind::Tag {
                    items: owned_slice(items),
                    expand,
                }))
            }
            "minecraft:loot_table" => {
                let tables = fields.take(json::field(members, "value", |value| {
                    nested_tables(value, references)
                }));
                let expand = expandable(members, &mut fields);
                let common = uniform(members, references, &mut fields);
                common.zip(
                    tables
                        .zip(expand)
                        .map(|(tables, expand)| EntryKind::Tables {
                            tables: owned_slice(tables),
                            expand,
                        }),
                )
            }
            "minecraft:alternatives" | "minecraft:sequence" | "minecraft:group" => {
                let children = fields.take(json::optional_field(members, "children", |list| {
                    json::list(list, |child| entry(child, references))
                }));
                let build = match kind {
                    "minecraft:alternatives" => EntryKind::Alternatives,
                    "minecraft:sequence" => EntryKind::Sequence,
                    _ => EntryKind::Group,
                };
                composite(members, references, &mut fields)
                    .zip(children.map(|children| build(owned_slice(children.unwrap_or_default()))))
            }
            other => {
                fields.take::<()>(unported("loot pool entry", other));
                None
            }
        };
        fields.finish(|| {
            let (common, kind) = built?;
            Some(LootEntry {
                kind,
                weight: common.weight,
                quality: common.quality,
                condition: common.condition,
                modifier: common.modifier,
            })
        })
    })
}

fn nested_table<'a>(
    input: &'a JsonElement,
    references: &References,
) -> DataResult<'a, NestedTable> {
    match identifier(input) {
        DataResult::Success(id) => {
            references.mention(TABLES, &id);
            DataResult::Success(NestedTable::Named(owned_str(&id)))
        }
        DataResult::Error(..) => {
            table(owned_str(""), input, references).map(|inline| NestedTable::Inline(owned(inline)))
        }
    }
}

pub(super) fn nested_tables<'a>(
    input: &'a JsonElement,
    references: &References,
) -> DataResult<'a, Vec<NestedTable>> {
    match input {
        JsonElement::String(text) if text.starts_with('#') => {
            tag_references(TABLES, input, references, NestedTable::Named)
        }
        JsonElement::Array(_) => json::list(input, |value| nested_table(value, references)),
        _ => nested_table(input, references).map(|table| vec![table]),
    }
}
