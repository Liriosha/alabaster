use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

use crate::messages::Profile;

pub struct ProfileCache<K> {
    entries: HashMap<K, (Option<Profile>, Instant)>,
    idle: Duration,
    size: usize,
}

impl<K: Eq + Hash + Clone> ProfileCache<K> {
    pub fn new(idle: Duration, size: usize) -> ProfileCache<K> {
        ProfileCache {
            entries: HashMap::new(),
            idle,
            size,
        }
    }

    pub fn get(&mut self, key: &K, now: Instant) -> Option<Option<Profile>> {
        let (profile, accessed) = self.entries.get_mut(key)?;
        if now.duration_since(*accessed) >= self.idle {
            self.entries.remove(key);
            return None;
        }
        *accessed = now;
        Some(profile.clone())
    }

    pub fn insert_absent(&mut self, key: K, profile: Option<Profile>, now: Instant) {
        if self.get(&key, now).is_some() {
            return;
        }
        self.entries.insert(key, (profile, now));
        while self.entries.len() > self.size {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (_, accessed))| *accessed)
                .map(|(key, _)| key.clone())
            else {
                return;
            };
            self.entries.remove(&oldest);
        }
    }
}
