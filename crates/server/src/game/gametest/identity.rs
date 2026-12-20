use std::collections::HashMap;

use calcite_random::{LegacyRandom, RandomSource, unique_seed};

use super::environments::EnvironmentRef;

const FIRST_CAPACITY: usize = 16;
const IDENTITY_BITS: i32 = 0x7FFF_FFFF;

pub struct IdentityHashes {
    random: LegacyRandom,
    known: HashMap<String, i32>,
}

impl Default for IdentityHashes {
    fn default() -> IdentityHashes {
        IdentityHashes {
            random: LegacyRandom::new(unique_seed()),
            known: HashMap::new(),
        }
    }
}

impl IdentityHashes {
    fn of(&mut self, key: String) -> i32 {
        if let Some(&hash) = self.known.get(&key) {
            return hash;
        }
        let hash = loop {
            let hash = self.random.next_int() & IDENTITY_BITS;
            if hash != 0 {
                break hash;
            }
        };
        self.known.insert(key, hash);
        hash
    }

    pub fn batch_key(&mut self, environment: &EnvironmentRef, level: usize) -> i32 {
        let environment = match environment {
            EnvironmentRef::Named(id) => self.of(format!("environment {id}")),
            EnvironmentRef::Inline(definition) => self.of(format!("inline {definition:?}")),
        };
        environment
            .wrapping_mul(31)
            .wrapping_add(self.of(format!("dimension {level}")))
    }

    pub fn test(&mut self, id: &str) -> i32 {
        self.of(format!("test {id}"))
    }
}

pub fn hash_map_order<T>(entries: Vec<(i32, T)>) -> Vec<T> {
    let mut capacity = FIRST_CAPACITY;
    while entries.len() * 4 > capacity * 3 {
        capacity *= 2;
    }
    let mut placed: Vec<(usize, usize, T)> = entries
        .into_iter()
        .enumerate()
        .map(|(inserted, (hash, entry))| {
            (
                ((hash ^ ((hash as u32) >> 16) as i32) as u32 as usize) & (capacity - 1),
                inserted,
                entry,
            )
        })
        .collect();
    placed.sort_by_key(|&(bucket, inserted, _)| (bucket, inserted));
    placed.into_iter().map(|(_, _, entry)| entry).collect()
}
