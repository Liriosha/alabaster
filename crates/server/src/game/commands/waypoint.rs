use calcite_java::mth::floor;
use calcite_nbt::Tag;

use super::super::Game;
use super::super::component::{
    ClickEvent, Component, Contents, HoverEvent, NAMED_COLORS, Style, TextColor, encode,
};
use super::super::entities::Behavior;
use super::super::play::{LocatorIcon, read_locator_icon};
use super::super::text::Text;
use super::super::tracking::Transmitter;
use super::arguments::{entity, identifier, integer, team_color};
use super::list::format_list;
use super::message::{CommandError, failure};
use super::{Ctx, Executor, Target, View};

const WAYPOINT: &str = "waypoint";
const COLOR: &str = "color";
const STYLE: &str = "style";
const NAMESPACE: &str = "minecraft:";
const RGB: i32 = 0xFF_FFFF;
const NO_COLOR: i32 = -1;

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("waypoint list", list),
    ("waypoint modify waypoint color color", color_named),
    ("waypoint modify waypoint color hex color", color_hex),
    ("waypoint modify waypoint color reset", color_reset),
    ("waypoint modify waypoint style reset", style_reset),
    ("waypoint modify waypoint style set style", style_set),
];

fn list(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let source = &context.source;
    let dimension = game.shared.world.levels[source.level].name.clone();
    let transmitters = game.waypoint_transmitters(source.level);
    if transmitters.is_empty() {
        let message =
            Text::translatable("commands.waypoint.list.empty", vec![Tag::String(dimension)])
                .into_tag();
        game.send_success(source, || message, false);
        return Ok(0);
    }
    let style = &game.shared.settings.tracking.waypoint_style;
    let names: Vec<Tag> = transmitters
        .iter()
        .filter_map(|&waypoint| game.view(transmitter_target(game, source.level, waypoint)))
        .map(|view| {
            let [x, y, z] = view.position().map(floor);
            let mut name = view.score_holder(game).feedback_name();
            name.style.click_event = Some(ClickEvent::SuggestCommand(format!(
                "/execute in {dimension} run tp @s {x} {y} {z}"
            )));
            name.style.hover_event = Some(Box::new(HoverEvent::Text(translatable(
                "chat.coordinates.tooltip",
            ))));
            let color = icon_of(view, style).color.unwrap_or(NO_COLOR);
            name.style.color = Some(TextColor::Rgb(color & RGB));
            encode(&name)
        })
        .collect();
    let count = transmitters.len() as i32;
    let arguments = vec![Tag::Int(count), Tag::String(dimension), format_list(names)];
    game.send_success(
        source,
        || Text::translatable("commands.waypoint.list.success", arguments).into_tag(),
        false,
    );
    Ok(count)
}

fn color_named(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let id = waypoint(game, context)?;
    let color = team_color(context, COLOR);
    let rgb = game.shared.settings.tracking.team_colors[color];
    change(game, context, id, |icon| icon.color = Some(rgb));
    let shown = colored(NAMED_COLORS[color], TextColor::Named(NAMED_COLORS[color]));
    modified(game, context, "commands.waypoint.modify.color", vec![shown])
}

fn color_hex(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let id = waypoint(game, context)?;
    let color = integer(context, COLOR);
    change(game, context, id, |icon| icon.color = Some(color));
    let shown = colored(&format!("{:06X}", color & RGB), TextColor::Rgb(color & RGB));
    modified(game, context, "commands.waypoint.modify.color", vec![shown])
}

fn color_reset(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let id = waypoint(game, context)?;
    change(game, context, id, |icon| icon.color = None);
    modified(
        game,
        context,
        "commands.waypoint.modify.color.reset",
        Vec::new(),
    )
}

fn style_reset(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let id = waypoint(game, context)?;
    change(game, context, id, |icon| icon.style = None);
    modified(game, context, "commands.waypoint.modify.style", Vec::new())
}

fn style_set(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let id = waypoint(game, context)?;
    let style = identifier(context, STYLE);
    let style = if style.contains(':') {
        style.to_owned()
    } else {
        format!("{NAMESPACE}{style}")
    };
    let default = game.shared.settings.tracking.waypoint_style.clone();
    change(game, context, id, |icon| {
        icon.style = (style != default).then_some(style)
    });
    modified(game, context, "commands.waypoint.modify.style", Vec::new())
}

fn transmitter_target(game: &Game, level: usize, waypoint: Transmitter) -> Target {
    match waypoint {
        Transmitter::Player(id) => Target::Player(id),
        Transmitter::Entity(id) => Target::Entity(game.entity_transmitter_level(level, id), id),
    }
}

fn icon_of(view: View, style: &str) -> LocatorIcon {
    match view {
        View::Player(player) => player.locator_icon(style),
        View::Entity(_, entity) => match &entity.behavior {
            Behavior::Mob(mob) => read_locator_icon(&mob.living.kept, style),
            _ => LocatorIcon::default(),
        },
    }
}

fn waypoint(game: &Game, context: &Ctx) -> Result<Target, CommandError> {
    let target = game.get_entity(entity(context, WAYPOINT), &context.source)?;
    match target {
        Target::Player(_) => Ok(target),
        Target::Entity(..) if game.view(target).is_some_and(View::is_living) => Ok(target),
        Target::Entity(..) => Err(failure("argument.waypoint.invalid", Vec::new())),
    }
}

fn change(game: &mut Game, context: &Ctx, target: Target, edit: impl FnOnce(&mut LocatorIcon)) {
    match target {
        Target::Player(id) => game.change_locator_icon(context.source.level, id, edit),
        Target::Entity(level, id) => {
            game.change_entity_locator_icon(context.source.level, (level, id), edit)
        }
    }
}

fn modified(
    game: &Game,
    context: &Ctx,
    key: &str,
    arguments: Vec<Tag>,
) -> Result<i32, CommandError> {
    game.send_success(
        &context.source,
        || Text::translatable(key, arguments).into_tag(),
        false,
    );
    Ok(0)
}

fn colored(text: &str, color: TextColor) -> Tag {
    let style = Style {
        color: Some(color),
        ..Style::default()
    };
    encode(&Component::literal(text.to_owned()).with_style(&style))
}

fn translatable(key: &str) -> Component {
    Component::from(Contents::Translatable {
        key: key.to_owned(),
        fallback: None,
        args: Vec::new(),
    })
}
