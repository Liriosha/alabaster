use crate::{DamageSourcePredicate, DistanceTest, EntityPredicate, ToolTest};
use calcite_codec::json;
use calcite_codec::{DataResult, Either, Fields, either, json_nbt};
use calcite_data::DoubleBounds;
use calcite_data::IntBounds;
use calcite_items::{ItemTest, Stored, decode_predicate};
use calcite_java::double_to_string;
use calcite_java::json::JsonElement;
use calcite_nbt::Tag;

use super::holders::{element, holder_set, identifier, owned, owned_slice, unported};
use super::references::References;

const ENTITY_SUB_PREDICATES: &str = "minecraft:entity_sub_predicate_type";
const COMPONENT_PREDICATES: &str = "minecraft:data_component_predicate_type";
const COMPONENT_TYPES: &str = "minecraft:data_component_type";
const ROOT: &str = "minecraft:root";
const DAMAGE_TYPES: &str = "minecraft:damage_type";

pub fn int_bounds(input: &JsonElement) -> DataResult<'_, (Option<i32>, Option<i32>)> {
    let range = || {
        json::map(input).flat_map(|members| {
            let mut fields = Fields::new();
            let min = fields.take(json::optional_field(members, "min", json::int));
            let max = fields.take(json::optional_field(members, "max", json::int));
            fields.finish(|| Some((min?, max?)))
        })
    };
    either(range(), || json::int(input)).flat_map(|found| match found {
        Either::Left((Some(min), Some(max))) if min > max => {
            swapped(min.to_string(), max.to_string())
        }
        Either::Left(bounds) => DataResult::Success(bounds),
        Either::Right(exact) => DataResult::Success((Some(exact), Some(exact))),
    })
}

pub fn positive_int(input: &JsonElement) -> DataResult<'_, i32> {
    json::int(input).flat_map(|value| {
        if value > 0 {
            DataResult::Success(value)
        } else {
            DataResult::error(move || format!("Value must be positive: {value}"))
        }
    })
}

fn swapped<'a, T>(min: String, max: String) -> DataResult<'a, T> {
    DataResult::error(move || {
        format!("Swapped bounds in range: Optional[{min}] is higher than Optional[{max}]")
    })
}

pub fn double_bounds(input: &JsonElement) -> DataResult<'_, DoubleBounds> {
    let range = || {
        json::map(input).flat_map(|members| {
            let mut fields = Fields::new();
            let min = fields.take(json::optional_field(members, "min", json::double));
            let max = fields.take(json::optional_field(members, "max", json::double));
            fields.finish(|| {
                Some(DoubleBounds {
                    min: min?,
                    max: max?,
                })
            })
        })
    };
    either(range(), || json::double(input)).flat_map(|found| match found {
        Either::Left(DoubleBounds {
            min: Some(min),
            max: Some(max),
        }) if min > max => swapped(double_to_string(min), double_to_string(max)),
        Either::Left(bounds) => DataResult::Success(bounds),
        Either::Right(exact) => DataResult::Success(DoubleBounds {
            min: Some(exact),
            max: Some(exact),
        }),
    })
}

fn any_bounds() -> DoubleBounds {
    DoubleBounds {
        min: None,
        max: None,
    }
}

pub fn tool_test(input: &JsonElement) -> DataResult<'_, ToolTest> {
    json::map(input).flat_map(|members| {
        let mut fields = Fields::new();
        let items = fields.take(json::optional_field(members, "items", |items| {
            holder_set("minecraft:item", items, |item| {
                element("minecraft:item", item)
            })
        }));
        let count = fields.take(json::optional_field(members, "count", int_bounds));
        let components = fields.take(json::optional_field(
            members,
            "components",
            exact_components,
        ));
        let predicates = fields.take(json::optional_field(
            members,
            "predicates",
            item_sub_predicates,
        ));
        fields.finish(|| {
            let (min, max) = count?.unwrap_or((None, None));
            Some(ToolTest {
                items: items?.map(owned_slice),
                count: IntBounds { min, max },
                components: components?.map(owned_slice),
                predicates: owned_slice(predicates?.unwrap_or_default()),
            })
        })
    })
}

fn exact_components(input: &JsonElement) -> DataResult<'_, Vec<u8>> {
    match json_nbt::decode_json(input, calcite_items::decode_exact_components) {
        Ok(patch) => DataResult::Success(calcite_items::wire_patch_bytes(&patch)),
        Err(message) => DataResult::error(move || message),
    }
}

pub fn normalized(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    }
}

pub fn json_tag(value: &JsonElement) -> Tag {
    json_nbt::convert(value)
}

enum SubPredicate {
    Typed(String),
    Present(u16),
}

fn item_sub_predicate_type(name: &str) -> DataResult<'_, SubPredicate> {
    let kind = match identifier(&JsonElement::String(name.to_owned())).detach() {
        DataResult::Success(kind) => kind,
        DataResult::Error(message, _) => {
            let text = message.render();
            return DataResult::error(move || {
                format!("Failed to parse either. First: {text}; Second: {text}")
            });
        }
    };
    if calcite_data::registry(COMPONENT_PREDICATES)
        .and_then(|kinds| kinds.id_of(&kind))
        .is_some()
    {
        return DataResult::Success(SubPredicate::Typed(kind));
    }
    match calcite_items::component_id(&kind) {
        Some(component) => DataResult::Success(SubPredicate::Present(component)),
        None => DataResult::error(move || {
            format!(
                "Failed to parse either. First: Unknown registry key in ResourceKey[{ROOT} / {COMPONENT_PREDICATES}]: {kind}; Second: Unknown registry key in ResourceKey[{ROOT} / {COMPONENT_TYPES}]: {kind}"
            )
        }),
    }
}

