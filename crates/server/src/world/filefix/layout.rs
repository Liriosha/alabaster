use std::io;
use std::path::Path;

use super::files::{delete, dimensions, move_file, move_matching, subfolders};
use super::progress::Progress;

const DIMENSION_DATA_MOVES: [(&str, &str); 3] = [
    ("chunks.dat", "minecraft/chunk_tickets.dat"),
    ("raids.dat", "minecraft/raids.dat"),
    ("world_border.dat", "minecraft/world_border.dat"),
];
const OLD_DATA_FOLDERS: [(&str, &str); 3] = [
    ("data", "dimensions/minecraft/overworld/data/minecraft"),
    (
        "DIM-1/data",
        "dimensions/minecraft/the_nether/data/minecraft",
    ),
    ("DIM1/data", "dimensions/minecraft/the_end/data/minecraft"),
];
const OLD_DATA_MOVES: [(&str, &str); 4] = [
    ("chunks.dat", "chunk_tickets.dat"),
    ("raids.dat", "raids.dat"),
    ("raids_end.dat", "raids.dat"),
    ("world_border.dat", "world_border.dat"),
];
const WORLD_DATA_MOVES: [(&str, &str); 4] = [
    ("scoreboard.dat", "minecraft/scoreboard.dat"),
    ("stopwatches.dat", "minecraft/stopwatches.dat"),
    ("idcounts.dat", "minecraft/maps/last_id.dat"),
    ("random_sequences.dat", "minecraft/random_sequences.dat"),
];
const OLD_DIMENSIONS: [(&str, &str); 3] = [
    ("", "dimensions/minecraft/overworld"),
    ("DIM-1", "dimensions/minecraft/the_nether"),
    ("DIM1", "dimensions/minecraft/the_end"),
];
const DIMENSION_STORAGE: [&str; 3] = ["region", "entities", "poi"];
const PLAYER_MOVES: [(&str, &str); 3] = [
    ("advancements", "players/advancements"),
    ("playerdata", "players/data"),
    ("stats", "players/stats"),
];
const OBSOLETE: [&str; 5] = [
    "data/villages.dat",
    "data/villages_end.dat",
    "data/villages_nether.dat",
    "data/advancements",
    "data/functions",
];
const LEFTOVER_STRUCTURES: [&str; 8] = [
    "Monument",
    "Stronghold",
    "Mineshaft",
    "Temple",
    "Mansion",
    "Village",
    "Fortress",
    "EndCity",
];

pub const RESOURCE_PACK_OPERATIONS: usize = 1;
pub const DIMENSION_STORAGE_OPERATIONS: usize = 8;
pub const PLAYER_STORAGE_OPERATIONS: usize = PLAYER_MOVES.len();
pub const OBSOLETE_OPERATIONS: usize = OBSOLETE.len() + LEFTOVER_STRUCTURES.len() * 2;

pub fn move_resource_pack(base: &Path, progress: &mut Progress) -> io::Result<()> {
    move_file(base, "resources.zip", "resourcepacks/resources.zip")?;
    progress.finish_operations(1);
    Ok(())
}

pub fn move_dimension_storage(base: &Path, progress: &mut Progress) -> io::Result<()> {
    for dimension in dimensions(base) {
        for (from, to) in DIMENSION_DATA_MOVES {
            move_file(&dimension.join("data"), from, to)?;
        }
    }
    progress.finish_operations(1);
    for (folder, target) in OLD_DATA_FOLDERS {
        for (from, to) in OLD_DATA_MOVES {
            move_file(base, &format!("{folder}/{from}"), &format!("{target}/{to}"))?;
        }
    }
    progress.finish_operations(1);
    delete(base, "DIM1/data")?;
    progress.finish_operations(1);
    delete(base, "DIM-1/data")?;
    progress.finish_operations(1);
    move_world_data(&base.join("data"))?;
    progress.finish_operations(1);
    for (folder, target) in OLD_DIMENSIONS {
        for storage in DIMENSION_STORAGE {
            let from = if folder.is_empty() {
                storage.to_owned()
            } else {
                format!("{folder}/{storage}")
            };
            move_file(base, &from, &format!("{target}/{storage}"))?;
        }
    }
    progress.finish_operations(1);
    delete(base, "DIM-1")?;
    progress.finish_operations(1);
    delete(base, "DIM1")?;
    progress.finish_operations(1);
    Ok(())
}

fn move_world_data(data: &Path) -> io::Result<()> {
    for (from, to) in &WORLD_DATA_MOVES[..2] {
        move_file(data, from, to)?;
    }
    move_matching(data, command_storage_target)?;
    let (from, to) = WORLD_DATA_MOVES[2];
    move_file(data, from, to)?;
    move_matching(data, map_target)?;
    let (from, to) = WORLD_DATA_MOVES[3];
    move_file(data, from, to)
}

fn command_storage_target(name: &str) -> Option<String> {
    let namespace = name
        .strip_prefix("command_storage_")?
        .strip_suffix(".dat")?;
    let valid = !namespace.is_empty()
        && namespace
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-'));
    valid.then(|| format!("{namespace}/command_storage.dat"))
}

fn map_target(name: &str) -> Option<String> {
    let id = name.strip_prefix("map_")?.strip_suffix(".dat")?;
    (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        .then(|| format!("minecraft/maps/{id}.dat"))
}

pub fn move_player_storage(base: &Path, progress: &mut Progress) -> io::Result<()> {
    for (from, to) in PLAYER_MOVES {
        move_file(base, from, to)?;
        progress.finish_operations(1);
    }
    Ok(())
}

pub fn remove_obsolete(base: &Path, progress: &mut Progress) -> io::Result<()> {
    for path in OBSOLETE {
        delete(base, path)?;
        progress.finish_operations(1);
    }
    for structure in LEFTOVER_STRUCTURES {
        delete(base, &format!("data/{structure}.dat"))?;
        progress.finish_operations(1);
        delete(base, &format!("data/{structure}_index.dat"))?;
        progress.finish_operations(1);
    }
    Ok(())
}

pub fn rename_generated_structures(base: &Path, progress: &mut Progress) -> io::Result<()> {
    for namespace in subfolders(&base.join("generated")) {
        move_file(&namespace, "structures", "structure")?;
    }
    progress.finish_operations(1);
    Ok(())
}
