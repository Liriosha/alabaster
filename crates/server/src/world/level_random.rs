use std::ops::{Deref, DerefMut};
use std::sync::Mutex;

use calcite_loot::LootRandom;
use calcite_random::{LegacyPositionalRandomFactory, LegacyRandom, RandomSource};

pub struct LevelRandom {
    random: LegacyRandom,
    shared_draws: Mutex<Option<LegacyRandom>>,
}

impl LevelRandom {
    pub fn new(random: LegacyRandom) -> LevelRandom {
        LevelRandom {
            random,
            shared_draws: Mutex::new(None),
        }
    }

    pub fn reseed(&mut self, seed: i64) {
        self.settle();
        self.random.set_seed(seed);
    }

    pub fn current(&mut self) -> LegacyRandom {
        self.settle();
        self.random.clone()
    }

    fn settle(&mut self) {
        if let Some(advanced) = self
            .shared_draws
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            self.random = advanced;
        }
    }

    pub fn draw_shared<T>(&self, draw: impl FnOnce(&mut LegacyRandom) -> T) -> T {
        let mut pending = self
            .shared_draws
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let random = pending.get_or_insert_with(|| self.random.clone());
        draw(random)
    }
}

impl Clone for LevelRandom {
    fn clone(&self) -> LevelRandom {
        let pending = self
            .shared_draws
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        LevelRandom::new(pending.clone().unwrap_or_else(|| self.random.clone()))
    }
}

impl Deref for LevelRandom {
    type Target = LegacyRandom;

    fn deref(&self) -> &LegacyRandom {
        &self.random
    }
}

impl DerefMut for LevelRandom {
    fn deref_mut(&mut self) -> &mut LegacyRandom {
        self.settle();
        &mut self.random
    }
}

impl RandomSource for LevelRandom {
    type Positional = LegacyPositionalRandomFactory;

    fn fork(&mut self) -> LevelRandom {
        LevelRandom::new(RandomSource::fork(self.deref_mut()))
    }

    fn fork_positional(&mut self) -> LegacyPositionalRandomFactory {
        RandomSource::fork_positional(self.deref_mut())
    }

    fn set_seed(&mut self, seed: i64) {
        RandomSource::set_seed(self.deref_mut(), seed);
    }

    fn next_int(&mut self) -> i32 {
        RandomSource::next_int(self.deref_mut())
    }

    fn next_int_bounded(&mut self, bound: i32) -> i32 {
        RandomSource::next_int_bounded(self.deref_mut(), bound)
    }

    fn next_long(&mut self) -> i64 {
        RandomSource::next_long(self.deref_mut())
    }

    fn next_boolean(&mut self) -> bool {
        RandomSource::next_boolean(self.deref_mut())
    }

    fn next_float(&mut self) -> f32 {
        RandomSource::next_float(self.deref_mut())
    }

    fn next_double(&mut self) -> f64 {
        RandomSource::next_double(self.deref_mut())
    }

    fn next_gaussian(&mut self) -> f64 {
        RandomSource::next_gaussian(self.deref_mut())
    }
}

impl LootRandom for LevelRandom {
    fn next_int_bounded(&mut self, bound: i32) -> i32 {
        RandomSource::next_int_bounded(self, bound)
    }

    fn next_float(&mut self) -> f32 {
        RandomSource::next_float(self)
    }

    fn next_boolean(&mut self) -> bool {
        RandomSource::next_boolean(self)
    }

    fn with_level(&mut self, draw: &mut dyn FnMut(&mut dyn LootRandom)) -> bool {
        draw(self);
        true
    }
}
