use calcite_nbt::Tag;
use calcite_protocol::play;

use super::super::text::Text;
use super::super::{Game, send};
use super::arguments::{entity, integer, string};
use super::message::CommandError;
use super::{Ctx, Executor};
use crate::messages::ConnectionId;

const HOSTNAME: &str = "hostname";
const PORT: &str = "port";
const PLAYERS: &str = "players";
const DEFAULT_PORT: i32 = 25565;

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("transfer hostname", own),
    ("transfer hostname port", own),
    ("transfer hostname port players", players),
];

fn own(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let player = game.player_or_error(&context.source)?;
    let port = context
        .argument(PORT)
        .map_or(DEFAULT_PORT, |_| integer(context, PORT));
    transfer(game, context, port, &[player])
}

fn players(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let targets = game.get_players(entity(context, PLAYERS), &context.source)?;
    transfer(game, context, integer(context, PORT), &targets)
}

fn transfer(
    game: &mut Game,
    context: &Ctx,
    port: i32,
    targets: &[ConnectionId],
) -> Result<i32, CommandError> {
    let host = string(context, HOSTNAME);
    let packet = play::transfer(host, port).expect("a command argument fits in a protocol string");
    for target in targets {
        send(&game.peers[target].commands, packet.clone());
    }
    Ok(game.send_tracked(
        &context.source,
        targets,
        |name| message("single", name, host, port),
        |count| message("multiple", Tag::Int(count), host, port),
    ))
}

fn message(form: &str, subject: Tag, host: &str, port: i32) -> Tag {
    let arguments = vec![subject, Tag::String(host.to_owned()), Tag::Int(port)];
    Text::translatable(&format!("commands.transfer.success.{form}"), arguments).into_tag()
}
