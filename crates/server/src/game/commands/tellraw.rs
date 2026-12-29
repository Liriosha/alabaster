use super::super::Game;
use super::super::component::encode;
use super::arguments::{component, entity};
use super::message::CommandError;
use super::{Ctx, Executor, Target};

const TARGETS: &str = "targets";
const MESSAGE: &str = "message";

pub const EXECUTORS: &[(&str, Executor)] = &[("tellraw targets message", tellraw)];

fn tellraw(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let message = component(context, MESSAGE);
    let mut sent = 0;
    for player in game.get_players(entity(context, TARGETS), &context.source)? {
        let resolved =
            game.resolve_component_for(&context.source, Some(Target::Player(player)), message)?;
        game.tell_player(player, &encode(&resolved));
        sent += 1;
    }
    Ok(sent)
}
