use calcite_codec::json::{self, Members};
use calcite_java::json::JsonElement;

use super::metadata::{parse_object, section};
use crate::java_regex::JavaPattern;

const FILTER: &str = "filter";

pub struct Filter {
    patterns: Vec<(Option<JavaPattern>, Option<JavaPattern>)>,
}

impl Filter {
    pub fn read(text: &str) -> Result<Option<Filter>, ()> {
        let root = parse_object(text).map_err(|_| ())?;
        let Some(value) = section(&root, FILTER) else {
            return Ok(None);
        };
        let fields = json::map(value).into_result().map_err(|_| ())?;
        let block = json::get(fields, "block").ok_or(())?;
        let patterns = block
            .elements()
            .ok_or(())?
            .iter()
            .map(pattern)
            .collect::<Result<_, _>>()?;
        Ok(Some(Filter { patterns }))
    }

    pub fn filters_namespace(&self, namespace: &str) -> bool {
        self.patterns
            .iter()
            .any(|(pattern, _)| matches(pattern.as_ref(), namespace))
    }

    pub fn filters_path(&self, path: &str) -> bool {
        self.patterns
            .iter()
            .any(|(_, pattern)| matches(pattern.as_ref(), path))
    }
}

fn matches(pattern: Option<&JavaPattern>, text: &str) -> bool {
    pattern.is_none_or(|pattern| pattern.accepts(text))
}

fn pattern(value: &JsonElement) -> Result<(Option<JavaPattern>, Option<JavaPattern>), ()> {
    let fields = json::map(value).into_result().map_err(|_| ())?;
    Ok((regex(fields, "namespace")?, regex(fields, "path")?))
}

fn regex(fields: &Members, name: &str) -> Result<Option<JavaPattern>, ()> {
    match json::get(fields, name) {
        None => Ok(None),
        Some(value) => {
            let text = json::string(value).into_result().map_err(|_| ())?;
            JavaPattern::finding(text).map(Some).map_err(|_| ())
        }
    }
}
