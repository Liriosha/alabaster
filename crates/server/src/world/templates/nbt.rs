use calcite_data::BlockState;
use calcite_nbt::{Compound, Tag};
use calcite_world::DATA_VERSION;
use calcite_worldgen::template::Decoded;

use super::StructureTemplate;
use crate::log;

const SIZE: &str = "size";
const BLOCKS: &str = "blocks";
const PALETTE: &str = "palette";
const PALETTES: &str = "palettes";
const ENTITIES: &str = "entities";
const POS: &str = "pos";
const BLOCK_POS: &str = "blockPos";
const STATE: &str = "state";
const NBT: &str = "nbt";
const ID: &str = "id";
const PROPERTIES: &str = "properties";
const DATA_VERSION_KEY: &str = "DataVersion";

fn write_state(state: BlockState) -> Tag {
    let block = state.block();
    let mut tag = Compound::new();
    tag.insert(ID.to_owned(), Tag::String(block.name().to_owned()));
    if block.properties().next().is_some() {
        let mut properties = Compound::new();
        for property in block.properties() {
            if let Some(value) = state.value(property) {
                properties.insert(
                    property.name().to_owned(),
                    Tag::String(property.values()[value].to_owned()),
                );
            }
        }
        tag.insert(PROPERTIES.to_owned(), Tag::Compound(properties));
    }
    Tag::Compound(tag)
}

pub fn load(decoded: Decoded) -> StructureTemplate {
    for warning in &decoded.warnings {
        log::warn(warning);
    }
    StructureTemplate {
        size: decoded.size,
        palettes: decoded.palettes,
        entities: decoded.entities,
        author: String::new(),
    }
}

fn int_list(values: [i32; 3]) -> Tag {
    Tag::List(values.into_iter().map(Tag::Int).collect())
}

fn double_list(values: [f64; 3]) -> Tag {
    Tag::List(values.into_iter().map(Tag::Double).collect())
}

struct SimplePalette(Vec<Option<BlockState>>);

impl SimplePalette {
    fn id_for(&mut self, state: BlockState) -> i32 {
        let index = self
            .0
            .iter()
            .position(|known| *known == Some(state))
            .unwrap_or_else(|| {
                self.0.push(Some(state));
                self.0.len() - 1
            });
        index as i32
    }

    fn map(&mut self, state: BlockState, id: i32) {
        let index = id as usize;
        if self.0.len() <= index {
            self.0.resize(index + 1, None);
        }
        self.0[index] = Some(state);
    }

    fn tag(&self) -> Tag {
        Tag::List(
            self.0
                .iter()
                .flatten()
                .map(|state| write_state(*state))
                .collect(),
        )
    }
}

pub fn save(template: &StructureTemplate) -> Compound {
    let mut tag = Compound::new();
    let mut palettes: Vec<SimplePalette> = template
        .palettes
        .iter()
        .map(|_| SimplePalette(Vec::new()))
        .collect();
    let mut blocks = Vec::new();
    if let Some(main) = template.palettes.first() {
        for (index, block) in main.iter().enumerate() {
            let id = palettes[0].id_for(block.state);
            let mut entry = Compound::new();
            entry.insert(POS.to_owned(), int_list(block.pos));
            entry.insert(STATE.to_owned(), Tag::Int(id));
            if let Some(nbt) = &block.nbt {
                entry.insert(NBT.to_owned(), Tag::Compound(nbt.clone()));
            }
            blocks.push(Tag::Compound(entry));
            for (other, palette) in template.palettes.iter().zip(palettes.iter_mut()).skip(1) {
                palette.map(other[index].state, id);
            }
        }
    }
    tag.insert(BLOCKS.to_owned(), Tag::List(blocks));
    match palettes.as_slice() {
        [] => tag.insert(PALETTE.to_owned(), Tag::List(Vec::new())),
        [single] => tag.insert(PALETTE.to_owned(), single.tag()),
        many => tag.insert(
            PALETTES.to_owned(),
            Tag::List(many.iter().map(SimplePalette::tag).collect()),
        ),
    };
    let entities = template
        .entities
        .iter()
        .map(|entity| {
            let mut entry = Compound::new();
            entry.insert(POS.to_owned(), double_list(entity.pos));
            entry.insert(BLOCK_POS.to_owned(), int_list(entity.block_pos));
            entry.insert(NBT.to_owned(), Tag::Compound(entity.nbt.clone()));
            Tag::Compound(entry)
        })
        .collect();
    tag.insert(ENTITIES.to_owned(), Tag::List(entities));
    tag.insert(SIZE.to_owned(), int_list(template.size));
    tag.insert(DATA_VERSION_KEY.to_owned(), Tag::Int(DATA_VERSION));
    tag
}
