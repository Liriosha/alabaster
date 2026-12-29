use calcite_java::{hash_map_order_in, uuid_hash};
use calcite_nbt::{Compound, Tag};
use calcite_random::{LegacyRandom, RandomSource};

use super::combat::uuid_of;

const DISCARD_THRESHOLD: i32 = 2;
const NEW_MAP_CAPACITY: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GossipType {
    pub name: &'static str,
    pub weight: i32,
    pub max: i32,
    pub decay_per_day: i32,
    pub decay_per_transfer: i32,
}

pub const MAJOR_NEGATIVE: GossipType = GossipType {
    name: "major_negative",
    weight: -5,
    max: 100,
    decay_per_day: 10,
    decay_per_transfer: 10,
};
pub const MINOR_NEGATIVE: GossipType = GossipType {
    name: "minor_negative",
    weight: -1,
    max: 200,
    decay_per_day: 20,
    decay_per_transfer: 20,
};
pub const MINOR_POSITIVE: GossipType = GossipType {
    name: "minor_positive",
    weight: 1,
    max: 25,
    decay_per_day: 1,
    decay_per_transfer: 5,
};
pub const MAJOR_POSITIVE: GossipType = GossipType {
    name: "major_positive",
    weight: 5,
    max: 20,
    decay_per_day: 0,
    decay_per_transfer: 20,
};
pub const TRADING: GossipType = GossipType {
    name: "trading",
    weight: 1,
    max: 25,
    decay_per_day: 2,
    decay_per_transfer: 20,
};
const TYPES: [GossipType; 5] = [
    MAJOR_NEGATIVE,
    MINOR_NEGATIVE,
    MINOR_POSITIVE,
    MAJOR_POSITIVE,
    TRADING,
];

