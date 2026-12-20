use calcite_data::identifier;
use calcite_nbt::{Compound, Tag};

use super::int_or;

const NAME: &str = "name";
const TARGET: &str = "target";
const POOL: &str = "pool";
const FINAL_STATE: &str = "final_state";
const JOINT: &str = "joint";
const PLACEMENT_PRIORITY: &str = "placement_priority";
const SELECTION_PRIORITY: &str = "selection_priority";
const EMPTY: &str = "minecraft:empty";
const AIR: &str = "minecraft:air";
const ROLLABLE: &str = "rollable";
const ALIGNED: &str = "aligned";

#[derive(Clone, Debug, PartialEq)]
pub struct Jigsaw {
    pub name: String,
    pub target: String,
    pub pool: String,
    pub final_state: String,
    pub joint: &'static str,
    pub placement_priority: i32,
    pub selection_priority: i32,
}

pub fn joint_named(name: &str) -> &'static str {
    if name == ROLLABLE { ROLLABLE } else { ALIGNED }
}

fn joint_for(horizontal_front: bool) -> &'static str {
    if horizontal_front { ALIGNED } else { ROLLABLE }
}

fn identifier_or_empty(tag: &Compound, key: &str) -> String {
    match tag.get(key) {
        Some(Tag::String(text)) => identifier::parse(text).unwrap_or_else(|| EMPTY.to_owned()),
        _ => EMPTY.to_owned(),
    }
}

impl Default for Jigsaw {
    fn default() -> Jigsaw {
        Jigsaw {
            name: EMPTY.to_owned(),
            target: EMPTY.to_owned(),
            pool: EMPTY.to_owned(),
            final_state: AIR.to_owned(),
            joint: ROLLABLE,
            placement_priority: 0,
            selection_priority: 0,
        }
    }
}

impl Jigsaw {
    pub fn load(tag: &Compound, horizontal_front: bool) -> Jigsaw {
        let joint = match tag.get(JOINT) {
            Some(Tag::String(joint)) if joint == ROLLABLE => ROLLABLE,
            Some(Tag::String(joint)) if joint == ALIGNED => ALIGNED,
            _ => joint_for(horizontal_front),
        };
        let final_state = match tag.get(FINAL_STATE) {
            Some(Tag::String(state)) => state.clone(),
            _ => AIR.to_owned(),
        };
        Jigsaw {
            name: identifier_or_empty(tag, NAME),
            target: identifier_or_empty(tag, TARGET),
            pool: identifier_or_empty(tag, POOL),
            final_state,
            joint,
            placement_priority: int_or(tag, PLACEMENT_PRIORITY, 0),
            selection_priority: int_or(tag, SELECTION_PRIORITY, 0),
        }
    }

    pub fn save(&self, tag: &mut Compound) {
        tag.insert(NAME.to_owned(), Tag::String(self.name.clone()));
        tag.insert(TARGET.to_owned(), Tag::String(self.target.clone()));
        tag.insert(POOL.to_owned(), Tag::String(self.pool.clone()));
        tag.insert(
            FINAL_STATE.to_owned(),
            Tag::String(self.final_state.clone()),
        );
        tag.insert(JOINT.to_owned(), Tag::String(self.joint.to_owned()));
        tag.insert(
            PLACEMENT_PRIORITY.to_owned(),
            Tag::Int(self.placement_priority),
        );
        tag.insert(
            SELECTION_PRIORITY.to_owned(),
            Tag::Int(self.selection_priority),
        );
    }
}
