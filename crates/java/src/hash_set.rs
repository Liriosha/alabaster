use std::borrow::Borrow;

use crate::hash::{grown_capacity, hash_map_order_in, new_set_capacity};
use crate::open_hash_map::JavaHash;

#[derive(Clone, Debug)]
pub struct JavaHashSet<T> {
    items: Vec<T>,
    capacity: usize,
}

impl<T> Default for JavaHashSet<T> {
    fn default() -> JavaHashSet<T> {
        JavaHashSet {
            items: Vec::new(),
            capacity: new_set_capacity(),
        }
    }
}

impl<T: JavaHash> JavaHashSet<T> {
    pub fn with_table(capacity: usize) -> JavaHashSet<T> {
        JavaHashSet {
            items: Vec::new(),
            capacity,
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn contains<Q: PartialEq + ?Sized>(&self, item: &Q) -> bool
    where
        T: Borrow<Q>,
    {
        self.items.iter().any(|known| known.borrow() == item)
    }

    pub fn insert(&mut self, item: T) -> bool {
        if self.items.contains(&item) {
            return false;
        }
        self.items.push(item);
        self.capacity = grown_capacity(self.capacity, self.items.len());
        true
    }

    pub fn remove<Q: PartialEq + ?Sized>(&mut self, item: &Q) -> bool
    where
        T: Borrow<Q>,
    {
        let Some(index) = self.items.iter().position(|known| known.borrow() == item) else {
            return false;
        };
        self.items.remove(index);
        true
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.order().into_iter().map(|index| &self.items[index])
    }

    pub fn drain(&mut self) -> Vec<T> {
        let mut slots: Vec<Option<T>> = std::mem::take(&mut self.items)
            .into_iter()
            .map(Some)
            .collect();
        let hashes: Vec<i32> = slots.iter().flatten().map(JavaHash::java_hash).collect();
        hash_map_order_in(&hashes, self.capacity)
            .into_iter()
            .filter_map(|index| slots[index].take())
            .collect()
    }

    fn order(&self) -> Vec<usize> {
        let hashes: Vec<i32> = self.items.iter().map(JavaHash::java_hash).collect();
        hash_map_order_in(&hashes, self.capacity)
    }
}
