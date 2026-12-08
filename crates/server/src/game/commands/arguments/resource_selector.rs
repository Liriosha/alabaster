use calcite_brigadier::StringReader;

use super::super::super::gametest::parse_selection;
use super::super::message::{CommandError, failure_at, string as string_tag};

pub const TEST_INSTANCES: &str = "minecraft:test_instance";

pub fn parse_resource_selector(
    reader: &mut StringReader,
    registry: &str,
) -> Result<Vec<String>, CommandError> {
    let (pattern, tests) = parse_selection(reader);
    let found: Vec<String> = tests.into_iter().map(|test| test.id).collect();
    if found.is_empty() {
        return Err(failure_at(
            "argument.resource_selector.not_found",
            vec![string_tag(&pattern), string_tag(registry)],
            reader,
        ));
    }
    Ok(found)
}
