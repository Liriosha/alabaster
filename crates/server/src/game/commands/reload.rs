use super::super::Game;
use super::super::text::Text;
use super::message::CommandError;
use super::{Ctx, Executor};

pub const RELOAD_FAILURE: &str = "commands.reload.failure";

pub const EXECUTORS: &[(&str, Executor)] = &[("reload", reload)];

fn reload(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let selected = game.packs.discover_new();
    game.send_success(
        &context.source,
        || Text::translatable("commands.reload.success", Vec::new()).into_tag(),
        true,
    );
    if !game.reload_resources(selected) {
        game.send_failure(
            &context.source,
            Text::translatable(RELOAD_FAILURE, Vec::new()).into_tag(),
        );
    }
    Ok(0)
}
