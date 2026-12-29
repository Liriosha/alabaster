use calcite_brigadier::Suggestions;
use calcite_data::{TimelineData, timelines};
use calcite_nbt::Tag;

use super::super::Game;
use super::super::clocks::{MoveResult, clock_timelines};
use super::super::text::Text;
use super::arguments::{float, identifier, integer};
use super::message::{CommandError, Message, failure, string};
use super::suggestions::{Builder, Suggester, suggest_resources};
use super::{Ctx, Executor};

const CLOCK: &str = "clock";
const TIMELINE: &str = "timeline";
const TIME_MARKER: &str = "timemarker";
const TIME: &str = "time";
const RATE: &str = "rate";

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("time set time", set_total_ticks),
    ("time set timemarker", set_time_marker),
    ("time add time", add_time),
    ("time pause", pause),
    ("time resume", resume),
    ("time rate rate", set_rate),
    ("time query time", query_time),
    ("time query timeline", query_timeline_ticks),
    ("time query timeline repetition", query_timeline_repetitions),
    ("time query gametime", query_game_time),
    ("time of clock set time", set_total_ticks),
    ("time of clock set timemarker", set_time_marker),
    ("time of clock add time", add_time),
    ("time of clock pause", pause),
    ("time of clock resume", resume),
    ("time of clock rate rate", set_rate),
    ("time of clock query time", query_time),
    ("time of clock query timeline", query_timeline_ticks),
    (
        "time of clock query timeline repetition",
        query_timeline_repetitions,
    ),
];

pub const SUGGESTERS: &[(&str, Suggester)] = &[
    ("time set timemarker", suggest_time_markers),
    ("time of clock set timemarker", suggest_time_markers),
    ("time query timeline", suggest_timelines),
    ("time of clock query timeline", suggest_timelines),
];

fn wrap_time(ticks: i64) -> i32 {
    (ticks % i64::from(i32::MAX)) as i32
}

fn clock(game: &Game, context: &Ctx) -> Result<usize, CommandError> {
    let clocks = &game.shared.world.clocks;
    if context.argument(CLOCK).is_some() {
        let name = identifier(context, CLOCK);
        return Ok(clocks
            .id_of(name)
            .expect("clock arguments name registered clocks"));
    }
    let dimension = game.shared.world.levels[context.source.level].dimension_type;
    dimension
        .default_clock
        .and_then(|name| clocks.id_of(name))
        .ok_or_else(|| {
            failure(
                "commands.time.no_default_clock",
                vec![string(dimension.name)],
            )
        })
}

fn total_ticks(game: &Game, clock: usize) -> i64 {
    game.shared.world.clocks.state(clock).total_ticks
}

fn announce(game: &Game, context: &Ctx, key: &str, arguments: Vec<Tag>, broadcast: bool) {
    game.send_success(
        &context.source,
        || Text::translatable(key, arguments).into_tag(),
        broadcast,
    );
}

fn set_total_ticks(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let clock = clock(game, context)?;
    let ticks = integer(context, TIME);
    let name = game.shared.world.clocks.name(clock);
    if total_ticks(game, clock) == i64::from(ticks) {
        return Err(failure(
            "commands.time.set.already_at_time",
            vec![string(name), Tag::Int(ticks)],
        ));
    }
    game.modify_clock(clock, |state| {
        state.total_ticks = i64::from(ticks);
        state.partial_tick = 0.0;
    });
    announce(
        game,
        context,
        "commands.time.set.absolute",
        vec![string(name), Tag::Int(ticks)],
        true,
    );
    Ok(ticks)
}

fn add_time(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let clock = clock(game, context)?;
    let ticks = integer(context, TIME);
    game.modify_clock(clock, |state| {
        state.total_ticks = (state.total_ticks + i64::from(ticks)).max(0)
    });
    let total = total_ticks(game, clock);
    let name = game.shared.world.clocks.name(clock);
    announce(
        game,
        context,
        "commands.time.set.absolute",
        vec![string(name), Tag::Long(total)],
        true,
    );
    Ok(wrap_time(total))
}

fn set_time_marker(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let clock = clock(game, context)?;
    let marker_name = identifier(context, TIME_MARKER);
    let name = game.shared.world.clocks.name(clock);
    let result = game.move_to_time_marker(clock, marker_name);
    match result {
        MoveResult::NoTimeMarkerFound => Err(failure(
            "commands.time.no_time_marker_found",
            vec![string(marker_name), string(name)],
        )),
        MoveResult::NotMoved => Err(failure(
            "commands.time.set.already_at_time_marker",
            vec![string(name), string(marker_name)],
        )),
        MoveResult::Moved => {
            let arguments = vec![string(name), string(marker_name)];
            announce(
                game,
                context,
                "commands.time.set.time_marker",
                arguments,
                true,
            );
            Ok(wrap_time(total_ticks(game, clock)))
        }
    }
}

