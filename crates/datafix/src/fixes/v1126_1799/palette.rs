use std::collections::HashMap;

use calcite_nbt::{Compound, Tag};

use super::block_states::identity;
use super::packed::{PackedBits, ceil_log2};
use super::palette_blocks::{
    Block, State, banner, bed, door, flower_pot, is_fix, is_virtual, note_block, skull,
};
use crate::tag::{get, list_of, number_bool, number_byte, number_int, remove, set, stream, text};

const FILTER_ME: &str = "%%FILTER_ME%%";
const UPPER_HALVES: [&str; 6] = [
    "minecraft:sunflower",
    "minecraft:lilac",
    "minecraft:tall_grass",
    "minecraft:large_fern",
    "minecraft:rose_bush",
    "minecraft:peony",
];

pub fn fix(chunk: &mut Tag) {
    let Some(level) = get(chunk, "Level") else {
        return;
    };
    if get(level, "Sections").and_then(stream).is_none() {
        return;
    }
    let upgraded = UpgradeChunk::new(level).write();
    set(chunk, "Level", upgraded);
}

fn name(state: &Tag) -> &str {
    text(get(state, "Name")).unwrap_or("")
}

fn property<'a>(state: &'a Tag, key: &str) -> &'a str {
    text(get(state, "Properties").and_then(|properties| get(properties, key))).unwrap_or("")
}

pub fn byte_buffer(tag: Option<&Tag>) -> Option<Vec<i8>> {
    match tag? {
        Tag::ByteArray(bytes) => Some(bytes.clone()),
        other => {
            let items = stream(other)?;
            items.iter().all(crate::tag::is_number).then(|| {
                items
                    .iter()
                    .map(|item| number_byte(Some(item), 0))
                    .collect()
            })
        }
    }
}

fn nibble(data: &[i8], x: usize, y: usize, z: usize) -> i32 {
    let index = y << 8 | z << 4 | x;
    let byte = i32::from(data[index >> 1]);
    if index & 1 == 0 {
        byte & 15
    } else {
        byte >> 4 & 15
    }
}

fn layer(section: &Tag, key: &str) -> Vec<i8> {
    byte_buffer(get(section, key))
        .filter(|bytes| bytes.len() == 2048)
        .unwrap_or_else(|| vec![0; 2048])
}

pub fn side_mask(west: bool, east: bool, north: bool, south: bool) -> i32 {
    if north {
        if east {
            2
        } else if west {
            128
        } else {
            1
        }
    } else if south {
        if west {
            32
        } else if east {
            8
        } else {
            16
        }
    } else if east {
        4
    } else if west {
        64
    } else {
        0
    }
}

struct Section {
    states: Vec<State>,
    ids: HashMap<Block, usize>,
    list: Vec<Tag>,
    section: Tag,
    has_data: bool,
    to_fix: Vec<(i32, Vec<i32>)>,
    update: Vec<i32>,
    y: i32,
    buffer: Vec<usize>,
}

impl Section {
    fn new(section: Tag) -> Section {
        let y = number_int(get(&section, "Y"), 0);
        let has_data = get(&section, "Blocks").is_some();
        Section {
            states: Vec::new(),
            ids: HashMap::new(),
            list: Vec::new(),
            section,
            has_data,
            to_fix: Vec::new(),
            update: Vec::new(),
            y,
            buffer: vec![0; 4096],
        }
    }

    fn block(&self, pos: i32) -> Tag {
        match usize::try_from(pos)
            .ok()
            .filter(|&pos| pos <= 4095)
            .and_then(|pos| self.states.get(self.buffer[pos]))
        {
            Some(state) => state.tag.clone(),
            None => State::new(Block::Air).tag,
        }
    }

    fn set_block(&mut self, index: usize, block: Block) {
        let id = match self.ids.get(&block) {
            Some(&id) => id,
            None => {
                let state = State::new(block.clone());
                self.list.push(if name(&state.tag) == FILTER_ME {
                    State::new(Block::Air).tag
                } else {
                    state.tag.clone()
                });
                self.states.push(state);
                self.ids.insert(block, self.states.len() - 1);
                self.states.len() - 1
            }
        };
        self.buffer[index] = id;
    }

    fn upgrade(&mut self, mut sides: i32) -> i32 {
        if !self.has_data {
            return sides;
        }
        let blocks = byte_buffer(get(&self.section, "Blocks")).unwrap_or_default();
        let data = layer(&self.section, "Data");
        let add = layer(&self.section, "Add");
        self.set_block(0, Block::Air);
        for index in 0..4096 {
            let (x, y, z) = (index & 15, index >> 8 & 15, index >> 4 & 15);
            let byte = blocks.get(index).map_or(0, |&byte| i32::from(byte) & 255);
            let id = nibble(&add, x, y, z) << 12 | byte << 4 | nibble(&data, x, y, z);
            if is_fix(id >> 4) {
                self.add_fix(id >> 4, index as i32);
            }
            if is_virtual(id >> 4) {
                let side = side_mask(x == 0, x == 15, z == 0, z == 15);
                if side == 0 {
                    self.update.push(index as i32);
                } else {
                    sides |= side;
                }
            }
            self.set_block(index, Block::Data(identity(id)));
        }
        sides
    }

