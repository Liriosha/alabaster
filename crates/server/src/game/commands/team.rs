use calcite_nbt::Tag;

use super::super::Game;
use super::super::component::{Component, encode};
use super::super::scoreboard::{
    COLLISION_RULES, CollisionRule, Holder, Team, VISIBILITIES, Visibility,
};
use super::super::text::Text;
use super::arguments::{boolean, component, string, team_color};
use super::list::{format_list, format_sorted_names};
use super::message::{CommandError, failure, failure_owned, string as string_tag};
use super::scoreboard::{Tracker, suggest_holders};
use super::suggestions::Suggester;
use super::{Ctx, Executor};

const TEAM: &str = "team";
const DISPLAY_NAME: &str = "displayName";
const MEMBERS: &str = "members";
const VALUE: &str = "value";
const ALLOWED: &str = "allowed";
const PREFIX: &str = "prefix";
const SUFFIX: &str = "suffix";
const NAME_TAGS: [Executor; 4] = [
    name_tags::<0>,
    name_tags::<1>,
    name_tags::<2>,
    name_tags::<3>,
];
const DEATH_MESSAGES: [Executor; 4] = [
    death_messages::<0>,
    death_messages::<1>,
    death_messages::<2>,
    death_messages::<3>,
];
const COLLISIONS: [Executor; 4] = [
    collisions::<0>,
    collisions::<1>,
    collisions::<2>,
    collisions::<3>,
];

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("team list", list_teams),
    ("team list team", list_members),
    ("team add team", add),
    ("team add team displayName", add),
    ("team remove team", remove),
    ("team empty team", empty),
    ("team join team", join_self),
    ("team join team members", join),
    ("team leave members", leave),
    ("team modify team displayName displayName", set_display_name),
    ("team modify team color reset", clear_color),
    ("team modify team color value", set_color),
    ("team modify team friendlyFire allowed", set_friendly_fire),
    (
        "team modify team seeFriendlyInvisibles allowed",
        set_see_invisibles,
    ),
    ("team modify team prefix prefix", set_prefix),
    ("team modify team suffix suffix", set_suffix),
];

pub const SUGGESTERS: &[(&str, Suggester)] = &[
    ("team join team members", suggest_holders),
    ("team leave members", suggest_holders),
];

pub fn executors() -> Vec<(String, Executor)> {
    let mut list = Vec::new();
    for (index, (name, _)) in VISIBILITIES.iter().enumerate() {
        list.push((
            format!("team modify team nametagVisibility {name}"),
            NAME_TAGS[index],
        ));
        list.push((
            format!("team modify team deathMessageVisibility {name}"),
            DEATH_MESSAGES[index],
        ));
    }
    for (index, (name, _)) in COLLISION_RULES.iter().enumerate() {
        list.push((
            format!("team modify team collisionRule {name}"),
            COLLISIONS[index],
        ));
    }
    list
}

fn message(key: &str, args: Vec<Tag>) -> Tag {
    Text::translatable(key, args).into_tag()
}

fn formatted(team: &Team) -> Tag {
    encode(&team.formatted_display_name())
}

fn team_named<'a>(game: &'a Game, context: &Ctx) -> Result<&'a Team, CommandError> {
    let name = string(context, TEAM);
    game.scoreboard
        .team(name)
        .ok_or_else(|| failure("team.notFound", vec![string_tag(name)]))
}

fn list_teams(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let names: Vec<Tag> = game.scoreboard.teams().map(formatted).collect();
    let count = names.len() as i32;
    if names.is_empty() {
        game.send_success(
            &context.source,
            || message("commands.team.list.teams.empty", Vec::new()),
            false,
        );
    } else {
        let args = vec![Tag::Int(count), format_list(names)];
        game.send_success(
            &context.source,
            || message("commands.team.list.teams.success", args),
            false,
        );
    }
    Ok(count)
}

