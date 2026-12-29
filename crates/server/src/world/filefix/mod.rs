mod files;
mod layout;
mod legacy_structures;
mod level_dat;
mod progress;
mod restage;
mod swap;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use calcite_datafix::{CURRENT, data_version};
use calcite_java::json::JsonElement;
use calcite_nbt::Tag;

use super::session_lock::SessionLock;
use crate::log;
use crate::log::MAIN_THREAD;
use crate::management::Notifier;
use files::read_compressed;
use level_dat::{read_level, write_level};
use progress::Progress;
use swap::{
    Capabilities, FILE_FIX_FOLDER, FileMove, IN_PROGRESS, NEW_WORLD, SwapFailure, read_moves,
    remove_if_present, swap_in,
};

const SESSION_LOCK: &str = "session.lock";
const INTRODUCTION: i32 = 4772;
const STARTED: &str = "world/upgrade_started";
const FINISHED: &str = "world/upgrade_finished";
const FAILED: &str = "world/upgrade_failed";
const FIXING_FAILED: &str = "The world upgrade failed during file fixing";
const SWAPPING_FAILED: &str = "The world upgrade failed while swapping in the file-fixed world";

type Operation = fn(&Path, &mut Progress) -> io::Result<()>;

struct FileFix {
    version: i32,
    operations: usize,
    run: Operation,
}

static FIXES: [FileFix; 8] = [
    FileFix {
        version: 1493,
        operations: 1,
        run: legacy_structures::store_legacy_structures,
    },
    FileFix {
        version: 4772,
        operations: layout::RESOURCE_PACK_OPERATIONS,
        run: layout::move_resource_pack,
    },
    FileFix {
        version: 4772,
        operations: layout::DIMENSION_STORAGE_OPERATIONS,
        run: layout::move_dimension_storage,
    },
    FileFix {
        version: 4772,
        operations: layout::PLAYER_STORAGE_OPERATIONS,
        run: layout::move_player_storage,
    },
    FileFix {
        version: 4772,
        operations: 1,
        run: level_dat::level_dat_to_saved_data,
    },
    FileFix {
        version: 4772,
        operations: layout::OBSOLETE_OPERATIONS,
        run: layout::remove_obsolete,
    },
    FileFix {
        version: 4773,
        operations: 1,
        run: layout::rename_generated_structures,
    },
    FileFix {
        version: 4899,
        operations: 1,
        run: level_dat::reenable_spectators_in_hardcore,
    },
];

fn file_fixer_version(level_version: i32) -> i32 {
    if level_version < INTRODUCTION {
        0
    } else {
        level_version
    }
}

fn latest() -> i32 {
    FIXES.iter().map(|fix| fix.version).max().unwrap_or(0)
}

pub fn requires_file_fixing(level_version: i32) -> bool {
    file_fixer_version(level_version) < latest()
}

pub fn fix_world(
    world: &Path,
    level_id: &str,
    lock: &mut SessionLock,
    notifier: &Notifier,
) -> io::Result<()> {
    let Some(root) = read_compressed(&world.join("level.dat"))? else {
        return Ok(());
    };
    let version = root
        .compound("Data")
        .map_or(-1, |data| data_version(data, -1));
    if !requires_file_fixing(version) {
        return Ok(());
    }
    log::info_from(
        MAIN_THREAD,
        &format!("Starting upgrade for world \"{level_id}\""),
    );
    notifier.notify(STARTED, None);
    let file_fix = world.join(FILE_FIX_FOLDER);
    let temp_world = file_fix.join(NEW_WORLD);
    let moves = match start_or_continue(world, version, lock, notifier) {
        Ok(moves) => moves,
        Err(error) => {
            if !matches!(
                error.kind(),
                io::ErrorKind::Unsupported | io::ErrorKind::InvalidData
            ) {
                notifier.notify(FAILED, Some(JsonElement::String(FIXING_FAILED.to_owned())));
            }
            return Err(error);
        }
    };
    match swap_in(world, level_id, lock, &moves, &temp_world, &file_fix) {
        Ok(()) => {
            notifier.notify(FINISHED, None);
            Ok(())
        }
        Err(SwapFailure::Aborted(error)) => {
            notifier.notify(
                FAILED,
                Some(JsonElement::String(SWAPPING_FAILED.to_owned())),
            );
            Err(error)
        }
        Err(SwapFailure::Failed(error)) => Err(error),
    }
}

fn start_or_continue(
    world: &Path,
    version: i32,
    lock: &mut SessionLock,
    notifier: &Notifier,
) -> io::Result<Vec<FileMove>> {
    let file_fix = world.join(FILE_FIX_FOLDER);
    let temp_world = file_fix.join(NEW_WORLD);
    let in_progress = file_fix.join(IN_PROGRESS);
    if in_progress.exists() {
        log::warn_from(
            MAIN_THREAD,
            "Found previously interrupted world upgrade, attempting to continue it",
        );
        return read_moves(world, &temp_world, &in_progress);
    }
    if file_fix.exists() {
        fs::remove_dir_all(&file_fix)?;
    }
    fs::create_dir(&file_fix)?;
    if let Err(refusal) = level_dat::refuse_old_custom_worlds(world, file_fixer_version(version)) {
        progress(file_fixer_version(version), notifier).finish_operations(0);
        if let Err(error) = fs::remove_dir_all(&file_fix) {
            log::error_from(
                MAIN_THREAD,
                &format!(
                    "Failed to clean up
{error}"
                ),
            );
        }
        return Err(refusal);
    }
    Capabilities::detect(&file_fix)?.require_atomic_move()?;
    let skipped: [PathBuf; 2] = [file_fix.clone(), world.join(SESSION_LOCK)];
    let snapshot = restage::snapshot(world, std::slice::from_ref(&file_fix))?;
    lock.release();
    apply_fixes(world, file_fixer_version(version), notifier)?;
    lock.acquire().map_err(io::Error::other)?;
    restage::stage(world, &temp_world, &skipped, &snapshot)
}

fn applicable(from: i32) -> impl Iterator<Item = &'static FileFix> {
    FIXES
        .iter()
        .filter(move |fix| fix.version > from && fix.version <= CURRENT)
}

fn progress(from: i32, notifier: &Notifier) -> Progress {
    Progress::new(
        applicable(from).map(|fix| fix.operations).sum(),
        notifier.clone(),
    )
}

fn apply_fixes(world: &Path, from: i32, notifier: &Notifier) -> io::Result<()> {
    let mut progress = progress(from, notifier);
    for fix in applicable(from) {
        (fix.run)(world, &mut progress)?;
    }
    write_updated_level(world)?;
    remove_if_present(&world.join("level.dat_old"))?;
    remove_if_present(&world.join("session.lock"))
}

fn write_updated_level(world: &Path) -> io::Result<()> {
    let Some(mut data) = read_level(world, CURRENT)? else {
        return Ok(());
    };
    add_versions(&mut data);
    write_level(world, data, CURRENT)
}

fn add_versions(data: &mut calcite_nbt::Compound) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64);
    data.insert("LastPlayed".to_owned(), Tag::Long(now));
    data.insert(
        "Version".to_owned(),
        Tag::Compound(calcite_world::version_tag()),
    );
}
