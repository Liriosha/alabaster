use std::fs;
use std::path::Path;

use calcite_java::uuid::uuid_to_string;
use calcite_world::SavedPlayer;
use jiff::fmt::strtime;

use crate::log;
use crate::messages::Profile;

const PLAYER_FOLDER: &str = "players/data";
const BACKUP_DATE: &str = "%Y-%m-%d_%H-%M-%S";

pub fn create_player_folder(world: &Path) {
    let _ = fs::create_dir_all(world.join(PLAYER_FOLDER));
}

pub fn load_player(world: &Path, profile: &Profile) -> Option<SavedPlayer> {
    let folder = world.join(PLAYER_FOLDER);
    let uuid = uuid_to_string(profile.id);
    let current = read(&folder.join(format!("{uuid}.dat")), &profile.name);
    if current.is_none() {
        back_up(&folder, &uuid, &profile.name);
    }
    current.or_else(|| read(&folder.join(format!("{uuid}.dat_old")), &profile.name))
}

fn read(path: &Path, name: &str) -> Option<SavedPlayer> {
    match SavedPlayer::load(path) {
        Ok(saved) => saved,
        Err(_) => {
            log::warn(&format!("Failed to load player data for {name}"));
            None
        }
    }
}

fn back_up(folder: &Path, uuid: &str, name: &str) {
    let real = folder.join(format!("{uuid}.dat"));
    if !real.is_file() {
        return;
    }
    let stamp = strtime::format(BACKUP_DATE, &calcite_java::time_zone::now())
        .expect("the backup date pattern is valid");
    if let Err(error) = fs::copy(&real, folder.join(format!("{uuid}_corrupted_{stamp}.dat"))) {
        log::warn(&format!(
            "Failed to copy the player.dat file for {name}\n{error}"
        ));
    }
}
