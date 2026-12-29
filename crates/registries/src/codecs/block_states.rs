use calcite_codec::{DataResult, Either, either, json};
use calcite_data::{Block, BlockState as State};
use calcite_java::json::JsonElement;
use calcite_nbt::{Compound, Tag};

use crate::decode::{Decoding, decode};
use crate::references::identifier;
use crate::schema::{Custom, Schema};
use crate::value::Value;

const ROOT: &str = "minecraft:root";
const BLOCKS: &str = "minecraft:block";

pub struct FullState;
pub struct StateOrBlock;

pub const FULL_STATE: Schema = Schema::Custom(&FullState);
pub const BLOCK_STATE: Schema = Schema::Custom(&StateOrBlock);

pub fn state(value: &Value) -> State {
    State::from_id(value.int() as u16).expect("decoded block states are valid")
}

pub fn block_named<'a>(input: &'a JsonElement) -> DataResult<'a, Block> {
    identifier(input).flat_map(|id| match Block::from_name(&id) {
        Some(block) => DataResult::Success(block),
        None => DataResult::error(move || {
            format!("Unknown registry key in ResourceKey[{ROOT} / {BLOCKS}]: {id}")
        }),
    })
}

fn with_properties(block: Block, properties: Option<&JsonElement>) -> State {
    let Some(JsonElement::Object(members)) = properties else {
        return block.default_state();
    };
    block
        .properties()
        .fold(block.default_state(), |state, property| {
            let named = json::get(members, property.name()).and_then(|value| match value {
                JsonElement::String(text) => property
                    .values()
                    .iter()
                    .position(|candidate| candidate == text),
                _ => None,
            });
            named
                .and_then(|index| state.with(property, index))
                .unwrap_or(state)
        })
}

impl Custom for FullState {
    fn decode<'a>(&self, _: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        json::map(input).flat_map(|members| {
            let Some(id) = json::get(members, "id") else {
                return json::no_key(members, "id");
            };
            block_named(id).map(|block| {
                Value::Int(i32::from(
                    with_properties(block, json::get(members, "properties")).id(),
                ))
            })
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        let state = state(value);
        let block = state.block();
        let mut compound = Compound::new();
        let mut properties = Compound::new();
        for property in block.properties().collect::<Vec<_>>().into_iter().rev() {
            let index = state
                .value(property)
                .expect("a block's state has each of its properties");
            properties.insert(
                property.name().to_owned(),
                Tag::String(property.values()[index].to_owned()),
            );
        }
        if block.properties().next().is_some() {
            compound.insert("properties".to_owned(), Tag::Compound(properties));
        }
        compound.insert("id".to_owned(), Tag::String(block.name().to_owned()));
        Tag::Compound(compound)
    }
}

impl Custom for StateOrBlock {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        let block =
            block_named(input).map(|block| Value::Int(i32::from(block.default_state().id())));
        either(block, || decode(decoding, &FULL_STATE, input)).map(Either::unwrap)
    }

    fn encode(&self, value: &Value) -> Tag {
        let state = state(value);
        if state == state.block().default_state() {
            return Tag::String(state.block().name().to_owned());
        }
        FullState.encode(value)
    }
}
