use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const LOCK: &str = "session.lock";
const ALL_PERMISSIONS: u32 = 0o777;

pub fn compare(vanilla: &Path, ours: &Path) -> Vec<String> {
    let mut failures = Vec::new();
    let (left, right) = (
        folders(&vanilla.join("world")),
        folders(&ours.join("world")),
    );
    if left != right {
        failures.push(format!(
            "world folders differ\n  vanilla {left:?}\n  ours    {right:?}"
        ));
    }
    let (left, right) = (files(&vanilla.join("world")), files(&ours.join("world")));
    if left != right {
        failures.push(format!(
            "world files differ\n  vanilla {left:?}\n  ours    {right:?}"
        ));
    }
    failures
}

fn files(root: &Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| {
            let mode = entry.metadata().map_or(0, |metadata| {
                metadata.permissions().mode() & ALL_PERMISSIONS
            });
            format!("{} {mode:o}", entry.file_name().to_string_lossy())
        })
        .collect();
    found.sort();
    if let Ok(lock) = fs::read(root.join(LOCK)) {
        found.push(format!("{LOCK} holds {lock:?}"));
    }
    found
}

fn folders(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    walk(root, "", &mut found);
    found.sort();
    found
}

fn walk(dir: &Path, prefix: &str, found: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            walk(&entry.path(), &format!("{name}/"), found);
            found.push(name);
        }
    }
}
