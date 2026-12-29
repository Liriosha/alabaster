use calcite_data::{Block, BlockState};

use crate::template::geometry::{Mirror, Rotation};

static TRANSFORMS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/transforms.bin"));
const TRANSFORM_COUNT: usize = 5;

#[macro_export]
macro_rules! state {
    ($text:literal) => {{
        static STATE: std::sync::OnceLock<calcite_data::BlockState> = std::sync::OnceLock::new();
        *STATE.get_or_init(|| $crate::template::states::parse($text))
    }};
}

#[macro_export]
macro_rules! block {
    ($name:literal) => {{
        static BLOCK: std::sync::OnceLock<calcite_data::Block> = std::sync::OnceLock::new();
        *BLOCK.get_or_init(|| $crate::template::states::block($name))
    }};
}

pub fn block(name: &str) -> Block {
    Block::from_name(name).unwrap_or_else(|| panic!("{name} is not a block"))
}

pub fn parse(text: &str) -> BlockState {
    let (name, properties) = match text.split_once('[') {
        Some((name, rest)) => (
            name,
            rest.strip_suffix(']')
                .unwrap_or_else(|| panic!("{text} has no closing bracket")),
        ),
        None => (text, ""),
    };
    let mut state = block(name).default_state();
    for pair in properties.split(',').filter(|pair| !pair.is_empty()) {
        let (property, value) = pair
            .split_once('=')
            .unwrap_or_else(|| panic!("{text} has a property without a value"));
        state = state.with_named(property, value).unwrap_or_else(|| {
            panic!("{text} sets {property} to {value}, which its block doesn't have")
        });
    }
    state
}

pub fn with(state: BlockState, property: &str, value: &str) -> BlockState {
    state
        .with_named(property, value)
        .unwrap_or_else(|| panic!("{} has no {property}={value}", state.block().name()))
}

pub fn value(state: BlockState, property: &str) -> Option<&'static str> {
    let property = state.block().property(property)?;
    property.values().get(state.value(property)?).copied()
}

fn transformed(state: BlockState, index: usize) -> BlockState {
    let at = (usize::from(state.id()) * TRANSFORM_COUNT + index) * 2;
    let id = u16::from_le_bytes([TRANSFORMS[at], TRANSFORMS[at + 1]]);
    BlockState::from_id(id).expect("transformed states are states")
}

pub fn rotate(state: BlockState, rotation: Rotation) -> BlockState {
    match rotation {
        Rotation::None => state,
        Rotation::Clockwise90 => transformed(state, 0),
        Rotation::Clockwise180 => transformed(state, 1),
        Rotation::CounterClockwise90 => transformed(state, 2),
    }
}

pub fn mirror(state: BlockState, mirror: Mirror) -> BlockState {
    match mirror {
        Mirror::None => state,
        Mirror::LeftRight => transformed(state, 3),
        Mirror::FrontBack => transformed(state, 4),
    }
}
