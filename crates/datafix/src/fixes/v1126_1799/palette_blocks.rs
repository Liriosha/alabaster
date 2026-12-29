use calcite_nbt::{Compound, Tag};

use super::block_states::state_of;
use crate::tables::{FLOWER_POTS, PALETTE_DYE_COLORS, PALETTE_FIX_BLOCKS, PALETTE_VIRTUAL_BLOCKS};
use crate::tag::string;

const DOORS: [&str; 7] = [
    "oak_door",
    "iron_door",
    "spruce_door",
    "birch_door",
    "jungle_door",
    "acacia_door",
    "dark_oak_door",
];
const SKULLS: [(&str, &str); 6] = [
    ("skeleton", "skull"),
    ("wither_skeleton", "skull"),
    ("zombie", "head"),
    ("player", "head"),
    ("creeper", "head"),
    ("dragon", "head"),
];
const FACINGS: [&str; 4] = ["north", "east", "south", "west"];

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Block {
    Data(usize),
    Air,
    Pumpkin,
    SnowyPodzol,
    SnowyGrass,
    SnowyMycelium,
    Upper(&'static str),
    FlowerPot(&'static str),
    Skull(String),
    Door(String),
    #[allow(clippy::enum_variant_names)]
    NoteBlock(String),
    Bed(String),
    Banner(String),
}

pub struct State {
    pub tag: Tag,
}

impl State {
    pub fn new(block: Block) -> State {
        State {
            tag: block_tag(&block),
        }
    }
}

pub fn is_fix(block: i32) -> bool {
    PALETTE_FIX_BLOCKS.contains(&block)
}

pub fn is_virtual(block: i32) -> bool {
    PALETTE_VIRTUAL_BLOCKS.contains(&block)
}

pub fn legacy_state(id: &str, properties: &[(&str, String)]) -> Tag {
    let mut tag = Compound::new();
    tag.insert("Name".to_owned(), string(id));
    if !properties.is_empty() {
        let properties: Compound = properties
            .iter()
            .map(|(key, value)| ((*key).to_owned(), Tag::String(value.clone())))
            .collect();
        tag.insert("Properties".to_owned(), Tag::Compound(properties));
    }
    Tag::Compound(tag)
}

pub fn flower_pot(key: &str) -> Block {
    let found = FLOWER_POTS
        .iter()
        .find(|(name, _)| *name == key)
        .or_else(|| {
            FLOWER_POTS
                .iter()
                .find(|(name, _)| *name == "minecraft:air0")
        });
    Block::FlowerPot(found.map_or("minecraft:air0", |(name, _)| name))
}

pub fn skull(key: &str) -> Block {
    if skull_state(key).is_some() {
        Block::Skull(key.to_owned())
    } else {
        Block::Skull("0north".to_owned())
    }
}

pub fn note_block(key: &str) -> Block {
    if note_state(key).is_some() {
        Block::NoteBlock(key.to_owned())
    } else {
        Block::NoteBlock("false0".to_owned())
    }
}

pub fn door(key: &str) -> Option<Block> {
    door_state(key).map(|_| Block::Door(key.to_owned()))
}

pub fn bed(key: &str) -> Option<Block> {
    bed_state(key).map(|_| Block::Bed(key.to_owned()))
}

pub fn banner(key: &str) -> Option<Block> {
    banner_state(key).map(|_| Block::Banner(key.to_owned()))
}

fn block_tag(block: &Block) -> Tag {
    let found = match block {
        Block::Data(identity) => Some(state_of(*identity).clone()),
        Block::Air => Some(legacy_state("minecraft:air", &[])),
        Block::Pumpkin => Some(legacy_state("minecraft:pumpkin", &[])),
        Block::SnowyPodzol => Some(legacy_state(
            "minecraft:podzol",
            &[("snowy", "true".to_owned())],
        )),
        Block::SnowyGrass => Some(legacy_state(
            "minecraft:grass_block",
            &[("snowy", "true".to_owned())],
        )),
        Block::SnowyMycelium => Some(legacy_state(
            "minecraft:mycelium",
            &[("snowy", "true".to_owned())],
        )),
        Block::Upper(name) => Some(legacy_state(name, &[("half", "upper".to_owned())])),
        Block::FlowerPot(key) => FLOWER_POTS
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, id)| legacy_state(id, &[])),
        Block::Skull(key) => skull_state(key),
        Block::Door(key) => door_state(key),
        Block::NoteBlock(key) => note_state(key),
        Block::Bed(key) => bed_state(key),
        Block::Banner(key) => banner_state(key),
    };
    found.unwrap_or_else(|| legacy_state("minecraft:air", &[]))
}

