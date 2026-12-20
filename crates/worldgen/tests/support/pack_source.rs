use std::fs;
use std::path::{Path, PathBuf};

use calcite_data::VERSION_ID;
use calcite_registries::{File, Source, VanillaSource};

pub struct PackSource {
    root: PathBuf,
    pub vanilla: VanillaSource,
}

impl PackSource {
    pub fn new(root: &str) -> PackSource {
        PackSource {
            root: PathBuf::from(root).join("data"),
            vanilla: VanillaSource {
                version: VERSION_ID.to_owned(),
            },
        }
    }

    pub fn pack_files(&self, folder: &str) -> Vec<File> {
        let mut files = Vec::new();
        let Ok(namespaces) = fs::read_dir(&self.root) else {
            return files;
        };
        for namespace in namespaces.flatten() {
            let name = namespace.file_name().to_string_lossy().into_owned();
            let top = namespace.path().join(folder);
            let mut found = Vec::new();
            walk(&top, &mut found);
            for path in found {
                let relative = path
                    .strip_prefix(&top)
                    .expect("walked files sit in their folder");
                let relative = relative
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");
                let text = fs::read_to_string(&path).map_err(|error| error.to_string());
                files.push(File {
                    id: format!("{name}:{relative}"),
                    pack: "file/custom".to_owned(),
                    known: None,
                    text,
                });
            }
        }
        files
    }
}

fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, found);
        } else {
            found.push(path);
        }
    }
}

fn sort_key(file: &File) -> (String, String) {
    let (namespace, path) = file.id.split_once(':').expect("file ids are namespaced");
    (path.to_owned(), namespace.to_owned())
}

impl Source for PackSource {
    fn files(&self, folder: &str) -> Vec<File> {
        let ours = self.pack_files(folder);
        let mut files: Vec<File> = self
            .vanilla
            .files(folder)
            .into_iter()
            .filter(|file| ours.iter().all(|own| own.id != file.id))
            .collect();
        files.extend(ours);
        files.sort_by_key(sort_key);
        files
    }

    fn tag_exists(&self, registry: &str, tag: &str) -> bool {
        let folder = registry.strip_prefix("minecraft:").unwrap_or(registry);
        let own = tag.split_once(':').is_some_and(|(namespace, path)| {
            self.root
                .join(namespace)
                .join("tags")
                .join(folder)
                .join(format!("{path}.json"))
                .is_file()
        });
        own || self.vanilla.tag_exists(registry, tag)
    }
}
