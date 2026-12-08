use std::path::Path;

use calcite_nbt::{Compound, Tag};
use calcite_world::{Parsed, SavedFile, read_saved_file};

use crate::log;

pub const MINECRAFT: &str = "minecraft";

pub fn read_saved(thread: &str, folder: &Path, namespace: &str, name: &str) -> Option<Compound> {
    match read_saved_file(folder, namespace, name) {
        SavedFile::Missing => None,
        SavedFile::Read(Some(Tag::Compound(data))) => Some(data),
        SavedFile::Read(other) => {
            let shown = other.map_or_else(|| "null".to_owned(), |tag| tag.to_string());
            report_invalid(thread, namespace, name, &format!("Not a map: {shown}"));
            None
        }
        SavedFile::Unreadable(error) => {
            report_unreadable(thread, namespace, name, &error.to_string());
            None
        }
    }
}

pub fn report_unreadable(thread: &str, namespace: &str, name: &str, error: &str) {
    log::error_from(
        thread,
        &format!("Error loading saved data: SavedDataType[{namespace}:{name}]\n{error}"),
    );
}

pub fn report_invalid(thread: &str, namespace: &str, name: &str, problem: &str) {
    log::error_from(
        thread,
        &format!("Failed to parse saved data for 'SavedDataType[{namespace}:{name}]': {problem}"),
    );
}

pub fn load_saved<T>(
    thread: &str,
    folder: &Path,
    name: &str,
    load: impl FnOnce(Option<&Compound>) -> Parsed<T>,
) -> T {
    let saved = read_saved(thread, folder, MINECRAFT, name);
    let loaded = load(saved.as_ref());
    if let Some(problem) = loaded.problem {
        report_invalid(thread, MINECRAFT, name, &problem);
    }
    loaded.value
}
