use calcite_codec::{self as codec, DataResult, Either, either};
use calcite_data::{Block, BlockState, identifier};
use calcite_nbt::{Compound, Tag};

use super::load_codecs::identifier_of;

const BLOCKS: &str = "minecraft:block";

fn block(tag: &Tag) -> DataResult<'_, Block> {
    identifier_of(tag).flat_map(|id| match Block::from_name(&id) {
        Some(block) => DataResult::Success(block),
        None => DataResult::error(move || {
            format!("Unknown registry key in ResourceKey[minecraft:root / {BLOCKS}]: {id}")
        }),
    })
}

fn dispatched(tag: &Tag) -> DataResult<'_, BlockState> {
    codec::map(tag).flat_map(|map| {
        codec::field(map, "id", block)
            .map(|_| decode_properties(map).expect("the block id decoded"))
    })
}

pub fn block_state(tag: &Tag) -> DataResult<'_, BlockState> {
    either(block(tag).map(|block| block.default_state()), || {
        dispatched(tag)
    })
    .map(Either::unwrap)
}

fn decode_properties(tag: &Compound) -> Option<BlockState> {
    let block = Block::from_name(&identifier::read(tag.string("id")?).ok()?)?;
    let default = block.default_state();
    let Some(properties) = tag.compound("properties") else {
        return Some(default);
    };
    let mut state = default;
    for property in block.properties() {
        let value = properties
            .string(property.name())
            .and_then(|value| state.with_named(property.name(), value));
        state = value.unwrap_or_else(|| default_value(state, default, property.name()));
    }
    Some(state)
}

fn default_value(state: BlockState, default: BlockState, name: &str) -> BlockState {
    let property = default
        .block()
        .property(name)
        .expect("the block has the property");
    let value = default
        .value(property)
        .expect("the default state has every property");
    state
        .with(property, value)
        .expect("a property value fits its block")
}

pub fn encode_state(state: BlockState) -> Tag {
    let block = state.block();
    if state == block.default_state() {
        return Tag::String(block.name().to_owned());
    }
    let mut properties = Compound::new();
    for property in block.properties().collect::<Vec<_>>().into_iter().rev() {
        if let Some(value) = state.value(property) {
            properties.insert(
                property.name().to_owned(),
                Tag::String(property.values()[value].to_owned()),
            );
        }
    }
    let mut tag = Compound::new();
    tag.insert("id".to_owned(), Tag::String(block.name().to_owned()));
    tag.insert("properties".to_owned(), Tag::Compound(properties));
    Tag::Compound(tag)
}
