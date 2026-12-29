use std::fs;
use std::path::Path;

use calcite_world::LevelData;
use jiff::fmt::strtime;

use crate::log;

const DATA_FILE: &str = "level.dat";
const OLD_DATA_FILE: &str = "level.dat_old";
const CORRUPTED_DATE: &str = "%Y-%m-%d_%H-%M-%S";

pub fn recover_level_data(world: &Path) -> bool {
    let (data, old) = (world.join(DATA_FILE), world.join(OLD_DATA_FILE));
    if LevelData::readable(&data) {
        return true;
    }
    log::warn(&format!(
        "Failed to load world data from {}",
        data.display()
    ));
    log::info(&format!("Attempting to use fallback {}", old.display()));
    if !LevelData::readable(&old) {
        log::error("Failed to load world data. World files may be corrupted. Shutting down.");
        return false;
    }
    restore_from_old(world, &data, &old);
    true
}

fn restore_from_old(world: &Path, data: &Path, old: &Path) {
    if data.exists() {
        let stamp = strtime::format(CORRUPTED_DATE, &calcite_java::time_zone::now())
            .expect("the corrupted file date pattern is valid");
        let corrupted = world.join(format!("{DATA_FILE}_corrupted_{stamp}"));
        let _ = fs::remove_file(&corrupted);
        if fs::rename(data, &corrupted).is_err() {
            return;
        }
    }
    let _ = fs::rename(old, data);
}
