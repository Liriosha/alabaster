use std::ops::Deref;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TagSet {
    names: Vec<String>,
    summary: u64,
}

fn bit(tag: &str) -> u64 {
    let bytes = tag.as_bytes();
    let first = bytes.first().map_or(0, |&byte| u64::from(byte));
    let last = bytes.last().map_or(0, |&byte| u64::from(byte));
    1 << ((bytes.len() as u64)
        .wrapping_mul(31)
        .wrapping_add(first * 7)
        .wrapping_add(last)
        & 63)
}

fn summary_of(names: &[String]) -> u64 {
    names.iter().fold(0, |summary, name| summary | bit(name))
}

impl TagSet {
    pub fn new(names: Vec<String>) -> TagSet {
        let summary = summary_of(&names);
        TagSet { names, summary }
    }

    pub fn contains(&self, tag: &str) -> bool {
        self.summary & bit(tag) != 0 && self.names.iter().any(|name| name == tag)
    }

    pub fn push(&mut self, tag: String) {
        self.summary |= bit(&tag);
        self.names.push(tag);
    }

    pub fn remove(&mut self, tag: &str) -> bool {
        if self.summary & bit(tag) == 0 {
            return false;
        }
        let before = self.names.len();
        self.names.retain(|name| name != tag);
        if self.names.len() == before {
            return false;
        }
        self.summary = summary_of(&self.names);
        true
    }
}

impl Deref for TagSet {
    type Target = [String];

    fn deref(&self) -> &[String] {
        &self.names
    }
}