fn list_members(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let team = team_named(game, context)?;
    let members = team.members();
    let count = members.len() as i32;
    let args = if members.is_empty() {
        vec![formatted(team)]
    } else {
        vec![
            formatted(team),
            Tag::Int(count),
            format_sorted_names(members),
        ]
    };
    let key = if count == 0 {
        "commands.team.list.members.empty"
    } else {
        "commands.team.list.members.success"
    };
    game.send_success(&context.source, || message(key, args), false);
    Ok(count)
}

fn add(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let name = string(context, TEAM).to_owned();
    let display_name = match context.argument(DISPLAY_NAME) {
        Some(_) => game.resolve_component(&context.source, component(context, DISPLAY_NAME))?,
        None => Component::literal(name.clone()),
    };
    if game.scoreboard.team(&name).is_some() {
        return Err(failure("commands.team.add.duplicate", Vec::new()));
    }
    let mut packets = Vec::new();
    game.scoreboard.add_team(Team::new(&name), &mut packets);
    game.scoreboard_packets(packets);
    modify(game, &name, |team| team.display_name = display_name);
    success(game, context, &name, "commands.team.add.success");
    Ok(game.scoreboard.team_count() as i32)
}

fn remove(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let team = team_named(game, context)?;
    let name = team.name.clone();
    let display = formatted(team);
    let members = member_names(team);
    let mut packets = Vec::new();
    game.scoreboard.remove_team(&name, &mut packets);
    game.scoreboard_packets(packets);
    game.update_team_waypoints(&members);
    game.send_success(
        &context.source,
        || message("commands.team.remove.success", vec![display]),
        true,
    );
    Ok(game.scoreboard.team_count() as i32)
}

fn empty(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let team = team_named(game, context)?;
    let name = team.name.clone();
    let members = member_names(team);
    if members.is_empty() {
        return Err(failure("commands.team.empty.unchanged", Vec::new()));
    }
    for member in &members {
        leave_team(game, member);
    }
    let count = members.len() as i32;
    let display = game
        .scoreboard
        .team(&name)
        .map_or_else(|| Tag::String(String::new()), formatted);
    game.send_success(
        &context.source,
        || {
            message(
                "commands.team.empty.success",
                vec![Tag::Int(count), display],
            )
        },
        true,
    );
    Ok(count)
}

fn join_self(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let name = team_named(game, context)?.name.clone();
    let target = game.entity_or_error(&context.source)?;
    let holders: Vec<Holder> = game
        .view(target)
        .map(|view| view.score_holder(game))
        .into_iter()
        .collect();
    join_holders(game, context, &name, &holders)
}

fn join(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let name = team_named(game, context)?.name.clone();
    let holders = game.score_holders(context, MEMBERS, true)?;
    join_holders(game, context, &name, &holders)
}

fn join_holders(
    game: &mut Game,
    context: &Ctx,
    name: &str,
    holders: &[Holder],
) -> Result<i32, CommandError> {
    let joined: Vec<bool> = holders
        .iter()
        .map(|holder| join_team(game, &holder.name, name))
        .collect();
    let mut tracker = Tracker::default();
    for (holder, joined) in holders.iter().zip(joined) {
        tracker.track_with(
            || game.refreshed_holder(holder).feedback_name(),
            i32::from(joined),
        );
    }
    let display = game
        .scoreboard
        .team(name)
        .map_or_else(|| Tag::String(String::new()), formatted);
    Ok(tracker.feedback(
        game,
        context,
        false,
        |holder, _| {
            message(
                "commands.team.join.success.single",
                vec![holder, display.clone()],
            )
        },
        |count, _| {
            message(
                "commands.team.join.success.multiple",
                vec![Tag::Int(count), display.clone()],
            )
        },
    ))
}