fn pause(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    set_paused(game, context, true)
}

fn resume(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    set_paused(game, context, false)
}

fn set_paused(game: &mut Game, context: &Ctx, paused: bool) -> Result<i32, CommandError> {
    let clock = clock(game, context)?;
    let name = game.shared.world.clocks.name(clock);
    if game.shared.world.clocks.state(clock).paused == paused {
        let key = if paused {
            "commands.time.pause.already_paused"
        } else {
            "commands.time.pause.already_running"
        };
        return Err(failure(key, vec![string(name)]));
    }
    game.modify_clock(clock, |state| state.paused = paused);
    let key = if paused {
        "commands.time.pause"
    } else {
        "commands.time.resume"
    };
    announce(game, context, key, vec![string(name)], true);
    Ok(1)
}

fn set_rate(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let clock = clock(game, context)?;
    let rate = float(context, RATE);
    let name = game.shared.world.clocks.name(clock);
    if game.shared.world.clocks.state(clock).rate == rate {
        return Err(failure(
            "commands.time.rate.already_same",
            vec![string(name), Tag::Float(rate)],
        ));
    }
    game.modify_clock(clock, |state| state.rate = rate);
    announce(
        game,
        context,
        "commands.time.rate",
        vec![string(name), Tag::Float(rate)],
        true,
    );
    Ok(1)
}

fn query_time(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let clock = clock(game, context)?;
    let total = total_ticks(game, clock);
    let name = game.shared.world.clocks.name(clock);
    announce(
        game,
        context,
        "commands.time.query.absolute",
        vec![string(name), Tag::Long(total)],
        false,
    );
    Ok(wrap_time(total))
}

fn query_game_time(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let time = game.shared.world.data.game_time;
    announce(
        game,
        context,
        "commands.time.query.gametime",
        vec![Tag::Long(time)],
        false,
    );
    Ok(wrap_time(time))
}

fn timeline_of_clock(
    game: &Game,
    context: &Ctx,
) -> Result<(i64, &'static TimelineData), CommandError> {
    let clock = clock(game, context)?;
    let name = identifier(context, TIMELINE);
    let timeline = timelines()
        .iter()
        .find(|timeline| timeline.name == name)
        .expect("timeline arguments name registered timelines");
    let clock_name = game.shared.world.clocks.name(clock);
    if timeline.clock != clock_name {
        return Err(failure(
            "commands.time.wrong_timeline_for_clock",
            vec![string(timeline.name), string(clock_name)],
        ));
    }
    Ok((total_ticks(game, clock), timeline))
}

fn query_timeline_ticks(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let (total, timeline) = timeline_of_clock(game, context)?;
    let ticks = timeline
        .period_ticks
        .map_or(total, |period| total % i64::from(period));
    announce(
        game,
        context,
        "commands.time.query.timeline",
        vec![string(timeline.name), Tag::Long(ticks)],
        false,
    );
    Ok(wrap_time(ticks))
}

fn query_timeline_repetitions(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let (total, timeline) = timeline_of_clock(game, context)?;
    let repetitions = timeline
        .period_ticks
        .map_or(0, |period| (total / i64::from(period)) as i32);
    let arguments = vec![string(timeline.name), Tag::Long(i64::from(repetitions))];
    announce(
        game,
        context,
        "commands.time.query.timeline.repetitions",
        arguments,
        false,
    );
    Ok(wrap_time(i64::from(repetitions)))
}

fn suggest_time_markers(game: &Game, context: &Ctx, mut builder: Builder) -> Suggestions<Message> {
    let Ok(clock) = clock(game, context) else {
        return Suggestions::empty();
    };
    let shown = clock_timelines(game.shared.world.clocks.name(clock))
        .flat_map(|timeline| {
            timeline
                .time_markers
                .iter()
                .filter(|marker| marker.show_in_commands)
        })
        .map(|marker| marker.name);
    suggest_resources(shown, &mut builder, "");
    builder.build()
}

fn suggest_timelines(game: &Game, context: &Ctx, mut builder: Builder) -> Suggestions<Message> {
    let Ok(clock) = clock(game, context) else {
        return Suggestions::empty();
    };
    let names = clock_timelines(game.shared.world.clocks.name(clock)).map(|timeline| timeline.name);
    suggest_resources(names, &mut builder, "");
    builder.build()
}
