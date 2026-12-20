use calcite_nbt::Tag;
use calcite_protocol::play;

use super::super::text::Text;
use super::super::{Game, send};
use super::arguments::{entity, identifier, inline_nbt};
use super::message::CommandError;
use super::{Ctx, Executor};
use crate::messages::ConnectionId;
use crate::world::registry_id;

const TARGETS: &str = "targets";
const DIALOG: &str = "dialog";
const DIALOGS: &str = "minecraft:dialog";

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("dialog show targets dialog", show),
    ("dialog clear targets", clear),
];

fn show(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let targets = game.get_players(entity(context, TARGETS), &context.source)?;
    let packet = match inline_nbt(context, DIALOG) {
        Some(dialog) => play::show_inline_dialog(dialog),
        None => {
            let key = identifier(context, DIALOG);
            play::show_dialog(
                registry_id(DIALOGS, key).unwrap_or_else(|| panic!("{key} is a parsed dialog")),
            )
        }
    };
    respond(game, context, &targets, "show", packet)
}

fn clear(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let targets = game.get_players(entity(context, TARGETS), &context.source)?;
    respond(game, context, &targets, "clear", play::clear_dialog())
}

fn respond(
    game: &mut Game,
    context: &Ctx,
    targets: &[ConnectionId],
    action: &str,
    packet: Vec<u8>,
) -> Result<i32, CommandError> {
    for target in targets {
        if let Some(peer) = game.peers.get(target) {
            send(&peer.commands, packet.clone());
        }
    }
    Ok(game.send_tracked(
        &context.source,
        targets,
        |name| {
            Text::translatable(&format!("commands.dialog.{action}.single"), vec![name]).into_tag()
        },
        |count| {
            Text::translatable(
                &format!("commands.dialog.{action}.multiple"),
                vec![Tag::Int(count)],
            )
            .into_tag()
        },
    ))
}