fn skull_state(key: &str) -> Option<Tag> {
    SKULLS.iter().enumerate().find_map(|(index, (name, kind))| {
        let rest = key.strip_prefix(&index.to_string())?;
        if FACINGS.contains(&rest) {
            return Some(legacy_state(
                &format!("minecraft:{name}_wall_{kind}"),
                &[("facing", rest.to_owned())],
            ));
        }
        let rotation: u8 = rest
            .parse()
            .ok()
            .filter(|rotation: &u8| *rotation < 16 && rest == rotation.to_string())?;
        Some(legacy_state(
            &format!("minecraft:{name}_{kind}"),
            &[("rotation", rotation.to_string())],
        ))
    })
}

fn door_state(key: &str) -> Option<Tag> {
    for door in DOORS {
        let Some(rest) = key.strip_prefix(&format!("minecraft:{door}")) else {
            continue;
        };
        for facing in ["east", "north", "south", "west"] {
            for half in ["lower", "upper"] {
                for hinge in ["left", "right"] {
                    for open in ["false", "true"] {
                        for powered in ["false", "true"] {
                            if rest == format!("{facing}{half}{hinge}{open}{powered}") {
                                let properties = [
                                    ("facing", facing),
                                    ("half", half),
                                    ("hinge", hinge),
                                    ("open", open),
                                    ("powered", powered),
                                ]
                                .map(|(key, value)| (key, value.to_owned()));
                                return Some(legacy_state(
                                    &format!("minecraft:{door}"),
                                    &properties,
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

fn note_state(key: &str) -> Option<Tag> {
    let (powered, note) = key
        .strip_prefix("true")
        .map(|note| ("true", note))
        .or_else(|| key.strip_prefix("false").map(|note| ("false", note)))?;
    let value: u8 = note
        .parse()
        .ok()
        .filter(|value: &u8| *value < 26 && note == value.to_string())?;
    Some(legacy_state(
        "minecraft:note_block",
        &[("powered", powered.to_owned()), ("note", value.to_string())],
    ))
}

fn color(id: &str) -> Option<&'static str> {
    let id: i32 = id
        .parse()
        .ok()
        .filter(|value: &i32| id == value.to_string())?;
    PALETTE_DYE_COLORS
        .iter()
        .find(|(color_id, _)| *color_id == id)
        .map(|(_, name)| *name)
}

fn bed_state(key: &str) -> Option<Tag> {
    for facing in ["south", "west", "north", "east"] {
        for (occupied, part) in [("false", "foot"), ("false", "head"), ("true", "head")] {
            let Some(id) = key.strip_prefix(&format!("{facing}{occupied}{part}")) else {
                continue;
            };
            let color = color(id).filter(|color| *color != "red")?;
            let properties = [("facing", facing), ("occupied", occupied), ("part", part)]
                .map(|(key, value)| (key, value.to_owned()));
            return Some(legacy_state(&format!("minecraft:{color}_bed"), &properties));
        }
    }
    None
}

fn banner_state(key: &str) -> Option<Tag> {
    let (head, id) = key.rsplit_once('_')?;
    let banner_id: i32 = id
        .parse()
        .ok()
        .filter(|value: &i32| id == value.to_string())?;
    let color = color(&(15 - banner_id).to_string()).filter(|color| *color != "white")?;
    if FACINGS.contains(&head) {
        return Some(legacy_state(
            &format!("minecraft:{color}_wall_banner"),
            &[("facing", head.to_owned())],
        ));
    }
    let rotation: u8 = head
        .parse()
        .ok()
        .filter(|rotation: &u8| *rotation < 16 && head == rotation.to_string())?;
    Some(legacy_state(
        &format!("minecraft:{color}_banner"),
        &[("rotation", rotation.to_string())],
    ))
}
