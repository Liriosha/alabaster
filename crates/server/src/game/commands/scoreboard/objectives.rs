use calcite_nbt::Tag;

use super::super::super::Game;
use super::super::super::component::{Component, encode};
use super::super::super::scoreboard::{NumberFormat, Objective, RenderType};
use super::super::super::text::Text;
use super::super::Ctx;
use super::super::arguments::{boolean, component, criteria, display_slot, string, style};
use super::super::list::format_list;
use super::super::message::{CommandError, failure};
use crate::game::scoreboard::slot_name;

const OBJECTIVE: &str = "objective";
const CRITERIA: &str = "criteria";
const DISPLAY_NAME: &str = "displayName";
const VALUE: &str = "value";
const CONTENTS: &str = "contents";
const STYLE: &str = "style";
const SLOT: &str = "slot";

fn message(key: &str, args: Vec<Tag>) -> Tag {
    Text::translatable(key, args).into_tag()
}

fn formatted(objective: &Objective) -> Tag {
    encode(&objective.formatted_display_name())
}

pub fn list(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let names: Vec<Tag> = game.scoreboard.objectives().map(formatted).collect();
    let count = names.len() as i32;
    if names.is_empty() {
        game.send_success(
            &context.source,
            || message("commands.scoreboard.objectives.list.empty", Vec::new()),
            false,
        );
    } else {
        game.send_success(
            &context.source,
            || {
                message(
                    "commands.scoreboard.objectives.list.success",
                    vec![Tag::Int(count), format_list(names)],
                )
            },
            false,
        );
    }
    Ok(count)
}

pub fn add(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let name = string(context, OBJECTIVE);
    let display_name = match context.argument(DISPLAY_NAME) {
        Some(_) => Some(game.resolve_component(&context.source, component(context, DISPLAY_NAME))?),
        None => None,
    };
    if game.scoreboard.objective(name).is_some() {
        return Err(failure(
            "commands.scoreboard.objectives.add.duplicate",
            Vec::new(),
        ));
    }
    let display_name = display_name.unwrap_or_else(|| Component::literal(name.to_owned()));
    let criteria = criteria(context, CRITERIA).clone();
    let objective = Objective {
        name: name.to_owned(),
        serial: 0,
        render_type: criteria.default_render_type(),
        criteria,
        display_name,
        display_auto_update: false,
        number_format: None,
    };
    let added = formatted(&objective);
    game.scoreboard.add_objective(objective);
    game.send_success(
        &context.source,
        || message("commands.scoreboard.objectives.add.success", vec![added]),
        true,
    );
    Ok(game.scoreboard.objective_count() as i32)
}

pub fn set_display_name(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let name = game.objective_named(context, OBJECTIVE)?.name.clone();
    let display_name = game.resolve_component(&context.source, component(context, DISPLAY_NAME))?;
    if game
        .scoreboard
        .objective(&name)
        .is_some_and(|objective| objective.display_name != display_name)
    {
        modify(game, &name, |objective| {
            objective.display_name = display_name
        });
        let objective = game.objective_named(context, OBJECTIVE)?;
        let args = vec![Tag::String(name.clone()), formatted(objective)];
        game.send_success(
            &context.source,
            || message("commands.scoreboard.objectives.modify.displayname", args),
            true,
        );
    }
    Ok(0)
}

pub fn render_integer(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    set_render_type(game, context, RenderType::Integer)
}

pub fn render_hearts(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    set_render_type(game, context, RenderType::Hearts)
}

fn set_render_type(
    game: &mut Game,
    context: &Ctx,
    render_type: RenderType,
) -> Result<i32, CommandError> {
    let objective = game.objective_named(context, OBJECTIVE)?;
    if objective.render_type != render_type {
        let name = objective.name.clone();
        modify(game, &name, |objective| objective.render_type = render_type);
        let display = formatted(game.objective_named(context, OBJECTIVE)?);
        game.send_success(
            &context.source,
            || {
                message(
                    "commands.scoreboard.objectives.modify.rendertype",
                    vec![display],
                )
            },
            true,
        );
    }
    Ok(0)
}

