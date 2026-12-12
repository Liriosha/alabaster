use std::collections::{HashMap, HashSet};

use calcite_java::OpenHashMap;
use calcite_nbt::{Compound, Tag};

use super::packed::{PackedBits, PaletteSection};
use super::palette::side_mask;
use crate::fix::Cx;
use crate::layout::Ty;
use crate::read::typed;
use crate::tables::{LEAVES, LOGS};
use crate::tag::{get, get_mut, number_byte, number_int, set, string, text};

const DIRECTIONS: [[i32; 3]; 6] = [
    [-1, 0, 0],
    [1, 0, 0],
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
];

fn index(x: i32, y: i32, z: i32) -> i32 {
    y << 8 | z << 4 | x
}

fn leaf_kind(name: &str) -> Option<i32> {
    LEAVES
        .iter()
        .find(|(leaf, _)| *leaf == name)
        .map(|(_, kind)| *kind)
}

fn state_id(name: &str, persistent: bool, distance: i32) -> i32 {
    leaf_kind(name).unwrap_or(0) << 5 | if persistent { 16 } else { 0 } | distance
}

fn property<'a>(state: &'a Tag, key: &str) -> &'a str {
    text(get(state, "Properties").and_then(|properties| get(properties, key))).unwrap_or("")
}

fn leaf_tag(name: &str, persistent: bool, distance: i32) -> Tag {
    let mut properties = Compound::new();
    properties.insert(
        "persistent".to_owned(),
        string(if persistent { "true" } else { "false" }),
    );
    properties.insert("distance".to_owned(), Tag::String(distance.to_string()));
    let mut tag = Compound::new();
    tag.insert("Properties".to_owned(), Tag::Compound(properties));
    tag.insert("Name".to_owned(), string(name));
    Tag::Compound(tag)
}

struct LeavesSection {
    section: PaletteSection,
    leaves: HashSet<usize>,
    logs: HashSet<usize>,
    state_ids: HashMap<i32, usize>,
}

impl LeavesSection {
    fn read(tag: &Tag) -> LeavesSection {
        let mut leaves = HashSet::new();
        let mut logs = HashSet::new();
        let mut state_ids = HashMap::new();
        let section = PaletteSection::read(tag, |palette| {
            for (i, state) in palette.iter_mut().enumerate() {
                let name = text(get(state, "Name")).unwrap_or("").to_owned();
                if leaf_kind(&name).is_some() {
                    let persistent = property(state, "decayable") == "false";
                    leaves.insert(i);
                    state_ids.insert(state_id(&name, persistent, 7), i);
                    *state = leaf_tag(&name, persistent, 7);
                }
                if LOGS.contains(&name.as_str()) {
                    logs.insert(i);
                }
            }
            leaves.is_empty() && logs.is_empty()
        });
        LeavesSection {
            section,
            leaves,
            logs,
            state_ids,
        }
    }

    fn distance(&self, block: usize) -> i32 {
        if self.logs.contains(&block) {
            0
        } else {
            property(&self.section.palette[block], "distance")
                .parse()
                .unwrap_or(0)
        }
    }

    fn set_distance(&mut self, pos: usize, block: usize, distance: i32) {
        let base = &self.section.palette[block];
        let name = text(get(base, "Name")).unwrap_or("").to_owned();
        let persistent = property(base, "persistent") == "true";
        let state = state_id(&name, persistent, distance);
        let id = match self.state_ids.get(&state) {
            Some(&id) => id,
            None => {
                let id = self.section.palette.len();
                self.leaves.insert(id);
                self.state_ids.insert(state, id);
                self.section
                    .palette
                    .push(leaf_tag(&name, persistent, distance));
                id
            }
        };
        let Some(storage) = self.section.storage.as_mut() else {
            return;
        };
        if 1 << storage.bits() <= id {
            let mut grown = PackedBits::new(storage.bits() + 1, 4096);
            for i in 0..4096 {
                grown.set(i, storage.get(i) as u64);
            }
            *storage = grown;
        }
        storage.set(pos, id as u64);
    }
}

pub fn leaves(cx: &mut Cx) {
    cx.each(Ty::Chunk, |chunk| {
        let Some(level) = get_mut(chunk, "Level") else {
            return;
        };
        let sides = match get_mut(level, "Sections") {
            Some(Tag::List(sections)) => fix_sections(sections),
            _ => 0,
        };
        if sides != 0 {
            let mut upgrade = get(level, "UpgradeData")
                .cloned()
                .unwrap_or_else(|| Tag::Compound(Compound::new()));
            let old = number_byte(get(&upgrade, "Sides"), 0);
            set(&mut upgrade, "Sides", Tag::Byte(old | sides as i8));
            set(level, "UpgradeData", upgrade);
        }
    });
}

