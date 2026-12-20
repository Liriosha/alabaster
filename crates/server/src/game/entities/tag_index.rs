use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::BuildHasherDefault;

use calcite_data::NameHasher;

use crate::world::pos_hash::{PosMap, PosSet};

use super::Entities;
use crate::messages::ConnectionId;

const JOURNAL_LIMIT: usize = 4096;

type NameKeyed<V> = HashMap<String, V, BuildHasherDefault<NameHasher>>;

thread_local! {
    static JOURNAL: RefCell<Option<Vec<(i32, String)>>> = const { RefCell::new(None) };
    static OVERFLOWED: Cell<bool> = const { Cell::new(false) };
    static LOSSES: RefCell<NameKeyed<u64>> = RefCell::new(HashMap::default());
}

pub fn note_tag_loss(tag: &str) {
    LOSSES.with(|losses| {
        let mut losses = losses.borrow_mut();
        match losses.get_mut(tag) {
            Some(count) => *count += 1,
            None => {
                losses.insert(tag.to_owned(), 1);
            }
        }
    });
}

fn losses_of(tag: &str) -> u64 {
    LOSSES.with(|losses| losses.borrow().get(tag).copied().unwrap_or(0))
}

pub fn note_tags<'a>(id: i32, tags: impl IntoIterator<Item = &'a str>) {
    JOURNAL.with(|journal| {
        let mut journal = journal.borrow_mut();
        let Some(entries) = journal.as_mut() else {
            return;
        };
        entries.extend(tags.into_iter().map(|tag| (id, tag.to_owned())));
        if entries.len() > JOURNAL_LIMIT {
            entries.clear();
            OVERFLOWED.set(true);
        }
    });
}

pub struct Journal {
    entries: Vec<(i32, String)>,
    overflowed: bool,
}

pub fn drain_journal() -> Journal {
    JOURNAL.with(|journal| {
        let mut journal = journal.borrow_mut();
        let entries = std::mem::take(journal.get_or_insert_with(Vec::new));
        Journal {
            entries,
            overflowed: OVERFLOWED.replace(false),
        }
    })
}

#[derive(Default)]
pub struct TagIndex {
    built: Option<u64>,
    usable: bool,
    next: u64,
    stale: usize,
    removals: u64,
    sequences: PosMap<i32, u64>,
    absent: PosSet<i32>,
    tagged: NameKeyed<Tagged>,
}

#[derive(Default)]
struct Tagged {
    checked: u64,
    losses: u64,
    entries: Vec<(u64, i32)>,
}

impl TagIndex {
    fn add(&mut self, id: i32, tag: &str) {
        let Some(&sequence) = self.sequences.get(&id) else {
            return;
        };
        let tagged = match self.tagged.get_mut(tag) {
            Some(tagged) => tagged,
            None => self.tagged.entry(tag.to_owned()).or_insert_with(|| Tagged {
                checked: self.removals,
                losses: 0,
                entries: Vec::new(),
            }),
        };
        let entries = &mut tagged.entries;
        if let Err(at) = entries.binary_search(&(sequence, id)) {
            entries.insert(at, (sequence, id));
        }
    }

    fn synced(&mut self, before: u64, after: u64) -> bool {
        if self.built != Some(before) {
            return false;
        }
        self.built = Some(after);
        true
    }

    pub(super) fn appended<'a>(
        &mut self,
        (before, after): (u64, u64),
        id: i32,
        tags: Option<impl IntoIterator<Item = &'a String>>,
    ) {
        if !self.synced(before, after) {
            return;
        }
        let Some(tags) = tags else {
            self.built = None;
            return;
        };
        if self.sequences.insert(id, self.next).is_some() {
            self.built = None;
            return;
        }
        self.next += 1;
        for tag in tags {
            self.add(id, tag);
        }
    }

    pub(super) fn forgotten<'a>(
        &mut self,
        version: u64,
        id: i32,
        tags: impl IntoIterator<Item = &'a String>,
    ) {
        if self.built != Some(version) {
            return;
        }
        let Some(sequence) = self.sequences.remove(&id) else {
            return;
        };
        for tag in tags {
            if let Some(tagged) = self.tagged.get_mut(tag.as_str())
                && let Ok(at) = tagged.entries.binary_search(&(sequence, id))
            {
                tagged.entries.remove(at);
            }
        }
    }

    pub(super) fn removed(&mut self, (before, after): (u64, u64), ids: &[i32]) {
        if !self.synced(before, after) {
            return;
        }
        for id in ids {
            self.sequences.remove(id);
            self.absent.remove(id);
        }
        self.stale += ids.len();
        self.removals += 1;
        if self.stale > self.sequences.len() + 1024 {
            self.built = None;
        }
    }
}

impl Entities {
    pub(in crate::game) fn apply_tag_journal(&self, journal: &Journal) {
        let mut index = self.tag_index.borrow_mut();
        if index.built != Some(self.order_version) {
            return;
        }
        if journal.overflowed {
            index.built = None;
            return;
        }
        for (id, tag) in &journal.entries {
            index.add(*id, tag);
        }
    }

    pub(in crate::game) fn tagged(
        &self,
        tag: &str,
        player_tags: &dyn Fn(ConnectionId) -> Vec<String>,
    ) -> Option<Vec<i32>> {
        let mut index = self.tag_index.borrow_mut();
        if index.built != Some(self.order_version) {
            self.rebuild_tag_index(&mut index, player_tags);
        }
        if !index.usable {
            return None;
        }
        let TagIndex {
            tagged,
            sequences,
            removals,
            ..
        } = &mut *index;
        let Some(tagged) = tagged.get_mut(tag) else {
            return Some(Vec::new());
        };
        let left = tagged.checked != *removals;
        tagged.checked = *removals;
        let lost = losses_of(tag);
        let unchanged = tagged.losses == lost;
        tagged.losses = lost;
        if !left && unchanged {
            return Some(tagged.entries.iter().map(|&(_, id)| id).collect());
        }
        let members = &self.members;
        let mut found = Vec::new();
        tagged.entries.retain(|(sequence, id)| {
            if left && sequences.get(id) != Some(sequence) {
                return false;
            }
            let held = members
                .get(id)
                .is_none_or(|entity| entity.tags.contains(tag));
            if held {
                found.push(*id);
            }
            held
        });
        Some(found)
    }

    fn rebuild_tag_index(
        &self,
        index: &mut TagIndex,
        player_tags: &dyn Fn(ConnectionId) -> Vec<String>,
    ) {
        *index = TagIndex {
            built: Some(self.order_version),
            next: self.order.len() as u64,
            ..TagIndex::default()
        };
        for (position, &super::members::Listed { id, .. }) in self.order.iter().enumerate() {
            if index.sequences.insert(id, position as u64).is_some() {
                index.tagged.clear();
                return;
            }
            if let Some(entity) = self.members.get(&id) {
                for tag in entity.tags.iter() {
                    index.add(id, tag);
                }
            } else if let Some(present) = self.players.get(&id) {
                for tag in player_tags(present.connection) {
                    index.add(id, &tag);
                }
            } else {
                index.absent.insert(id);
            }
        }
        index.usable = true;
    }

    pub(super) fn index_restored_tags(&mut self, id: i32, tags: &[String]) {
        let index = self.tag_index.get_mut();
        if !index.absent.remove(&id) {
            return;
        }
        for tag in tags {
            index.add(id, tag);
        }
    }
}
