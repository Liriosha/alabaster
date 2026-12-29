use calcite_nbt::Tag;

use super::super::super::Game;
use super::super::super::gametest::output_player_coordinates;
use super::super::super::gametest::{
    find_test_blocks, find_test_containing, test_box_at, test_instance_at,
};
use super::super::super::text::Text;
use super::super::message::{CommandError, failure, string as string_tag};
use super::super::source::Source;
use super::finding::{FULL_RADIUS, GlobalPos, NEARBY_RADIUS, source_block, test_name};
use crate::world::blocks::Pos;

const PICK_DISTANCE: f64 = 10.0;
const TELEPORT_DISTANCE: i32 = 3;
const FACINGS: [(Pos, i32); 4] = [
    ([0, 0, -1], 0),
    ([1, 0, 0], 90),
    ([0, 0, 1], 180),
    ([-1, 0, 0], 270),
];

fn selected_positions(game: &mut Game, source: &Source, selected: &[String]) -> Vec<GlobalPos> {
    let center = source_block(source);
    let mut matches = Vec::new();
    for (index, level) in game.shared.world.levels.iter_mut().enumerate() {
        for pos in find_test_blocks(level, center, FULL_RADIUS) {
            level.load_chunk_at(pos);
            if test_instance_at(level, pos)
                .and_then(|test| test.data.test.as_ref())
                .is_some_and(|id| selected.contains(id))
            {
                matches.push((index, pos));
            }
        }
    }
    matches
}

fn found_message(game: &Game, source: &Source, (level, pos): GlobalPos, rotation: usize) -> Tag {
    let (facing, y_rot) = FACINGS[rotation];
    let teleport: Pos = std::array::from_fn(|axis| pos[axis] + facing[axis] * TELEPORT_DISTANCE);
    let dimension = &game.shared.world.levels[level].name;
    let [x, y, z] = teleport;
    let command = format!("/execute in {dimension} run tp @s {x} {y} {z} {y_rot} 0");
    let origin = source_block(source);
    let distance = if level == source.level {
        let [dx, dz] = [origin[0] - pos[0], origin[2] - pos[2]];
        ((dx.wrapping_mul(dx).wrapping_add(dz.wrapping_mul(dz))) as f32)
            .sqrt()
            .floor()
            .to_string()
    } else {
        "N/A".to_owned()
    };
    let path = dimension
        .split_once(':')
        .map_or(dimension.as_str(), |(_, path)| path);
    let coordinates = Text::translatable("chat.coordinates", pos.map(Tag::Int).to_vec())
        .append(Tag::String(format!(" ->[{path}]")))
        .into_tag();
    let link = Text::translatable("chat.square_brackets", vec![coordinates])
        .color("green")
        .suggest_command(&command)
        .hover_text(Text::translatable("chat.coordinates.tooltip", Vec::new()).into_tag())
        .into_tag();
    Text::translatable(
        "commands.test.locate.found",
        vec![link, string_tag(&distance)],
    )
    .into_tag()
}

pub fn locate(game: &mut Game, source: &Source, selected: &[String]) -> Result<i32, CommandError> {
    game.send_source_message(
        source,
        &Text::translatable("commands.test.locate.started", Vec::new()).into_tag(),
    );
    let mut dimensions = Vec::new();
    let mut found = 0;
    for (level, pos) in selected_positions(game, source, selected) {
        let Some(test) = test_box_at(&game.shared.world.levels[level], pos) else {
            continue;
        };
        if !dimensions.contains(&level) {
            dimensions.push(level);
        }
        let message = found_message(game, source, (level, pos), test.rotation);
        game.send_success(source, || message, false);
        found += 1;
    }
    if found == 0 {
        return Err(failure("commands.test.error.no_test_instances", Vec::new()));
    }
    output_player_coordinates(game, source, &dimensions);
    game.send_success(
        source,
        || Text::translatable("commands.test.locate.done", vec![Tag::Int(found)]).into_tag(),
        true,
    );
    Ok(found)
}

pub fn show_pos(game: &mut Game, source: &Source, var: &str) -> Result<i32, CommandError> {
    let id = game.player_or_error(source)?;
    let Some(player) = game.player(id) else {
        return Err(failure("permissions.requires.player", Vec::new()));
    };
    let target = player.pick(&game.shared, PICK_DISTANCE).pos;
    let level = &mut game.shared.world.levels[source.level];
    let found = find_test_containing(level, target, NEARBY_RADIUS)
        .or_else(|| find_test_containing(level, target, FULL_RADIUS));
    let Some(block) = found else {
        return Err(failure(
            "commands.test.error.no_test_containing_pos",
            target.map(Tag::Int).to_vec(),
        ));
    };
    let (Some(test), Some(instance)) = (test_box_at(level, block), test_instance_at(level, block))
    else {
        return Err(failure(
            "commands.test.error.test_instance_not_found",
            Vec::new(),
        ));
    };
    let structure = test.structure_pos();
    let relative: Pos = std::array::from_fn(|axis| target[axis] - structure[axis]);
    let [x, y, z] = relative;
    let name = test_name_text(instance.data.test.as_deref());
    let copy = format!("final BlockPos {var} = new BlockPos({x}, {y}, {z});");
    let coordinates =
        Text::translatable("commands.test.coordinates", relative.map(Tag::Int).to_vec())
            .bold()
            .color("green")
            .hover_text(Text::translatable("commands.test.coordinates.copy", Vec::new()).into_tag())
            .copy_to_clipboard(&copy)
            .into_tag();
    let message = Text::translatable(
        "commands.test.relative_position",
        vec![string_tag(&name), coordinates],
    )
    .into_tag();
    game.send_success(source, || message, false);
    super::super::super::send(
        &game.peers[&id].commands,
        calcite_protocol::play::game_test_highlight_pos(target, relative),
    );
    Ok(1)
}

fn test_name_text(id: Option<&str>) -> String {
    match test_name(id) {
        Tag::String(id) => id,
        _ => calcite_data::translation("test_instance_block.invalid_test")
            .unwrap_or_default()
            .to_owned(),
    }
}