fn leave(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let holders = game.score_holders(context, MEMBERS, true)?;
    let left: Vec<bool> = holders
        .iter()
        .map(|holder| leave_team(game, &holder.name))
        .collect();
    let mut tracker = Tracker::default();
    for (holder, left) in holders.iter().zip(left) {
        tracker.track_with(
            || game.refreshed_holder(holder).feedback_name(),
            i32::from(left),
        );
    }
    Ok(tracker.feedback(
        game,
        context,
        false,
        |holder, _| message("commands.team.leave.success.single", vec![holder]),
        |count, _| {
            message(
                "commands.team.leave.success.multiple",
                vec![Tag::Int(count)],
            )
        },
    ))
}

fn set_display_name(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let name = team_named(game, context)?.name.clone();
    let display_name = game.resolve_component(&context.source, component(context, DISPLAY_NAME))?;
    if game
        .scoreboard
        .team(&name)
        .is_some_and(|team| team.display_name == display_name)
    {
        return Err(failure("commands.team.option.name.unchanged", Vec::new()));
    }
    modify(game, &name, |team| team.display_name = display_name);
    success(game, context, &name, "commands.team.option.name.success");
    Ok(0)
}

fn set_color(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let team = team_named(game, context)?;
    let color = team_color(context, VALUE);
    if team.color == Some(color) {
        return Err(failure("commands.team.option.color.unchanged", Vec::new()));
    }
    let name = team.name.clone();
    modify(game, &name, |team| team.color = Some(color));
    let args = vec![
        team_display(game, &name),
        Tag::String(super::super::component::NAMED_COLORS[color].to_owned()),
    ];
    game.send_success(
        &context.source,
        || message("commands.team.option.color.success", args),
        true,
    );
    Ok(0)
}

fn clear_color(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let team = team_named(game, context)?;
    if team.color.is_none() {
        return Err(failure("commands.team.option.color.unchanged", Vec::new()));
    }
    let name = team.name.clone();
    modify(game, &name, |team| team.color = None);
    success(
        game,
        context,
        &name,
        "commands.team.option.color.clear.success",
    );
    Ok(0)
}

fn set_friendly_fire(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let team = team_named(game, context)?;
    let allowed = boolean(context, ALLOWED);
    if team.friendly_fire == allowed {
        let key = if allowed {
            "alreadyEnabled"
        } else {
            "alreadyDisabled"
        };
        return Err(failure_owned(
            format!("commands.team.option.friendlyfire.{key}"),
            Vec::new(),
        ));
    }
    let name = team.name.clone();
    modify(game, &name, |team| team.friendly_fire = allowed);
    let key = if allowed { "enabled" } else { "disabled" };
    success(
        game,
        context,
        &name,
        &format!("commands.team.option.friendlyfire.{key}"),
    );
    Ok(0)
}

fn set_see_invisibles(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let team = team_named(game, context)?;
    let allowed = boolean(context, ALLOWED);
    if team.see_invisibles == allowed {
        let key = if allowed {
            "alreadyEnabled"
        } else {
            "alreadyDisabled"
        };
        return Err(failure_owned(
            format!("commands.team.option.seeFriendlyInvisibles.{key}"),
            Vec::new(),
        ));
    }
    let name = team.name.clone();
    modify(game, &name, |team| team.see_invisibles = allowed);
    let key = if allowed { "enabled" } else { "disabled" };
    success(
        game,
        context,
        &name,
        &format!("commands.team.option.seeFriendlyInvisibles.{key}"),
    );
    Ok(0)
}

fn name_tags<const VISIBILITY: usize>(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let visibility = VISIBILITIES[VISIBILITY].1;
    set_visibility(game, context, "nametagVisibility", visibility, |team| {
        &mut team.name_tag_visibility
    })
}

fn death_messages<const VISIBILITY: usize>(
    game: &mut Game,
    context: &Ctx,
) -> Result<i32, CommandError> {
    let visibility = VISIBILITIES[VISIBILITY].1;
    set_visibility(
        game,
        context,
        "deathMessageVisibility",
        visibility,
        |team| &mut team.death_message_visibility,
    )
}

