use calcite_nbt::Tag;

use super::super::Game;
use super::super::play::PlayListener;
use super::super::text::Text;
use super::arguments::{entity, identifier};
use super::message::{CommandError, Message, failure, string as string_tag};
use super::suggestions::{Builder, Suggester};
use super::{Ctx, Executor};
use crate::messages::ConnectionId;
use calcite_brigadier::Suggestions;

const TARGETS: &str = "targets";
const TARGET: &str = "target";
const POST_EFFECT: &str = "posteffect";

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("posteffect add targets posteffect", add),
    ("posteffect clear targets", clear),
    ("posteffect list target", list),
    ("posteffect remove targets posteffect", remove),
];

pub const SUGGESTERS: &[(&str, Suggester)] = &[
    ("posteffect add targets posteffect", suggest_none),
    ("posteffect remove targets posteffect", suggest_none),
];

fn suggest_none(_: &Game, _: &Ctx, builder: Builder) -> Suggestions<Message> {
    builder.build()
}

struct Messages {
    failed: &'static str,
    single: &'static str,
    multiple: &'static str,
}

fn track(
    game: &mut Game,
    context: &Ctx,
    change: impl Fn(&mut PlayListener) -> bool,
) -> Result<Vec<(ConnectionId, i32)>, CommandError> {
    let targets = game.get_players(entity(context, TARGETS), &context.source)?;
    let mut tracked = Vec::new();
    for target in targets {
        let changed = game.player_mut(target).is_some_and(&change);
        tracked.push((target, i32::from(changed)));
    }
    Ok(tracked)
}

fn feedback(
    game: &Game,
    context: &Ctx,
    tracked: &[(ConnectionId, i32)],
    messages: &Messages,
    effect: Option<&str>,
) -> Result<i32, CommandError> {
    if tracked.iter().all(|(_, changed)| *changed == 0) {
        return Err(failure(messages.failed, Vec::new()));
    }
    let shown = effect.map(string_tag);
    Ok(game.send_tracked_values(
        &context.source,
        tracked,
        |name, _| {
            Text::translatable(
                messages.single,
                shown.iter().cloned().chain([name]).collect(),
            )
            .into_tag()
        },
        |count, _| {
            Text::translatable(
                messages.multiple,
                shown.iter().cloned().chain([Tag::Int(count)]).collect(),
            )
            .into_tag()
        },
    ))
}

fn add(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let effect = identifier(context, POST_EFFECT);
    let tracked = track(game, context, |player| player.add_post_effect(effect))?;
    let messages = Messages {
        failed: "commands.posteffect.add.failed",
        single: "commands.posteffect.add.success.single",
        multiple: "commands.posteffect.add.success.multiple",
    };
    feedback(game, context, &tracked, &messages, Some(effect))
}

fn clear(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let tracked = track(game, context, PlayListener::clear_post_effects)?;
    let messages = Messages {
        failed: "commands.posteffect.clear.failed",
        single: "commands.posteffect.clear.success.single",
        multiple: "commands.posteffect.clear.success.multiple",
    };
    feedback(game, context, &tracked, &messages, None)
}

fn remove(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let effect = identifier(context, POST_EFFECT);
    let tracked = track(game, context, |player| player.remove_post_effect(effect))?;
    let messages = Messages {
        failed: "commands.posteffect.remove.failed",
        single: "commands.posteffect.remove.success.single",
        multiple: "commands.posteffect.remove.success.multiple",
    };
    feedback(game, context, &tracked, &messages, Some(effect))
}

fn list(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let target = game.get_players(entity(context, TARGET), &context.source)?[0];
    let effects: Vec<String> = game
        .player(target)
        .map(|player| player.post_effects().to_vec())
        .unwrap_or_default();
    let name = game.display_name_of(target.into());
    let message = if effects.is_empty() {
        Text::translatable("commands.posteffect.list.empty", vec![name])
    } else {
        let arguments = vec![
            name,
            Tag::Int(effects.len() as i32),
            string_tag(&effects.join(", ")),
        ];
        Text::translatable("commands.posteffect.list.success", arguments)
    };
    game.send_success(&context.source, || message.into_tag(), false);
    Ok(effects.len() as i32)
}
