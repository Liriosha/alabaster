use calcite_nbt::Tag;

use super::super::super::Game;
use super::super::super::gametest::test_box_at;
use super::super::super::text::Text;
use super::super::message::{CommandError, failure};
use super::super::source::Source;
use super::finding::{Finder, find_positions};
use crate::world::blocks::UPDATE_LIMIT;

const CLEAR_NO_TESTS: &str = "commands.test.clear.error.no_tests";

pub fn clear(game: &mut Game, source: &Source, finder: &Finder) -> Result<i32, CommandError> {
    game.clear_game_tests();
    let positions = find_positions(game, source, finder)?;
    let tests: Vec<_> = positions
        .into_iter()
        .filter_map(|(level, pos)| {
            test_box_at(&game.shared.world.levels[level], pos).map(|test| (level, test))
        })
        .collect();
    for (level, test) in &tests {
        game.clear_space_for_structure(*level, &test.test_box());
        game.remove_barriers(*level, test);
        game.shared.world.levels[*level].destroy_block(test.block, false, UPDATE_LIMIT);
        game.send_level_events(*level);
    }
    if tests.is_empty() {
        return Err(failure(CLEAR_NO_TESTS, Vec::new()));
    }
    let count = tests.len() as i32;
    game.send_success(
        source,
        || Text::translatable("commands.test.clear.success", vec![Tag::Int(count)]).into_tag(),
        true,
    );
    Ok(count)
}
