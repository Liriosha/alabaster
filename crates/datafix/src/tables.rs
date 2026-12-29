use std::collections::HashMap;
use std::sync::OnceLock;

pub enum RuleValue {
    Boolean,
    InvertedBoolean,
    Integer(i64, i64),
}

include!(concat!(env!("OUT_DIR"), "/flat_tables.rs"));

pub struct Lookup {
    pairs: &'static [(&'static str, &'static str)],
    map: OnceLock<HashMap<&'static str, &'static str>>,
}

impl Lookup {
    pub const fn new(pairs: &'static [(&'static str, &'static str)]) -> Lookup {
        Lookup {
            pairs,
            map: OnceLock::new(),
        }
    }

    pub fn get(&self, key: &str) -> Option<&'static str> {
        self.map
            .get_or_init(|| self.pairs.iter().copied().collect())
            .get(key)
            .copied()
    }
}
