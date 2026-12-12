use calcite_data::identifier;
use calcite_items::{Value, encode_component};
use calcite_nbt::{Compound, Tag};

use super::components::{Collected, ItemView, id, read};
use super::container::implicit_name;
use super::custom_name;
use crate::game::component::{self, Component};

const PATTERNS: &str = "patterns";
const BANNER_NAME: &str = "CustomName";
const PROFILE: &str = "profile";
const NOTE_BLOCK_SOUND: &str = "note_block_sound";
const SKULL_NAME: &str = "custom_name";
const PATTERNS_COMPONENT: &str = "minecraft:banner_patterns";
const PROFILE_COMPONENT: &str = "minecraft:profile";
const NOTE_BLOCK_SOUND_COMPONENT: &str = "minecraft:note_block_sound";
const CUSTOM_NAME_COMPONENT: &str = "minecraft:custom_name";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Banner {
    pub name: Option<Box<Component>>,
    pub patterns: Option<Value>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skull {
    pub profile: Option<Value>,
    pub note_block_sound: Option<String>,
    pub name: Option<Box<Component>>,
}

impl Banner {
    pub fn load(tag: &Compound) -> Banner {
        let patterns = read_component(tag, PATTERNS, PATTERNS_COMPONENT)
            .filter(|patterns| !is_empty_list(patterns));
        Banner {
            name: custom_name(tag, BANNER_NAME),
            patterns,
        }
    }

    pub fn save(&self, tag: &mut Compound) {
        if let Some(patterns) = &self.patterns {
            tag.insert(PATTERNS.to_owned(), encode(PATTERNS_COMPONENT, patterns));
        }
        if let Some(name) = &self.name {
            tag.insert(BANNER_NAME.to_owned(), component::encode(name));
        }
    }

    pub fn apply_implicit(&mut self, view: &mut ItemView) {
        self.patterns = view
            .get(PATTERNS_COMPONENT)
            .filter(|patterns| !is_empty_list(patterns))
            .cloned();
        self.name = implicit_name(view);
    }

    pub fn collect_implicit(&self, out: &mut Collected) {
        out.set(
            PATTERNS_COMPONENT,
            Some(self.patterns.clone().unwrap_or(Value::List(Vec::new()))),
        );
        out.set(CUSTOM_NAME_COMPONENT, self.name.as_deref().map(name_value));
    }
}

impl Skull {
    pub fn load(tag: &Compound) -> Skull {
        let note_block_sound = match tag.get(NOTE_BLOCK_SOUND) {
            Some(Tag::String(sound)) => identifier::parse(sound),
            _ => None,
        };
        Skull {
            profile: read_component(tag, PROFILE, PROFILE_COMPONENT),
            note_block_sound,
            name: custom_name(tag, SKULL_NAME),
        }
    }

    pub fn save(&self, tag: &mut Compound) {
        if let Some(profile) = &self.profile {
            tag.insert(PROFILE.to_owned(), encode(PROFILE_COMPONENT, profile));
        }
        if let Some(sound) = &self.note_block_sound {
            tag.insert(NOTE_BLOCK_SOUND.to_owned(), Tag::String(sound.clone()));
        }
        if let Some(name) = &self.name {
            tag.insert(SKULL_NAME.to_owned(), component::encode(name));
        }
    }

    pub fn apply_implicit(&mut self, view: &mut ItemView) {
        self.profile = view.get(PROFILE_COMPONENT).cloned();
        self.note_block_sound = match view.get_tag(NOTE_BLOCK_SOUND_COMPONENT) {
            Some(Tag::String(sound)) => Some(sound),
            _ => None,
        };
        self.name = implicit_name(view);
    }

    pub fn collect_implicit(&self, out: &mut Collected) {
        let sound = self
            .note_block_sound
            .as_ref()
            .and_then(|sound| read(NOTE_BLOCK_SOUND_COMPONENT, &Tag::String(sound.clone())));
        out.set(PROFILE_COMPONENT, self.profile.clone());
        out.set(NOTE_BLOCK_SOUND_COMPONENT, sound);
        out.set(CUSTOM_NAME_COMPONENT, self.name.as_deref().map(name_value));
    }
}

pub fn name_value(name: &Component) -> Value {
    read(CUSTOM_NAME_COMPONENT, &component::encode(name))
        .expect("an encoded name decodes as a custom name")
}

fn read_component(tag: &Compound, key: &str, component: &str) -> Option<Value> {
    read(component, tag.get(key)?)
}

fn encode(component: &str, value: &Value) -> Tag {
    encode_component(id(component), value)
}

fn is_empty_list(value: &Value) -> bool {
    matches!(value, Value::List(entries) if entries.is_empty())
}
