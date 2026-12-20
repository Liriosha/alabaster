use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use calcite_data::VERSION_ID;

use super::key_reach::{Reached, Sources};
use super::runner::group_world;
use super::{MANIFEST_DIR, pair, returning, wild_mobs};

const HARNESS: &str = "tests/network_parity";
const DATAPACKS: &str = "datapacks";
const SEEDED_AGENT: &str = "SeededEntities.java";
const SIDE_SUFFIXES: [&str; 2] = [".snbt", ".java"];
const EVERY_GROUP: [&str; 4] = [
    "datapacks::install",
    "light::prepare_world",
    "demo::prepare_world",
    "demo::arguments",
];
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

fn traces() -> String {
    [
        super::pair::GOAL_TRACE_VARIABLE,
        super::pair::DRAW_TRACE_VARIABLE,
    ]
    .map(|name| std::env::var(name).unwrap_or_default())
    .join("|")
}

fn harness() -> PathBuf {
    Path::new(MANIFEST_DIR).join(HARNESS)
}

fn sources() -> &'static Sources {
    static SOURCES: OnceLock<Sources> = OnceLock::new();
    SOURCES.get_or_init(|| {
        let harness = harness();
        check_side_files(&harness);
        Sources::read(&harness)
    })
}

fn check_side_files(harness: &Path) {
    let known: Vec<PathBuf> = returning::NAMES
        .iter()
        .map(|name| returning::source(name))
        .chain([returning::writer(), harness.join(SEEDED_AGENT)])
        .collect();
    for entry in fs::read_dir(harness)
        .expect("the harness folder is readable")
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        let known = known.iter().any(|path| {
            path.file_name()
                .is_some_and(|known| known.to_string_lossy() == name)
        });
        assert!(
            known || !SIDE_SUFFIXES.iter().any(|suffix| name.ends_with(suffix)),
            "tape_key.rs doesn't know which groups use {name}"
        );
    }
}

pub fn saved_players(group: &str) -> Vec<&'static str> {
    named_players(&sources().reach(group, &EVERY_GROUP))
}

fn named_players(reached: &Reached) -> Vec<&'static str> {
    returning::NAMES
        .into_iter()
        .filter(|name| reached.names(&format!("\"{name}\"")))
        .collect()
}

pub fn group_key(group: &str) -> u64 {
    let start = VERSION_ID
        .bytes()
        .chain(group.bytes())
        .chain(group_world(group).generation())
        .chain(processors().to_string().into_bytes())
        .chain(traces().into_bytes())
        .chain(pair::settings(group).into_bytes())
        .fold(FNV_OFFSET, fold);
    reached_key(start, &harness(), sources(), group)
}

fn reached_key(start: u64, harness: &Path, sources: &Sources, group: &str) -> u64 {
    let reached = sources.reach(group, &EVERY_GROUP);
    let seeded = wild_mobs::seeded(group);
    let players = named_players(&reached);
    let mut files: Vec<PathBuf> = reached.files.iter().cloned().collect();
    if seeded {
        files.push(harness.join(SEEDED_AGENT));
    }
    if !players.is_empty() {
        files.push(side_file(harness, &returning::writer()));
    }
    files.extend(
        players
            .iter()
            .map(|name| side_file(harness, &returning::source(name))),
    );
    let mut packs = Vec::new();
    collect(&harness.join(DATAPACKS).join(group), &mut packs);
    packs.sort();
    files.extend(packs);
    let mut hash = reached
        .block
        .bytes()
        .chain([u8::from(seeded)])
        .fold(start, fold);
    for (module, text) in &reached.items {
        hash = module.bytes().chain(text.bytes()).fold(hash, fold);
    }
    for binding in &reached.bindings {
        hash = binding.bytes().fold(hash, fold);
    }
    files.iter().fold(hash, |hash, file| {
        let name = file
            .strip_prefix(harness)
            .unwrap_or(file)
            .to_string_lossy()
            .into_owned();
        let bytes = fs::read(file)
            .unwrap_or_else(|error| panic!("{} can't be read: {error}", file.display()));
        name.bytes().chain(bytes).fold(hash, fold)
    })
}

fn side_file(harness: &Path, file: &Path) -> PathBuf {
    harness.join(file.file_name().expect("a side file has a name"))
}

pub fn print_rekeys(other: &Path) {
    let (ours, theirs) = (sources(), Sources::read(other));
    let (mut both, mut changed) = (0, Vec::new());
    for group in ours
        .groups()
        .filter(|group| theirs.groups().any(|other| other == *group))
    {
        both += 1;
        if reached_key(FNV_OFFSET, &harness(), ours, group)
            != reached_key(FNV_OFFSET, other, &theirs, group)
        {
            changed.push(group);
        }
    }
    println!(
        "{} of {both} groups have another key in {}: {}",
        changed.len(),
        other.display(),
        changed.join(" ")
    );
}

fn processors() -> usize {
    std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
}

fn fold(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, files);
        } else {
            files.push(path);
        }
    }
}
