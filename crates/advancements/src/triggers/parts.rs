use calcite_codec::json::{self, Members};
use calcite_codec::{DataResult, Either, Fields, either};
use calcite_data::{DoubleBounds, IntBounds};
use calcite_java::json::JsonElement;
use calcite_loot::decode::holders::{
    element, holder_set, identifier, owned_slice, owned_str, tag_key,
};
use calcite_loot::decode::{LootDecoder, double_bounds, int_bounds, tool_test};
use calcite_loot::{LootCondition, ToolTest};

const BLOCKS: &str = "minecraft:block";

pub fn condition<'a>(
    fields: &mut Fields<'a>,
    members: &'a Members,
    name: &'static str,
    decoder: &LootDecoder,
) -> Option<Option<LootCondition>> {
    fields.take(json::optional_field(members, name, |input| {
        decoder.condition(input)
    }))
}

pub fn item<'a>(
    fields: &mut Fields<'a>,
    members: &'a Members,
    name: &'static str,
) -> Option<Option<ToolTest>> {
    fields.take(json::optional_field(members, name, tool_test))
}

pub fn ints<'a>(members: &'a Members, name: &'static str) -> DataResult<'a, IntBounds> {
    json::defaulted_field(members, name, || (None, None), int_bounds)
        .map(|(min, max)| IntBounds { min, max })
}

pub fn doubles<'a>(members: &'a Members, name: &'static str) -> DataResult<'a, DoubleBounds> {
    json::defaulted_field(members, name, || DoubleBounds::ANY, double_bounds)
}

pub fn sorted<T: Ord>(mut values: Vec<T>) -> Box<[T]> {
    values.sort_unstable();
    values.dedup();
    owned_slice(values)
}

pub fn named_list<'a>(
    input: &'a JsonElement,
    registry: &'static str,
    decoder: &LootDecoder,
    inline: impl Fn(&'a JsonElement) -> DataResult<'a, ()> + Copy,
) -> DataResult<'a, Box<[Box<str>]>> {
    let named = move |element: &'a JsonElement| -> DataResult<'a, Option<Box<str>>> {
        match identifier(element) {
            DataResult::Success(id) => {
                decoder.mention(registry, &id);
                DataResult::Success(Some(owned_str(&id)))
            }
            DataResult::Error(..) => inline(element).map(|()| None),
        }
    };
    let direct = || {
        either(json::list(input, named), || named(input)).map(|found| match found {
            Either::Left(list) => list.into_iter().flatten().collect(),
            Either::Right(single) => single.into_iter().collect(),
        })
    };
    either(tag_key(input), direct)
        .flat_map(|found| match found {
            Either::Left(tag) => decoder
                .tag_members(registry, &tag)
                .map(|members| members.iter().map(|id| owned_str(id)).collect()),
            Either::Right(names) => DataResult::Success(names),
        })
        .map(owned_slice)
}

pub fn block_set(input: &JsonElement) -> DataResult<'_, Box<[u16]>> {
    holder_set(BLOCKS, input, |block| element(BLOCKS, block))
        .map(|blocks| sorted(blocks.into_iter().map(|block| block as u16).collect()))
}
