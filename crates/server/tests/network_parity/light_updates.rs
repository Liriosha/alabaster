use std::collections::BTreeMap;

use calcite_protocol::Reader;

use super::normalize::hex;

const EMPTY: &str = "empty";

pub type Sections = BTreeMap<(char, usize), String>;

pub fn sections(mut reader: Reader) -> Sections {
    let masks: Vec<Vec<u8>> = (0..4)
        .map(|_| {
            let length = reader.varint().expect("mask length");
            reader
                .bytes(usize::try_from(length).expect("length"))
                .expect("mask")
                .to_vec()
        })
        .collect();
    let mut sections = Sections::new();
    for (layer, mask, empty) in [('s', &masks[0], &masks[2]), ('b', &masks[1], &masks[3])] {
        let count = reader.varint().expect("layer count");
        let mut layers = (0..count).map(|_| {
            let length = reader.varint().expect("layer length");
            hex(reader
                .bytes(usize::try_from(length).expect("length"))
                .expect("layer"))
        });
        for bit in 0..mask.len().max(empty.len()) * 8 {
            if is_set(mask, bit) {
                sections.insert((layer, bit), layers.next().expect("one layer per set bit"));
            } else if is_set(empty, bit) {
                sections.insert((layer, bit), EMPTY.to_owned());
            }
        }
    }
    reader.finish().expect("light update has no extra bytes");
    sections
}

fn is_set(bytes: &[u8], bit: usize) -> bool {
    bytes
        .get(bit / 8)
        .is_some_and(|byte| byte >> (bit % 8) & 1 == 1)
}

pub fn fold(chunk_light: &str, update: &Sections) -> String {
    let mut groups: Vec<BTreeMap<usize, String>> = chunk_light
        .split('|')
        .take(2)
        .map(|group| {
            group
                .split_whitespace()
                .filter_map(|part| {
                    let (bit, data) = part.split_once(':')?;
                    Some((bit.parse().ok()?, data.to_owned()))
                })
                .collect()
        })
        .collect();
    groups.resize_with(2, BTreeMap::new);
    for (&(layer, bit), data) in update {
        let zero = data == EMPTY || data.bytes().all(|byte| byte == b'0');
        let group = usize::from(layer == 'b');
        groups[group].insert(
            bit,
            if zero {
                "zero".to_owned()
            } else {
                data.clone()
            },
        );
    }
    groups
        .iter()
        .map(|group| {
            group
                .iter()
                .map(|(bit, data)| format!("{bit}:{data} "))
                .collect::<String>()
                + "|"
        })
        .collect()
}

pub fn show(sections: &Sections) -> String {
    sections
        .iter()
        .map(|((layer, index), data)| format!(" {layer}{index}={data}"))
        .collect()
}

pub fn parse(shown: &str) -> Sections {
    shown
        .split_whitespace()
        .filter_map(|part| {
            let (key, data) = part.split_once('=')?;
            let mut chars = key.chars();
            let layer = chars.next()?;
            Some(((layer, chars.as_str().parse().ok()?), data.to_owned()))
        })
        .collect()
}
