use calcite_nbt::Tag;

use super::super::Game;
use super::super::text::Text;
use super::message::{CommandError, failure};
use super::{Ctx, Executor};

const NAMES: [&str; 4] = ["peaceful", "easy", "normal", "hard"];

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("difficulty", query),
    ("difficulty peaceful", |game, context| set(game, context, 0)),
    ("difficulty easy", |game, context| set(game, context, 1)),
    ("difficulty normal", |game, context| set(game, context, 2)),
    ("difficulty hard", |game, context| set(game, context, 3)),
];

fn display_name(difficulty: u8) -> Tag {
    Text::translatable(
        &format!("options.difficulty.{}", NAMES[usize::from(difficulty)]),
        Vec::new(),
    )
    .into_tag()
}

fn query(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let difficulty = game.shared.difficulty();
    game.send_success(
        &context.source,
        || {
            Text::translatable("commands.difficulty.query", vec![display_name(difficulty)])
                .into_tag()
        },
        false,
    );
    Ok(i32::from(difficulty))
}

fn set(game: &mut Game, context: &Ctx, difficulty: u8) -> Result<i32, CommandError> {
    if game.shared.difficulty() == difficulty {
        return Err(failure(
            "commands.difficulty.failure",
            vec![display_name(difficulty)],
        ));
    }
    game.change_difficulty(difficulty);
    game.send_success(
        &context.source,
        || {
            Text::translatable(
                "commands.difficulty.success",
                vec![display_name(difficulty)],
            )
            .into_tag()
        },
        true,
    );
    Ok(0)
}
