use calcite_nbt::Tag;
use calcite_protocol::play;

use super::super::component::encode;
use super::super::text::Text;
use super::super::{Game, send};
use super::arguments::{component, entity, integer};
use super::message::CommandError;
use super::{Ctx, Executor, Target};
use crate::messages::ConnectionId;

const TARGETS: &str = "targets";
const TITLE: &str = "title";

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("title targets clear", clear),
    ("title targets reset", reset),
    ("title targets title title", title),
    ("title targets subtitle title", subtitle),
    ("title targets actionbar title", actionbar),
    ("title targets times fadeIn stay fadeOut", times),
];

fn clear(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    send_to_players(game, context, &play::clear_titles(false), "cleared")
}

fn reset(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    send_to_players(game, context, &play::clear_titles(true), "reset")
}

fn times(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let packet = play::set_titles_animation(
        integer(context, "fadeIn"),
        integer(context, "stay"),
        integer(context, "fadeOut"),
    );
    send_to_players(game, context, &packet, "times")
}

fn title(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    show(game, context, play::set_title_text, "show.title")
}

fn subtitle(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    show(game, context, play::set_subtitle_text, "show.subtitle")
}

fn actionbar(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    show(game, context, play::set_action_bar_text, "show.actionbar")
}

fn show(
    game: &mut Game,
    context: &Ctx,
    packet: fn(&Tag) -> Vec<u8>,
    response: &str,
) -> Result<i32, CommandError> {
    let title = component(context, TITLE);
    let targets = game.get_players(entity(context, TARGETS), &context.source)?;
    for &player in &targets {
        let resolved =
            game.resolve_component_for(&context.source, Some(Target::Player(player)), title)?;
        send(&game.peers[&player].commands, packet(&encode(&resolved)));
    }
    Ok(feedback(game, context, &targets, response))
}

fn send_to_players(
    game: &mut Game,
    context: &Ctx,
    packet: &[u8],
    response: &str,
) -> Result<i32, CommandError> {
    let targets = game.get_players(entity(context, TARGETS), &context.source)?;
    for &player in &targets {
        send(&game.peers[&player].commands, packet.to_vec());
    }
    Ok(feedback(game, context, &targets, response))
}

fn feedback(game: &Game, context: &Ctx, targets: &[ConnectionId], response: &str) -> i32 {
    game.send_tracked(
        &context.source,
        targets,
        |player| {
            Text::translatable(&format!("commands.title.{response}.single"), vec![player])
                .into_tag()
        },
        |count| {
            Text::translatable(
                &format!("commands.title.{response}.multiple"),
                vec![Tag::Int(count)],
            )
            .into_tag()
        },
    )
}
