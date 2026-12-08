use calcite_data::mob_effects;
use calcite_nbt::Tag;

use super::super::Game;
use super::super::play::{EffectInstance, INFINITE, effect_id};
use super::super::text::Text;
use super::arguments::{boolean, entity, identifier, integer};
use super::message::{CommandError, failure_owned};
use super::{Ctx, Executor, Target};
use crate::game::entities::{Effect, Entity, mob};

const TARGETS: &str = "targets";
const EFFECT: &str = "effect";
const SECONDS: &str = "seconds";
const AMPLIFIER: &str = "amplifier";
const HIDE_PARTICLES: &str = "hideParticles";
const TICKS_PER_SECOND: i32 = 20;
const DEFAULT_TICKS: i32 = 600;
const DEFAULT_INSTANT_TICKS: i32 = 1;

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("effect clear", clear_own),
    ("effect clear targets", clear_all),
    ("effect clear targets effect", clear_one),
    ("effect give targets effect", give_default),
    ("effect give targets effect seconds", give_timed),
    ("effect give targets effect seconds amplifier", give_timed),
    (
        "effect give targets effect seconds amplifier hideParticles",
        give_timed,
    ),
    ("effect give targets effect infinite", give_infinite),
    (
        "effect give targets effect infinite amplifier",
        give_infinite,
    ),
    (
        "effect give targets effect infinite amplifier hideParticles",
        give_infinite,
    ),
];

fn chosen_effect(context: &Ctx) -> (usize, Tag) {
    let key = identifier(context, EFFECT);
    let effect = effect_id(key).unwrap_or_else(|| panic!("{key} is a vanilla mob effect"));
    let path = mob_effects()[effect].name.replacen(':', ".", 1);
    (
        effect,
        Text::translatable(&format!("effect.{path}"), Vec::new()).into_tag(),
    )
}

fn give_default(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    give(game, context, None)
}

fn give_timed(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    give(game, context, Some(integer(context, SECONDS)))
}

fn give_infinite(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    give(game, context, Some(INFINITE))
}

fn give(game: &mut Game, context: &Ctx, seconds: Option<i32>) -> Result<i32, CommandError> {
    let (effect, name) = chosen_effect(context);
    let instantaneous = mob_effects()[effect].instantaneous;
    let duration = match seconds {
        Some(seconds) if instantaneous || seconds == INFINITE => seconds,
        Some(seconds) => seconds * TICKS_PER_SECOND,
        None if instantaneous => DEFAULT_INSTANT_TICKS,
        None => DEFAULT_TICKS,
    };
    let amplifier = context
        .argument(AMPLIFIER)
        .map_or(0, |_| integer(context, AMPLIFIER));
    let particles = context
        .argument(HIDE_PARTICLES)
        .is_none_or(|_| !boolean(context, HIDE_PARTICLES));
    let targets = game.get_entities(entity(context, TARGETS), &context.source)?;
    let instance = EffectInstance::new(effect, duration, amplifier, false, particles);
    let source = context
        .source
        .entity
        .and_then(|source| game.loot_facts(source));
    let tracked = track(
        game,
        &targets,
        |player, arena| player.add_effect_from(instance.clone(), source.as_ref(), arena),
        |mob, effects| mob::add_effect(mob, instance.clone(), effects),
    );
    respond(
        game,
        context,
        &tracked,
        "commands.effect.give",
        |target| vec![name.clone(), target, Tag::Int(duration / TICKS_PER_SECOND)],
        |count| {
            vec![
                name.clone(),
                Tag::Int(count),
                Tag::Int(duration / TICKS_PER_SECOND),
            ]
        },
    )
}

fn clear_own(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let target = game.entity_or_error(&context.source)?;
    clear_everything(game, context, &[target])
}

fn clear_all(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let targets = game.get_entities(entity(context, TARGETS), &context.source)?;
    clear_everything(game, context, &targets)
}

fn clear_everything(
    game: &mut Game,
    context: &Ctx,
    targets: &[Target],
) -> Result<i32, CommandError> {
    let tracked = track(
        game,
        targets,
        |player, arena| player.remove_all_effects(arena),
        mob::remove_all_effects,
    );
    respond(
        game,
        context,
        &tracked,
        "commands.effect.clear.everything",
        |target| vec![target],
        |count| vec![Tag::Int(count)],
    )
}

fn clear_one(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let (effect, name) = chosen_effect(context);
    let targets = game.get_entities(entity(context, TARGETS), &context.source)?;
    let tracked = track(
        game,
        &targets,
        |player, arena| player.remove_effect(effect, arena),
        |mob, effects| mob::remove_effect(mob, effect, effects),
    );
    respond(
        game,
        context,
        &tracked,
        "commands.effect.clear.specific",
        |target| vec![name.clone(), target],
        |count| vec![name.clone(), Tag::Int(count)],
    )
}

fn track(
    game: &mut Game,
    targets: &[Target],
    mut act: impl FnMut(&mut super::super::play::PlayListener, &mut super::super::play::Arena) -> bool,
    mut affect: impl FnMut(&mut Entity, &mut Vec<Effect>) -> bool,
) -> Vec<(Target, i32)> {
    let mut tracked = Vec::new();
    for &target in targets {
        let changed = match target {
            Target::Player(id) => {
                let mut others = Vec::new();
                let changed = game.with_arena(id, &mut others, &mut act).unwrap_or(false);
                game.broadcast_from(id, &others);
                game.flush_signals(id);
                changed
            }
            Target::Entity(level, id) => game
                .affect_mob(level, id, |mob, _, effects| affect(mob, effects))
                .unwrap_or(false),
        };
        tracked.push((target, i32::from(changed)));
    }
    tracked
}

fn respond(
    game: &mut Game,
    context: &Ctx,
    tracked: &[(Target, i32)],
    prefix: &str,
    single: impl FnOnce(Tag) -> Vec<Tag>,
    multiple: impl FnOnce(i32) -> Vec<Tag>,
) -> Result<i32, CommandError> {
    if tracked.iter().all(|(_, value)| *value == 0) {
        return Err(failure_owned(format!("{prefix}.failed"), Vec::new()));
    }
    Ok(game.send_tracked_values(
        &context.source,
        tracked,
        |target, _| {
            Text::translatable(&format!("{prefix}.success.single"), single(target)).into_tag()
        },
        |count, _| {
            Text::translatable(&format!("{prefix}.success.multiple"), multiple(count)).into_tag()
        },
    ))
}
