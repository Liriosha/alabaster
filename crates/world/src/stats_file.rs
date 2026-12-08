use std::fmt;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use calcite_codec::{DataResult, Message, json};
use calcite_data::{Registry, identifier, registry};
use calcite_java::gson::{self, Json, Style};
use calcite_java::json::{JsonElement, JsonError, parse_strict};

use crate::level_data::DATA_VERSION;

const STAT_TYPES: &str = "minecraft:stat_type";
const MESSAGE_SEPARATOR: &str = "; ";
const STAT_VALUE_REGISTRIES: [(&str, &str); 9] = [
    ("minecraft:mined", "minecraft:block"),
    ("minecraft:crafted", "minecraft:item"),
    ("minecraft:used", "minecraft:item"),
    ("minecraft:broken", "minecraft:item"),
    ("minecraft:picked_up", "minecraft:item"),
    ("minecraft:dropped", "minecraft:item"),
    ("minecraft:killed", "minecraft:entity_type"),
    ("minecraft:killed_by", "minecraft:entity_type"),
    ("minecraft:custom", "minecraft:custom_stat"),
];
const PRETTY: Style = Style {
    pretty: true,
    html_safe: true,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct StatKey {
    pub kind: usize,
    pub value: usize,
}

#[derive(Default)]
pub struct StatsFile {
    pub stats: Vec<(StatKey, i32)>,
    pub problem: Option<String>,
}

type Entry<K, V> = (Option<String>, Option<(K, V)>);

pub enum StatsFileError {
    Read(PathBuf, io::Error),
    Parse(PathBuf, JsonError),
}

impl fmt::Display for StatsFileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StatsFileError::Read(path, error) => write!(
                formatter,
                "Couldn't read statistics file {}\n{error}",
                path.display()
            ),
            StatsFileError::Parse(path, error) => write!(
                formatter,
                "Couldn't parse statistics file {}\n{}\nCaused by: {}",
                path.display(),
                error.syntax_exception(),
                error.cause()
            ),
        }
    }
}

pub fn stat_types() -> &'static Registry {
    registry(STAT_TYPES).expect("the stat type registry is generated")
}

pub fn stat_value_registry(kind: usize) -> &'static str {
    let name = stat_types()
        .name_of(kind)
        .expect("stat type ids come from the registry");
    let (_, values) = STAT_VALUE_REGISTRIES
        .iter()
        .find(|(stat_type, _)| *stat_type == name)
        .expect("every stat type has a value registry");
    values
}

pub fn stat_values(kind: usize) -> &'static Registry {
    registry(stat_value_registry(kind)).expect("stat value registries are generated")
}

pub fn locate_stats(world: &Path, uuid: &str, name: &str) -> Result<PathBuf, (PathBuf, PathBuf)> {
    let folder = world.join("players/stats");
    let by_uuid = folder.join(format!("{uuid}.json"));
    if by_uuid.exists() {
        return Ok(by_uuid);
    }
    let by_name = folder.join(format!("{name}.json"));
    if by_name.is_file() && fs::rename(&by_name, &by_uuid).is_err() {
        return Err((by_name, by_uuid));
    }
    Ok(by_uuid)
}

pub fn load_stats(path: &Path) -> Result<StatsFile, StatsFileError> {
    let mut file = StatsFile::default();
    if !path.is_file() {
        return Ok(file);
    }
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(file),
        Err(error) => return Err(StatsFileError::Read(path.to_owned(), error)),
    };
    let text = calcite_datafix::upgrade_stats_text(&text).unwrap_or(text);
    let root =
        parse_strict(&text).map_err(|error| StatsFileError::Parse(path.to_owned(), error))?;
    let Some(groups) = root.get("stats") else {
        return Ok(file);
    };
    let groups = match grouped_stats(groups) {
        DataResult::Success(groups) => groups,
        DataResult::Error(message, partial) => {
            file.problem = Some(message.render());
            partial.unwrap_or_default()
        }
    };
    for (kind, counts) in groups {
        file.stats.extend(
            counts
                .into_iter()
                .map(|(value, count)| (StatKey { kind, value }, count)),
        );
    }
    Ok(file)
}

