use std::sync::OnceLock;

use calcite_nbt::Tag;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatParameter {
    Sender,
    Target,
    Content,
}

pub struct ChatTypeData {
    pub name: &'static str,
    pub translation_key: &'static str,
    pub parameters: &'static [ChatParameter],
    pub style: Tag,
}

static CHAT_TYPES: OnceLock<Vec<ChatTypeData>> = OnceLock::new();

pub fn install_chat_types(types: Vec<ChatTypeData>) {
    if CHAT_TYPES.set(types).is_err() {
        panic!("the chat types are installed once per process");
    }
}

pub fn chat_types() -> &'static [ChatTypeData] {
    CHAT_TYPES
        .get()
        .expect("the world registries are loaded before chat types are read")
}
