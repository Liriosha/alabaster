use calcite_data::Block;
use calcite_nbt::Tag;

use super::super::super::Game;
use super::super::super::gametest::test_position_around;
use super::super::super::gametest::{BlockBox, TestBox, new_test_box};
use super::super::super::text::Text;
use super::super::message::{CommandError, failure};
use super::super::source::Source;
use super::finding::test_name;
use crate::world::block_entities::{Data, TestInstance};
use crate::world::blocks::{Pos, UPDATE_ALL};

const MAX_SIZE: i32 = 48;
const CLEARED: &str = "cleared";
const NO_ROTATION: &str = "none";

fn block(name: &str) -> Block {
    Block::from_name(name).unwrap_or_else(|| panic!("{name} is a block"))
}

pub fn create(
    game: &mut Game,
    source: &Source,
    id: &str,
    size: [i32; 3],
) -> Result<i32, CommandError> {
    if size.iter().any(|&axis| axis > MAX_SIZE) {
        return Err(failure(
            "commands.test.error.too_large",
            vec![Tag::Int(MAX_SIZE)],
        ));
    }
    let level = source.level;
    let pos = test_position_around(game, source, level);
    game.clear_space_for_structure(level, &new_test_box(pos, size));
    let world_level = &mut game.shared.world.levels[level];
    world_level.set_block(
        pos,
        block("minecraft:test_instance_block").default_state(),
        UPDATE_ALL,
    );
    let mut test = TestInstance::default();
    test.data.test = Some(id.to_owned());
    test.data.size = size;
    test.data.rotation = NO_ROTATION;
    test.data.status = CLEARED;
    if let Some(entity) = world_level.block_entity_mut(pos)
        && let Data::TestInstance(held) = &mut entity.data
    {
        **held = test.clone();
    }
    world_level.block_entity_changed(pos);
    world_level.send_block_updated(pos);
    let low = TestBox::of(pos, &test).structure_pos();
    let bedrock = block("minecraft:bedrock").default_state();
    let high: Pos = [low[0] + size[0] - 1, low[1], low[2] + size[2] - 1];
    for floor in BlockBox::from_corners(low, high).positions() {
        world_level.set_block(floor, bedrock, UPDATE_ALL);
    }
    game.send_level_events(level);
    let name = test_name(Some(id));
    game.send_success(
        source,
        || Text::translatable("commands.test.create.success", vec![name]).into_tag(),
        true,
    );
    Ok(1)
}
