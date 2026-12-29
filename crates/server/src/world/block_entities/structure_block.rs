use calcite_data::identifier;
use calcite_nbt::{Compound, Tag};

use super::{bool_or, int_or};

pub const ROTATIONS: [&str; 4] = [
    "NONE",
    "CLOCKWISE_90",
    "CLOCKWISE_180",
    "COUNTERCLOCKWISE_90",
];
pub const MIRRORS: [&str; 3] = ["NONE", "LEFT_RIGHT", "FRONT_BACK"];
pub const MODES: [&str; 4] = ["SAVE", "LOAD", "CORNER", "DATA"];
const DEFAULT_MODE: &str = "DATA";
const MAX_OFFSET: i32 = 48;
const MAX_SIZE: i32 = 48;
const DEFAULT_POS: [i32; 3] = [0, 1, 0];
const POS_KEYS: [&str; 3] = ["posX", "posY", "posZ"];
const SIZE_KEYS: [&str; 3] = ["sizeX", "sizeY", "sizeZ"];

#[derive(Clone, Debug, PartialEq)]
pub struct StructureBlock {
    pub name: Option<String>,
    pub author: String,
    pub metadata: String,
    pub offset: [i32; 3],
    pub size: [i32; 3],
    pub rotation: &'static str,
    pub mirror: &'static str,
    pub mode: &'static str,
    pub ignore_entities: bool,
    pub strict: bool,
    pub powered: bool,
    pub show_air: bool,
    pub show_bounding_box: bool,
    pub integrity: f32,
    pub seed: i64,
}

pub fn structure_mode(state_mode: &str) -> &'static str {
    MODES
        .iter()
        .find(|mode| mode.eq_ignore_ascii_case(state_mode))
        .copied()
        .unwrap_or(DEFAULT_MODE)
}

fn text(tag: &Compound, key: &str) -> String {
    match tag.get(key) {
        Some(Tag::String(text)) => text.clone(),
        _ => String::new(),
    }
}

fn named(tag: &Compound, key: &str, names: &[&'static str], default: &'static str) -> &'static str {
    match tag.get(key) {
        Some(Tag::String(text)) => names
            .iter()
            .find(|name| **name == text.as_str())
            .copied()
            .unwrap_or(default),
        _ => default,
    }
}

impl StructureBlock {
    pub fn new(mode: &'static str) -> StructureBlock {
        StructureBlock {
            name: None,
            author: String::new(),
            metadata: String::new(),
            offset: DEFAULT_POS,
            size: [0; 3],
            rotation: ROTATIONS[0],
            mirror: MIRRORS[0],
            mode,
            ignore_entities: true,
            strict: false,
            powered: false,
            show_air: false,
            show_bounding_box: true,
            integrity: 1.0,
            seed: 0,
        }
    }

    pub fn load(tag: &Compound) -> StructureBlock {
        let name = text(tag, "name");
        StructureBlock {
            name: if name.is_empty() {
                None
            } else {
                identifier::parse(&name)
            },
            author: text(tag, "author"),
            metadata: text(tag, "metadata"),
            offset: [0, 1, 2].map(|axis| {
                int_or(tag, POS_KEYS[axis], DEFAULT_POS[axis]).clamp(-MAX_OFFSET, MAX_OFFSET)
            }),
            size: SIZE_KEYS.map(|key| int_or(tag, key, 0).clamp(0, MAX_SIZE)),
            rotation: named(tag, "rotation", &ROTATIONS, ROTATIONS[0]),
            mirror: named(tag, "mirror", &MIRRORS, MIRRORS[0]),
            mode: named(tag, "mode", &MODES, DEFAULT_MODE),
            ignore_entities: bool_or(tag, "ignoreEntities", true),
            strict: bool_or(tag, "strict", false),
            powered: bool_or(tag, "powered", false),
            show_air: bool_or(tag, "showair", false),
            show_bounding_box: bool_or(tag, "showboundingbox", true),
            integrity: tag
                .get("integrity")
                .and_then(Tag::float_value)
                .unwrap_or(1.0),
            seed: tag.get("seed").and_then(Tag::long_value).unwrap_or(0),
        }
    }

    pub fn save(&self, tag: &mut Compound) {
        tag.insert(
            "name".to_owned(),
            Tag::String(self.name.clone().unwrap_or_default()),
        );
        tag.insert("author".to_owned(), Tag::String(self.author.clone()));
        tag.insert("metadata".to_owned(), Tag::String(self.metadata.clone()));
        for (key, value) in POS_KEYS
            .iter()
            .zip(self.offset)
            .chain(SIZE_KEYS.iter().zip(self.size))
        {
            tag.insert((*key).to_owned(), Tag::Int(value));
        }
        tag.insert("rotation".to_owned(), Tag::String(self.rotation.to_owned()));
        tag.insert("mirror".to_owned(), Tag::String(self.mirror.to_owned()));
        tag.insert("mode".to_owned(), Tag::String(self.mode.to_owned()));
        tag.insert(
            "ignoreEntities".to_owned(),
            Tag::Byte(i8::from(self.ignore_entities)),
        );
        tag.insert("strict".to_owned(), Tag::Byte(i8::from(self.strict)));
        tag.insert("powered".to_owned(), Tag::Byte(i8::from(self.powered)));
        tag.insert("showair".to_owned(), Tag::Byte(i8::from(self.show_air)));
        tag.insert(
            "showboundingbox".to_owned(),
            Tag::Byte(i8::from(self.show_bounding_box)),
        );
        tag.insert("integrity".to_owned(), Tag::Float(self.integrity));
        tag.insert("seed".to_owned(), Tag::Long(self.seed));
    }
}
