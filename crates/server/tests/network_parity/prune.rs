use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use calcite_parity::{FOLDER_SHELF, JAVA_SHELF};

use super::tape::{COMPLETE, keyed_dir, shelf};
use super::world::WORLDS;

const KEPT_FOR: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const DAY_SECONDS: u64 = 24 * 60 * 60;
const MIB: u64 = 1024 * 1024;

struct Stale {
    path: PathBuf,
    bytes: u64,
    unused: Duration,
}

pub fn run(groups: &[&str], delete: bool) {
    let now = SystemTime::now();
    let mut stale = Vec::new();
    for group in entries(&shelf()) {
        if !group.is_dir() || group.file_name().is_some_and(|name| name == WORLDS) {
            continue;
        }
        if group
            .file_name()
            .is_some_and(|name| name == JAVA_SHELF || name == FOLDER_SHELF)
        {
            for tape in entries(&group).iter().flat_map(|helper| entries(helper)) {
                let unused = now.duration_since(last_used(&tape)).unwrap_or_default();
                if unused > KEPT_FOR {
                    stale.push(Stale {
                        bytes: size(&tape),
                        path: tape,
                        unused,
                    });
                }
            }
            continue;
        }
        let name = group
            .file_name()
            .expect("a group folder has a name")
            .to_string_lossy()
            .into_owned();
        let current = groups
            .contains(&name.as_str())
            .then(|| key_name(&keyed_dir(&name)));
        for tape in entries(&group) {
            if current.as_deref() == Some(key_name(&tape).as_str()) {
                continue;
            }
            let unused = now.duration_since(last_used(&tape)).unwrap_or_default();
            if unused > KEPT_FOR {
                stale.push(Stale {
                    bytes: size(&tape),
                    path: tape,
                    unused,
                });
            }
        }
    }
    let verb = if delete { "removed" } else { "would remove" };
    for Stale {
        path,
        bytes,
        unused,
    } in &stale
    {
        println!(
            "{verb}	{}	{} MiB	unused for {} days",
            path.display(),
            bytes / MIB,
            unused.as_secs() / DAY_SECONDS
        );
        if delete {
            remove(path);
        }
    }
    let total: u64 = stale.iter().map(|stale| stale.bytes).sum();
    println!(
        "{verb} {} superseded tape entries, {} MiB",
        stale.len(),
        total / MIB
    );
}

fn key_name(tape: &Path) -> String {
    let name = tape
        .file_name()
        .expect("a tape has a name")
        .to_string_lossy();
    name.split('.').next().unwrap_or_default().to_owned()
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("{} can't be listed: {error}", dir.display()))
        .map(|entry| entry.expect("tape entries are readable").path())
        .collect();
    paths.sort();
    paths
}

fn last_used(tape: &Path) -> SystemTime {
    let marker = tape.join(COMPLETE);
    let dated = if marker.is_file() {
        marker.as_path()
    } else {
        tape
    };
    fs::symlink_metadata(dated)
        .and_then(|metadata| metadata.modified())
        .unwrap_or_else(|error| panic!("{} has no date: {error}", dated.display()))
}

fn size(path: &Path) -> u64 {
    let metadata = fs::symlink_metadata(path)
        .unwrap_or_else(|error| panic!("{} can't be measured: {error}", path.display()));
    if metadata.is_dir() {
        entries(path).iter().map(|entry| size(entry)).sum()
    } else {
        metadata.len()
    }
}

fn remove(path: &Path) {
    let removed = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    removed.unwrap_or_else(|error| panic!("{} can't be removed: {error}", path.display()));
}