fn set_visibility(
    game: &mut Game,
    context: &Ctx,
    option: &str,
    visibility: Visibility,
    field: fn(&mut Team) -> &mut Visibility,
) -> Result<i32, CommandError> {
    let mut team = team_named(game, context)?.clone();
    if *field(&mut team) == visibility {
        return Err(failure_owned(
            format!("commands.team.option.{option}.unchanged"),
            Vec::new(),
        ));
    }
    modify(game, &team.name, |team| *field(team) = visibility);
    let shown = Text::translatable(
        &format!("team.visibility.{}", visibility.name()),
        Vec::new(),
    )
    .into_tag();
    let args = vec![team_display(game, &team.name), shown];
    game.send_success(
        &context.source,
        || message(&format!("commands.team.option.{option}.success"), args),
        true,
    );
    Ok(0)
}

fn collisions<const RULE: usize>(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let rule: CollisionRule = COLLISION_RULES[RULE].1;
    let team = team_named(game, context)?;
    if team.collision_rule == rule {
        return Err(failure(
            "commands.team.option.collisionRule.unchanged",
            Vec::new(),
        ));
    }
    let name = team.name.clone();
    modify(game, &name, |team| team.collision_rule = rule);
    let shown =
        Text::translatable(&format!("team.collision.{}", rule.name()), Vec::new()).into_tag();
    let args = vec![team_display(game, &name), shown];
    game.send_success(
        &context.source,
        || message("commands.team.option.collisionRule.success", args),
        true,
    );
    Ok(0)
}

fn set_prefix(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    set_affix(
        game,
        context,
        PREFIX,
        "commands.team.option.prefix.success",
        |team, prefix| team.prefix = prefix,
    )
}

fn set_suffix(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    set_affix(
        game,
        context,
        SUFFIX,
        "commands.team.option.suffix.success",
        |team, suffix| team.suffix = suffix,
    )
}

fn set_affix(
    game: &mut Game,
    context: &Ctx,
    argument: &str,
    key: &str,
    apply: fn(&mut Team, Component),
) -> Result<i32, CommandError> {
    let name = team_named(game, context)?.name.clone();
    let affix = game.resolve_component(&context.source, component(context, argument))?;
    let shown = encode(&affix);
    modify(game, &name, |team| apply(team, affix));
    game.send_success(&context.source, || message(key, vec![shown]), false);
    Ok(1)
}

fn modify(game: &mut Game, name: &str, change: impl FnOnce(&mut Team)) {
    let mut packets = Vec::new();
    game.scoreboard.modify_team(name, change, &mut packets);
    game.scoreboard_packets(packets);
    let members = game
        .scoreboard
        .team(name)
        .map(member_names)
        .unwrap_or_default();
    game.update_team_waypoints(&members);
}

fn member_names(team: &Team) -> Vec<String> {
    team.members().into_iter().map(str::to_owned).collect()
}

fn leave_team(game: &mut Game, member: &str) -> bool {
    let mut packets = Vec::new();
    let left = game.scoreboard.remove_from_team(member, &mut packets);
    game.scoreboard_packets(packets);
    if left {
        game.update_player_waypoint(member);
    }
    left
}

fn join_team(game: &mut Game, member: &str, team: &str) -> bool {
    leave_team(game, member);
    let mut packets = Vec::new();
    let joined = game.scoreboard.add_to_team(member, team, &mut packets);
    game.scoreboard_packets(packets);
    if joined {
        game.update_player_waypoint(member);
    }
    joined
}

fn team_display(game: &Game, name: &str) -> Tag {
    game.scoreboard
        .team(name)
        .map_or_else(|| Tag::String(String::new()), formatted)
}

fn success(game: &Game, context: &Ctx, name: &str, key: &str) {
    let args = vec![team_display(game, name)];
    game.send_success(&context.source, || message(key, args), true);
}
