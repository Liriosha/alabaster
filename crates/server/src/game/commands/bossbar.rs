use calcite_brigadier::Suggestions;
use calcite_nbt::Tag;

use super::super::boss_bars::{BossBar, COLORS, OVERLAYS, Outbox, Viewer};
use super::super::component::encode;
use super::super::entities::insecure_uuid;
use super::super::text::Text;
use super::super::{Game, send};
use super::arguments::{boolean, component, entity, identifier, integer};
use super::list::format_list;
use super::message::{CommandError, Message, failure, failure_owned, string as string_tag};
use super::suggestions::{Builder, Suggester, suggest_resources};
use super::{Ctx, Executor};
use crate::messages::ConnectionId;

const ID: &str = "id";
const NAME: &str = "name";
const VALUE: &str = "value";
const MAX: &str = "max";
const VISIBLE: &str = "visible";
const TARGETS: &str = "targets";
const COLOR_SETTERS: [Executor; 7] = [
    set_color::<0>,
    set_color::<1>,
    set_color::<2>,
    set_color::<3>,
    set_color::<4>,
    set_color::<5>,
    set_color::<6>,
];
const STYLE_SETTERS: [Executor; 5] = [
    set_style::<0>,
    set_style::<1>,
    set_style::<2>,
    set_style::<3>,
    set_style::<4>,
];

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("bossbar add id name", add),
    ("bossbar remove id", remove),
    ("bossbar list", list),
    ("bossbar set id name name", set_name),
    ("bossbar set id value value", set_value),
    ("bossbar set id max max", set_max),
    ("bossbar set id visible visible", set_visible),
    ("bossbar set id players", clear_players),
    ("bossbar set id players targets", set_players),
    ("bossbar get id value", get_value),
    ("bossbar get id max", get_max),
    ("bossbar get id visible", get_visible),
    ("bossbar get id players", get_players),
];

pub const SUGGESTERS: &[(&str, Suggester)] = &[
    ("bossbar remove id", suggest_bars),
    ("bossbar set id", suggest_bars),
    ("bossbar get id", suggest_bars),
];

pub fn executors() -> Vec<(String, Executor)> {
    let colors = COLORS
        .iter()
        .zip(COLOR_SETTERS)
        .map(|((name, _), setter)| (format!("bossbar set id color {name}"), setter));
    let styles = OVERLAYS
        .iter()
        .zip(STYLE_SETTERS)
        .map(|(name, setter)| (format!("bossbar set id style {name}"), setter));
    colors.chain(styles).collect()
}

pub(super) fn suggest_bars(
    game: &Game,
    _context: &Ctx,
    mut builder: Builder,
) -> Suggestions<Message> {
    suggest_resources(game.boss_bars.ids(), &mut builder, "");
    builder.build()
}

fn message(key: &str, args: Vec<Tag>) -> Tag {
    Text::translatable(key, args).into_tag()
}

pub(super) fn bar<'a>(game: &'a Game, context: &Ctx) -> Result<&'a BossBar, CommandError> {
    let id = identifier(context, ID);
    game.boss_bars
        .get(id)
        .ok_or_else(|| failure("commands.bossbar.unknown", vec![string_tag(id)]))
}

fn display(game: &Game, context: &Ctx) -> Tag {
    game.boss_bars.get(identifier(context, ID)).map_or_else(
        || Tag::String(String::new()),
        |bar| encode(&bar.display_name()),
    )
}

fn change<T>(
    game: &mut Game,
    context: &Ctx,
    apply: impl FnOnce(&mut BossBar, &mut Outbox) -> T,
) -> Option<T> {
    let mut out = Vec::new();
    let result = game
        .boss_bars
        .change(identifier(context, ID), |bar| apply(bar, &mut out));
    game.deliver_boss_bar_packets(out);
    result
}

impl Game {
    pub(in crate::game) fn deliver_boss_bar_packets(&self, out: Outbox) {
        for (connection, packet) in out {
            if let Some(peer) = self.peers.get(&connection) {
                send(&peer.commands, packet);
            }
        }
    }
}

fn succeed(game: &Game, context: &Ctx, key: &str, extra: Vec<Tag>) {
    let mut args = vec![display(game, context)];
    args.extend(extra);
    game.send_success(&context.source, || message(key, args), true);
}

fn add(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let id = identifier(context, ID);
    let resolved = game.resolve_component(&context.source, component(context, NAME))?;
    if game.boss_bars.get(id).is_some() {
        return Err(failure(
            "commands.bossbar.create.failed",
            vec![string_tag(id)],
        ));
    }
    let name = game.resolve_component_for(&context.source, None, &resolved)?;
    let uuid = insecure_uuid(&mut game.shared.world.levels[context.source.level].random);
    game.boss_bars.create(id, name, uuid);
    succeed(game, context, "commands.bossbar.create.success", Vec::new());
    Ok(game.boss_bars.count() as i32)
}

fn remove(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    bar(game, context)?;
    let shown = display(game, context);
    let mut out = Vec::new();
    game.boss_bars.remove(identifier(context, ID), &mut out);
    game.deliver_boss_bar_packets(out);
    game.send_success(
        &context.source,
        || message("commands.bossbar.remove.success", vec![shown]),
        true,
    );
    Ok(game.boss_bars.count() as i32)
}

fn list(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let names: Vec<Tag> = game
        .boss_bars
        .bars()
        .map(|bar| encode(&bar.display_name()))
        .collect();
    let count = names.len() as i32;
    if names.is_empty() {
        game.send_success(
            &context.source,
            || message("commands.bossbar.list.bars.none", Vec::new()),
            false,
        );
    } else {
        let args = vec![Tag::Int(count), format_list(names)];
        game.send_success(
            &context.source,
            || message("commands.bossbar.list.bars.some", args),
            false,
        );
    }
    Ok(count)
}

