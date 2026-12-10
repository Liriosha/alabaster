use std::net::SocketAddr;

use calcite_protocol::play;

use super::advancement::{ADVANCEMENT_COMMANDS, ADVANCEMENT_SUGGESTIONS};
use super::attribute::{ATTRIBUTE_COMMANDS, ATTRIBUTE_SUGGESTIONS};
use super::bossbar::{BOSSBAR_COMMANDS, BOSSBAR_STORE_COMMANDS, BOSSBAR_SUGGESTIONS};
use super::commands::{ASKER, run, suggest};
use super::data::{DATA_COMMANDS, DATA_SUGGESTIONS};
use super::execute::{EXECUTE_COMMANDS, EXECUTE_SUGGESTIONS};
use super::experience::EXPERIENCE_COMMANDS;
use super::general::GENERAL_COMMANDS;
use super::join::Session;
use super::nbt_path::{NBT_PATH_COMMANDS, NBT_PATH_SUGGESTIONS};
use super::players::OPERATOR;
use super::random::{RANDOM_COMMANDS, RANDOM_SUGGESTIONS};
use super::recipe::{RECIPE_COMMANDS, RECIPE_SUGGESTIONS};
use super::rotate::ROTATE_COMMANDS;
use super::scenario::compare_scenarios;
use super::scoreboard::{CRITERIA_COMMANDS, SCOREBOARD_COMMANDS, SCOREBOARD_SUGGESTIONS};
use super::sounds::{SOUND_COMMANDS, SOUND_SUGGESTIONS};
use super::spawn::{COORDINATE_SUGGESTIONS, SPAWN_COMMANDS};
use super::stopwatch::{STOPWATCH_CLEANUP, STOPWATCH_COMMANDS, STOPWATCH_SUGGESTIONS};
use super::swing::{SWING_COMMANDS, SWING_SUGGESTIONS};
use super::tag::{TAG_COMMANDS, TAG_SUGGESTIONS};
use super::team::{TEAM_COMMANDS, TEAM_MEMBER_COMMANDS, TEAM_SUGGESTIONS};
use super::teleport::TELEPORT_COMMANDS;
use super::tellraw::{TELLRAW_COMMANDS, TELLRAW_SUGGESTIONS};
use super::tick::{TICK_COMMANDS, TICK_SUGGESTIONS};
use super::time::{TIME_COMMANDS, TIME_SUGGESTIONS};
use super::transfer::TRANSFER_COMMANDS;
use super::waits::STEP;
use super::weather::{LATE_WEATHER_COMMANDS, THUNDER_COMMANDS, WEATHER_COMMANDS};
use super::world_border::WORLD_BORDER_COMMANDS;

pub fn compare_world(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "world commands",
        &[(OPERATOR, world)],
    )
}

pub fn compare_paths(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "nbt path commands",
        &[(OPERATOR, paths)],
    )
}

pub fn compare_text(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "text commands",
        &[(OPERATOR, text)],
    )
}

pub fn compare_scores(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "score commands",
        &[
            (OPERATOR, scores),
            (ASKER, join_teams),
            (OPERATOR, suggest_scores),
        ],
    )
}

fn world(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, TIME_COMMANDS);
    run(session, WEATHER_COMMANDS);
    let thunder: Vec<Vec<u8>> = THUNDER_COMMANDS
        .iter()
        .map(|command| play::chat_command(command))
        .collect();
    session.step("thunder cleared in the same tick", &thunder, STEP);
    run(session, LATE_WEATHER_COMMANDS);
    run(session, EXPERIENCE_COMMANDS);
    run(session, SPAWN_COMMANDS);
    run(session, TELEPORT_COMMANDS);
    run(session, WORLD_BORDER_COMMANDS);
    run(session, TRANSFER_COMMANDS);
    run(session, RANDOM_COMMANDS);
    run(session, STOPWATCH_COMMANDS);
    run(session, SOUND_COMMANDS);
    run(session, RECIPE_COMMANDS);
    run(session, ATTRIBUTE_COMMANDS);
    run(session, ADVANCEMENT_COMMANDS);
    run(session, ROTATE_COMMANDS);
    run(session, SWING_COMMANDS);
    run(session, TICK_COMMANDS);
    suggest(session, TIME_SUGGESTIONS);
    suggest(session, COORDINATE_SUGGESTIONS);
    suggest(session, RANDOM_SUGGESTIONS);
    suggest(session, STOPWATCH_SUGGESTIONS);
    suggest(session, SOUND_SUGGESTIONS);
    suggest(session, RECIPE_SUGGESTIONS);
    suggest(session, ATTRIBUTE_SUGGESTIONS);
    suggest(session, ADVANCEMENT_SUGGESTIONS);
    suggest(session, SWING_SUGGESTIONS);
    suggest(session, TICK_SUGGESTIONS);
    run(session, STOPWATCH_CLEANUP);
}

fn paths(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, DATA_COMMANDS);
    run(session, NBT_PATH_COMMANDS);
    suggest(session, DATA_SUGGESTIONS);
    suggest(session, NBT_PATH_SUGGESTIONS);
}

fn text(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, STOPWATCH_COMMANDS);
    run(session, DATA_COMMANDS);
    run(session, TELLRAW_COMMANDS);
    run(session, EXECUTE_COMMANDS);
    suggest(session, TELLRAW_SUGGESTIONS);
    suggest(session, EXECUTE_SUGGESTIONS);
    run(session, STOPWATCH_CLEANUP);
}

fn scores(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SCOREBOARD_COMMANDS);
    run(session, CRITERIA_COMMANDS);
    run(session, TEAM_COMMANDS);
    run(session, TAG_COMMANDS);
    run(session, BOSSBAR_COMMANDS);
    run(session, BOSSBAR_STORE_COMMANDS);
    run(session, GENERAL_COMMANDS);
}

fn join_teams(session: &mut Session) {
    run(session, TEAM_MEMBER_COMMANDS);
}

fn suggest_scores(session: &mut Session) {
    suggest(session, SCOREBOARD_SUGGESTIONS);
    suggest(session, TEAM_SUGGESTIONS);
    suggest(session, TAG_SUGGESTIONS);
    suggest(session, BOSSBAR_SUGGESTIONS);
}
