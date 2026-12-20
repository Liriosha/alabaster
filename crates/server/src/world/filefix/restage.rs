use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use calcite_java::JavaHashMap;

use super::swap::FileMove;

#[cfg(unix)]
type Inode = (u64, u64);
#[cfg(windows)]
type Inode = file_id::FileId;
type Identity = (Inode, SystemTime);

pub struct Snapshot {
    files: HashSet<Identity>,
    listings: HashMap<Inode, Vec<String>>,
}

#[derive(Default)]
struct Moves {
    directories: Vec<PathBuf>,
    copied: Vec<FileMove>,
    preexisting: Vec<FileMove>,
}

struct Child {
    path: PathBuf,
    metadata: fs::Metadata,
}

pub fn snapshot(world: &Path, skipped: &[PathBuf]) -> io::Result<Snapshot> {
    let mut snapshot = Snapshot {
        files: HashSet::new(),
        listings: HashMap::new(),
    };
    let mut pending = vec![world.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let mut names = Vec::new();
        for (name, child) in children(&dir, skipped)? {
            if child.metadata.is_dir() {
                pending.push(child.path);
            } else {
                snapshot
                    .files
                    .insert(identity(&child.path, &child.metadata)?);
            }
            names.push(name);
        }
        snapshot
            .listings
            .insert(inode(&dir, &fs::symlink_metadata(&dir)?)?, names);
    }
    Ok(snapshot)
}

fn identity(path: &Path, metadata: &fs::Metadata) -> io::Result<Identity> {
    Ok((inode(path, metadata)?, metadata.modified()?))
}

#[cfg(unix)]
fn inode(_path: &Path, metadata: &fs::Metadata) -> io::Result<Inode> {
    use std::os::unix::fs::MetadataExt;
    Ok((metadata.dev(), metadata.ino()))
}

#[cfg(windows)]
fn inode(path: &Path, _metadata: &fs::Metadata) -> io::Result<Inode> {
    file_id::get_file_id(path)
}

fn children(dir: &Path, skipped: &[PathBuf]) -> io::Result<Vec<(String, Child)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if skipped.contains(&path) {
            continue;
        }
        let metadata = fs::symlink_metadata(&path)?;
        found.push((
            entry.file_name().to_string_lossy().into_owned(),
            Child { path, metadata },
        ));
    }
    Ok(found)
}

pub fn stage(
    world: &Path,
    temp_world: &Path,
    skipped: &[PathBuf],
    snapshot: &Snapshot,
) -> io::Result<Vec<FileMove>> {
    let mut moves = Moves::default();
    collect(world, temp_world, skipped, snapshot, &mut moves)?;
    fs::create_dir(temp_world)?;
    for directory in &moves.directories {
        fs::create_dir(directory)?;
    }
    for file_move in &moves.copied {
        fs::rename(&file_move.from, &file_move.to)?;
    }
    Ok(moves.preexisting)
}

fn collect(
    dir: &Path,
    target: &Path,
    skipped: &[PathBuf],
    snapshot: &Snapshot,
    moves: &mut Moves,
) -> io::Result<()> {
    let current = children(dir, skipped)?;
    let mut nodes: JavaHashMap<String, Option<Child>> = JavaHashMap::default();
    let original = snapshot
        .listings
        .get(&inode(dir, &fs::symlink_metadata(dir)?)?);
    for name in original.into_iter().flatten() {
        nodes.insert(name.clone(), None);
    }
    for name in original.into_iter().flatten() {
        if !current.iter().any(|(present, _)| present == name) {
            nodes.remove(name.as_str());
        }
    }
    for (name, child) in current {
        nodes.insert(name, Some(child));
    }
    for (name, child) in nodes.iter() {
        let Some(child) = child else { continue };
        let to = target.join(name);
        if child.metadata.is_dir() {
            moves.directories.push(to.clone());
            collect(&child.path, &to, skipped, snapshot, moves)?;
        } else if snapshot
            .files
            .contains(&identity(&child.path, &child.metadata)?)
        {
            moves.preexisting.push(FileMove {
                from: child.path.clone(),
                to,
            });
        } else {
            moves.copied.push(FileMove {
                from: child.path.clone(),
                to,
            });
        }
    }
    Ok(())
}
