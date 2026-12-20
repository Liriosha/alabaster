use calcite_codec::json::{self, Members};
use calcite_codec::{DataResult, Fields};
use calcite_java::json::JsonElement;
use calcite_nbt::{Compound, Tag};

use super::attribute_values::value_schema;
use super::attributes::attribute;
use super::context_numbers::{CONTEXT_FLOAT, CONTEXT_INT, ENTITY_TARGET};
use super::level_values::LEVEL_BASED_VALUE;
use super::predicates::{BLOCK, DAMAGE_SOURCE, ENTITY, ITEM, LOCATION};
use crate::decode::{Decoding, decode};
use crate::encode::encode;
use crate::references::identifier;
use crate::schema::{
    Custom, Dispatch, FLOAT, HolderSetShape, INT, Kinds, Preset, Schema, case, codec_float_range,
    defaulted, holder, non_empty_list, optional, reference, required,
};
use crate::value::Value;

const PREDICATES: &str = "minecraft:predicate";

pub static LOOT_CONDITION: Schema = holder(PREDICATES, &CONDITION);
static CONDITIONS: Schema = Schema::Holders(HolderSetShape {
    registry: PREDICATES,
    inline: &CONDITION,
    always_list: false,
});
static ENCHANTMENT: Schema = reference("minecraft:enchantment");
static INT_LINE: Schema =
    Schema::Record(&[optional("min", &CONTEXT_INT), optional("max", &CONTEXT_INT)]);
static FLOAT_LINE: Schema = Schema::Record(&[
    optional("min", &CONTEXT_FLOAT),
    optional("max", &CONTEXT_FLOAT),
]);
pub static INT_RANGE: Schema = Schema::Either(&CONTEXT_INT, &INT_LINE);
pub static FLOAT_RANGE: Schema = Schema::Either(&CONTEXT_FLOAT, &FLOAT_LINE);
static SCORES: Schema = Schema::Map(&Schema::String, &INT_RANGE);
static CHANCE: Schema = codec_float_range(0.0, 1.0);
static CHANCES: Schema = non_empty_list(&FLOAT);

pub static CONDITION: Schema = Schema::Dispatch(Dispatch {
    key: "type",
    kinds: Kinds::Registry("minecraft:loot_condition_type"),
    cases: &[
        case(
            "minecraft:inverted",
            &Schema::Record(&[required("term", &LOOT_CONDITION)]),
        ),
        case(
            "minecraft:any_of",
            &Schema::Record(&[required("terms", &CONDITIONS)]),
        ),
        case(
            "minecraft:all_of",
            &Schema::Record(&[required("terms", &CONDITIONS)]),
        ),
        case(
            "minecraft:random_chance",
            &Schema::Record(&[required("chance", &CONTEXT_FLOAT)]),
        ),
        case(
            "minecraft:random_chance_with_enchanted_bonus",
            &Schema::Record(&[
                required("unenchanted_chance", &CHANCE),
                required("enchanted_chance", &LEVEL_BASED_VALUE),
                required("enchantment", &ENCHANTMENT),
            ]),
        ),
        case(
            "minecraft:entity_properties",
            &Schema::Record(&[
                optional("predicate", &ENTITY),
                required("entity", &ENTITY_TARGET),
            ]),
        ),
        case("minecraft:killed_by_player", &Schema::Unit),
        case(
            "minecraft:entity_scores",
            &Schema::Record(&[
                required("scores", &SCORES),
                required("entity", &ENTITY_TARGET),
            ]),
        ),
        case("minecraft:match_block", &BLOCK),
        case(
            "minecraft:match_tool",
            &Schema::Record(&[optional("predicate", &ITEM)]),
        ),
        case(
            "minecraft:table_bonus",
            &Schema::Record(&[
                required("enchantment", &ENCHANTMENT),
                required("chances", &CHANCES),
            ]),
        ),
        case("minecraft:survives_explosion", &Schema::Unit),
        case(
            "minecraft:damage_source_properties",
            &Schema::Record(&[optional("predicate", &DAMAGE_SOURCE)]),
        ),
        case(
            "minecraft:location_check",
            &Schema::Record(&[
                optional("predicate", &LOCATION),
                defaulted("offsetX", &INT, Preset::Int(0)),
                defaulted("offsetY", &INT, Preset::Int(0)),
                defaulted("offsetZ", &INT, Preset::Int(0)),
            ]),
        ),
        case(
            "minecraft:weather_check",
            &Schema::Record(&[
                optional("raining", &Schema::Bool),
                optional("thundering", &Schema::Bool),
            ]),
        ),
        case(
            "minecraft:time_check",
            &Schema::Record(&[
                required("clock", &reference("minecraft:world_clock")),
                optional("period", &Schema::Long),
                required("value", &INT_RANGE),
            ]),
        ),
        case(
            "minecraft:int_value_check",
            &Schema::Record(&[
                required("value", &CONTEXT_INT),
                required("test", &INT_RANGE),
            ]),
        ),
        case(
            "minecraft:float_value_check",
            &Schema::Record(&[
                required("value", &CONTEXT_FLOAT),
                required("test", &FLOAT_RANGE),
            ]),
        ),
        case(
            "minecraft:enchantment_active_check",
            &Schema::Record(&[required("active", &Schema::Bool)]),
        ),
        case(
            "minecraft:environment_attribute_check",
            &Schema::Custom(&AttributeCheck),
        ),
    ],
});

pub struct AttributeCheck;

impl Custom for AttributeCheck {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        json::map(input).flat_map(|members| self.decode_members(decoding, members))
    }

    fn decode_members<'a>(
        &self,
        decoding: &Decoding,
        members: &'a Members,
    ) -> DataResult<'a, Value> {
        let Some(name) = json::get(members, "attribute") else {
            return json::no_key(members, "attribute");
        };
        identifier(name).flat_map(attribute).flat_map(|data| {
            let mut fields = Fields::new();
            let value = fields.take(json::field(members, "value", |value| {
                decode(decoding, value_schema(data.kind), value)
            }));
            fields.finish(|| {
                Some(Value::Record(vec![
                    Some(Value::String(data.name.to_owned())),
                    Some(value?),
                ]))
            })
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        let name = value.at(0).text();
        let data = calcite_data::environment_attribute(name).expect("decoded attributes exist");
        let mut compound = Compound::new();
        compound.insert(
            "value".to_owned(),
            encode(value_schema(data.kind), value.at(1)),
        );
        compound.insert("attribute".to_owned(), Tag::String(name.to_owned()));
        Tag::Compound(compound)
    }
}
