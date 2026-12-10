use std::cell::RefCell;

use calcite_ai::brain::behaviors::java_shuffle;
use calcite_random::{LegacyRandom, RandomSource};

thread_local! {
    static SHUFFLE: RefCell<LegacyRandom> = RefCell::new(LegacyRandom::new(clock_seed()));
}

fn clock_seed() -> i64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    nanos as i64
}

pub fn thread_random_between_inclusive(min: i32, max: i32) -> i32 {
    SHUFFLE.with(|random| random.borrow_mut().next_int_between_inclusive(min, max))
}

pub fn collections_shuffle<T>(list: &mut [T]) {
    SHUFFLE.with(|random| java_shuffle(list, &mut random.borrow_mut()));
}
