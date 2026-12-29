use std::sync::{Arc, RwLock};

use calcite_brigadier::StringReader;
use calcite_registries::elements;
use calcite_registries::value::Value;

use super::environments::{EnvironmentRef, reference};

const REGISTRY: &str = "minecraft:test_instance";
const BLOCK_BASED: u16 = 0;
pub const ROTATIONS: [&str; 4] = ["none", "clockwise_90", "180", "counterclockwise_90"];
const DEFAULT_NAMESPACE: &str = "minecraft:";

#[derive(Clone, Debug, PartialEq)]
pub enum TestKind {
    Function(String),
    BlockBased,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TestInstanceDef {
    pub id: String,
    pub kind: TestKind,
    pub environment: EnvironmentRef,
    pub structure: String,
    pub dimension: String,
    pub max_ticks: i32,
    pub setup_ticks: i32,
    pub required: bool,
    pub rotation: usize,
    pub manual_only: bool,
    pub max_attempts: i32,
    pub required_successes: i32,
    pub sky_access: bool,
    pub padding: i32,
}

static TEST_INSTANCES: RwLock<Option<Arc<Vec<TestInstanceDef>>>> = RwLock::new(None);

pub fn test_instances() -> Arc<Vec<TestInstanceDef>> {
    TEST_INSTANCES
        .read()
        .expect("no thread panicked holding the test instances")
        .clone()
        .unwrap_or_default()
}

pub fn test_instance(id: &str) -> Option<TestInstanceDef> {
    test_instances().iter().find(|test| test.id == id).cloned()
}

pub fn load_test_instances() {
    let loaded = elements(REGISTRY)
        .iter()
        .map(|(id, value)| instance(id, value))
        .collect();
    *TEST_INSTANCES
        .write()
        .expect("no thread panicked holding the test instances") = Some(Arc::new(loaded));
}

fn instance(id: &str, value: &Value) -> TestInstanceDef {
    let (case, body) = value.case();
    let (kind, data) = match case {
        BLOCK_BASED => (TestKind::BlockBased, body.at(0)),
        _ => (TestKind::Function(body.at(0).text().to_owned()), body.at(1)),
    };
    TestInstanceDef {
        id: id.to_owned(),
        kind,
        environment: reference(data.at(0)),
        dimension: data.at(1).text().to_owned(),
        structure: data.at(2).text().to_owned(),
        max_ticks: data.at(3).int(),
        setup_ticks: data.at(4).int(),
        required: data.at(5).boolean(),
        rotation: ROTATIONS
            .iter()
            .position(|name| *name == data.at(6).text())
            .unwrap_or_default(),
        manual_only: data.at(7).boolean(),
        max_attempts: data.at(8).int(),
        required_successes: data.at(9).int(),
        sky_access: data.at(10).boolean(),
        padding: data.at(11).int(),
    }
}

fn allowed(c: char) -> bool {
    matches!(c, '0'..='9' | 'a'..='z' | '_' | ':' | '/' | '.' | '-' | '*' | '?')
}

pub fn parse_selection(reader: &mut StringReader) -> (String, Vec<TestInstanceDef>) {
    let start = reader.cursor();
    while reader.peek().is_some_and(allowed) {
        reader.skip();
    }
    let read = &reader.string()[start..reader.cursor()];
    let pattern = if read.contains(':') {
        read.to_owned()
    } else {
        format!("{DEFAULT_NAMESPACE}{read}")
    };
    let found = test_instances()
        .iter()
        .filter(|test| wildcard_match(&test.id, &pattern))
        .cloned()
        .collect();
    (pattern, found)
}

fn wildcard_match(name: &str, pattern: &str) -> bool {
    let name: Vec<char> = name.chars().collect();
    let pattern: Vec<char> = pattern.chars().collect();
    let (mut at, mut next) = (0, 0);
    let mut backtrack: Option<(usize, usize)> = None;
    while at < name.len() {
        match pattern.get(next) {
            Some('*') => {
                backtrack = Some((next, at));
                next += 1;
            }
            Some(&wanted) if wanted == '?' || wanted == name[at] => {
                at += 1;
                next += 1;
            }
            _ => match backtrack {
                Some((star, from)) => {
                    next = star + 1;
                    at = from + 1;
                    backtrack = Some((star, from + 1));
                }
                None => return false,
            },
        }
    }
    pattern[next..].iter().all(|&c| c == '*')
}
