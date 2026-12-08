use crate::{BlockTest, FluidTest, LocationTest, ValueTest};
use calcite_codec::json::{self, Members};
use calcite_codec::{DataResult, Either, Fields, either};
use calcite_data::{DoubleBounds, IntBounds};
use calcite_java::json::JsonElement;

use super::entity_parts::exact_components;
use super::function_kinds::custom_data;
use super::holders::{element, holder_set, identifier, owned, owned_slice, owned_str};
use super::predicates::{double_bounds, int_bounds, item_sub_predicates};

const BLOCKS: &str = "minecraft:block";
const BIOMES: &str = "minecraft:worldgen/biome";
const FLUIDS: &str = "minecraft:fluid";
const STRUCTURES: &str = "minecraft:worldgen/structure";

pub fn block_predicate(members: &Members) -> DataResult<'_, BlockTest> {
    let mut fields = Fields::new();
    let blocks = fields.take(json::optional_field(members, "blocks", |blocks| {
        holder_set(BLOCKS, blocks, |block| element(BLOCKS, block))
    }));
    let properties = fields.take(json::optional_field(members, "state", state_properties));
    let nbt = fields.take(json::optional_field(members, "nbt", custom_data));
    let components = fields.take(json::defaulted_field(
        members,
        "components",
        Vec::new,
        exact_components,
    ));
    let predicates = fields.take(json::defaulted_field(
        members,
        "predicates",
        Vec::new,
        item_sub_predicates,
    ));
    fields.finish(|| {
        let blocks = blocks?
            .map(|blocks| owned_slice(blocks.into_iter().map(|block| block as u16).collect()));
        Some(BlockTest {
            blocks,
            properties: owned_slice(properties?.unwrap_or_default()),
            nbt: nbt?.map(owned),
            components: owned_slice(components?),
            predicates: owned_slice(predicates?),
        })
    })
}

pub fn state_properties(input: &JsonElement) -> DataResult<'_, Vec<(Box<str>, ValueTest)>> {
    json::unbounded_map(input, value_test).map(|found| {
        found
            .into_iter()
            .map(|(name, test)| (owned_str(&name), test))
            .collect()
    })
}

fn value_test(input: &JsonElement) -> DataResult<'_, ValueTest> {
    let ranged = || {
        json::map(input).flat_map(|members| {
            let mut fields = Fields::new();
            let min = fields.take(json::optional_field(members, "min", json::string));
            let max = fields.take(json::optional_field(members, "max", json::string));
            fields.finish(|| Some(ValueTest::Range(min?.map(owned_str), max?.map(owned_str))))
        })
    };
    either(json::string(input), ranged).map(|found| match found {
        Either::Left(exact) => ValueTest::Exact(owned_str(exact)),
        Either::Right(range) => range,
    })
}

pub fn location(input: &JsonElement) -> DataResult<'_, LocationTest> {
    json::map(input).flat_map(|members| {
        let mut fields = Fields::new();
        let position = fields.take(json::optional_field(members, "position", position));
        let biomes = fields.take(json::optional_field(members, "biomes", |biomes| {
            holder_set(BIOMES, biomes, |biome| element(BIOMES, biome))
        }));
        let structures = fields.take(json::optional_field(members, "structures", structures));
        let dimension = fields.take(json::optional_field(members, "dimension", identifier));
        let smokey = fields.take(json::optional_field(members, "smokey", json::boolean));
        let light = fields.take(json::optional_field(members, "light", light));
        let block = fields.take(json::optional_field(members, "block", |block| {
            json::map(block).flat_map(block_predicate)
        }));
        let fluid = fields.take(json::optional_field(members, "fluid", fluid));
        let can_see_sky = fields.take(json::optional_field(members, "can_see_sky", json::boolean));
        fields.finish(|| {
            Some(LocationTest {
                position: position?,
                biomes: biomes?.map(owned_slice),
                structures: structures?,
                dimension: dimension?.map(|dimension| owned_str(&dimension)),
                smokey: smokey?,
                light: light?,
                block: block?,
                fluid: fluid?,
                can_see_sky: can_see_sky?,
            })
        })
    })
}

fn position(input: &JsonElement) -> DataResult<'_, [DoubleBounds; 3]> {
    json::map(input).flat_map(|members| {
        let mut fields = Fields::new();
        let mut axis = |key: &'static str| {
            fields
                .take(json::optional_field(members, key, double_bounds))
                .map(|bounds| bounds.unwrap_or(DoubleBounds::ANY))
        };
        let (x, y, z) = (axis("x"), axis("y"), axis("z"));
        fields.finish(|| Some([x?, y?, z?]))
    })
}

fn light(input: &JsonElement) -> DataResult<'_, IntBounds> {
    json::map(input).flat_map(|members| {
        json::optional_field(members, "light", int_bounds).map(|bounds| {
            let (min, max) = bounds.unwrap_or((None, None));
            IntBounds { min, max }
        })
    })
}

fn structures(input: &JsonElement) -> DataResult<'_, Box<[u16]>> {
    holder_set(STRUCTURES, input, |structure| {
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
}

fn fluid(input: &JsonElement) -> DataResult<'_, FluidTest> {
    json::map(input).flat_map(|members| {
        let mut fields = Fields::new();
        let fluids = fields.take(json::optional_field(members, "fluids", |fluids| {
            holder_set(FLUIDS, fluids, |fluid| element(FLUIDS, fluid))
        }));
        let properties = fields.take(json::optional_field(members, "state", state_properties));
        fields.finish(|| {
            Some(FluidTest {
                fluids: fluids?.map(owned_slice),
                properties: properties?.map(owned_slice),
            })
        })
    })
}
