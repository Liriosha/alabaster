use crate::clock::Moment;

use calcite_brigadier::Suggestions;
use calcite_nbt::Tag;

use super::super::Game;
use super::super::text::Text;
use super::arguments::{double, identifier};
use super::message::{CommandError, Message, failure};
use super::suggestions::{Builder, Suggester, suggest_resources};
use super::{Ctx, Executor};

const ID: &str = "id";
const SCALE: &str = "scale";
const DEFAULT_SCALE: f64 = 1.0;

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("stopwatch create id", create),
    ("stopwatch query id", query),
    ("stopwatch query id scale", query),
    ("stopwatch restart id", restart),
    ("stopwatch remove id", remove),
];

pub const SUGGESTERS: &[(&str, Suggester)] = &[
    ("stopwatch query id", suggest_stopwatches),
    ("stopwatch restart id", suggest_stopwatches),
    ("stopwatch remove id", suggest_stopwatches),
    ("execute if stopwatch id", suggest_stopwatches),
    ("execute unless stopwatch id", suggest_stopwatches),
];

fn suggest_stopwatches(game: &Game, _: &Ctx, mut builder: Builder) -> Suggestions<Message> {
    suggest_resources(game.shared.world.stopwatches.ids(), &mut builder, "");
    builder.build()
}

fn now(game: &Game) -> i64 {
    game.shared.millis(Moment::now()) as i64
}

fn create(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let id = identifier(context, ID);
    let now = now(game);
    if !game.shared.world.stopwatches.add(id, now) {
        return Err(failure(
            "commands.stopwatch.already_exists",
            vec![literal(id)],
        ));
    }
    Ok(success(
        game,
        context,
        "commands.stopwatch.create.success",
        id,
    ))
}

fn query(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let id = identifier(context, ID);
    let scale = context
        .argument(SCALE)
        .map_or(DEFAULT_SCALE, |_| double(context, SCALE));
    let elapsed = elapsed_seconds(game, id)?;
    game.send_success(
        &context.source,
        || {
            Text::translatable(
                "commands.stopwatch.query",
                vec![literal(id), Tag::Double(elapsed)],
            )
            .into_tag()
        },
        true,
    );
    Ok((elapsed * scale) as i32)
}

pub(super) fn elapsed_seconds(game: &Game, id: &str) -> Result<f64, CommandError> {
    game.shared
        .world
        .stopwatches
        .elapsed_seconds(id, now(game))
        .ok_or_else(|| failure("commands.stopwatch.does_not_exist", vec![literal(id)]))
}

fn restart(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let id = identifier(context, ID);
    let now = now(game);
    if !game.shared.world.stopwatches.restart(id, now) {
        return Err(failure(
            "commands.stopwatch.does_not_exist",
            vec![literal(id)],
        ));
    }
    Ok(success(
        game,
        context,
        "commands.stopwatch.restart.success",
        id,
    ))
}

fn remove(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let id = identifier(context, ID);
    if !game.shared.world.stopwatches.remove(id) {
        return Err(failure(
            "commands.stopwatch.does_not_exist",
            vec![literal(id)],
        ));
    }
    Ok(success(
        game,
        context,
        "commands.stopwatch.remove.success",
        id,
    ))
}

fn success(game: &Game, context: &Ctx, key: &str, id: &str) -> i32 {
    game.send_success(
        &context.source,
        || Text::translatable(key, vec![literal(id)]).into_tag(),
        true,
    );
    1
}

fn literal(id: &str) -> Tag {
    Text::literal(id).into_tag()
}
