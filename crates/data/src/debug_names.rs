use calcite_java::uuid_hash;
use calcite_random::{LegacyRandom, RandomSource};

use crate::generated::{DEBUG_NAMES_FIRST, DEBUG_NAMES_SECOND};

pub fn debug_entity_name(uuid: u128) -> String {
    let mut random = LegacyRandom::new(i64::from(uuid_hash(uuid) >> 2));
    let first = DEBUG_NAMES_FIRST[random.next_int_bounded(DEBUG_NAMES_FIRST.len() as i32) as usize];
    let second =
        DEBUG_NAMES_SECOND[random.next_int_bounded(DEBUG_NAMES_SECOND.len() as i32) as usize];
    format!("{first}{second}")
}
