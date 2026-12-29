use calcite_nbt::{Compound, Tag};

use crate::CURRENT;
use crate::engine::run;
use crate::schema::Ty;

const SAVED_DATA_DEFAULT: i32 = 1343;
const POI_DEFAULT: i32 = 1945;
const CONTEXT: &str = "__context";

pub fn data_version(data: &Compound, default: i32) -> i32 {
    data.get("DataVersion")
        .and_then(Tag::int_value)
        .unwrap_or(default)
}

pub fn upgrade_typed(ty: Ty, data: Compound, default: i32, to: i32) -> Compound {
    let from = data_version(&data, default);
    fixed(ty, data, from, to)
}

pub fn upgrade_level(data: Compound) -> Compound {
    upgrade_typed(Ty::Level, data, -1, CURRENT)
}

pub fn upgrade_level_to(data: Compound, to: i32) -> Compound {
    upgrade_typed(Ty::Level, data, -1, to)
}

pub fn upgrade_player(data: Compound) -> Compound {
    upgrade_typed(Ty::Player, data, -1, CURRENT)
}

pub fn upgrade_player_to(data: Compound, to: i32) -> Compound {
    upgrade_typed(Ty::Player, data, -1, to)
}

pub fn upgrade_world_gen_settings(
    settings: Compound,
    from: i32,
    to: i32,
) -> Result<Compound, &'static str> {
    refusable(Ty::WorldGenSettings, settings, from, to)
}

pub fn upgrade_saved_data(relative: &str, data: Compound) -> Compound {
    match saved_data_type(relative) {
        Some(ty) => upgrade_typed(ty, data, SAVED_DATA_DEFAULT, CURRENT),
        None => data,
    }
}

pub fn upgrade_chunk(chunk: Compound, dimension: &str, generator: Option<&str>) -> Compound {
    upgrade_chunk_to(chunk, dimension, generator, CURRENT)
}

pub fn upgrade_chunk_to(
    mut chunk: Compound,
    dimension: &str,
    generator: Option<&str>,
    to: i32,
) -> Compound {
    let from = data_version(&chunk, -1);
    if from >= to {
        return chunk;
    }
    let mut context = Compound::new();
    context.insert("dimension".to_owned(), Tag::String(dimension.to_owned()));
    if let Some(generator) = generator {
        context.insert("generator".to_owned(), Tag::String(generator.to_owned()));
    }
    chunk.insert(CONTEXT.to_owned(), Tag::Compound(context));
    let mut chunk = fixed(Ty::Chunk, chunk, from, to);
    chunk.remove(CONTEXT);
    stamped(chunk, to)
}

pub fn upgrade_entity_chunk(chunk: Compound) -> Compound {
    region_file_chunk(Ty::EntityChunk, chunk, -1)
}

pub fn upgrade_poi_chunk(chunk: Compound) -> Compound {
    region_file_chunk(Ty::PoiChunk, chunk, POI_DEFAULT)
}

fn region_file_chunk(ty: Ty, chunk: Compound, default: i32) -> Compound {
    let from = data_version(&chunk, default);
    if from >= CURRENT {
        return chunk;
    }
    stamped(fixed(ty, chunk, from, CURRENT), CURRENT)
}

fn stamped(mut data: Compound, version: i32) -> Compound {
    data.insert("DataVersion".to_owned(), Tag::Int(version));
    data
}

fn fixed(ty: Ty, data: Compound, from: i32, to: i32) -> Compound {
    let mut tag = Tag::Compound(data);
    let _ = run(ty, &mut tag, from, to);
    compound_of(tag)
}

fn refusable(ty: Ty, data: Compound, from: i32, to: i32) -> Result<Compound, &'static str> {
    let mut tag = Tag::Compound(data);
    run(ty, &mut tag, from, to)?;
    Ok(compound_of(tag))
}

fn compound_of(tag: Tag) -> Compound {
    match tag {
        Tag::Compound(data) => data,
        _ => Compound::new(),
    }
}

fn saved_data_type(relative: &str) -> Option<Ty> {
    let name = relative.strip_suffix(".dat").unwrap_or(relative);
    if name.ends_with("/command_storage") {
        return Some(Ty::SavedCommandStorage);
    }
    if name.strip_prefix("minecraft/maps/").is_some_and(|number| {
        !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
    }) {
        return Some(Ty::SavedMapData);
    }
    let ty = match name {
        "minecraft/custom_boss_events" => Ty::SavedCustomBossEvents,
        "minecraft/scoreboard" => Ty::SavedScoreboard,
        "minecraft/chunk_tickets" => Ty::SavedTickets,
        "minecraft/world_border" => Ty::SavedWorldBorder,
        "minecraft/game_rules" => Ty::SavedGameRules,
        "minecraft/ender_dragon_fight" => Ty::SavedEnderDragonFight,
        "minecraft/wandering_trader" => Ty::SavedWanderingTrader,
        "minecraft/maps/last_id" => Ty::SavedMapIndex,
        "minecraft/weather" => Ty::SavedWeather,
        "minecraft/scheduled_events" => Ty::SavedScheduledEvents,
        "minecraft/world_gen_settings" => Ty::SavedWorldGenSettings,
        "minecraft/random_sequences" => Ty::SavedRandomSequences,
        "minecraft/stopwatches" => Ty::SavedStopwatches,
        "minecraft/raids" => Ty::SavedRaids,
        "minecraft/world_clocks" => Ty::SavedWorldClocks,
        _ => return None,
    };
    Some(ty)
}
