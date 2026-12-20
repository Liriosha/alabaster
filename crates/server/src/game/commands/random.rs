use calcite_brigadier::Suggestions;
use calcite_nbt::Tag;
use calcite_random::RandomSource;

use super::super::Game;
use super::super::text::Text;
use super::arguments::{boolean, identifier, int_range, integer};
use super::message::{CommandError, Message, failure};
use super::suggestions::{Builder, Suggester, matching};
use super::{Ctx, Executor};

const RANGE: &str = "range";
const SEQUENCE: &str = "sequence";
const SEED: &str = "seed";
const INCLUDE_WORLD_SEED: &str = "includeWorldSeed";
const INCLUDE_SEQUENCE_ID: &str = "includeSequenceId";

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("random value range", sample),
    ("random value range sequence", sample),
    ("random roll range", roll),
    ("random roll range sequence", roll),
    ("random reset *", reset_all),
    ("random reset * seed", reset_all_with_defaults),
    (
        "random reset * seed includeWorldSeed",
        reset_all_with_defaults,
    ),
    (
        "random reset * seed includeWorldSeed includeSequenceId",
        reset_all_with_defaults,
    ),
    ("random reset sequence", reset),
    ("random reset sequence seed", reset_with_seed),
    (
        "random reset sequence seed includeWorldSeed",
        reset_with_seed,
    ),
    (
        "random reset sequence seed includeWorldSeed includeSequenceId",
        reset_with_seed,
    ),
];

pub const SUGGESTERS: &[(&str, Suggester)] = &[
    ("random value range sequence", suggest_sequences),
    ("random roll range sequence", suggest_sequences),
    ("random reset sequence", suggest_sequences),
];

fn suggest_sequences(game: &Game, _: &Ctx, builder: Builder) -> Suggestions<Message> {
    let sequences = game.shared.world.random_sequences.lock();
    matching(sequences.keys(), builder)
}

fn sample(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    draw(game, context, false)
}

fn roll(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    draw(game, context, true)
}

fn draw(game: &mut Game, context: &Ctx, announce: bool) -> Result<i32, CommandError> {
    let range = int_range(context, RANGE);
    let min = range.min.unwrap_or(i32::MIN);
    let max = range.max.unwrap_or(i32::MAX);
    let world = &mut game.shared.world;
    let seed = world.seed;
    let mut sequences = world.random_sequences.lock();
    let mut sequence = context
        .argument(SEQUENCE)
        .map(|_| sequences.get(identifier(context, SEQUENCE), seed));
    let span = i64::from(max) - i64::from(min);
    if span == 0 {
        return Err(failure("commands.random.error.range_too_small", Vec::new()));
    }
    if span >= i64::from(i32::MAX) {
        return Err(failure("commands.random.error.range_too_large", Vec::new()));
    }
    let bound = max.wrapping_sub(min).wrapping_add(1);
    let drawn = match &mut sequence {
        Some(sequence) => sequence.next_int_bounded(bound),
        None => world.levels[context.source.level]
            .random
            .next_int_bounded(bound),
    };
    let value = drawn.wrapping_add(min);
    drop(sequences);
    if announce {
        let arguments = vec![
            game.source_display_name(&context.source),
            Tag::Int(value),
            Tag::Int(min),
            Tag::Int(max),
        ];
        game.broadcast_system_message(
            &Text::translatable("commands.random.roll", arguments).into_tag(),
        );
    } else {
        game.send_success(
            &context.source,
            || {
                Text::translatable("commands.random.sample.success", vec![Tag::Int(value)])
                    .into_tag()
            },
            false,
        );
    }
    Ok(value)
}

fn reset(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let key = identifier(context, SEQUENCE);
    let world = &mut game.shared.world;
    world.random_sequences.lock().reset(key, world.seed);
    Ok(reset_message(game, context, key))
}

fn reset_with_seed(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let key = identifier(context, SEQUENCE);
    let (include_world_seed, include_sequence_id) = inclusions(context);
    let world = &mut game.shared.world;
    world.random_sequences.lock().reset_with(
        key,
        world.seed,
        integer(context, SEED),
        include_world_seed,
        include_sequence_id,
    );
    Ok(reset_message(game, context, key))
}

fn reset_message(game: &Game, context: &Ctx, key: &str) -> i32 {
    game.send_success(
        &context.source,
        || {
            Text::translatable(
                "commands.random.reset.success",
                vec![Text::literal(key).into_tag()],
            )
            .into_tag()
        },
        false,
    );
    1
}

fn reset_all(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let count = game.shared.world.random_sequences.lock().clear();
    Ok(reset_all_message(game, context, count))
}

fn reset_all_with_defaults(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let (include_world_seed, include_sequence_id) = inclusions(context);
    let mut sequences = game.shared.world.random_sequences.lock();
    sequences.set_seed_defaults(
        integer(context, SEED),
        include_world_seed,
        include_sequence_id,
    );
    let count = sequences.clear();
    Ok(reset_all_message(game, context, count))
}

fn reset_all_message(game: &Game, context: &Ctx, count: usize) -> i32 {
    let count = count as i32;
    game.send_success(
        &context.source,
        || {
            Text::translatable("commands.random.reset.all.success", vec![Tag::Int(count)])
                .into_tag()
        },
        false,
    );
    count
}

fn inclusions(context: &Ctx) -> (bool, bool) {
    let flag = |name: &str| {
        context
            .argument(name)
            .is_none_or(|_| boolean(context, name))
    };
    (flag(INCLUDE_WORLD_SEED), flag(INCLUDE_SEQUENCE_ID))
}
