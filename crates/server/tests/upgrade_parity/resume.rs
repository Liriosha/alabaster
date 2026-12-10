use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use calcite_parity::scratch_dir;
use serde_json::json;

use super::{PROPERTIES, copy_world, launch};

const FILE_FIX: &str = "filefix";
const NEW_WORLD: &str = "new_world";
const IN_PROGRESS: &str = "upgrade_in_progress.json";
const SKIPPED: [&str; 1] = ["session.lock"];
const OLD_FOLDERS: [(&str, &str); 3] = [
    ("dimensions/minecraft/overworld/", ""),
    ("dimensions/minecraft/the_nether/", "DIM-1/"),
    ("dimensions/minecraft/the_end/", "DIM1/"),
];

static UPGRADED: OnceLock<PathBuf> = OnceLock::new();

pub fn leave_mid_fix(world: &Path) {
    let upgraded = UPGRADED.get_or_init(|| upgraded_by_vanilla(world));
    let new_world = world.join(FILE_FIX).join(NEW_WORLD);
    let mut moves = Vec::new();
    for relative in files(upgraded) {
        let target = new_world.join(&relative);
        fs::create_dir_all(target.parent().expect("a file has a parent"))
            .expect("the new world is writable");
        let source = old_path(&relative)
            .filter(|old| same_bytes(&world.join(old), &upgraded.join(&relative)));
        match source {
            Some(old) if !moves.is_empty() => moves.push(json!({ "from": old, "to": relative })),
            Some(old) => {
                fs::copy(upgraded.join(&relative), &target).expect("the new world is writable");
                moves.push(json!({ "from": old, "to": relative }));
            }
            None => {
                fs::copy(upgraded.join(&relative), &target).expect("the new world is writable");
            }
        }
    }
    assert!(
        moves.len() > 1,
        "the upgraded world shares region files with the old one"
    );
    let text =
        serde_json::to_string_pretty(&json!({ "moves": moves })).expect("the moves serialize");
    fs::write(world.join(FILE_FIX).join(IN_PROGRESS), text)
        .expect("the file fix folder is writable");
}

fn upgraded_by_vanilla(world: &Path) -> PathBuf {
    let dir = scratch_dir("upgrade-resume-source");
    launch::prepare(&dir, PROPERTIES);
    copy_world(world, &dir);
    launch::vanilla_start_and_stop(&dir, &["nogui"], true, String::new);
    dir.join("world")
}

fn files(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for path in fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
        {
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let relative = path
                .strip_prefix(root)
                .expect("under the root")
                .to_string_lossy()
                .into_owned();
            if !SKIPPED.contains(&relative.as_str()) {
                found.push(relative);
            }
        }
    }
    found.sort();
    found
}

fn old_path(relative: &str) -> Option<String> {
    OLD_FOLDERS.iter().find_map(|(new, old)| {
        relative
            .strip_prefix(new)
            .map(|rest| format!("{old}{rest}"))
    })
}

fn same_bytes(left: &Path, right: &Path) -> bool {
    matches!((fs::read(left), fs::read(right)), (Ok(left), Ok(right)) if left == right)
}
