use calcite_codec::json::{self, Members};
use calcite_codec::json_nbt::decode_json;
use calcite_data::identifier;
use calcite_java::json::{JsonElement, parse_value_strict};
use calcite_nbt::Tag;

use super::super::component::{Decoding, decode, encode};
use super::features::{Features, hash_set_order};
use super::format::{
    Declared, PackFormat, Range, compatible, contains, int, int_range, pack_format,
};
use crate::log;

const PARSE_EXCEPTION: &str = "com.google.gson.JsonParseException";
const SYNTAX_EXCEPTION: &str = "com.google.gson.JsonSyntaxException";
const OBJECT_CLASS: &str = "com.google.gson.JsonObject";
const PACK: &str = "pack";
const FEATURES: &str = "features";
const OVERLAYS: &str = "overlays";

pub struct Metadata {
    pub description: Tag,
    pub compatible: bool,
    pub features: Features,
    pub overlays: Vec<String>,
}

pub fn read(id: &str, text: Option<&str>) -> Option<Metadata> {
    let parsed = match text {
        Some(text) => parse(text),
        None => Ok(None),
    };
    match parsed {
        Ok(Some(metadata)) => Some(metadata),
        Ok(None) => {
            log::warn(&format!("Missing metadata in pack {id}"));
            None
        }
        Err(exception) => {
            log::warn(&format!(
                "Failed to read pack {id} metadata\n{}",
                caused(&exception)
            ));
            None
        }
    }
}

fn caused(exception: &[String]) -> String {
    let mut lines = exception.iter();
    let mut text = lines.next().cloned().unwrap_or_default();
    for cause in lines {
        text.push_str("\nCaused by: ");
        text.push_str(cause);
    }
    text
}

pub fn parse_object(text: &str) -> Result<Vec<(String, JsonElement)>, Vec<String>> {
    match parse_value_strict(text) {
        Ok(JsonElement::Object(members)) => Ok(members),
        Ok(other) => Err(vec![format!(
            "{SYNTAX_EXCEPTION}: Expected a {OBJECT_CLASS} but was {}; at path $",
            element_class(&other)
        )]),
        Err(error) => {
            let cause = error.cause();
            Err(vec![format!("{PARSE_EXCEPTION}: {cause}"), cause])
        }
    }
}

fn element_class(element: &JsonElement) -> &'static str {
    match element {
        JsonElement::Null => "com.google.gson.JsonNull",
        JsonElement::Array(_) => "com.google.gson.JsonArray",
        JsonElement::Object(_) => OBJECT_CLASS,
        _ => "com.google.gson.JsonPrimitive",
    }
}

fn parse(text: &str) -> Result<Option<Metadata>, Vec<String>> {
    let root = match parse_object(text) {
        Ok(root) => root,
        Err(exception) => {
            log::warn(&format!(
                "Error reading pack metadata, attempting fallback type\n{}",
                caused(&exception)
            ));
            return Err(exception);
        }
    };
    let failed = |message: String| vec![format!("{PARSE_EXCEPTION}: {message}")];
    let (description, compatible) = match section(&root, PACK) {
        None => return Ok(None),
        Some(section) => match pack_section(section) {
            Ok((description, range)) => (description, compatible(range)),
            Err(message) => {
                log::warn(&format!(
                    "Error reading pack metadata, attempting fallback type\n{PARSE_EXCEPTION}: {message}"
                ));
                (description(section).map_err(failed)?, false)
            }
        },
    };
    let features = match section(&root, FEATURES) {
        Some(section) => features(section).map_err(failed)?,
        None => Features::default(),
    };
    let overlays = match section(&root, OVERLAYS) {
        Some(section) => overlays(section).map_err(failed)?,
        None => Vec::new(),
    };
    Ok(Some(Metadata {
        description,
        compatible,
        features,
        overlays,
    }))
}

pub fn section<'a>(root: &'a Members, name: &str) -> Option<&'a JsonElement> {
    root.iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
}

fn object(value: &JsonElement) -> Result<&Members, String> {
    json::map(value).into_result()
}

fn joined(errors: Vec<String>) -> String {
    errors.into_iter().rev().collect::<Vec<_>>().join("; ")
}

fn pack_section(section: &JsonElement) -> Result<(Tag, Range), String> {
    let description = description(section);
    let range = object(section).and_then(|fields| {
        declared(
            fields,
            (
                "min_format",
                "max_format",
                Some("pack_format"),
                "supported_formats",
            ),
        )
        .and_then(|declared| declared.validate(true, false, "Pack", "supported_formats"))
    });
    match (description, range) {
        (Ok(description), Ok(range)) => Ok((description, range)),
        (description, range) => Err(joined(
            [description.err(), range.err()]
                .into_iter()
                .flatten()
                .collect(),
        )),
    }
}

