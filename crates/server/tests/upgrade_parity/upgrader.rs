use std::fs;
use std::path::Path;

use calcite_anvil::{Compression, RegionFile};
use calcite_world::ChunkStorage;

use super::launch::STDOUT_LOG;

const MAIN: &str = "[main/";
const POLLED: [&str; 9] = [
    "Counting chunks...",
    "Failed! :(",
    "Upgrading all chunks...",
    "Upgrading all entities...",
    "Upgrading all points of interest...",
    "Finishing up upgrading chunks...",
    "Finishing up upgrading entities...",
    "Finishing up upgrading points of interest...",
    " chunks)...",
];
const FINISHED: &str = "World optimization finished after ";
const DIMENSIONS_FOLDER: &str = "world/dimensions/minecraft";
const DIMENSIONS: [&str; 3] = ["overworld", "the_nether", "the_end"];
const STORAGES: [&str; 3] = ["region", "entities", "poi"];
pub const THREADS: [&[&str]; 3] = [
    super::startup::LOADING,
    &["[Server thread/"],
    &["[World Upgrader #0/"],
];

pub fn mask_console(dir: &Path) {
    let path = dir.join(STDOUT_LOG);
    let text = fs::read_to_string(&path).unwrap_or_default();
    let mut kept = String::new();
    for line in text.lines() {
        if line.contains(MAIN) && POLLED.iter().any(|polled| line.ends_with(polled)) {
            continue;
        }
        match line.find(FINISHED) {
            Some(start) => {
                kept.push_str(&line[..start + FINISHED.len()]);
                kept.push_str("<n> seconds");
            }
            None => kept.push_str(line),
        }
        kept.push('\n');
    }
    fs::write(&path, kept).expect("the log is writable");
}

pub fn last_listed(vanilla: &Path) -> String {
    let mut listed = String::new();
    for dimension in DIMENSIONS {
        for folder in STORAGES {
            let relative = Path::new(DIMENSIONS_FOLDER).join(dimension).join(folder);
            if let Some((x, z)) = last_listed_chunk(&vanilla.join(relative)) {
                listed.push_str(&format!("{dimension} {folder} {x} {z}\n"));
            }
        }
    }
    listed
}

pub fn forget_last_written(listed: &str, vanilla: &Path, ours: &Path) {
    for line in listed.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        let [dimension, folder, x, z] = words[..] else {
            panic!("{line} isn't a listed chunk")
        };
        let relative = Path::new(DIMENSIONS_FOLDER).join(dimension).join(folder);
        let (x, z): (i32, i32) = (x.parse().expect("a chunk x"), z.parse().expect("a chunk z"));
        for dir in [vanilla, ours] {
            let mut storage = ChunkStorage::new(dir.join(&relative));
            storage.clear(x, z).expect("the chunk can be cleared");
            storage.close().expect("the regions close");
        }
    }
}

fn last_listed_chunk(folder: &Path) -> Option<(i32, i32)> {
    let mut last = None;
    for entry in fs::read_dir(folder).ok()?.flatten() {
        let path = entry.path();
        let Some((region_x, region_z)) = region_of(&path) else {
            continue;
        };
        let Ok((mut region, _)) = RegionFile::open(&path, Compression::Deflate) else {
            continue;
        };
        let listed = (0..32)
            .flat_map(|x| (0..32).map(move |z| (x, z)))
            .rfind(|&(x, z)| region.chunk_exists(x, z));
        if let Some((x, z)) = listed {
            last = Some((region_x * 32 + x, region_z * 32 + z));
        }
    }
    last
}

fn region_of(path: &Path) -> Option<(i32, i32)> {
    let name = path.file_name()?.to_str()?;
    let (x, z) = name
        .strip_prefix("r.")?
        .strip_suffix(".mca")?
        .split_once('.')?;
    Some((x.parse().ok()?, z.parse().ok()?))
}
