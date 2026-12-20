use calcite_brigadier::Suggestions;
use calcite_nbt::Tag;

use super::super::Game;
use super::super::text::Text;
use super::arguments::profiles;
use super::message::{CommandError, Message, failure};
use super::suggestions::{Builder, Suggester, matching};
use super::{Ctx, Executor};

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("whitelist on", enable),
    ("whitelist off", disable),
    ("whitelist list", show_list),
    ("whitelist add targets", add_players),
    ("whitelist remove targets", remove_players),
    ("whitelist reload", reload),
];
pub const SUGGESTERS: &[(&str, Suggester)] = &[
    ("whitelist add targets", suggest_unlisted),
    ("whitelist remove targets", suggest_listed),
];

fn suggest_unlisted(game: &Game, _: &Ctx, builder: Builder) -> Suggestions<Message> {
    let players = &game.shared.players;
    let names = game
        .in_game()
        .filter(|(_, player)| !players.is_whitelisted(player.profile.id))
        .map(|(_, player)| player.profile.name.as_str());
    matching(names, builder)
}

fn suggest_listed(game: &Game, _: &Ctx, builder: Builder) -> Suggestions<Message> {
    let names = game.shared.players.whitelist_names();
    matching(names.iter().map(String::as_str), builder)
}

fn reload(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    game.shared.players.reload_whitelist();
    game.send_success(
        &context.source,
        || Text::translatable("commands.whitelist.reloaded", Vec::new()).into_tag(),
        true,
    );
    game.kick_unlisted_players();
    Ok(1)
}

fn add_players(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let targets = game.resolve_profiles(profiles(context, "targets"), &context.source)?;
    let mut count = 0;
    for target in targets {
        if game.shared.players.is_whitelisted(target.id) {
            continue;
        }
        game.shared.players.add_to_whitelist(&target);
        game.send_success(
            &context.source,
            || {
                Text::translatable(
                    "commands.whitelist.add.success",
                    vec![Tag::String(target.name.clone())],
                )
                .into_tag()
            },
            true,
        );
        count += 1;
    }
    if count == 0 {
        return Err(failure("commands.whitelist.add.failed", Vec::new()));
    }
    Ok(count)
}

fn remove_players(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let targets = game.resolve_profiles(profiles(context, "targets"), &context.source)?;
    let mut count = 0;
    for target in targets {
        if !game.shared.players.is_whitelisted(target.id) {
            continue;
        }
        game.shared.players.remove_from_whitelist(&target);
        game.send_success(
            &context.source,
            || {
                Text::translatable(
                    "commands.whitelist.remove.success",
                    vec![Tag::String(target.name.clone())],
                )
                .into_tag()
            },
            true,
        );
        count += 1;
    }
    if count == 0 {
        return Err(failure("commands.whitelist.remove.failed", Vec::new()));
    }
    game.kick_unlisted_players();
    Ok(count)
}

fn enable(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    if game.shared.properties.white_list {
        return Err(failure("commands.whitelist.alreadyOn", Vec::new()));
    }
    game.shared.properties.set_white_list(true);
    game.send_success(
        &context.source,
        || Text::translatable("commands.whitelist.enabled", Vec::new()).into_tag(),
        true,
    );
    game.kick_unlisted_players();
    Ok(1)
}

fn disable(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    if !game.shared.properties.white_list {
        return Err(failure("commands.whitelist.alreadyOff", Vec::new()));
    }
    game.shared.properties.set_white_list(false);
    game.send_success(
        &context.source,
        || Text::translatable("commands.whitelist.disabled", Vec::new()).into_tag(),
        true,
    );
    Ok(1)
}

fn show_list(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let names = game.shared.players.whitelist_names();
    let count = i32::try_from(names.len()).unwrap_or(i32::MAX);
    if names.is_empty() {
        game.send_success(
            &context.source,
            || Text::translatable("commands.whitelist.none", Vec::new()).into_tag(),
            false,
        );
    } else {
        game.send_success(
            &context.source,
            || {
                Text::translatable(
                    "commands.whitelist.list",
                    vec![Tag::Int(count), Tag::String(names.join(", "))],
                )
                .into_tag()
            },
            false,
        );
    }
    Ok(count)
}