fn type_named(name: &str) -> Option<GossipType> {
    TYPES.into_iter().find(|kind| kind.name == name)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gossips {
    targets: Vec<(u128, Vec<(GossipType, i32)>)>,
    capacity: usize,
}

impl Gossips {
    fn ordered(&self) -> Vec<usize> {
        let hashes: Vec<i32> = self
            .targets
            .iter()
            .map(|(target, _)| uuid_hash(*target))
            .collect();
        hash_map_order_in(&hashes, self.capacity.max(NEW_MAP_CAPACITY))
    }

    pub fn clear(&mut self) {
        self.targets.clear();
    }

    pub fn put_all(&mut self, source: &Gossips) {
        for index in source.ordered() {
            let (target, entries) = &source.targets[index];
            let held = self.entries_of(*target);
            for &(kind, value) in entries {
                match held.iter_mut().find(|(present, _)| *present == kind) {
                    Some((_, present)) => *present = value,
                    None => held.push((kind, value)),
                }
            }
        }
    }

    pub fn copy(&self) -> Gossips {
        let mut copy = Gossips::default();
        copy.put_all(self);
        copy
    }

    pub fn entries(&self) -> Vec<(u128, GossipType, i32)> {
        self.ordered()
            .into_iter()
            .flat_map(|index| {
                let (target, entries) = &self.targets[index];
                TYPES.into_iter().filter_map(move |kind| {
                    entries
                        .iter()
                        .find(|(held, _)| *held == kind)
                        .map(|&(_, value)| (*target, kind, value))
                })
            })
            .collect()
    }

    fn entries_of(&mut self, target: u128) -> &mut Vec<(GossipType, i32)> {
        if self.capacity == 0 || self.targets.len() > self.capacity * 3 / 4 {
            self.capacity = if self.capacity == 0 {
                NEW_MAP_CAPACITY
            } else {
                self.capacity * 2
            };
        }
        if let Some(index) = self.targets.iter().position(|(held, _)| *held == target) {
            return &mut self.targets[index].1;
        }
        self.targets.push((target, Vec::new()));
        &mut self.targets.last_mut().expect("a target was just added").1
    }

    fn merge(
        &mut self,
        target: u128,
        kind: GossipType,
        value: i32,
        merge: impl Fn(i32, i32) -> i32,
    ) {
        let entries = self.entries_of(target);
        match entries.iter_mut().find(|(held, _)| *held == kind) {
            Some((_, held)) => *held = merge(*held, value),
            None => entries.push((kind, value)),
        }
    }

    fn drop_empty(&mut self) {
        self.targets.retain(|(_, entries)| !entries.is_empty());
    }

    pub fn decay(&mut self) {
        for (_, entries) in &mut self.targets {
            entries.retain_mut(|(kind, value)| {
                *value -= kind.decay_per_day;
                *value >= DISCARD_THRESHOLD
            });
        }
        self.drop_empty();
    }

    pub fn transfer_from(
        &mut self,
        source: &Gossips,
        random: &mut LegacyRandom,
        max_count: i32,
    ) -> usize {
        let entries = source.entries();
        if entries.is_empty() {
            return 0;
        }
        let mut ranges = Vec::with_capacity(entries.len());
        let mut end = 0;
        for &(_, kind, value) in &entries {
            end += (value * kind.weight).abs();
            ranges.push(end - 1);
        }
        let mut chosen: Vec<usize> = Vec::new();
        for _ in 0..max_count {
            let choice = random.next_int_bounded(end);
            let index = ranges.partition_point(|&range| range < choice);
            if !chosen.contains(&index) {
                chosen.push(index);
            }
        }
        for &index in &chosen {
            let (target, kind, value) = entries[index];
            let decayed = value - kind.decay_per_transfer;
            if decayed >= DISCARD_THRESHOLD {
                self.merge(target, kind, decayed, i32::max);
            }
        }
        chosen.len()
    }

    pub fn add(&mut self, target: u128, kind: GossipType, amount: i32) {
        let entries = self.entries_of(target);
        match entries.iter_mut().find(|(held, _)| *held == kind) {
            Some((_, held)) => {
                let sum = *held + amount;
                *held = if sum > kind.max {
                    kind.max.max(*held)
                } else {
                    sum
                };
            }
            None => entries.push((kind, amount)),
        }
        if let Some(index) = entries.iter().position(|(held, _)| *held == kind) {
            let value = entries[index].1;
            if value > kind.max {
                entries[index].1 = kind.max;
            }
            if value < DISCARD_THRESHOLD {
                entries.remove(index);
            }
        }
        self.drop_empty();
    }

    pub fn reputation(&self, target: u128, counts: impl Fn(GossipType) -> bool) -> i32 {
        let Some((_, entries)) = self.targets.iter().find(|(held, _)| *held == target) else {
            return 0;
        };
        entries
            .iter()
            .filter(|(kind, _)| counts(*kind))
            .map(|(kind, value)| value * kind.weight)
            .sum()
    }

    pub fn save(&self) -> Tag {
        let gossips = self
            .entries()
            .into_iter()
            .map(|(target, kind, value)| {
                let mut gossip = Compound::new();
                gossip.insert("Target".to_owned(), Tag::from_uuid(target));
                gossip.insert("Type".to_owned(), Tag::String(kind.name.to_owned()));
                gossip.insert("Value".to_owned(), Tag::Int(value));
                Tag::Compound(gossip)
            })
            .collect();
        Tag::List(gossips)
    }

    pub fn load(saved: &[Tag]) -> Gossips {
        let mut gossips = Gossips::default();
        for gossip in saved {
            let Tag::Compound(gossip) = gossip else {
                continue;
            };
            let (Some(target), Some(kind), Some(value)) = (
                uuid_of(gossip.get("Target")),
                gossip.string("Type").and_then(type_named),
                gossip.int("Value").filter(|value| *value > 0),
            ) else {
                continue;
            };
            let entries = gossips.entries_of(target);
            entries.retain(|(held, _)| *held != kind);
            entries.push((kind, value));
        }
        gossips
    }
}
