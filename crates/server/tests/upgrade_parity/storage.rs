use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use calcite_nbt::Tag;
use calcite_world::ChunkStorage;

use super::saved::{difference, dump};

const IGNORED: [&str; 3] = ["session.lock", "stdout.log", "raids.dat"];
const SHOWN: usize = 3;

pub fn compare_layout(vanilla: &Path, ours: &Path) -> Vec<String> {
    let (left, right) = (
        listing(&vanilla.join("world")),
        listing(&ours.join("world")),
    );
    let only_vanilla: Vec<&String> = left.difference(&right).collect();
    let only_ours: Vec<&String> = right.difference(&left).collect();
    if only_vanilla.is_empty() && only_ours.is_empty() {
        return Vec::new();
    }
    vec![format!(
        "the world folders differ\n  only vanilla: {only_vanilla:?}\n  only ours: {only_ours:?}"
    )]
}

fn listing(root: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let relative = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .display()
                .to_string();
            if IGNORED.iter().any(|ignored| relative.ends_with(ignored)) {
                continue;
            }
            if path.is_dir() {
                pending.push(path);
            }
            out.insert(relative);
        }
    }
    out
}

pub fn compare_chunks(vanilla: &Path, ours: &Path, folder: &str) -> Vec<String> {
    let mut failures = Vec::new();
    for dimension in ["overworld", "the_nether", "the_end"] {
        let dir = |root: &Path| {
            root.join("world/dimensions/minecraft")
                .join(dimension)
                .join(folder)
        };
        let (vanilla_dir, our_dir) = (dir(vanilla), dir(ours));
        let regions: BTreeSet<(i32, i32)> = regions(&vanilla_dir)
            .into_iter()
            .chain(regions(&our_dir))
            .collect();
        let (mut left, mut right) = (ChunkStorage::new(vanilla_dir), ChunkStorage::new(our_dir));
        let mut differing = Vec::new();
        for (region_x, region_z) in regions {
            for local in 0..1024 {
                let (x, z) = (region_x * 32 + local % 32, region_z * 32 + local / 32);
                let (a, b) = (shown(left.read(x, z)), shown(right.read(x, z)));
                if a != b {
                    differing.push((x, z, a, b));
                }
            }
        }
        if !differing.is_empty() {
            failures.push(format!(
                "{dimension} {folder}: {} chunks differ",
                differing.len()
            ));
        }
        for (x, z, a, b) in differing.iter().take(SHOWN) {
            failures.push(difference(&format!("{dimension} {folder} {x},{z}"), a, b));
        }
    }
    failures
}

fn shown(read: Result<Option<calcite_nbt::Compound>, String>) -> String {
    match read {
        Ok(Some(chunk)) => {
            let mut out = String::new();
            dump(&Tag::Compound(chunk), "", 0, true, &[], &mut out);
            out
        }
        other => format!("{other:?}\n"),
    }
}

fn regions(dir: &PathBuf) -> Vec<(i32, i32)> {
    fs::read_dir(dir)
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
