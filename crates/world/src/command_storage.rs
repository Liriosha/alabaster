use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use calcite_codec::{DataResult, field, map};
use calcite_data::identifier;
use calcite_nbt::{Compound, Oversized, Tag};

use crate::saved_data::write_named_saved_data;
use crate::saved_maps::{decode_map, map_result};

pub const COMMAND_STORAGE_FILE: &str = "command_storage";
const CONTENTS: &str = "contents";

struct Container {
    storage: Compound,
    dirty: bool,
}

pub struct CommandStorage {
    folder: PathBuf,
    containers: BTreeMap<String, Container>,
    read: BTreeSet<String>,
}

impl CommandStorage {
    pub fn new(folder: &Path) -> CommandStorage {
        CommandStorage {
            folder: folder.to_path_buf(),
            containers: BTreeMap::new(),
            read: BTreeSet::new(),
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn was_read(&self, namespace: &str) -> bool {
        self.read.contains(namespace)
    }

    pub fn load(&mut self, namespace: &str, saved: Option<&Compound>) -> Option<String> {
        self.read.insert(namespace.to_owned());
        let saved = saved?;
        let entry = |path: &str, contents: &Tag| {
            if !identifier::valid_path(path) {
                return Err(format!(
                    "Invalid string to use as a resource path element: {path}"
                ));
            }
            map(contents)
                .into_result()
                .map(|_| (path.to_owned(), contents.clone()))
        };
        let decoded = field(saved, CONTENTS, |tag| {
            map(tag).flat_map(|contents| map_result(decode_map(contents, entry)))
        });
        let (problem, contents) = match decoded {
            DataResult::Success(contents) => (None, Some(contents)),
            DataResult::Error(message, contents) => (Some(message.render()), contents),
        };
        if let Some(contents) = contents {
            let mut storage = Compound::new();
            for (path, contents) in contents {
                storage.insert(path, contents);
            }
            self.containers.insert(
                namespace.to_owned(),
                Container {
                    storage,
                    dirty: false,
                },
            );
        }
        problem
    }

    pub fn get(&self, namespace: &str, path: &str) -> Option<&Tag> {
        self.containers
            .get(namespace)
            .and_then(|container| container.storage.get(path))
    }

    pub fn get_mut(&mut self, namespace: &str, path: &str) -> Option<&mut Tag> {
        self.containers
            .get_mut(namespace)
            .and_then(|container| container.storage.get_mut(path))
    }

    pub fn set(&mut self, namespace: &str, path: &str, contents: Compound) {
        let container = self
            .containers
            .entry(namespace.to_owned())
            .or_insert_with(|| Container {
                storage: Compound::new(),
                dirty: false,
            });
        if contents.is_empty() {
            container.storage.remove(path);
        } else {
            container
                .storage
                .insert(path.to_owned(), Tag::Compound(contents));
        }
        container.dirty = true;
    }

    pub fn keys(&self) -> impl Iterator<Item = String> {
        self.containers.iter().flat_map(|(namespace, container)| {
            container
                .storage
                .iter()
                .map(move |(path, _)| format!("{namespace}:{path}"))
        })
    }

    pub fn save_if_dirty(&mut self) -> Vec<io::Result<Vec<Oversized>>> {
        let mut results = Vec::new();
        for (namespace, container) in &mut self.containers {
            if !std::mem::take(&mut container.dirty) {
                continue;
            }
            let mut data = Compound::new();
            data.insert(
                CONTENTS.to_owned(),
                Tag::Compound(container.storage.clone()),
            );
            results.push(write_named_saved_data(
                &self.folder,
                namespace,
                COMMAND_STORAGE_FILE,
                data,
            ));
        }
        results
    }
}