fn grouped_stats(input: &JsonElement) -> DataResult<'_, Vec<(usize, Vec<(usize, i32)>)>> {
    read_map(input, |name, values| {
        match registry_key(stat_types(), name) {
            Err(message) => (Some(format!("{message}{MESSAGE_SEPARATOR}{message}")), None),
            Ok(kind) => match typed_stats(stat_values(kind), values) {
                DataResult::Success(counts) => (None, Some((kind, counts))),
                DataResult::Error(message, partial) => {
                    (Some(message.render()), partial.map(|counts| (kind, counts)))
                }
            },
        }
    })
}

fn typed_stats<'a>(
    values: &'static Registry,
    input: &'a JsonElement,
) -> DataResult<'a, Vec<(usize, i32)>> {
    read_map(input, |name, count| {
        match (registry_key(values, name), json::int(count).into_result()) {
            (Ok(value), Ok(count)) => (None, Some((value, count))),
            (Err(key), Ok(_)) => (Some(key), None),
            (Ok(_), Err(count)) => (Some(count), None),
            (Err(key), Err(count)) => (Some(format!("{count}{MESSAGE_SEPARATOR}{key}")), None),
        }
    })
}

fn read_map<'a, V>(
    input: &'a JsonElement,
    mut entry: impl FnMut(&'a str, &'a JsonElement) -> Entry<usize, V>,
) -> DataResult<'a, Vec<(usize, V)>> {
    json::map(input).flat_map(|members| {
        let mut read: Vec<(usize, V)> = Vec::new();
        let mut messages = Vec::new();
        let mut failed = Vec::new();
        for (name, value) in members {
            let (message, found) = entry(name, value);
            let message = match found {
                Some((key, _)) if read.iter().any(|(known, _)| *known == key) => {
                    Some(format!("Duplicate entry for key: '{name}'"))
                }
                Some(pair) => {
                    read.push(pair);
                    message
                }
                None => message,
            };
            if let Some(message) = message {
                JsonElement::insert(&mut failed, name.clone(), value.clone());
                messages.push(message);
            }
        }
        if messages.is_empty() {
            return DataResult::Success(read);
        }
        messages.reverse();
        let text = format!(
            "{} missed input: {}",
            messages.join(MESSAGE_SEPARATOR),
            JsonElement::Object(failed)
        );
        DataResult::Error(Message::new(move || text), Some(read))
    })
}

fn registry_key(registry: &Registry, name: &str) -> Result<usize, String> {
    let id = identifier::read(name)
        .map_err(|reason| format!("Not a valid resource location: {name} {reason}"))?;
    registry.id_of(&id).ok_or_else(|| {
        format!(
            "Unknown registry key in ResourceKey[minecraft:root / {}]: {id}",
            registry.name
        )
    })
}

pub fn save_stats(path: &Path, stats: &[(StatKey, i32)]) -> io::Result<()> {
    let mut groups: Vec<(String, Json)> = Vec::new();
    for (key, count) in stats {
        let type_name = stat_types().name_of(key.kind).unwrap_or_default();
        let value_name = stat_values(key.kind).name_of(key.value).unwrap_or_default();
        let entry = (value_name.to_owned(), Json::Int(i64::from(*count)));
        match groups.iter_mut().find(|(name, _)| name == type_name) {
            Some((_, Json::Object(values))) => values.push(entry),
            _ => groups.push((type_name.to_owned(), Json::Object(vec![entry]))),
        }
    }
    let root = Json::Object(vec![
        ("stats".to_owned(), Json::Object(groups)),
        ("DataVersion".to_owned(), Json::Int(i64::from(DATA_VERSION))),
    ]);
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, gson::to_string(&root, PRETTY))
}
