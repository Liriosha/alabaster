use calcite_data::{
    BUILD_TIME, DATA_PACK_VERSION, PROTOCOL_VERSION, RESOURCE_PACK_VERSION, STABLE, VERSION_ID,
    VERSION_NAME, VERSION_SERIES, WORLD_VERSION,
};
use calcite_java::date::date_to_string;
use calcite_nbt::Tag;

use super::super::Game;
use super::super::text::{Text, copy_on_click};
use super::message::{CommandError, string};
use super::{Ctx, Executor};

pub const EXECUTORS: &[(&str, Executor)] = &[("seed", seed), ("version", version)];

fn seed(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let seed = game.shared.world.seed;
    game.send_success(
        &context.source,
        || {
            Text::translatable(
                "commands.seed.success",
                vec![copy_on_click(&seed.to_string())],
            )
            .into_tag()
        },
        false,
    );
    Ok(seed as i32)
}

fn version(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let line = |key: &str, args: Vec<Tag>| Text::translatable(key, args).into_tag();
    let build_time = BUILD_TIME
        .parse::<jiff::Timestamp>()
        .map(|time| {
            date_to_string(&time.to_zoned_datetime(calcite_java::time_zone::default_zone()))
        })
        .expect("the build time in version.json is a timestamp");
    let lines = [
        line("commands.version.header", Vec::new()),
        line("commands.version.id", vec![string(VERSION_ID)]),
        line("commands.version.name", vec![string(VERSION_NAME)]),
        line("commands.version.data", vec![Tag::Int(WORLD_VERSION)]),
        line("commands.version.series", vec![string(VERSION_SERIES)]),
        line(
            "commands.version.protocol",
            vec![
                Tag::Int(PROTOCOL_VERSION),
                string(&format!("0x{PROTOCOL_VERSION:x}")),
            ],
        ),
        line(
            "commands.version.build_time",
            vec![Text::literal(&build_time).into_tag()],
        ),
        line(
            "commands.version.pack.resource",
            vec![string(RESOURCE_PACK_VERSION)],
        ),
        line(
            "commands.version.pack.data",
            vec![string(DATA_PACK_VERSION)],
        ),
        line(
            if STABLE {
                "commands.version.stable.yes"
            } else {
                "commands.version.stable.no"
            },
            Vec::new(),
        ),
    ];
    for message in &lines {
        game.send_source_message(&context.source, message);
    }
    Ok(1)
}
