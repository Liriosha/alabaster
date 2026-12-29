use std::fs;

use calcite_data::VERSION_NAME;
use jiff::fmt::strtime;

use super::super::Game;
use super::super::text::Text;
use super::message::{CommandError, failure, string as string_tag};
use super::{Ctx, Executor};
use crate::log;

const ENVIRONMENT: &str = "server";
const DEBUG_FOLDER: &str = "debug";
const START_DATE: &str = "%Y-%m-%d-%H%M%S";

pub struct JfrRecording {
    destination: String,
}

pub const EXECUTORS: &[(&str, Executor)] = &[("jfr start", start), ("jfr stop", stop)];

fn start(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    if game.jfr.is_some() {
        log::warn("Profiling already in progress");
        return Err(failure("commands.jfr.start.failed", Vec::new()));
    }
    let stamp = strtime::format(START_DATE, &calcite_java::time_zone::now()).unwrap_or_default();
    let name = format!("{ENVIRONMENT}-{VERSION_NAME}-{stamp}");
    let destination = format!("{DEBUG_FOLDER}/{ENVIRONMENT}-{stamp}.jfr");
    if let Err(error) = fs::create_dir_all(DEBUG_FOLDER) {
        log::warn(&format!("Failed to start jfr profiling\n{error}"));
        return Err(failure("commands.jfr.start.failed", Vec::new()));
    }
    game.jfr_recordings += 1;
    let id = game.jfr_recordings;
    log::info(&format!(
        "Started flight recorder profiling id({id}):name({name}) - will dump to {destination} on exit or stop command"
    ));
    game.jfr = Some(JfrRecording { destination });
    game.send_success(
        &context.source,
        || Text::translatable("commands.jfr.started", Vec::new()).into_tag(),
        false,
    );
    Ok(1)
}

fn stop(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let Some(recording) = game.jfr.take() else {
        return Err(failure(
            "commands.jfr.dump.failed",
            vec![string_tag("Not currently profiling")],
        ));
    };
    let destination = recording.destination;
    if let Err(error) = fs::write(&destination, []) {
        return Err(failure(
            "commands.jfr.dump.failed",
            vec![string_tag(&error.to_string())],
        ));
    }
    log::info(&format!(
        "Dumped flight recorder profiling to {destination}"
    ));
    let file = Text::literal(&destination)
        .underlined()
        .copy_to_clipboard(&destination)
        .hover_text(Text::translatable("chat.copy.click", Vec::new()).into_tag())
        .into_tag();
    game.send_success(
        &context.source,
        || Text::translatable("commands.jfr.stopped", vec![file]).into_tag(),
        false,
    );
    Ok(1)
}
