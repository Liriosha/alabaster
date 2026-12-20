use std::fs;
use std::path::Path;

const SUFFIX: &str = ".txt";
const SECTION_SIGN: char = '\u{a7}';

pub fn read(folder: &Path) -> Result<Vec<(String, String)>, String> {
    let not_found = || {
        format!(
            "Code of Conduct folder does not exist: {}",
            folder.display()
        )
    };
    if !fs::symlink_metadata(folder).is_ok_and(|metadata| metadata.is_dir()) {
        return Err(not_found());
    }
    let absolute = std::path::absolute(folder).map_err(|error| error.to_string())?;
    let mut texts = Vec::new();
    for entry in fs::read_dir(folder)
        .map_err(|error| format!("Failed to read Code of Conduct folder: {error}"))?
    {
        let entry = entry.map_err(|error| error.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(language) = name.strip_suffix(SUFFIX) else {
            continue;
        };
        let real = fs::canonicalize(entry.path()).map_err(|error| error.to_string())?;
        if real.parent() != Some(absolute.as_path()) {
            return Err(format!(
                "Failed to read Code of Conduct file \"{name}\" because it links to a file outside the allowed directory"
            ));
        }
        let bytes =
            fs::read(&real).map_err(|_| format!("Failed to read Code of Conduct file {name}"))?;
        let text = String::from_utf8(bytes)
            .map_err(|_| format!("Failed to read Code of Conduct file {name}"))?;
        texts.push((language.to_lowercase(), strip_color(&joined_lines(&text))));
    }
    Ok(texts)
}

pub fn for_language<'a>(texts: &'a [(String, String)], language: &str) -> Option<&'a str> {
    let find = |wanted: &str| {
        texts
            .iter()
            .find(|(language, _)| language == wanted)
            .map(|(_, text)| text.as_str())
    };
    find(&language.to_lowercase())
        .or_else(|| find("en_us"))
        .or_else(|| texts.first().map(|(_, text)| text.as_str()))
}

fn joined_lines(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    normalized
        .strip_suffix('\n')
        .unwrap_or(&normalized)
        .to_owned()
}

fn strip_color(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if character == SECTION_SIGN
            && characters.peek().is_some_and(
                |code| matches!(code.to_ascii_lowercase(), '0'..='9' | 'a'..='f' | 'k'..='o' | 'r'),
            )
        {
            characters.next();
            continue;
        }
        out.push(character);
    }
    out
}