fn fix_sections(sections: &mut [Tag]) -> i32 {
    let mut by_y: OpenHashMap<i32, LeavesSection> =
        OpenHashMap::with_expected(sections.len(), 0.75);
    by_y.try_capacity(sections.len());
    let mut read: Vec<LeavesSection> = sections.iter().map(LeavesSection::read).collect();
    read.sort_by_key(|section| section.section.y);
    for section in read {
        by_y.insert(section.section.y, section);
    }
    if by_y.values().all(|section| section.section.skippable()) {
        return 0;
    }
    let mut sides = 0;
    let mut queue: Vec<OpenHashMap<i32, ()>> = (0..7).map(|_| OpenHashMap::default()).collect();
    for section in by_y.values() {
        if section.section.skippable() {
            continue;
        }
        for i in 0..4096 {
            let block = section.section.block(i);
            if section.logs.contains(&block) {
                queue[0].insert(section.section.y << 12 | i as i32, ());
            } else if section.leaves.contains(&block) {
                let (x, z) = (i & 15, i >> 4 & 15);
                sides |= side_mask(x == 0, x == 15, z == 0, z == 15);
            }
        }
    }
    for distance in 1..7 {
        let current: Vec<i32> = queue[distance - 1].keys().copied().collect();
        for pos in current {
            let (x, y, z) = (pos & 15, pos >> 8 & 0xFF, pos >> 4 & 15);
            for [dx, dy, dz] in DIRECTIONS {
                let (nx, ny, nz) = (x + dx, y + dy, z + dz);
                if !(0..=15).contains(&nx) || !(0..=15).contains(&nz) || !(0..=255).contains(&ny) {
                    continue;
                }
                let Some(section) = by_y
                    .get_mut(&(ny >> 4))
                    .filter(|section| !section.section.skippable())
                else {
                    continue;
                };
                let at = index(nx, ny & 15, nz) as usize;
                let block = section.section.block(at);
                if section.leaves.contains(&block) && section.distance(block) > distance as i32 {
                    section.set_distance(at, block, distance as i32);
                    queue[distance].insert(index(nx, ny, nz), ());
                }
            }
        }
    }
    for tag in sections.iter_mut() {
        let y = number_int(get(tag, "Y"), 0);
        if let Some(section) = by_y.remove(&y) {
            section.section.write(tag);
        }
    }
    sides
}

pub fn trapped_chests(cx: &mut Cx) {
    let input = cx.input();
    cx.each(Ty::Chunk, |chunk| {
        let Some(level) = get_mut(chunk, "Level") else {
            return;
        };
        let Some(Tag::List(sections)) = get(level, "Sections") else {
            return;
        };
        let mut chests: HashSet<i32> = HashSet::new();
        for tag in sections {
            let mut ids = HashSet::new();
            let section = PaletteSection::read(tag, |palette| {
                ids.extend(
                    palette
                        .iter()
                        .enumerate()
                        .filter(|(_, state)| {
                            text(get(state, "Name")) == Some("minecraft:trapped_chest")
                        })
                        .map(|(i, _)| i),
                );
                ids.is_empty()
            });
            if !section.skippable() {
                for i in 0..4096 {
                    if ids.contains(&section.block(i)) {
                        chests.insert(section.y << 12 | i as i32);
                    }
                }
            }
        }
        let chunk_x = number_int(get(level, "xPos"), 0);
        let chunk_z = number_int(get(level, "zPos"), 0);
        let Some(Tag::List(block_entities)) = get_mut(level, "TileEntities") else {
            return;
        };
        for block_entity in block_entities
            .iter_mut()
            .filter(|block_entity| typed(input, Ty::BlockEntity, block_entity))
        {
            let x = number_int(get(block_entity, "x"), 0).wrapping_sub(chunk_x << 4);
            let y = number_int(get(block_entity, "y"), 0);
            let z = number_int(get(block_entity, "z"), 0).wrapping_sub(chunk_z << 4);
            if chests.contains(&index(x, y, z)) {
                set(block_entity, "id", string("minecraft:trapped_chest"));
            }
        }
    });
}
