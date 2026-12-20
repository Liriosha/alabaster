use std::fmt;
use std::fs;
use std::io::{self, ErrorKind};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

use calcite_java::date::{parse_stored_date, stored_date_at};
use calcite_java::gson::{self, Json, Style};
use serde::Deserialize;
use serde::de::{Deserializer, IgnoredAny, MapAccess, Visitor};

use calcite_data::identifier;

use crate::level_data::DATA_VERSION;

const DATA_VERSION_KEY: &str = "DataVersion";
const PRETTY: Style = Style {
    pretty: true,
    html_safe: true,
};

pub struct AdvancementFile {
    pub path: PathBuf,
    pub progress: Vec<SavedProgress>,
}

pub struct SavedProgress {
    pub id: String,
    pub criteria: Vec<(String, i64)>,
}

pub struct ProgressSnapshot<'a> {
    pub id: &'a str,
    pub criteria: Vec<(&'a str, i64)>,
    pub done: bool,
}

pub enum AdvancementFileError {
    Access(PathBuf, io::Error),
    Parse(PathBuf, String),
}

impl fmt::Display for AdvancementFileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AdvancementFileError::Access(path, error) => write!(
                formatter,
                "Couldn't access player advancements in {}\n{error}",
                path.display()
            ),
            AdvancementFileError::Parse(path, error) => write!(
                formatter,
                "Couldn't parse player advancements in {}\n{error}",
                path.display()
            ),
        }
    }
}

struct Ordered<T>(Vec<(String, T)>);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Ordered<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct OrderedVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for OrderedVisitor<T> {
            type Value = Ordered<T>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a JSON object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Ordered<T>, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    entries.push(entry);
                }
                Ok(Ordered(entries))
            }
        }

        deserializer.deserialize_map(OrderedVisitor(PhantomData))
    }
}

#[derive(Deserialize)]
struct ProgressJson {
    #[serde(default)]
    criteria: Option<Ordered<String>>,
    #[serde(default, rename = "done")]
    _done: Option<bool>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Entry {
    Progress(ProgressJson),
    Other(IgnoredAny),
}

pub fn advancements_path(world: &Path, uuid: &str) -> PathBuf {
    world
        .join("players/advancements")
        .join(format!("{uuid}.json"))
}

pub fn load_advancements(
    world: &Path,
    uuid: &str,
) -> Result<Option<AdvancementFile>, AdvancementFileError> {
    let path = advancements_path(world, uuid);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(AdvancementFileError::Access(path, error)),
    };
    let text = calcite_datafix::upgrade_advancements_text(&text).unwrap_or(text);
    let parse = |message: String| AdvancementFileError::Parse(path.clone(), message);
    let entries: Ordered<Entry> =
        serde_json::from_str(&text).map_err(|error| parse(error.to_string()))?;
    let mut progress = Vec::new();
    for (key, entry) in entries.0 {
        if key == DATA_VERSION_KEY {
            continue;
        }
        let Entry::Progress(json) = entry else {
            return Err(parse(format!("{key} is not an advancement progress")));
        };
        let id = identifier::parse(&key).ok_or_else(|| parse(format!("{key} is not an id")))?;
        let mut criteria = Vec::new();
        for (name, date) in json.criteria.map_or(Vec::new(), |criteria| criteria.0) {
            let obtained = parse_stored_date(&date)
                .ok_or_else(|| parse(format!("{date} is not a date")))?
                .as_millisecond();
            criteria.push((name, obtained));
        }
        progress.push(SavedProgress { id, criteria });
    }
    Ok(Some(AdvancementFile { path, progress }))
}

pub fn save_advancements(path: &Path, progress: &[ProgressSnapshot]) -> io::Result<()> {
    let mut entries: Vec<(String, Json)> = progress
        .iter()
        .map(|entry| {
            let criteria = entry
                .criteria
                .iter()
                .map(|(name, obtained)| ((*name).to_owned(), Json::Text(stored_date_at(*obtained))))
                .collect();
            let fields = vec![
                ("criteria".to_owned(), Json::Object(criteria)),
                ("done".to_owned(), Json::Bool(entry.done)),
            ];
            (entry.id.to_owned(), Json::Object(fields))
        })
        .collect();
    entries.push((
        DATA_VERSION_KEY.to_owned(),
        Json::Int(i64::from(DATA_VERSION)),
    ));
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, gson::to_string(&Json::Object(entries), PRETTY))
}
