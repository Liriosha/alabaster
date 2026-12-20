use std::path::Path;
use std::sync::OnceLock;

use super::glob;
use crate::java_regex::JavaPattern;
use crate::log;

const COMMENT: char = '#';
const TYPE_START: char = '[';
const TYPE_END: char = ']';
const ARGUMENT_EXCEPTION: &str = "java.lang.IllegalArgumentException";
const PATTERN_EXCEPTION: &str = "java.util.regex.PatternSyntaxException";

enum Entry {
    Prefix(String),
    Glob(String),
    Regex(String),
}

enum Matcher {
    Prefix(String),
    Pattern(JavaPattern),
}

#[derive(Default)]
pub struct AllowList {
    entries: Vec<Entry>,
    compiled: OnceLock<Vec<Matcher>>,
}

impl AllowList {
    pub fn parse(text: &str) -> Result<AllowList, String> {
        let entries = text
            .lines()
            .filter_map(|line| entry(line).transpose())
            .collect::<Result<Vec<_>, _>>()?;
        Ok(AllowList {
            entries,
            compiled: OnceLock::new(),
        })
    }

    pub fn matches(&self, target: &Path) -> bool {
        let text = target.to_string_lossy();
        self.compiled
            .get_or_init(|| self.compile())
            .iter()
            .any(|matcher| match matcher {
                Matcher::Prefix(prefix) => text.starts_with(prefix.as_str()),
                Matcher::Pattern(pattern) => pattern.accepts(&text),
            })
    }

    fn compile(&self) -> Vec<Matcher> {
        let compiled: Result<Vec<Matcher>, String> = self.entries.iter().map(matcher).collect();
        compiled.unwrap_or_else(|exception| {
            log::error(&format!("Failed to compile file pattern list\n{exception}"));
            Vec::new()
        })
    }
}

fn entry(line: &str) -> Result<Option<Entry>, String> {
    if line.chars().all(char::is_whitespace) || line.starts_with(COMMENT) {
        return Ok(None);
    }
    let Some(typed) = line.strip_prefix(TYPE_START) else {
        return Ok(Some(Entry::Prefix(line.to_owned())));
    };
    let Some((kind, contents)) = typed.split_once(TYPE_END) else {
        return Err(format!(
            "{ARGUMENT_EXCEPTION}: Unterminated type in line '{line}'"
        ));
    };
    match kind {
        "glob" => Ok(Some(Entry::Glob(contents.to_owned()))),
        "regex" => Ok(Some(Entry::Regex(contents.to_owned()))),
        "prefix" => Ok(Some(Entry::Prefix(contents.to_owned()))),
        _ => Err(format!(
            "{ARGUMENT_EXCEPTION}: Unsupported definition type in line '{line}'"
        )),
    }
}

fn matcher(entry: &Entry) -> Result<Matcher, String> {
    match entry {
        Entry::Prefix(prefix) => Ok(Matcher::Prefix(prefix.clone())),
        Entry::Glob(pattern) => {
            let expression = glob::to_regex(pattern)
                .map_err(|error| format!("{PATTERN_EXCEPTION}: {}", error.message(pattern)))?;
            JavaPattern::finding(&expression)
                .map(Matcher::Pattern)
                .map_err(|error| format!("{PATTERN_EXCEPTION}: {error}"))
        }
        Entry::Regex(expression) => whole(expression),
    }
}

fn whole(expression: &str) -> Result<Matcher, String> {
    JavaPattern::matching(expression)
        .map(Matcher::Pattern)
        .map_err(|error| format!("{PATTERN_EXCEPTION}: {error}"))
}
