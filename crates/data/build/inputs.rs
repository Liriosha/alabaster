use std::path::{Path, PathBuf};
use std::sync::Mutex;

static WATCHED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

pub fn watch(path: &Path) {
    println!("cargo::rerun-if-changed={}", path.display());
    WATCHED
        .lock()
        .expect("the watched list is never poisoned")
        .push(path.to_owned());
}

pub fn watched() -> Vec<PathBuf> {
    WATCHED
        .lock()
        .expect("the watched list is never poisoned")
        .clone()
}
