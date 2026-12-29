use std::sync::LazyLock;

use calcite_data::BlockState;

use super::tags::{BLOCK_REGISTRY, Tag};

const DRAGON_TRANSPARENT: &str = "minecraft:dragon_transparent";
const DRAGON_IMMUNE: &str = "minecraft:dragon_immune";

static TRANSPARENT_BLOCKS: LazyLock<Tag> =
    LazyLock::new(|| Tag::load(BLOCK_REGISTRY, DRAGON_TRANSPARENT));
static IMMUNE_BLOCKS: LazyLock<Tag> = LazyLock::new(|| Tag::load(BLOCK_REGISTRY, DRAGON_IMMUNE));

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DragonWall {
    Through,
    Breaks,
    Blocks,
}

pub fn dragon_wall(state: BlockState, griefing: bool) -> DragonWall {
    if state.is_air() || TRANSPARENT_BLOCKS.contains(state) {
        DragonWall::Through
    } else if griefing && !IMMUNE_BLOCKS.contains(state) {
        DragonWall::Breaks
    } else {
        DragonWall::Blocks
    }
}
