use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use calcite_java::JavaHashMap;
use calcite_nbt::{Accounter, Compound, Tag, write_named};
use calcite_world::read_nbt_file;
use flate2::Compression;
use flate2::write::GzEncoder;

use crate::log;
use crate::log::MAIN_THREAD;

const DEFAULT_DIMENSIONS: [&str; 3] = [
    "dimensions/minecraft/overworld",
    "dimensions/minecraft/the_nether",
    "dimensions/minecraft/the_end",
];

pub fn move_file(base: &Path, from: &str, to: &str) -> io::Result<()> {
    let source = base.join(from);
    if !source.exists() {
        return Ok(());
    }
    let target = base.join(to);
    if target.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("Cannot move file from {from} to {to}: Target already exists"),
        ));
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(source, target)
}

pub fn delete(base: &Path, relative: &str) -> io::Result<()> {
    let path = base.join(relative);
    if !path.exists() {
        return Ok(());
    }
    if path.is_dir() {
        let shown = format!("/{relative}");
        let left = match remaining_entries(&path) {
            Ok(left) => left,
            Err(error) => {
                log::warn_from(
                    MAIN_THREAD,
                    &format!("Failed to delete directory '{shown}' because {error}"),
                );
                return Ok(());
            }
        };
        if !left.is_empty() {
            let content: Vec<String> = left.iter().map(|name| format!("{shown}/{name}")).collect();
            log::warn_from(
                MAIN_THREAD,
                &format!(
                    "Failed to delete directory '{shown}', as it's not empty. Content: [{}]",
                    content.join(", ")
                ),
            );
            return Ok(());
        }
        return fs::remove_dir(&path);
    }
    fs::remove_file(&path)
}

fn remaining_entries(path: &Path) -> io::Result<Vec<String>> {
    let entries = listing(path)?;
    if entries.len() == 1
        && entries[0]
            .file_name()
            .is_some_and(|name| name == ".DS_Store")
    {
        let _ = fs::remove_file(&entries[0]);
    }
    let mut names: JavaHashMap<String, ()> = JavaHashMap::default();
    for entry in fs::read_dir(path)? {
        names.insert(entry?.file_name().to_string_lossy().into_owned(), ());
    }
    Ok(names.iter().map(|(name, _)| name.clone()).collect())
}

pub fn move_matching(folder: &Path, rename: impl Fn(&str) -> Option<String>) -> io::Result<()> {
    if !folder.is_dir() {
        return Ok(());
    }
    for path in listing(folder)? {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if let Some(target) = rename(name) {
            move_file(folder, name, &target)?;
        }
    }
    Ok(())
}

pub fn listing(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths: Vec<PathBuf> = fs::read_dir(folder)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<io::Result<_>>()?;
    paths.sort();
    Ok(paths)
}

pub fn subfolders(folder: &Path) -> Vec<PathBuf> {
    listing(folder)
        .map(|paths| paths.into_iter().filter(|path| path.is_dir()).collect())
        .unwrap_or_default()
}

pub fn dimensions(base: &Path) -> Vec<PathBuf> {
    let root = base.join("dimensions");
    let defaults = || {
        DEFAULT_DIMENSIONS
            .iter()
            .map(|dimension| base.join(dimension))
            .collect()
    };
    if !root.exists() {
        return defaults();
    }
    let found: Vec<PathBuf> = subfolders(&root)
        .iter()
        .flat_map(|namespace| subfolders(namespace))
        .collect();
    if found.is_empty() { defaults() } else { found }
}

pub fn read_compressed(path: &Path) -> io::Result<Option<Compound>> {
    read_nbt_file(path, Accounter::unlimited())
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))
}

pub fn write_compressed(path: &Path, tag: Compound) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut raw = Vec::new();
    write_named(&tag.into_java_order(), &mut raw);
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&raw)?;
    fs::write(path, encoder.finish()?)
}

pub fn wrapped(entries: Vec<(&str, Tag)>) -> Compound {
    entries
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect()
}
