use std::collections::HashMap;

use calcite_data::{NamedTag, RegistryTagSet, TagSet, entry_id, registry_names, tags};
use calcite_registries::{File, Source, WORLD_REGISTRIES, load, plain_text};
use serde_json::Value;

use super::pack_source::PackSource;

const SUFFIX: &str = ".json";

struct Entry {
    target: String,
    tag: bool,
    required: bool,
}

fn entry(value: &Value) -> Entry {
    let (id, required) = match value {
        Value::String(id) => (id.as_str(), true),
        other => (
            other["id"].as_str().expect("a tag entry names its target"),
            other["required"].as_bool().unwrap_or(true),
        ),
    };
    let (target, tag) = match id.strip_prefix('#') {
        Some(target) => (target, true),
        None => (id, false),
    };
    let target = if target.contains(':') {
        target.to_owned()
    } else {
        format!("minecraft:{target}")
    };
    Entry {
        target,
        tag,
        required,
    }
}

fn stacked(files: &[File]) -> Vec<(String, Vec<Entry>)> {
    let mut found: Vec<(String, Vec<Entry>)> = Vec::new();
    for file in files {
        let Some(name) = file.id.strip_suffix(SUFFIX) else {
            continue;
        };
        let json: Value = serde_json::from_str(file.text.as_ref().expect("a tag file is readable"))
            .expect("a tag file is JSON");
        let index = found
            .iter()
            .position(|(known, _)| known == name)
            .unwrap_or_else(|| {
                found.push((name.to_owned(), Vec::new()));
                found.len() - 1
            });
        if json["replace"].as_bool() == Some(true) {
            found[index].1.clear();
        }
        found[index]
            .1
            .extend(json["values"].as_array().into_iter().flatten().map(entry));
    }
    found
}

fn resolve(
    registry: &str,
    name: &str,
    files: &[(String, Vec<Entry>)],
    built: &mut HashMap<String, Option<Vec<u32>>>,
) -> Option<Vec<u32>> {
    if let Some(known) = built.get(name) {
        return known.clone();
    }
    built.insert(name.to_owned(), None);
    let (_, entries) = files.iter().find(|(known, _)| known == name)?;
    let mut ids: Vec<u32> = Vec::new();
    let mut missing = false;
    for entry in entries {
        let found = if entry.tag {
            resolve(registry, &entry.target, files, built)
        } else {
            entry_id(registry, &entry.target).map(|id| vec![id])
        };
        match found {
            Some(found) => {
                for id in found {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }
            None => missing |= entry.required,
        }
    }
    let ids = (!missing).then_some(ids);
    built.insert(name.to_owned(), ids.clone());
    ids
}

fn pack_tags(source: &PackSource) -> TagSet {
    let mut registries: Vec<&'static str> = registry_names().collect();
    registries.sort_unstable();
    registries.dedup();
    let current = tags();
    let loaded = registries
        .into_iter()
        .filter_map(|registry| {
            let folder = format!(
                "tags/{}",
                registry.strip_prefix("minecraft:").unwrap_or(registry)
            );
            let mut files = source.vanilla.files(&folder);
            files.extend(source.pack_files(&folder));
            let files = stacked(&files);
            if files.is_empty() {
                return current.registry(registry).cloned();
            }
            let mut built = HashMap::new();
            let tags = files
                .iter()
                .filter_map(|(name, _)| {
                    Some(NamedTag {
                        name: name.clone(),
                        entries: resolve(registry, name, &files, &mut built)?,
                    })
                })
                .collect();
            Some(RegistryTagSet { registry, tags })
        })
        .collect();
    TagSet::new(loaded)
}

pub fn install_world(source: &PackSource) {
    match load(source, &WORLD_REGISTRIES, plain_text) {
        Ok(registries) => {
            calcite_registries::install(&registries);
            calcite_data::install_tags(pack_tags(source));
            calcite_worldgen::tables::install(&registries);
        }
        Err(errors) => panic!(
            "the pack loads: {:?}",
            errors
                .iter()
                .map(|error| error.exception.join(" / "))
                .collect::<Vec<_>>()
        ),
    }
}
