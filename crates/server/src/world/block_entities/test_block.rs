use calcite_nbt::{Compound, Tag};

use super::bool_or;

const MODE: &str = "mode";
const MESSAGE: &str = "message";
const POWERED: &str = "powered";
const MODES: [&str; 4] = ["start", "log", "fail", "accept"];
const DEFAULT_MODE: &str = "fail";

#[derive(Clone, Debug, PartialEq)]
pub struct TestBlock {
    pub mode: &'static str,
    pub message: String,
    pub powered: bool,
    pub triggered: bool,
}

fn known_mode(mode: &str) -> Option<&'static str> {
    MODES.iter().find(|known| **known == mode).copied()
}

impl TestBlock {
    pub fn new(state_mode: &str) -> TestBlock {
        TestBlock {
            mode: known_mode(state_mode).unwrap_or(DEFAULT_MODE),
            message: String::new(),
            powered: false,
            triggered: false,
        }
    }

    pub fn load(tag: &Compound, triggered: bool) -> TestBlock {
        let mode = match tag.get(MODE) {
            Some(Tag::String(mode)) => known_mode(mode).unwrap_or(DEFAULT_MODE),
            _ => DEFAULT_MODE,
        };
        let message = match tag.get(MESSAGE) {
            Some(Tag::String(message)) => message.clone(),
            _ => String::new(),
        };
        TestBlock {
            mode,
            message,
            powered: bool_or(tag, POWERED, false),
            triggered,
        }
    }

    pub fn save(&self, tag: &mut Compound) {
        tag.insert(MODE.to_owned(), Tag::String(self.mode.to_owned()));
        tag.insert(MESSAGE.to_owned(), Tag::String(self.message.clone()));
        tag.insert(POWERED.to_owned(), Tag::Byte(i8::from(self.powered)));
    }
}
