use std::sync::{Arc, RwLock};

pub struct PerTagGeneration<T> {
    built: RwLock<Option<(u64, Arc<T>)>>,
}

impl<T> PerTagGeneration<T> {
    pub const fn new() -> PerTagGeneration<T> {
        PerTagGeneration {
            built: RwLock::new(None),
        }
    }

    pub fn get(&self, build: impl FnOnce() -> T) -> Arc<T> {
        let generation = calcite_data::tag_generation();
        if let Some((built_for, value)) = &*self
            .built
            .read()
            .expect("the tag value lock is never poisoned")
            && *built_for == generation
        {
            return Arc::clone(value);
        }
        let value = Arc::new(build());
        *self
            .built
            .write()
            .expect("the tag value lock is never poisoned") =
            Some((generation, Arc::clone(&value)));
        value
    }
}
