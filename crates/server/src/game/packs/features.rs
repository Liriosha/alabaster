use calcite_java::{hash_map_order, identifier_hash};

use super::config::PACKS;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Features(u64);

impl Features {
    pub fn from_names<'a>(names: impl IntoIterator<Item = &'a str>) -> (Features, Vec<String>) {
        let mut bits = 0;
        let mut unknown = Vec::new();
        for name in names {
            match PACKS.feature_flags.iter().position(|flag| flag == name) {
                Some(index) => bits |= 1 << index,
                None => {
                    if !unknown.iter().any(|known| known == name) {
                        unknown.push(name.to_owned());
                    }
                }
            }
        }
        (Features(bits), unknown)
    }

    pub fn defaults() -> Features {
        Features::from_names(PACKS.default_features.iter().map(String::as_str)).0
    }

    pub fn all() -> Features {
        Features::from_names(PACKS.feature_flags.iter().map(String::as_str)).0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn is_subset_of(self, other: Features) -> bool {
        self.0 & other.0 == self.0
    }

    pub fn join(self, other: Features) -> Features {
        Features(self.0 | other.0)
    }

    pub fn without(self, other: Features) -> Features {
        Features(self.0 & !other.0)
    }

    pub fn intersects(self, other: Features) -> bool {
        self.0 & other.0 != 0
    }

    pub fn names(self) -> Vec<&'static str> {
        PACKS
            .feature_flags
            .iter()
            .enumerate()
            .filter(|(index, _)| self.0 & (1 << index) != 0)
            .map(|(_, name)| name.as_str())
            .collect()
    }

    pub fn missing(allowed: Features, requested: Features) -> String {
        hash_set_order(&requested.names())
            .into_iter()
            .filter(|name| !allowed.names().contains(name))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

pub fn hash_set_order<'a>(names: &[&'a str]) -> Vec<&'a str> {
    let hashes: Vec<i32> = names.iter().map(|name| identifier_hash(name)).collect();
    hash_map_order(&hashes)
        .into_iter()
        .map(|index| names[index])
        .collect()
}