    fn add_fix(&mut self, block: i32, position: i32) {
        match self.to_fix.iter_mut().find(|(id, _)| *id == block) {
            Some((_, positions)) => positions.push(position),
            None => self.to_fix.push((block, vec![position])),
        }
    }

    fn write(mut self) -> Tag {
        if !self.has_data {
            return self.section;
        }
        set(
            &mut self.section,
            "Palette",
            Tag::List(std::mem::take(&mut self.list)),
        );
        let bits = ceil_log2(self.states.len()).max(4);
        let mut storage = PackedBits::new(bits, 4096);
        for (index, &id) in self.buffer.iter().enumerate() {
            storage.set(index, id as u64);
        }
        set(
            &mut self.section,
            "BlockStates",
            Tag::LongArray(storage.into_raw()),
        );
        for key in ["Blocks", "Data", "Add"] {
            remove(&mut self.section, key);
        }
        self.section
    }
}

struct UpgradeChunk {
    sides: i32,
    sections: Vec<Option<Section>>,
    level: Tag,
    block_entities: Vec<(i32, Tag)>,
}

impl UpgradeChunk {
    fn new(level: &Tag) -> UpgradeChunk {
        let chunk_x = number_int(get(level, "xPos"), 0) << 4;
        let chunk_z = number_int(get(level, "zPos"), 0) << 4;
        let mut block_entities: Vec<(i32, Tag)> = Vec::new();
        for entity in list_of(get(level, "TileEntities")) {
            let x = number_int(get(&entity, "x"), 0).wrapping_sub(chunk_x) & 15;
            let y = number_int(get(&entity, "y"), 0);
            let z = number_int(get(&entity, "z"), 0).wrapping_sub(chunk_z) & 15;
            let key = y << 8 | z << 4 | x;
            match block_entities.iter_mut().find(|(at, _)| *at == key) {
                Some((_, old)) => *old = entity,
                None => block_entities.push((key, entity)),
            }
        }
        let converted = number_bool(get(level, "convertedFromAlphaFormat"), false);
        let mut chunk = UpgradeChunk {
            sides: 0,
            sections: (0..16).map(|_| None).collect(),
            level: level.clone(),
            block_entities,
        };
        for section in list_of(get(level, "Sections")) {
            let mut section = Section::new(section);
            chunk.sides = section.upgrade(chunk.sides);
            if let Some(slot) = usize::try_from(section.y)
                .ok()
                .and_then(|y| chunk.sections.get_mut(y))
            {
                *slot = Some(section);
            }
        }
        for y in 0..16 {
            let fixes = chunk.sections[y]
                .as_ref()
                .map(|section| section.to_fix.clone())
                .unwrap_or_default();
            for (block, positions) in fixes {
                let dy = (y as i32) << 12;
                for pos in positions {
                    chunk.fix_block(block, pos | dy, converted);
                }
            }
        }
        chunk
    }