pub(super) fn item_sub_predicates(input: &JsonElement) -> DataResult<'_, Vec<ItemTest>> {
    json::dispatched_map(input, item_sub_predicate_type, |kind, value| match kind {
        SubPredicate::Present(component) => json::map(value).map(|_| ItemTest::Has(*component)),
        SubPredicate::Typed(kind) => match json_nbt::decode_json(value, |tag| {
            decode_predicate(&Stored, kind, tag).map(DataResult::detach)
        }) {
            Some(decoded) => decoded,
            None => unported("item sub-predicate", kind),
        },
    })
    .map(|found| found.into_iter().map(|(_, test)| test).collect())
}

pub fn potion_contents_test(input: &JsonElement) -> DataResult<'_, ItemTest> {
    const POTION_CONTENTS: &str = "minecraft:potion_contents";
    let decoded = json_nbt::decode_json(input, |tag| {
        decode_predicate(&Stored, POTION_CONTENTS, tag).map(DataResult::detach)
    });
    decoded.unwrap_or_else(|| unported("item sub-predicate", POTION_CONTENTS))
}

pub fn potions_predicate(input: &JsonElement) -> DataResult<'_, ToolTest> {
    potion_contents_test(input).map(|test| ToolTest {
        items: None,
        count: IntBounds {
            min: None,
            max: None,
        },
        components: None,
        predicates: owned_slice(vec![test]),
    })
}

pub fn damage_source(input: &JsonElement) -> DataResult<'_, DamageSourcePredicate> {
    damage_source_with(input, &References::default())
}

pub fn damage_source_with<'a>(
    input: &'a JsonElement,
    references: &References,
) -> DataResult<'a, DamageSourcePredicate> {
    json::map(input).flat_map(|members| {
        let mut fields = Fields::new();
        let tags = fields.take(json::optional_field(members, "tags", |tags| {
            json::list(tags, damage_tag)
        }));
        let direct = fields.take(json::optional_field(members, "direct_entity", |entity| {
            entity_predicate_with(entity, references)
        }));
        let source = fields.take(json::optional_field(members, "source_entity", |entity| {
            entity_predicate_with(entity, references)
        }));
        let is_direct = fields.take(json::optional_field(members, "is_direct", json::boolean));
        fields.finish(|| {
            Some(DamageSourcePredicate {
                tags: owned_slice(tags?.unwrap_or_default()),
                source_entity: source?.map(owned),
                direct_entity: direct?.map(owned),
                is_direct: is_direct?,
            })
        })
    })
}

fn damage_tag(input: &JsonElement) -> DataResult<'_, (Box<[u32]>, bool)> {
    json::map(input).flat_map(|members| {
        let mut fields = Fields::new();
        let types = fields.take(json::field(members, "id", |id| {
            holder_set(DAMAGE_TYPES, id, |kind| element(DAMAGE_TYPES, kind))
        }));
        let expected = fields.take(json::field(members, "expected", json::boolean));
        fields.finish(|| Some((owned_slice(types?), expected?)))
    })
}

pub fn entity_predicate(input: &JsonElement) -> DataResult<'_, EntityPredicate> {
    entity_predicate_with(input, &References::default())
}

pub fn entity_predicate_with<'a>(
    input: &'a JsonElement,
    references: &References,
) -> DataResult<'a, EntityPredicate> {
    let mut predicate = empty_entity_predicate();
    let parts = json::dispatched_map(input, sub_predicate_type, |kind, value| {
        super::entity_parts::part(kind, value, &mut predicate, references)
    });
    parts.map(move |_| predicate)
}

fn sub_predicate_type(name: &str) -> DataResult<'_, String> {
    let kind = normalized(name);
    match calcite_data::registry(ENTITY_SUB_PREDICATES).and_then(|kinds| kinds.id_of(&kind)) {
        Some(_) => DataResult::Success(kind),
        None => DataResult::error(move || {
            format!("Unknown registry key in ResourceKey[{ROOT} / {ENTITY_SUB_PREDICATES}]: {kind}")
        }),
    }
}

fn empty_entity_predicate() -> EntityPredicate {
    EntityPredicate {
        types: None,
        mainhand: None,
        head: None,
        distance: None,
        vehicle: None,
        sheep_sheared: None,
        cube_size: None,
        raider: None,
        fishing_hook: None,
        components: Box::new([]),
        parts: Box::new([]),
    }
}

pub fn distance(input: &JsonElement) -> DataResult<'_, DistanceTest> {
    json::map(input).flat_map(|members| {
        let mut fields = Fields::new();
        let mut axis = |key: &'static str| {
            fields
                .take(json::optional_field(members, key, double_bounds))
                .map(|bounds| bounds.unwrap_or_else(any_bounds))
        };
        let (x, y, z, horizontal, absolute) = (
            axis("x"),
            axis("y"),
            axis("z"),
            axis("horizontal"),
            axis("absolute"),
        );
        fields.finish(|| {
            Some(DistanceTest {
                x: x?,
                y: y?,
                z: z?,
                horizontal: horizontal?,
                absolute: absolute?,
            })
        })
    })
}
