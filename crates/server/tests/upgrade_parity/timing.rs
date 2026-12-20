use std::fs;
use std::io::{Read, Write};
use std::path::Path;

use calcite_nbt::{Accounter, Compound, Tag, read_named, write_named};
use calcite_world::ChunkStorage;
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;

use super::forced::Area;
use super::launch::STDOUT_LOG;

const PROGRESS: &str = "]: Upgrading progress: ";
const WORLD_CLOCKS: &str = "world/data/minecraft/world_clocks.dat";
const LEVEL_DAT: &str = "world/level.dat";
pub const OVERWORLD_REGIONS: &str = "world/dimensions/minecraft/overworld/region";
pub const TICK_LISTS: [&str; 2] = ["block_ticks", "fluid_ticks"];

pub fn drop_throttled_progress(dir: &Path) {
    let path = dir.join(STDOUT_LOG);
    let text = fs::read_to_string(&path).unwrap_or_default();
    let mut seen = false;
    let mut kept = String::new();
    for line in text.lines() {
        if line.contains(PROGRESS) {
            if seen {
                continue;
            }
            seen = true;
        }
        kept.push_str(line);
        kept.push('\n');
    }
    fs::write(&path, kept).expect("the log is writable");
}

fn game_time(dir: &Path) -> i64 {
    read(&dir.join(LEVEL_DAT))
        .and_then(|level| level.compound("Data").and_then(|data| data.long("Time")))
        .unwrap_or(0)
}

pub fn keep_full_chunks(dir: &Path, areas: &[Area]) {
    let time = game_time(dir);
    let folder = dir.join(OVERWORLD_REGIONS);
    let mut storage = ChunkStorage::new(folder.clone());
    for (region_x, region_z) in regions(&folder) {
        for local in 0..1024 {
            let (x, z) = (region_x * 32 + local % 32, region_z * 32 + local / 32);
            let Ok(Some(mut chunk)) = storage.read(x, z) else {
                continue;
            };
            if !areas.iter().any(|area| area.is_full(x, z)) {
                storage.clear(x, z).expect("the chunk can be cleared");
                continue;
            }
            if !areas.iter().any(|area| area.is_ticking(x, z)) {
                continue;
            }
            for list in TICK_LISTS {
                if let Some(Tag::List(ticks)) = chunk.get_mut(list) {
                    for tick in ticks.iter_mut() {
                        if let Tag::Compound(tick) = tick
                            && let Some(delay) = tick.int("t")
                        {
                            tick.insert("t".to_owned(), Tag::Int(delay + time as i32));
                        }
                    }
                }
            }
            storage
                .write(x, z, &chunk)
                .expect("the chunk can be written");
        }
    }
    storage.close().expect("the regions close");
}

pub fn regions(folder: &Path) -> Vec<(i32, i32)> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let (x, z) = name
                .strip_prefix("r.")?
                .strip_suffix(".mca")?
                .split_once('.')?;
            Some((x.parse().ok()?, z.parse().ok()?))
        })
        .collect()
}

pub fn settle_clocks(dir: &Path) {
    let time = game_time(dir);
    let path = dir.join(WORLD_CLOCKS);
    let Some(mut root) = read(&path) else { return };
    if let Some(Tag::Compound(clocks)) = root.get_mut("data") {
        for (_, clock) in clocks.iter_mut() {
            if let Tag::Compound(clock) = clock
                && let Some(total) = clock.long("total_ticks")
            {
                clock.insert("total_ticks".to_owned(), Tag::Long(total - time));
            }
        }
    }
    let mut written = Vec::new();
    write_named(&root, &mut written);
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&written).expect("gzip writes to memory");
    fs::write(&path, encoder.finish().expect("gzip finishes")).expect("saved data is writable");
}

fn read(path: &Path) -> Option<Compound> {
    let bytes = fs::read(path).ok()?;
    let mut raw = Vec::new();
    GzDecoder::new(bytes.as_slice())
        .read_to_end(&mut raw)
        .ok()?;
    read_named(&raw, &mut Accounter::unlimited()).ok()
}