fn set_name(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let current = bar(game, context)?.name().clone();
    let resolved = game.resolve_component(&context.source, component(context, NAME))?;
    let name = game.resolve_component_for(&context.source, None, &resolved)?;
    if current == name {
        return Err(failure("commands.bossbar.set.name.unchanged", Vec::new()));
    }
    change(game, context, |bar, out| bar.set_name(name, out));
    succeed(
        game,
        context,
        "commands.bossbar.set.name.success",
        Vec::new(),
    );
    Ok(0)
}

fn set_color<const COLOR: usize>(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    if bar(game, context)?.color() == COLOR {
        return Err(failure("commands.bossbar.set.color.unchanged", Vec::new()));
    }
    change(game, context, |bar, out| bar.set_color(COLOR, out));
    succeed(
        game,
        context,
        "commands.bossbar.set.color.success",
        Vec::new(),
    );
    Ok(0)
}

fn set_style<const STYLE: usize>(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    if bar(game, context)?.overlay() == STYLE {
        return Err(failure("commands.bossbar.set.style.unchanged", Vec::new()));
    }
    change(game, context, |bar, out| bar.set_overlay(STYLE, out));
    succeed(
        game,
        context,
        "commands.bossbar.set.style.success",
        Vec::new(),
    );
    Ok(0)
}

fn set_value(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let value = integer(context, VALUE);
    if bar(game, context)?.value() == value {
        return Err(failure("commands.bossbar.set.value.unchanged", Vec::new()));
    }
    change(game, context, |bar, out| bar.set_value(value, out));
    succeed(
        game,
        context,
        "commands.bossbar.set.value.success",
        vec![Tag::Int(value)],
    );
    Ok(value)
}

fn set_max(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let max = integer(context, MAX);
    if bar(game, context)?.max() == max {
        return Err(failure("commands.bossbar.set.max.unchanged", Vec::new()));
    }
    change(game, context, |bar, out| bar.set_max(max, out));
    succeed(
        game,
        context,
        "commands.bossbar.set.max.success",
        vec![Tag::Int(max)],
    );
    Ok(max)
}

fn set_visible(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let visible = boolean(context, VISIBLE);
    let state = if visible { "visible" } else { "hidden" };
    if bar(game, context)?.visible() == visible {
        return Err(failure_owned(
            format!("commands.bossbar.set.visibility.unchanged.{state}"),
            Vec::new(),
        ));
    }
    change(game, context, |bar, out| bar.set_visible(visible, out));
    succeed(
        game,
        context,
        &format!("commands.bossbar.set.visible.success.{state}"),
        Vec::new(),
    );
    Ok(0)
}

fn clear_players(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    bar(game, context)?;
    change_players(game, context, Vec::new())
}

fn set_players(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    bar(game, context)?;
    let targets = game.find_players(entity(context, TARGETS), &context.source)?;
    change_players(game, context, targets)
}

fn change_players(
    game: &mut Game,
    context: &Ctx,
    targets: Vec<ConnectionId>,
) -> Result<i32, CommandError> {
    let viewers: Vec<Viewer> = targets
        .iter()
        .filter_map(|&connection| {
            let uuid = game.player(connection)?.profile.id;
            Some(Viewer { connection, uuid })
        })
        .collect();
    if !change(game, context, |bar, out| bar.set_players(&viewers, out)).unwrap_or(false) {
        return Err(failure(
            "commands.bossbar.set.players.unchanged",
            Vec::new(),
        ));
    }
    let viewing = bar(game, context)?.viewers().len() as i32;
    if viewing == 0 {
        succeed(
            game,
            context,
            "commands.bossbar.set.players.success.none",
            Vec::new(),
        );
    } else {
        let names = targets
            .iter()
            .filter_map(|&target| {
                game.player(target)
                    .map(|player| player.display_name(&game.scoreboard))
            })
            .collect();
        succeed(
            game,
            context,
            "commands.bossbar.set.players.success.some",
            vec![Tag::Int(targets.len() as i32), format_list(names)],
        );
    }
    Ok(viewing)
}

fn get_value(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let value = bar(game, context)?.value();
    succeed(
        game,
        context,
        "commands.bossbar.get.value",
        vec![Tag::Int(value)],
    );
    Ok(value)
}

fn get_max(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let max = bar(game, context)?.max();
    succeed(
        game,
        context,
        "commands.bossbar.get.max",
        vec![Tag::Int(max)],
    );
    Ok(max)
}

fn get_visible(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let visible = bar(game, context)?.visible();
    let state = if visible { "visible" } else { "hidden" };
    succeed(
        game,
        context,
        &format!("commands.bossbar.get.visible.{state}"),
        Vec::new(),
    );
    Ok(i32::from(visible))
}

fn get_players(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let viewers: Vec<ConnectionId> = bar(game, context)?
        .viewers()
        .iter()
        .map(|viewer| viewer.connection)
        .collect();
    if viewers.is_empty() {
        succeed(
            game,
            context,
            "commands.bossbar.get.players.none",
            Vec::new(),
        );
    } else {
        let names = viewers
            .iter()
            .filter_map(|&viewer| {
                game.player(viewer)
                    .map(|player| player.display_name(&game.scoreboard))
            })
            .collect();
        succeed(
            game,
            context,
            "commands.bossbar.get.players.some",
            vec![Tag::Int(viewers.len() as i32), format_list(names)],
        );
    }
    Ok(viewers.len() as i32)
}
