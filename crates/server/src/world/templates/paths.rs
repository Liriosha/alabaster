use std::path::{Path, PathBuf};

const DIRECTORY: &str = "structure";
const EXTENSION: &str = ".nbt";
const RESERVED: [&str; 6] = ["COM", "CLOCK$", "CON", "PRN", "AUX", "NUL"];
const NUMBERED: [&str; 2] = ["COM", "LPT"];

fn allowed(segment: &str) -> bool {
    !segment.is_empty()
        && segment != "."
        && segment != ".."
        && segment
            .bytes()
            .all(|byte| matches!(byte, b'-' | b'.' | b'_' | b'a'..=b'z' | b'0'..=b'9'))
}

fn portable(segment: &str) -> bool {
    if segment.ends_with('.') {
        return false;
    }
    let stem = segment
        .split_once('.')
        .map_or(segment, |(stem, _)| stem)
        .to_ascii_uppercase();
    let numbered = NUMBERED.iter().any(|prefix| {
        stem.strip_prefix(prefix)
            .is_some_and(|digit| digit.len() == 1 && matches!(digit.as_bytes()[0], b'1'..=b'9'))
    });
    !RESERVED.contains(&stem.as_str()) && !numbered
}

pub fn structure_file(root: &Path, id: &str) -> Option<PathBuf> {
    let (namespace, path) = id.split_once(':')?;
    let file = format!("{DIRECTORY}/{path}{EXTENSION}");
    let parts: Vec<&str> = file.split('/').collect();
    if !parts.iter().all(|part| allowed(part) && portable(part)) {
        return None;
    }
    Some(
        parts
            .iter()
            .fold(root.join(namespace), |path, part| path.join(part)),
    )
}
