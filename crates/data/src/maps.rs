use crate::generated::{
    BANNER_BLOCK_COLORS, BANNER_DECORATIONS, MAP_DECORATION_KINDS, STATE_MAP_COLORS,
    WATER_MAP_COLOR,
};
use crate::{Block, BlockState};

pub const NO_MAP_COLOR: u8 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapDecorationKind {
    pub show_on_item_frame: bool,
    pub track_count: bool,
}

impl BlockState {
    pub fn map_color(self) -> u8 {
        STATE_MAP_COLORS[usize::from(self.id())]
    }
}

pub fn water_map_color() -> u8 {
    WATER_MAP_COLOR
}

pub fn map_decoration_kind(id: u32) -> Option<MapDecorationKind> {
    MAP_DECORATION_KINDS.get(id as usize).copied()
}

pub fn dye_count() -> usize {
    BANNER_DECORATIONS.len()
}

pub fn dye_name(dye: usize) -> Option<&'static str> {
    BANNER_DECORATIONS.get(dye).map(|(name, _)| *name)
}

pub fn dye_by_name(name: &str) -> Option<usize> {
    BANNER_DECORATIONS.iter().position(|(dye, _)| *dye == name)
}

pub fn banner_decoration(dye: usize) -> u32 {
    BANNER_DECORATIONS[dye].1
}

pub fn banner_dye(block: Block) -> Option<usize> {
    BANNER_BLOCK_COLORS
        .iter()
        .find(|(id, _)| *id == u64::from(block.id()))
        .map(|(_, dye)| *dye as usize)
}
