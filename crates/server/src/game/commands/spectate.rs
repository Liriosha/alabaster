use super::super::Game;
use super::super::text::Text;
use super::arguments::entity;
use super::message::{CommandError, failure};
use super::{Ctx, Executor, Target};
use crate::messages::ConnectionId;
use calcite_data::entity_types;
use calcite_nbt::Tag;

const TARGET: &str = "target";
const PLAYER: &str = "player";

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("spectate", |game, context| {
        let player = game.player_or_error(&context.source)?;
        spectate(game, context, None, player)
    }),
    ("spectate target", |game, context| {
        let target = game.get_entity(entity(context, TARGET), &context.source)?;
        let player = game.player_or_error(&context.source)?;
        spectate(game, context, Some(target), player)
    }),
    ("spectate target player", |game, context| {
        let target = game.get_entity(entity(context, TARGET), &context.source)?;
        let player = game.get_players(entity(context, PLAYER), &context.source)?[0];
        spectate(game, context, Some(target), player)
    }),
];

fn spectate(
    game: &mut Game,
    context: &Ctx,
    target: Option<Target>,
    player: ConnectionId,
) -> Result<i32, CommandError> {
    if target == Some(Target::Player(player)) {
        return Err(failure("commands.spectate.self", Vec::new()));
    }
    let spectator = game
        .player(player)
        .expect("the spectator was found among the players in game");
    if !spectator.is_spectator() {
        let name = spectator.display_name(&game.scoreboard);
        return Err(failure("commands.spectate.not_spectator", vec![name]));
    }
    let shown = target.map(|target| game.display_name_of(target));
    if let Some(target) = target
        && game.view(target).is_some_and(|camera| {
            entity_types()[camera.type_id().unwrap_or_default() as usize].tracking_range == 0
        })
    {
        return Err(failure(
            "commands.spectate.cannot_spectate",
            vec![shown.unwrap_or(Tag::String(String::new()))],
        ));
    }
    game.set_camera(player, target);
    let message = match shown {
        Some(name) => Text::translatable("commands.spectate.success.started", vec![name]),
        None => Text::translatable("commands.spectate.success.stopped", Vec::new()),
    };
    game.send_success(&context.source, || message.into_tag(), false);
    Ok(1)
}
