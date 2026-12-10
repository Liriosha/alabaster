use std::io;
use std::path::{Path, PathBuf};

use calcite_datafix::schema::Ty;
use calcite_datafix::{
    data_version, upgrade_level_to, upgrade_player_to, upgrade_typed, upgrade_world_gen_settings,
};
use calcite_nbt::{Compound, Tag};

use super::files::{read_compressed, wrapped, write_compressed};
use super::progress::Progress;

const SAVED_DATA_VERSION: i32 = 4772;
const SPECTATORS_VERSION: i32 = 4899;
const FALLBACK_PLAYER: &str = "players/data/00000000-0000-0000-0000-000000000000.dat";
const SPECTATORS_GENERATE_CHUNKS: &str = "minecraft:spectators_generate_chunks";
const BORDER_DIVIDERS: [(&str, f64); 3] =
    [("overworld", 1.0), ("the_nether", 8.0), ("the_end", 1.0)];

pub fn read_level(base: &Path, version: i32) -> io::Result<Option<Compound>> {
    Ok(read_compressed(&base.join("level.dat"))?
        .map(|root| upgrade_level_to(root.compound("Data").cloned().unwrap_or_default(), version)))
}

pub fn write_level(base: &Path, mut data: Compound, version: i32) -> io::Result<()> {
    data.insert("DataVersion".to_owned(), Tag::Int(version));
    write_compressed(
        &base.join("level.dat"),
        wrapped(vec![("Data", Tag::Compound(data))]),
    )
}

fn write_saved(path: &Path, data: Tag, version: i32) -> io::Result<()> {
    write_compressed(
        path,
        wrapped(vec![("data", data), ("DataVersion", Tag::Int(version))]),
    )
}

fn read_saved(path: &Path, ty: Ty, version: i32) -> io::Result<Option<Tag>> {
    Ok(read_compressed(path)?.map(|root| {
        let fixed = upgrade_typed(ty, root, -1, version);
        fixed
            .get("data")
            .filter(|data| matches!(data, Tag::Compound(_)))
            .cloned()
            .unwrap_or_else(|| Tag::Compound(Compound::new()))
    }))
}

fn world_data(base: &Path, file: &str) -> PathBuf {
    base.join("data/minecraft").join(file)
}

fn dimension_data(base: &Path, dimension: &str, file: &str) -> PathBuf {
    base.join(format!(
        "dimensions/minecraft/{dimension}/data/minecraft/{file}"
    ))
}

fn extract(content: &mut Compound, key: &str, path: &Path) -> io::Result<()> {
    if let Some(tag) = content.remove(key) {
        write_saved(path, tag, SAVED_DATA_VERSION)?;
    }
    Ok(())
}

pub fn level_dat_to_saved_data(base: &Path, progress: &mut Progress) -> io::Result<()> {
    if let Some(mut content) = read_level(base, SAVED_DATA_VERSION)? {
        extract(
            &mut content,
            "dragon_fight",
            &dimension_data(base, "the_end", "ender_dragon_fight.dat"),
        )?;
        extract_player(base, &mut content)?;
        extract(
            &mut content,
            "wandering_trader_migration_data",
            &world_data(base, "wandering_trader.dat"),
        )?;
        extract(
            &mut content,
            "CustomBossEvents",
            &world_data(base, "custom_boss_events.dat"),
        )?;
        extract(
            &mut content,
            "weather_data",
            &world_data(base, "weather.dat"),
        )?;
        extract(
            &mut content,
            "scheduled_events",
            &world_data(base, "scheduled_events.dat"),
        )?;
        extract_world_borders(base, &mut content)?;
        extract(
            &mut content,
            "game_rules",
            &world_data(base, "game_rules.dat"),
        )?;
        extract_world_gen_settings(base, &mut content)?;
        extract(
            &mut content,
            "world_clocks",
            &world_data(base, "world_clocks.dat"),
        )?;
        write_level(base, content, SAVED_DATA_VERSION)?;
    }
    progress.finish_operations(1);
    Ok(())
}

fn extract_player(base: &Path, content: &mut Compound) -> io::Result<()> {
    let Some(Tag::Compound(player)) = content.remove("Player") else {
        return Ok(());
    };
    let mut player = upgrade_player_to(player, SAVED_DATA_VERSION);
    let uuid = match player.get("UUID") {
        Some(uuid) => uuid.clone(),
        None => {
            player.insert("DataVersion".to_owned(), Tag::Int(SAVED_DATA_VERSION));
            write_compressed(&base.join(FALLBACK_PLAYER), player)?;
            Tag::IntArray(vec![0; 4])
        }
    };
    content.insert("singleplayer_uuid".to_owned(), uuid);
    Ok(())
}

fn extract_world_borders(base: &Path, content: &mut Compound) -> io::Result<()> {
    if let Some(border) = content.get("world_border").cloned() {
        for (dimension, divider) in BORDER_DIVIDERS {
            let mut divided = border.clone();
            if let Tag::Compound(fields) = &mut divided {
                for key in ["center_x", "center_z"] {
                    if let Some(value) = fields.get(key) {
                        let center = value.double_value().unwrap_or(0.0) / divider;
                        fields.insert(key.to_owned(), Tag::Double(center));
                    }
                }
            }
            write_saved(
                &dimension_data(base, dimension, "world_border.dat"),
                divided,
                SAVED_DATA_VERSION,
            )?;
        }
    }
    content.remove("world_border");
    Ok(())
}

fn extract_world_gen_settings(base: &Path, content: &mut Compound) -> io::Result<()> {
    let Some(settings) = fixed_world_gen_settings(content)? else {
        return Ok(());
    };
    write_saved(
        &world_data(base, "world_gen_settings.dat"),
        Tag::Compound(settings),
        SAVED_DATA_VERSION,
    )
}

fn fixed_world_gen_settings(content: &mut Compound) -> io::Result<Option<Compound>> {
    let Some(Tag::Compound(settings)) = content.remove("world_gen_settings") else {
        return Ok(None);
    };
    let from = data_version(content, -1);
    upgrade_world_gen_settings(settings, from, SAVED_DATA_VERSION)
        .map(Some)
        .map_err(io::Error::other)
}

pub fn refuse_old_custom_worlds(base: &Path, file_fixer_version: i32) -> io::Result<()> {
    if file_fixer_version >= SAVED_DATA_VERSION {
        return Ok(());
    }
    let Some(mut content) = read_level(base, SAVED_DATA_VERSION)? else {
        return Ok(());
    };
    fixed_world_gen_settings(&mut content).map(|_| ())
}

pub fn reenable_spectators_in_hardcore(base: &Path, progress: &mut Progress) -> io::Result<()> {
    if let Some(level) = read_level(base, SPECTATORS_VERSION)? {
        let hardcore = level
            .compound("difficulty_settings")
            .and_then(|settings| settings.boolean("hardcore"))
            .unwrap_or(false);
        let path = world_data(base, "game_rules.dat");
        if level.contains_key("singleplayer_uuid")
            && hardcore
            && let Some(Tag::Compound(mut rules)) =
                read_saved(&path, Ty::SavedGameRules, SPECTATORS_VERSION)?
        {
            if rules.contains_key(SPECTATORS_GENERATE_CHUNKS) {
                rules.insert(SPECTATORS_GENERATE_CHUNKS.to_owned(), Tag::Byte(1));
            }
            write_saved(&path, Tag::Compound(rules), SPECTATORS_VERSION)?;
        }
    }
    progress.finish_operations(1);
    Ok(())
}