pub fn set_auto_update(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let objective = game.objective_named(context, OBJECTIVE)?;
    let enabled = boolean(context, VALUE);
    if objective.display_auto_update != enabled {
        let name = objective.name.clone();
        modify(game, &name, |objective| {
            objective.display_auto_update = enabled
        });
        let args = vec![
            Tag::String(name),
            formatted(game.objective_named(context, OBJECTIVE)?),
        ];
        let key = if enabled {
            "commands.scoreboard.objectives.modify.displayAutoUpdate.enable"
        } else {
            "commands.scoreboard.objectives.modify.displayAutoUpdate.disable"
        };
        game.send_success(&context.source, || message(key, args), true);
    }
    Ok(0)
}

pub fn clear_format(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    set_format(game, context, None)
}

pub fn blank_format(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    set_format(game, context, Some(NumberFormat::Blank))
}

pub fn fixed_format(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let contents = game.resolve_component(&context.source, component(context, CONTENTS))?;
    set_format(game, context, Some(NumberFormat::Fixed(contents)))
}

pub fn styled_format(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let style = style(context, STYLE).clone();
    set_format(game, context, Some(NumberFormat::Styled(style)))
}

fn set_format(
    game: &mut Game,
    context: &Ctx,
    format: Option<NumberFormat>,
) -> Result<i32, CommandError> {
    let name = game.objective_named(context, OBJECTIVE)?.name.clone();
    let key = if format.is_some() {
        "commands.scoreboard.objectives.modify.objectiveFormat.set"
    } else {
        "commands.scoreboard.objectives.modify.objectiveFormat.clear"
    };
    modify(game, &name, |objective| objective.number_format = format);
    game.send_success(
        &context.source,
        || message(key, vec![Tag::String(name)]),
        true,
    );
    Ok(0)
}

pub fn remove(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let objective = game.objective_named(context, OBJECTIVE)?;
    let name = objective.name.clone();
    let display = formatted(objective);
    let mut packets = Vec::new();
    game.scoreboard.remove_objective(&name, &mut packets);
    game.scoreboard_packets(packets);
    game.send_success(
        &context.source,
        || {
            message(
                "commands.scoreboard.objectives.remove.success",
                vec![display],
            )
        },
        true,
    );
    Ok(game.scoreboard.objective_count() as i32)
}

pub fn clear_display(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let slot = display_slot(context, SLOT);
    if game.scoreboard.display_objective(slot).is_none() {
        return Err(failure(
            "commands.scoreboard.objectives.display.alreadyEmpty",
            Vec::new(),
        ));
    }
    let mut packets = Vec::new();
    game.scoreboard
        .set_display_objective(slot, None, &mut packets);
    game.scoreboard_packets(packets);
    let args = vec![Tag::String(slot_name(slot))];
    game.send_success(
        &context.source,
        || message("commands.scoreboard.objectives.display.cleared", args),
        true,
    );
    Ok(0)
}

pub fn set_display(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let slot = display_slot(context, SLOT);
    let objective = game.objective_named(context, OBJECTIVE)?;
    if game.scoreboard.display_objective(slot) == Some(objective.name.as_str()) {
        return Err(failure(
            "commands.scoreboard.objectives.display.alreadySet",
            Vec::new(),
        ));
    }
    let name = objective.name.clone();
    let display_name = encode(&objective.display_name);
    let mut packets = Vec::new();
    game.scoreboard
        .set_display_objective(slot, Some(name), &mut packets);
    game.scoreboard_packets(packets);
    let args = vec![Tag::String(slot_name(slot)), display_name];
    game.send_success(
        &context.source,
        || message("commands.scoreboard.objectives.display.set", args),
        true,
    );
    Ok(0)
}

fn modify(game: &mut Game, name: &str, change: impl FnOnce(&mut Objective)) {
    let mut packets = Vec::new();
    game.scoreboard.modify_objective(name, change, &mut packets);
    game.scoreboard_packets(packets);
}
