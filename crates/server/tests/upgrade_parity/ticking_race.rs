use std::path::Path;

use calcite_nbt::{Compound, Tag};
use calcite_world::ChunkStorage;

use super::forced::Area;
use super::timing::{OVERWORLD_REGIONS, regions};

const LEAVES: &str = "_leaves";
const DISTANCE: &str = "distance";
const MASKED: &str = "masked";
const COOKING_TIMES: &str = "CookingTimes";
const ID: &str = "id";
const PROPERTIES: &str = "properties";
const LEAF_PROPERTIES: [(&str, &str); 3] = [
    (DISTANCE, "7"),
    ("persistent", "false"),
    ("waterlogged", "false"),
];
const SECTION_BLOCKS: usize = 4096;
const MIN_BITS: usize = 4;

pub fn mask(dir: &Path, areas: &[Area], leaves: bool) {
    let folder = dir.join(OVERWORLD_REGIONS);
    let mut storage = ChunkStorage::new(folder.clone());
    for (region_x, region_z) in regions(&folder) {
        for local in 0..1024 {
            let (x, z) = (region_x * 32 + local % 32, region_z * 32 + local / 32);
            if !areas.iter().any(|area| area.is_ticking(x, z)) {
                continue;
            }
            let Ok(Some(mut chunk)) = storage.read(x, z) else {
                continue;
            };
            chunk.remove("block_ticks");
            if let Some(Tag::List(block_entities)) = chunk.get_mut("block_entities") {
                block_entities
                    .iter_mut()
                    .filter_map(compound)
                    .for_each(|block_entity| {
                        block_entity.remove(COOKING_TIMES);
                    });
            }
            if leaves && let Some(Tag::List(sections)) = chunk.get_mut("sections") {
                sections
                    .iter_mut()
                    .filter_map(block_states)
                    .for_each(mask_leaf_distances);
            }
            storage
                .write(x, z, &chunk)
                .expect("the chunk can be written");
        }
    }
    storage.close().expect("the regions close");
}

fn compound(tag: &mut Tag) -> Option<&mut Compound> {
    match tag {
        Tag::Compound(compound) => Some(compound),
        _ => None,
    }
}

fn block_states(section: &mut Tag) -> Option<&mut Compound> {
    match section {
        Tag::Compound(section) => match section.get_mut("block_states") {
            Some(Tag::Compound(states)) => Some(states),
            _ => None,
        },
        _ => None,
    }
}

fn mask_leaf_distances(states: &mut Compound) {
    let Some(palette) = states.list("palette") else {
        return;
    };
    let masked: Vec<Tag> = palette.iter().map(without_distance).collect();
    if masked
        .iter()
        .zip(palette)
        .all(|(masked, entry)| masked.to_string() == entry.to_string())
    {
        return;
    }
    let names: Vec<String> = masked.iter().map(Tag::to_string).collect();
    let indices = unpack(states.long_array("data"), palette.len());
    let mut fresh: Vec<Tag> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    let mut packed = Vec::with_capacity(SECTION_BLOCKS);
    for index in indices {
        let position = seen
            .iter()
            .position(|name| *name == names[index])
            .unwrap_or_else(|| {
                seen.push(&names[index]);
                fresh.push(masked[index].copy());
                fresh.len() - 1
            });
        packed.push(position);
    }
    match fresh.len() {
        1 => {
            states.remove("data");
        }
        len => {
            states.insert("data".to_owned(), Tag::LongArray(pack(&packed, len)));
        }
    }
    states.insert("palette".to_owned(), Tag::List(fresh));
}

fn without_distance(entry: &Tag) -> Tag {
    let (name, properties) = match entry {
        Tag::String(name) => (name.as_str(), None),
        Tag::Compound(state) => match (
            state.string(ID).or_else(|| state.string("")),
            state.compound(PROPERTIES),
        ) {
            (Some(name), properties) => (name, properties),
            _ => return entry.copy(),
        },
        _ => return entry.copy(),
    };
    if !name.ends_with(LEAVES) {
        return entry.copy();
    }
    let mut masked = Compound::new();
    for (key, default) in LEAF_PROPERTIES {
        let value = properties
            .and_then(|properties| properties.string(key))
            .unwrap_or(default);
        masked.insert(
            key.to_owned(),
            Tag::String(if key == DISTANCE { MASKED } else { value }.to_owned()),
        );
    }
    let mut state = Compound::new();
    state.insert(ID.to_owned(), Tag::String(name.to_owned()));
    state.insert(PROPERTIES.to_owned(), Tag::Compound(masked));
    Tag::Compound(state)
}

fn bits(len: usize) -> usize {
    ((usize::BITS - (len - 1).leading_zeros()) as usize).max(MIN_BITS)
}

fn unpack(data: Option<&[i64]>, len: usize) -> Vec<usize> {
    let Some(data) = data else {
        return vec![0; SECTION_BLOCKS];
    };
    let bits = bits(len);
    let per_long = 64 / bits;
    let mask = (1u64 << bits) - 1;
    (0..SECTION_BLOCKS)
        .map(|index| ((data[index / per_long] as u64 >> (index % per_long * bits)) & mask) as usize)
        .collect()
}

fn pack(indices: &[usize], len: usize) -> Vec<i64> {
    let bits = bits(len);
    let per_long = 64 / bits;
    let mut data = vec![0u64; SECTION_BLOCKS.div_ceil(per_long)];
    for (index, &value) in indices.iter().enumerate() {
        data[index / per_long] |= (value as u64) << (index % per_long * bits);
    }
    data.into_iter().map(|long| long as i64).collect()
}