fn description(section: &JsonElement) -> Result<Tag, String> {
    let fields = object(section)?;
    let value = json::get(fields, "description").ok_or_else(|| {
        format!(
            "No key description in MapLike[{}]",
            json::object_text(fields)
        )
    })?;
    let decoding = Decoding::new();
    let component = decode_json(value, |tag| decode(&decoding, tag).into_result())?;
    Ok(encode(&component))
}

fn declared(fields: &Members, names: (&str, &str, Option<&str>, &str)) -> Result<Declared, String> {
    let mut errors = Vec::new();
    let min = optional(
        &mut errors,
        json::get(fields, names.0).map(|value| pack_format(value, 0)),
    );
    let max = optional(
        &mut errors,
        json::get(fields, names.1).map(|value| pack_format(value, i32::MAX)),
    );
    let format = optional(
        &mut errors,
        names.2.and_then(|name| json::get(fields, name)).map(int),
    );
    let supported = optional(&mut errors, json::get(fields, names.3).map(int_range));
    if !errors.is_empty() {
        return Err(joined(errors));
    }
    Ok(Declared {
        min,
        max,
        format,
        supported,
    })
}

fn optional<T>(errors: &mut Vec<String>, result: Option<Result<T, String>>) -> Option<T> {
    match result? {
        Ok(value) => Some(value),
        Err(error) => {
            errors.push(error);
            None
        }
    }
}

fn features(section: &JsonElement) -> Result<Features, String> {
    let fields = object(section)?;
    let enabled = json::get(fields, "enabled")
        .ok_or_else(|| format!("No key enabled in MapLike[{section}]"))?;
    let list = enabled
        .elements()
        .ok_or_else(|| format!("Not a json array: {enabled}"))?;
    let mut names = Vec::with_capacity(list.len());
    for value in list {
        let text = value
            .as_str()
            .ok_or_else(|| format!("Not a string: {value}"))?;
        names.push(
            identifier::parse(text)
                .ok_or_else(|| format!("Not a valid resource location: {text}"))?,
        );
    }
    let (features, unknown) = Features::from_names(names.iter().map(String::as_str));
    if unknown.is_empty() {
        return Ok(features);
    }
    let unknown: Vec<&str> = unknown.iter().map(String::as_str).collect();
    Err(format!(
        "Unknown feature ids: [{}]",
        hash_set_order(&unknown).join(", ")
    ))
}

fn overlays(section: &JsonElement) -> Result<Vec<String>, String> {
    let fields = object(section)?;
    let entries = json::get(fields, "entries")
        .ok_or_else(|| format!("No key entries in MapLike[{section}]"))?;
    let list = entries
        .elements()
        .ok_or_else(|| format!("Not a json array: {entries}"))?;
    let mut parsed = Vec::with_capacity(list.len());
    for entry in list {
        let fields = object(entry)?;
        let directory = json::get(fields, "directory")
            .ok_or_else(|| format!("No key directory in MapLike[{entry}]"))
            .and_then(|value| {
                value
                    .as_str()
                    .ok_or_else(|| format!("Not a string: {value}"))
            })
            .and_then(valid_directory);
        let declared = declared(fields, ("min_format", "max_format", None, "formats"));
        match (declared, directory) {
            (Ok(declared), Ok(directory)) => parsed.push((declared, directory.to_owned())),
            (declared, directory) => {
                return Err(joined(
                    [declared.err(), directory.err()]
                        .into_iter()
                        .flatten()
                        .collect(),
                ));
            }
        }
    }
    let min_version = parsed
        .iter()
        .map(|(declared, _)| declared.effective_min_major())
        .min()
        .unwrap_or(i32::MAX);
    let mut ranges: Vec<(Range, String)> = Vec::new();
    for (declared, directory) in parsed {
        if declared.is_blank() {
            log::warn(&format!("Unknown or broken overlay entry {directory}"));
            continue;
        }
        let context = format!("Overlay \"{directory}\"");
        let require_old = min_version <= super::config::PACKS.last_pre_minor_format;
        let range = declared.validate(false, require_old, &context, "formats")?;
        ranges.push((range, directory));
    }
    let current = PackFormat::current();
    Ok(ranges
        .into_iter()
        .filter(|(range, _)| contains(*range, current))
        .map(|(_, directory)| directory)
        .collect())
}

fn valid_directory(path: &str) -> Result<&str, String> {
    let valid = !path.is_empty()
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if valid {
        Ok(path)
    } else {
        Err(format!("{path} is not accepted directory name"))
    }
}
