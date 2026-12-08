use std::collections::HashMap;
use std::sync::OnceLock;

use calcite_nbt::{Compound, Tag};

use crate::tag::{get, string, text};

const SIZE: usize = 4096;

struct Data {
    states: Vec<Tag>,
    map: Vec<Option<usize>>,
    by_old: HashMap<String, i32>,
    by_old_name: HashMap<String, i32>,
}

fn data() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut data = Data {
            states: Vec::new(),
            map: vec![None; SIZE],
            by_old: HashMap::new(),
            by_old_name: HashMap::new(),
        };
        let mut defaults: Vec<Option<usize>> = vec![None; SIZE >> 4];
        for line in include_str!(concat!(env!("OUT_DIR"), "/block_state_data.txt")).lines() {
            let mut fields = line.split('\t');
            let id: i32 = fields
                .next()
                .and_then(|id| id.parse().ok())
                .expect("a block state id");
            let fields: Vec<&str> = fields.collect();
            let mut states = fields
                .chunks(2)
                .map(|pair| (pair[0], pair.get(1).copied().unwrap_or("")));
            let (name, properties) = states.next().expect("a block state");
            let index = data.states.len();
            data.states.push(state(name, properties));
            data.map[id as usize] = Some(index);
            defaults[id as usize >> 4].get_or_insert(index);
            for (name, properties) in states {
                data.by_old_name.entry(name.to_owned()).or_insert(id);
                data.by_old.insert(
                    key(
                        name,
                        Some(properties)
                            .filter(|properties| !properties.is_empty())
                            .map(parse_properties),
                    ),
                    id,
                );
            }
        }
        for id in 0..SIZE {
            if data.map[id].is_none() {
                data.map[id] = defaults[id >> 4];
            }
        }
        data
    })
}

fn parse_properties(properties: &str) -> Vec<(String, String)> {
    properties
        .split(';')
        .map(|pair| {
            pair.split_once('=')
                .map_or((pair.to_owned(), String::new()), |(k, v)| {
                    (k.to_owned(), v.to_owned())
                })
        })
        .collect()
}

fn state(name: &str, properties: &str) -> Tag {
    let mut tag = Compound::new();
    tag.insert("Name".to_owned(), string(name));
    if !properties.is_empty() {
        let properties: Compound = parse_properties(properties)
            .into_iter()
            .map(|(key, value)| (key, Tag::String(value)))
            .collect();
        tag.insert("Properties".to_owned(), Tag::Compound(properties));
    }
    Tag::Compound(tag)
}

fn key(name: &str, properties: Option<Vec<(String, String)>>) -> String {
    match properties {
        None => name.to_owned(),
        Some(mut properties) => {
            properties.sort();
            let pairs: Vec<String> = properties
                .into_iter()
                .map(|(key, value)| format!("{key}\u{1}{value}"))
                .collect();
            format!("{name}\u{2}{}", pairs.join("\u{3}"))
        }
    }
}

fn old_key(tag: &Tag) -> Option<String> {
    let Tag::Compound(compound) = tag else {
        return None;
    };
    let name = text(compound.get("Name"))?;
    match compound.get("Properties") {
        None if compound.len() == 1 => Some(key(name, None)),
        Some(Tag::Compound(properties)) if compound.len() == 2 && !properties.is_empty() => {
            let pairs: Option<Vec<(String, String)>> = properties
                .iter()
                .map(|(key, value)| {
                    text(Some(value)).map(|value| (key.to_owned(), value.to_owned()))
                })
                .collect();
            Some(key(name, Some(pairs?)))
        }
        _ => None,
    }
}

pub fn identity(id: i32) -> usize {
    let data = data();
    let at = |id: usize| data.map.get(id).copied().flatten();
    usize::try_from(id)
        .ok()
        .and_then(at)
        .or_else(|| at(0))
        .expect("BlockStateData has air")
}

pub fn state_of(identity: usize) -> &'static Tag {
    &data().states[identity]
}

pub fn get_tag(id: i32) -> &'static Tag {
    state_of(identity(id))
}

fn name_of(tag: &Tag) -> String {
    text(get(tag, "Name")).unwrap_or("").to_owned()
}

pub fn upgrade_state(old: &Tag) -> Option<Tag> {
    let data = data();
    let id = *data.by_old.get(&old_key(old)?)?;
    data.map[id as usize].map(|index| data.states[index].clone())
}

pub fn upgrade_name(old: &str) -> String {
    let data = data();
    match data
        .by_old_name
        .get(old)
        .and_then(|&id| data.map[id as usize])
    {
        Some(index) => name_of(&data.states[index]),
        None => old.to_owned(),
    }
}

pub fn upgrade_id(id: i32) -> String {
    let data = data();
    match usize::try_from(id)
        .ok()
        .and_then(|id| data.map.get(id).copied().flatten())
    {
        Some(index) => name_of(&data.states[index]),
        None => "minecraft:air".to_owned(),
    }
}
