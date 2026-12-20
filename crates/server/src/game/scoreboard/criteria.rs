use calcite_data::identifier;
use calcite_world::{stat_types, stat_values};

use super::super::component::NAMED_COLORS;

const DUMMY: &str = "dummy";
const TRIGGER: &str = "trigger";
const COUNTED: [&str; 3] = ["deathCount", "playerKillCount", "totalKillCount"];
pub const HEALTH: &str = "health";
pub const FOOD: &str = "food";
pub const AIR: &str = "air";
pub const ARMOR: &str = "armor";
pub const EXPERIENCE: &str = "xp";
pub const LEVEL: &str = "level";
const READ_ONLY: [&str; 6] = [HEALTH, FOOD, AIR, ARMOR, EXPERIENCE, LEVEL];
const TEAM_CRITERIA: [&str; 2] = ["teamkill.", "killedByTeam."];
const STAT_SEPARATOR: char = ':';
const KEY_SEPARATOR: char = '.';
const NAMESPACE_SEPARATOR: char = ':';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderType {
    Integer,
    Hearts,
}

pub const RENDER_TYPES: [(&str, RenderType); 2] = [
    ("integer", RenderType::Integer),
    ("hearts", RenderType::Hearts),
];

impl RenderType {
    pub fn id(self) -> &'static str {
        match self {
            RenderType::Integer => RENDER_TYPES[0].0,
            RenderType::Hearts => RENDER_TYPES[1].0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Criteria(String);

impl Criteria {
    pub fn dummy() -> Criteria {
        Criteria(DUMMY.to_owned())
    }

    pub fn by_name(name: &str) -> Result<Option<Criteria>, String> {
        if custom_names().any(|custom| custom == name) {
            return Ok(Some(Criteria(name.to_owned())));
        }
        let Some((kind, value)) = name.split_once(STAT_SEPARATOR) else {
            return Ok(None);
        };
        let Some(kind_id) = stat_types().id_of(&by_separator(kind)?) else {
            return Ok(None);
        };
        let Some(value) = stat_values(kind_id).id_of(&by_separator(value)?) else {
            return Ok(None);
        };
        Ok(stat_types()
            .name_of(kind_id)
            .zip(stat_values(kind_id).name_of(value))
            .map(|(kind, value)| Criteria(stat_criteria(kind, value))))
    }

    pub fn name(&self) -> &str {
        &self.0
    }

    pub fn is_trigger(&self) -> bool {
        self.0 == TRIGGER
    }

    pub fn is_read_only(&self) -> bool {
        READ_ONLY.contains(&self.0.as_str())
    }

    pub fn default_render_type(&self) -> RenderType {
        if self.0 == HEALTH {
            RenderType::Hearts
        } else {
            RenderType::Integer
        }
    }

    pub fn suggestions() -> Vec<String> {
        let mut names: Vec<String> = custom_names().collect();
        let kinds = stat_types();
        for (kind_id, kind) in kinds.entries.iter().enumerate() {
            for value in stat_values(kind_id).entries {
                names.push(stat_criteria(kind, value));
            }
        }
        names
    }
}

fn custom_names() -> impl Iterator<Item = String> {
    [DUMMY, TRIGGER]
        .into_iter()
        .chain(COUNTED)
        .chain(READ_ONLY)
        .map(str::to_owned)
        .chain(
            TEAM_CRITERIA
                .into_iter()
                .flat_map(|prefix| NAMED_COLORS.map(|color| format!("{prefix}{color}"))),
        )
}

fn by_separator(text: &str) -> Result<String, String> {
    match text.split_once(KEY_SEPARATOR) {
        Some(("", path)) => {
            identifier::from_namespace_and_path(identifier::DEFAULT_NAMESPACE, path)
        }
        Some((namespace, path)) => identifier::from_namespace_and_path(namespace, path),
        None => identifier::from_namespace_and_path(identifier::DEFAULT_NAMESPACE, text),
    }
}

pub fn stat_criteria(kind: &str, value: &str) -> String {
    format!("{}{STAT_SEPARATOR}{}", key(kind), key(value))
}

fn key(id: &str) -> String {
    id.replace(NAMESPACE_SEPARATOR, &KEY_SEPARATOR.to_string())
}
