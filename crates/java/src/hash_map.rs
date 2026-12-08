use std::borrow::Borrow;

use crate::hash::{grown_capacity, hash_map_order_in, new_set_capacity};
use crate::open_hash_map::JavaHash;

#[derive(Clone, Debug)]
pub struct JavaHashMap<K, V> {
    entries: Vec<(K, V)>,
    capacity: usize,
}

impl<K, V> Default for JavaHashMap<K, V> {
    fn default() -> JavaHashMap<K, V> {
        JavaHashMap {
            entries: Vec::new(),
            capacity: new_set_capacity(),
        }
    }
}

impl<K: JavaHash, V> JavaHashMap<K, V> {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get<Q: PartialEq + ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        self.entries
            .iter()
            .find(|(known, _)| known.borrow() == key)
            .map(|(_, value)| value)
    }

    pub fn get_mut<Q: PartialEq + ?Sized>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
    {
        self.entries
            .iter_mut()
            .find(|(known, _)| known.borrow() == key)
            .map(|(_, value)| value)
    }

    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        if let Some((_, old)) = self.entries.iter_mut().find(|(known, _)| *known == key) {
            return Some(std::mem::replace(old, value));
        }
        self.entries.push((key, value));
        self.capacity = grown_capacity(self.capacity, self.entries.len());
        None
    }

    pub fn remove<Q: PartialEq + ?Sized>(&mut self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
    {
        let index = self
            .entries
            .iter()
            .position(|(known, _)| known.borrow() == key)?;
        Some(self.entries.remove(index).1)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.order().into_iter().map(|index| {
            let (key, value) = &self.entries[index];
            (key, value)
        })
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, value)| value)
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        let order = self.order();
        let mut slots: Vec<Option<&mut V>> = self
            .entries
            .iter_mut()
            .map(|(_, value)| Some(value))
            .collect();
        order
            .into_iter()
            .filter_map(move |index| slots[index].take())
    }

    fn order(&self) -> Vec<usize> {
        let hashes: Vec<i32> = self
            .entries
            .iter()
            .map(|(key, _)| key.java_hash())
            .collect();
        hash_map_order_in(&hashes, self.capacity)
    }
}
