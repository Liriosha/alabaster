use std::sync::{Arc, RwLock};

use calcite_data::game_rules;
use calcite_registries::elements;
use calcite_registries::value::Value;
use calcite_world::RuleValue;

const REGISTRY: &str = "minecraft:test_environment";
const ALL_OF: u16 = 0;
const CLOCK_TIME: u16 = 1;
const DIFFICULTY: u16 = 2;
const FUNCTIONS: u16 = 3;
const GAME_RULES: u16 = 4;
const TIMELINES: u16 = 5;
const UNREGISTERED: &str = "[unregistered]";
pub const DIFFICULTIES: [&str; 4] = ["peaceful", "easy", "normal", "hard"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeatherKind {
    Clear,
    Rain,
    Thunder,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EnvironmentRef {
    Named(String),
    Inline(Box<EnvironmentDef>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum EnvironmentDef {
    AllOf(Vec<EnvironmentRef>),
    ClockTime {
        clock: String,
        time: i32,
    },
    Difficulty(u8),
    Functions {
        setup: Option<String>,
        teardown: Option<String>,
    },
    GameRules(Vec<(usize, RuleValue)>),
    Timelines(Vec<String>),
    Weather(WeatherKind),
}

impl EnvironmentRef {
    pub fn registered_name(&self) -> &str {
        match self {
            EnvironmentRef::Named(id) => id,
            EnvironmentRef::Inline(_) => UNREGISTERED,
        }
    }

    pub fn definition(&self) -> Option<EnvironmentDef> {
        match self {
            EnvironmentRef::Named(id) => test_environment(id),
            EnvironmentRef::Inline(definition) => Some((**definition).clone()),
        }
    }
}

type Environments = Arc<Vec<(String, EnvironmentDef)>>;

static TEST_ENVIRONMENTS: RwLock<Option<Environments>> = RwLock::new(None);

fn test_environments() -> Environments {
    TEST_ENVIRONMENTS
        .read()
        .expect("no thread panicked holding the test environments")
        .clone()
        .unwrap_or_default()
}

pub fn test_environment(id: &str) -> Option<EnvironmentDef> {
    test_environments()
        .iter()
        .find(|(known, _)| known == id)
        .map(|(_, definition)| definition.clone())
}

pub fn load_test_environments() {
    let loaded = elements(REGISTRY)
        .iter()
        .map(|(id, value)| (id.clone(), definition(value)))
        .collect();
    *TEST_ENVIRONMENTS
        .write()
        .expect("no thread panicked holding the test environments") = Some(Arc::new(loaded));
}

pub fn reference(value: &Value) -> EnvironmentRef {
    match value {
        Value::Inline(direct) => EnvironmentRef::Inline(Box::new(definition(direct))),
        named => EnvironmentRef::Named(named.text().to_owned()),
    }
}

fn definition(value: &Value) -> EnvironmentDef {
    let (case, body) = value.case();
    let text = |index: usize| body.at(index).text().to_owned();
    match case {
        ALL_OF => EnvironmentDef::AllOf(body.at(0).items().iter().map(reference).collect()),
        CLOCK_TIME => EnvironmentDef::ClockTime {
            clock: text(0),
            time: body.at(1).int(),
        },
        DIFFICULTY => EnvironmentDef::Difficulty(
            DIFFICULTIES
                .iter()
                .position(|known| *known == body.at(0).text())
                .unwrap_or_default() as u8,
        ),
        FUNCTIONS => EnvironmentDef::Functions {
            setup: body.field(0).map(|setup| setup.text().to_owned()),
            teardown: body.field(1).map(|teardown| teardown.text().to_owned()),
        },
        GAME_RULES => EnvironmentDef::GameRules(rules(body.at(0))),
        TIMELINES => EnvironmentDef::Timelines(
            body.at(0)
                .items()
                .iter()
                .map(|timeline| timeline.text().to_owned())
                .collect(),
        ),
        _ => EnvironmentDef::Weather(match body.at(0).text() {
            "rain" => WeatherKind::Rain,
            "thunder" => WeatherKind::Thunder,
            _ => WeatherKind::Clear,
        }),
    }
}

fn rules(value: &Value) -> Vec<(usize, RuleValue)> {
    let Value::Map(entries) = value else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|(name, rule)| {
            let path = name.text().strip_prefix("minecraft:")?;
            let id = game_rules().iter().position(|known| known.name == path)?;
            let value = match rule {
                Value::Int(value) => RuleValue::Int(*value),
                other => RuleValue::Bool(other.boolean()),
            };
            Some((id, value))
        })
        .collect()
}
