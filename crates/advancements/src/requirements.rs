use calcite_codec::DataResult;
use calcite_codec::json;
use calcite_java::OpenHashMap;
use calcite_java::json::JsonElement;

pub fn requirements(input: &JsonElement) -> DataResult<'_, Vec<Vec<String>>> {
    json::list(input, |group| {
        json::list(group, |name| json::string(name).map(str::to_owned))
    })
}

pub fn names(groups: &[Vec<String>]) -> Vec<String> {
    let mut set: OpenHashMap<String, ()> = OpenHashMap::default();
    for group in groups {
        set.try_capacity(set.len() + group.len());
        for name in group {
            set.insert(name.clone(), ());
        }
    }
    set.keys().cloned().collect()
}

pub fn validate(groups: &[Vec<String>], expected: &[String]) -> Result<(), String> {
    for group in groups {
        if group.is_empty() && expected.is_empty() {
            return Err("Requirement entry cannot be empty".to_owned());
        }
    }
    let referenced = names(groups);
    let missing: Vec<&str> = expected
        .iter()
        .filter(|name| !referenced.contains(name))
        .map(String::as_str)
        .collect();
    let unknown: Vec<&str> = referenced
        .iter()
        .filter(|name| !expected.contains(name))
        .map(String::as_str)
        .collect();
    if missing.is_empty() && unknown.is_empty() {
        return Ok(());
    }
    Err(format!(
        "Advancement completion requirements did not exactly match specified criteria. Missing: [{}]. Unknown: [{}]",
        missing.join(", "),
        unknown.join(", ")
    ))
}
