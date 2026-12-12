use std::sync::atomic::{AtomicU32, Ordering};

use crate::registries::{entry_id, synchronized_installed};

const UNRESOLVED: u32 = u32::MAX;

pub struct RuntimeId {
    registry: &'static str,
    name: &'static str,
    resolved: AtomicU32,
}

impl RuntimeId {
    pub const fn new(registry: &'static str, name: &'static str) -> RuntimeId {
        RuntimeId {
            registry,
            name,
            resolved: AtomicU32::new(UNRESOLVED),
        }
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn get(&self) -> usize {
        let cached = self.resolved.load(Ordering::Relaxed);
        if cached != UNRESOLVED {
            return cached as usize;
        }
        let id = entry_id(self.registry, self.name)
            .unwrap_or_else(|| panic!("{} is missing from {}", self.name, self.registry));
        if synchronized_installed() {
            self.resolved.store(id, Ordering::Relaxed);
        }
        id as usize
    }
}
