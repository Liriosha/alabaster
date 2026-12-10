use calcite_nbt::{Accounter, Compound, Tag, read_any_prefix, write_any};
use calcite_protocol::Reader;
use calcite_protocol::{write_utf, write_varint};

const MAX_STRING: usize = 32767;
const IDENTITY_KEYED_MAPS: [&str; 2] = ["attributes", "tracks"];
const ENCHANTMENT_REGISTRY: &str = "minecraft:enchantment";
const ENCHANTMENT_EFFECTS: &str = "effects";
const HASHED_COMPONENT_MAP_SIZE: usize = 8;

fn identity_keyed_maps_sorted(tag: Tag) -> Tag {
    match tag {
        Tag::Compound(compound) => {
            let mut entries: Vec<(String, Tag)> = compound
                .iter()
                .map(|(key, value)| (key.to_owned(), value.clone()))
                .collect();
            let mut sorted = Compound::new();
            for (key, value) in entries.drain(..) {
                let value = match value {
                    Tag::Compound(map) if IDENTITY_KEYED_MAPS.contains(&key.as_str()) => {
                        Tag::Compound(sorted_keys(map))
                    }
                    other => identity_keyed_maps_sorted(other),
                };
                sorted.insert(key, value);
            }
            Tag::Compound(sorted)
        }
        Tag::List(items) => Tag::List(items.into_iter().map(identity_keyed_maps_sorted).collect()),
        other => other,
    }
}

fn sorted_keys(map: Compound) -> Compound {
    let mut entries: Vec<(String, Tag)> = map
        .iter()
        .map(|(key, value)| (key.to_owned(), identity_keyed_maps_sorted(value.clone())))
        .collect();
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    let mut sorted = Compound::new();
    for (key, value) in entries {
        sorted.insert(key, value);
    }
    sorted
}

fn hashed_effects_sorted(tag: Tag) -> Tag {
    let Tag::Compound(mut entry) = tag else {
        return tag;
    };
    if let Some(Tag::Compound(effects)) = entry.get(ENCHANTMENT_EFFECTS)
        && effects.len() >= HASHED_COMPONENT_MAP_SIZE
    {
        let sorted = sorted_keys(effects.clone());
        entry.insert(ENCHANTMENT_EFFECTS.to_owned(), Tag::Compound(sorted));
    }
    Tag::Compound(entry)
}

pub fn registry_data_with_identity_maps_sorted(packet: &[u8]) -> Vec<u8> {
    let mut reader = Reader::new(packet);
    let mut out = Vec::new();
    let id = reader.varint().expect("registry data has an id");
    write_varint(&mut out, id);
    let name = reader
        .utf(MAX_STRING)
        .expect("registry data names its registry");
    write_utf(&mut out, &name, MAX_STRING).expect("short");
    let count = reader.varint().expect("registry data counts its entries");
    write_varint(&mut out, count);
    for _ in 0..count {
        let entry = reader.utf(MAX_STRING).expect("an entry has a name");
        write_utf(&mut out, &entry, MAX_STRING).expect("short");
        let present = reader.bool().expect("an entry says whether it has data");
        out.push(u8::from(present));
        if present {
            let rest = reader.rest();
            let (tag, used) =
                read_any_prefix(rest, &mut Accounter::new(u64::MAX)).expect("entry data is NBT");
            let tag = tag.map(identity_keyed_maps_sorted);
            let tag = if name == ENCHANTMENT_REGISTRY {
                tag.map(hashed_effects_sorted)
            } else {
                tag
            };
            write_any(tag.as_ref(), &mut out);
            reader = Reader::new(&rest[used..]);
        }
    }
    out
}
