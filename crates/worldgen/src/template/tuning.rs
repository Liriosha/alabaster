use std::sync::OnceLock;

use serde::Deserialize;

const TEMPLATES: &str = include_str!("../../data/templates.toml");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockAge {
    pub replace_chance: f32,
    pub full_blocks: Vec<String>,
    pub cracked: String,
    pub mossy: String,
    pub stairs: String,
    pub mossy_stairs: String,
    pub plain_slabs: [String; 2],
    pub mossy_slab: String,
    pub mossy_wall: String,
    pub obsidian: String,
    pub crying_obsidian: String,
    pub crying_chance: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Aging {
    pub block_age: BlockAge,
    pub blackstone: Vec<(String, String)>,
}

pub fn aging() -> &'static Aging {
    static PARSED: OnceLock<Aging> = OnceLock::new();
    PARSED.get_or_init(|| {
        toml::from_str(TEMPLATES)
            .unwrap_or_else(|error| panic!("data/templates.toml is invalid: {error}"))
    })
}
