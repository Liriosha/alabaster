use std::mem::{Discriminant, discriminant};

use calcite_advancements::{Key, Trigger};
use calcite_java::grown_capacity;

use super::PlayerAdvancements;

const NEW_MAP_CAPACITY: usize = 16;

pub(super) type TriggerKind = Discriminant<Trigger>;

impl PlayerAdvancements {
    pub(super) fn kind_of(&self, key: Key) -> TriggerKind {
        discriminant(self.set.trigger(key))
    }

    pub(super) fn listener_capacity(&self, kind: TriggerKind, listening: usize) -> usize {
        self.listener_maps
            .get(&kind)
            .copied()
            .unwrap_or_else(|| grown_capacity(NEW_MAP_CAPACITY, listening))
    }

    pub(super) fn open_listener_maps(&mut self) {
        let set = self.set.clone();
        for (&kind, keys) in &set.listeners.by_kind {
            let listening = keys.iter().filter(|&&key| self.listening(key)).count();
            if listening > 0 {
                self.listener_maps
                    .insert(kind, grown_capacity(NEW_MAP_CAPACITY, listening));
            }
        }
    }

    pub(super) fn grow_listener_maps(&mut self, advancement: u16) {
        for kind in self.kinds_in(advancement) {
            let listening = self.listening_of_kind(kind).count();
            if listening > 0 {
                let capacity = self
                    .listener_maps
                    .get(&kind)
                    .copied()
                    .unwrap_or(NEW_MAP_CAPACITY);
                self.listener_maps
                    .insert(kind, grown_capacity(capacity, listening));
            }
        }
    }

    pub(super) fn drop_empty_listener_maps(&mut self, advancement: u16) {
        for kind in self.kinds_in(advancement) {
            if self.listening_of_kind(kind).next().is_none() {
                self.listener_maps.remove(&kind);
            }
        }
    }

    fn listening_of_kind(&self, kind: TriggerKind) -> impl Iterator<Item = Key> + '_ {
        self.set
            .listeners
            .by_kind
            .get(&kind)
            .into_iter()
            .flatten()
            .copied()
            .filter(|&key| self.listening(key))
    }

    fn kinds_in(&self, advancement: u16) -> Vec<TriggerKind> {
        let mut kinds: Vec<TriggerKind> = Vec::new();
        for criterion in 0..self.definition(advancement).criteria.len() {
            let kind = self.kind_of((advancement, criterion));
            if !kinds.contains(&kind) && self.set.listeners.by_kind.contains_key(&kind) {
                kinds.push(kind);
            }
        }
        kinds
    }
}
