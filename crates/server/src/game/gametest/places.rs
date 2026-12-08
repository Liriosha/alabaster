use calcite_nbt::Tag;
use calcite_world::HeightmapKind;

use super::super::Game;
use super::super::commands::{Source, Target};
use super::super::text::Text;
use crate::world::blocks::Pos;
use crate::world::chunk_map::ChunkStatus;

const OVERWORLD: &str = "minecraft:overworld";
const TEST_Z_OFFSET: i32 = 3;

pub struct Placement {
    pub player_pos: Pos,
    pub surface_y: i32,
}

pub fn player_and_test_info(game: &mut Game, source: &Source, level: usize) -> Placement {
    let player = game
        .source_player(source)
        .and_then(|id| game.view(Target::Player(id)))
        .map(|view| view.position().map(|axis| axis.floor() as i32));
    let player_pos = player.unwrap_or_else(|| source.position.map(|axis| axis.floor() as i32));
    let world_level = &mut game.shared.world.levels[level];
    world_level.load_now((player_pos[0] >> 4, player_pos[2] >> 4), ChunkStatus::Full);
    let surface_y = world_level.height(HeightmapKind::WorldSurface, player_pos[0], player_pos[2]);
    Placement {
        player_pos,
        surface_y,
    }
}

pub fn test_position_around(game: &mut Game, source: &Source, level: usize) -> Pos {
    let info = player_and_test_info(game, source, level);
    [
        info.player_pos[0],
        info.surface_y,
        info.player_pos[2] + TEST_Z_OFFSET,
    ]
}

fn dimension_path(name: &str) -> &str {
    name.split_once(':').map_or(name, |(_, path)| path)
}

fn player_in_current_test_dimension(game: &Game, source: &Source, dimensions: &[usize]) -> bool {
    let Some(level) = game
        .source_player(source)
        .and_then(|id| game.player(id))
        .map(|player| player.level_index())
    else {
        return false;
    };
    let overworld = game
        .shared
        .world
        .levels
        .iter()
        .position(|known| known.name == OVERWORLD);
    dimensions.len() <= 1
        && dimensions.contains(&level)
        && overworld.is_some_and(|overworld| dimensions.contains(&overworld))
}

pub fn output_player_coordinates(game: &mut Game, source: &Source, dimensions: &[usize]) {
    let info = player_and_test_info(game, source, source.level);
    if player_in_current_test_dimension(game, source, dimensions) {
        return;
    }
    let Some(player) = game.source_player(source).and_then(|id| game.player(id)) else {
        return;
    };
    let [y_rot, x_rot] = player.rotation();
    let dimension = game.shared.world.levels[player.level_index()].name.clone();
    let [x, y, z] = info.player_pos;
    let command = format!(
        "/execute in {dimension} run tp @s {x} {y} {z} {} {}",
        y_rot.floor() as i32,
        x_rot.floor() as i32
    );
    let coordinates = Text::translatable(
        "test.player.coordinates",
        vec![
            Tag::Int(x),
            Tag::Int(y),
            Tag::Int(z),
            Tag::String(dimension_path(&dimension).to_owned()),
        ],
    )
    .into_tag();
    let message = Text::translatable("chat.square_brackets", vec![coordinates])
        .color("gold")
        .suggest_command(&command)
        .hover_text(Text::translatable("chat.coordinates.tooltip", Vec::new()).into_tag())
        .into_tag();
    game.send_success(source, || message, false);
}

pub fn output_test_coordinates(game: &mut Game, source: &Source, dimensions: &[usize]) {
    for &dimension in dimensions {
        let test = player_and_test_info(game, source, dimension);
        player_and_test_info(game, source, source.level);
        if player_in_current_test_dimension(game, source, dimensions) {
            return;
        }
        let name = game.shared.world.levels[dimension].name.clone();
        let [x, _, z] = test.player_pos;
        let y = test.surface_y;
        let command = format!("/execute in {name} run tp @s {x} {y} {z} 0 0");
        let coordinates = Text::translatable(
            "test.run.coordinates",
            vec![
                Tag::Int(x),
                Tag::Int(y),
                Tag::Int(z),
                Tag::String(dimension_path(&name).to_owned()),
            ],
        )
        .into_tag();
        let message = Text::translatable("chat.square_brackets", vec![coordinates])
            .color("yellow")
            .suggest_command(&command)
            .hover_text(Text::translatable("chat.coordinates.tooltip", Vec::new()).into_tag())
            .into_tag();
        game.send_success(source, || message, false);
    }
}
