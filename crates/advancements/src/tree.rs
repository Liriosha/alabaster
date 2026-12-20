use std::collections::HashMap;

use calcite_java::{identifier_hash, string_hash};

use crate::decode::Decoded;
use crate::definition::{AdvancementDefinition, AdvancementSet, Criterion};
use crate::layout;
use crate::listeners::Listeners;
use crate::requirements::names;
use crate::wire;

pub struct Built {
    pub set: AdvancementSet,
    pub orphans: Vec<String>,
}

impl Built {
    pub fn tree_size(&self) -> usize {
        self.set.len() - self.orphans.len()
    }
}

pub fn build(entries: Vec<(String, Decoded)>) -> Built {
    let (inserted, orphans) = insertion(&entries);
    let by_name: HashMap<Box<str>, u16> = entries
        .iter()
        .enumerate()
        .map(|(id, (name, _))| (name.as_str().into(), id as u16))
        .collect();
    let parents: Vec<Option<u16>> = entries
        .iter()
        .enumerate()
        .map(|(index, (_, entry))| {
            entry
                .parent
                .as_deref()
                .filter(|_| inserted[index])
                .map(|parent| by_name[parent])
        })
        .collect();
    let children = children(&parents);
    let locations = locations(&entries, &parents, &children);
    let orphans = orphans
        .into_iter()
        .map(|index| entries[index].0.clone())
        .collect();
    let definitions: Vec<AdvancementDefinition> = entries
        .into_iter()
        .enumerate()
        .map(|(id, (name, entry))| {
            definition(
                name,
                entry,
                Place {
                    root: root(&parents, id),
                    in_tree: inserted[id],
                    children: &children[id],
                    parent: parents[id],
                    location: locations[id],
                },
            )
        })
        .collect();
    let listeners = Listeners::new(&definitions);
    let player_conditions = definitions.iter().any(|definition| {
        definition
            .criteria
            .iter()
            .any(|criterion| criterion.player.is_some())
    });
    Built {
        set: AdvancementSet {
            definitions: definitions.into_boxed_slice(),
            listeners,
            by_name,
            player_conditions,
        },
        orphans,
    }
}

struct Place<'a> {
    root: u16,
    in_tree: bool,
    children: &'a [usize],
    parent: Option<u16>,
    location: (f32, f32),
}

fn insertion(entries: &[(String, Decoded)]) -> (Vec<bool>, Vec<usize>) {
    let index_of: HashMap<&str, usize> = entries
        .iter()
        .enumerate()
        .map(|(index, (name, _))| (name.as_str(), index))
        .collect();
    let mut inserted = vec![false; entries.len()];
    let mut waiting: Vec<usize> = (0..entries.len()).collect();
    while !waiting.is_empty() {
        let before = waiting.len();
        waiting.retain(|&index| {
            let ready =
                entries[index].1.parent.as_deref().is_none_or(|parent| {
                    index_of.get(parent).is_some_and(|&parent| inserted[parent])
                });
            if ready {
                inserted[index] = true;
            }
            !ready
        });
        if waiting.len() == before {
            break;
        }
    }
    (inserted, waiting)
}

fn children(parents: &[Option<u16>]) -> Vec<Vec<usize>> {
    let mut children = vec![Vec::new(); parents.len()];
    for (index, parent) in parents.iter().enumerate() {
        if let Some(parent) = parent {
            children[usize::from(*parent)].push(index);
        }
    }
    children
}

fn root(parents: &[Option<u16>], mut index: usize) -> u16 {
    while let Some(parent) = parents[index] {
        index = usize::from(parent);
    }
    index as u16
}

fn locations(
    decoded: &[(String, Decoded)],
    parents: &[Option<u16>],
    children: &[Vec<usize>],
) -> Vec<(f32, f32)> {
    let has_display: Vec<bool> = decoded
        .iter()
        .map(|(_, entry)| entry.display.is_some())
        .collect();
    let mut locations = vec![(0.0, 0.0); decoded.len()];
    for index in 0..decoded.len() {
        if parents[index].is_none() && has_display[index] {
            layout::run(index, children, &has_display, &mut locations);
        }
    }
    locations
}

fn definition(name: String, entry: Decoded, place: Place) -> AdvancementDefinition {
    let (x, y) = place.location;
    let mut bytes = Vec::new();
    wire::identifier(&mut bytes, &name);
    wire::optional_identifier(&mut bytes, entry.parent.as_deref());
    match &entry.display {
        Some(display) => {
            bytes.push(1);
            display.write(&mut bytes);
        }
        None => bytes.push(0),
    }
    wire::requirements(&mut bytes, &entry.requirements);
    bytes.push(u8::from(entry.telemetry));
    bytes.extend_from_slice(&x.to_be_bytes());
    bytes.extend_from_slice(&y.to_be_bytes());
    let order = names(&entry.requirements);
    let mut triggers: Vec<Option<(String, crate::definition::Instance)>> =
        entry.criteria.into_iter().map(Some).collect();
    let criteria: Vec<Criterion> = order
        .iter()
        .map(|criterion| {
            let slot = triggers
                .iter_mut()
                .find(|slot| slot.as_ref().is_some_and(|(known, _)| known == criterion))
                .expect("requirements name every criterion");
            let (name, instance) = slot.take().expect("found above");
            Criterion {
                hash: string_hash(&name),
                name: name.into_boxed_str(),
                trigger: instance.trigger,
                player: instance.player,
            }
        })
        .collect();
    let requirements = entry
        .requirements
        .iter()
        .map(|group| {
            group
                .iter()
                .map(|criterion| {
                    order
                        .iter()
                        .position(|known| known == criterion)
                        .expect("names cover requirements") as u16
                })
                .collect()
        })
        .collect();
    AdvancementDefinition {
        hash: identifier_hash(&name),
        name: name.into_boxed_str(),
        parent: place.parent,
        root: place.root,
        in_tree: place.in_tree,
        children: place.children.iter().map(|&child| child as u16).collect(),
        display: entry.display.map(|display| display.into_display()),
        criteria: criteria.into_boxed_slice(),
        requirements,
        rewards: entry.rewards,
        entry: bytes.into_boxed_slice(),
    }
}
