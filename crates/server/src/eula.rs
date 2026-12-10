use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::log::{self, MAIN_THREAD};
use calcite_java::date;
use calcite_java::properties as java_properties;

pub fn agreed(path: &Path, comment: &str) -> bool {
    let values = fs::read(path)
        .ok()
        .and_then(|bytes| java_properties::parse(&java_properties::decode_latin1(&bytes)).ok());
    match values {
        Some(values) => values
            .get("eula")
            .is_some_and(|value| value.eq_ignore_ascii_case("true")),
        None => {
            log::warn_from(MAIN_THREAD, &format!("Failed to load {}", path.display()));
            let defaults = HashMap::from([("eula".to_owned(), "false".to_owned())]);
            let text = java_properties::store(
                &defaults,
                comment,
                &date::date_to_string(&calcite_java::time_zone::now()),
                true,
            );
            if let Err(error) = fs::write(path, text) {
                log::warn_from(
                    MAIN_THREAD,
                    &format!(
                        "Failed to save {}\n{}",
                        path.display(),
                        calcite_java::file_exception(path, &error)
                    ),
                );
            }
            false
        }
    }
}