    fn fix_block(&mut self, block: i32, pos: i32, converted: bool) {
        match block {
            2 => self.snowy(pos, "minecraft:grass_block", Block::SnowyGrass),
            3 => self.snowy(pos, "minecraft:podzol", Block::SnowyPodzol),
            110 => self.snowy(pos, "minecraft:mycelium", Block::SnowyMycelium),
            25 => {
                if let Some(entity) = self.remove_block_entity(pos) {
                    let note = number_int(get(&entity, "note"), 0).clamp(0, 24);
                    let key = format!("{}{note}", number_bool(get(&entity, "powered"), false));
                    self.set_block(pos, note_block(&key));
                }
            }
            26 => {
                if let Some(entity) = self.block_entity(pos) {
                    let color = number_int(get(entity, "color"), 0);
                    let state = self.block(pos);
                    if color != 14 && (0..16).contains(&color) {
                        let key = format!(
                            "{}{}{}{color}",
                            property(&state, "facing"),
                            property(&state, "occupied"),
                            property(&state, "part")
                        );
                        if let Some(bed) = bed(&key) {
                            self.set_block(pos, bed);
                        }
                    }
                }
            }
            64 | 71 | 193..=197 => self.door(pos, converted),
            86 => {
                if name(&self.block(pos)) == "minecraft:carved_pumpkin" {
                    let below = self.block(vertical(pos, -1));
                    if matches!(name(&below), "minecraft:grass_block" | "minecraft:dirt") {
                        self.set_block(pos, Block::Pumpkin);
                    }
                }
            }
            140 => {
                if let Some(entity) = self.remove_block_entity(pos) {
                    let key = format!(
                        "{}{}",
                        text(get(&entity, "Item")).unwrap_or(""),
                        number_int(get(&entity, "Data"), 0)
                    );
                    self.set_block(pos, flower_pot(&key));
                }
            }
            144 => {
                if let Some(entity) = self.block_entity(pos) {
                    let kind = number_int(get(entity, "SkullType"), 0).to_string();
                    let facing = property(&self.block(pos), "facing").to_owned();
                    let key = if facing != "up" && facing != "down" {
                        format!("{kind}{facing}")
                    } else {
                        format!("{kind}{}", number_int(get(entity, "Rot"), 0))
                    };
                    self.set_block(pos, skull(&key));
                }
            }
            175 => {
                if property(&self.block(pos), "half") == "upper" {
                    let below = self.block(vertical(pos, -1));
                    if let Some(upper) = UPPER_HALVES.iter().find(|upper| **upper == name(&below)) {
                        self.set_block(pos, Block::Upper(upper));
                    }
                }
            }
            176 | 177 => {
                if let Some(entity) = self.block_entity(pos) {
                    let color = number_int(get(entity, "Base"), 0);
                    let state = self.block(pos);
                    if color != 15 && (0..16).contains(&color) {
                        let key = format!(
                            "{}_{color}",
                            property(&state, if block == 176 { "rotation" } else { "facing" })
                        );
                        if let Some(banner) = banner(&key) {
                            self.set_block(pos, banner);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn snowy(&mut self, pos: i32, block: &str, snowy: Block) {
        if name(&self.block(pos)) == block {
            let above = self.block(vertical(pos, 1));
            if matches!(name(&above), "minecraft:snow" | "minecraft:snow_layer") {
                self.set_block(pos, snowy);
            }
        }
    }

    fn door(&mut self, pos: i32, converted: bool) {
        let lower = self.block(pos);
        if !name(&lower).ends_with("_door") || property(&lower, "half") != "lower" {
            return;
        }
        let above = vertical(pos, 1);
        let upper = self.block(above);
        let door_name = name(&lower);
        if door_name != name(&upper) {
            return;
        }
        let facing = property(&lower, "facing");
        let open = property(&lower, "open");
        let hinge = if converted {
            "left"
        } else {
            property(&upper, "hinge")
        };
        let powered = if converted {
            "false"
        } else {
            property(&upper, "powered")
        };
        let lower_key = format!("{door_name}{facing}lower{hinge}{open}{powered}");
        let upper_key = format!("{door_name}{facing}upper{hinge}{open}{powered}");
        if let Some(block) = door(&lower_key) {
            self.set_block(pos, block);
        }
        if let Some(block) = door(&upper_key) {
            self.set_block(above, block);
        }
    }

    fn block_entity(&self, pos: i32) -> Option<&Tag> {
        self.block_entities
            .iter()
            .find(|(at, _)| *at == pos)
            .map(|(_, entity)| entity)
    }

    fn remove_block_entity(&mut self, pos: i32) -> Option<Tag> {
        let index = self.block_entities.iter().position(|(at, _)| *at == pos)?;
        Some(self.block_entities.remove(index).1)
    }

    fn section(&self, pos: i32) -> Option<&Section> {
        self.sections
            .get((pos >> 12) as usize)
            .and_then(Option::as_ref)
    }

    fn block(&self, pos: i32) -> Tag {
        match self.section(pos).filter(|_| (0..=65535).contains(&pos)) {
            Some(section) => section.block(pos & 4095),
            None => State::new(Block::Air).tag,
        }
    }

    fn set_block(&mut self, pos: i32, block: Block) {
        if (0..=65535).contains(&pos)
            && let Some(Some(section)) = self.sections.get_mut((pos >> 12) as usize)
        {
            section.set_block((pos & 4095) as usize, block);
        }
    }

    fn write(self) -> Tag {
        let mut level = self.level;
        if self.block_entities.is_empty() {
            remove(&mut level, "TileEntities");
        } else {
            set(
                &mut level,
                "TileEntities",
                Tag::List(
                    self.block_entities
                        .into_iter()
                        .map(|(_, entity)| entity)
                        .collect(),
                ),
            );
        }
        let mut indices = Compound::new();
        let mut sections = Vec::new();
        for section in self.sections.into_iter().flatten() {
            indices.insert(section.y.to_string(), Tag::IntArray(section.update.clone()));
            sections.push(section.write());
        }
        let mut upgrade = Compound::new();
        upgrade.insert("Sides".to_owned(), Tag::Byte(self.sides as i8));
        upgrade.insert("Indices".to_owned(), Tag::Compound(indices));
        set(&mut level, "UpgradeData", Tag::Compound(upgrade));
        set(&mut level, "Sections", Tag::List(sections));
        level
    }
}

fn vertical(pos: i32, step: i32) -> i32 {
    let y = (pos >> 8) + step;
    if (0..=255).contains(&y) {
        pos & 0xFF | y << 8
    } else {
        -1
    }
}
