use crate::pos::{section_offset, zero_node};
use crate::storage::{LayerStorage, NewLayer, Queued, SectionStorage};

const HAS_DATA: u8 = 32;
const NEIGHBOR_COUNT: u8 = 31;
const MAX_NEIGHBORS: i32 = 26;

impl<K: LayerStorage> SectionStorage<K> {
    pub(crate) fn update_section_status(&mut self, section: i64, empty: bool) {
        let state = self.section_state(section);
        let new_state = if empty {
            state & !HAS_DATA
        } else {
            state | HAS_DATA
        };
        if state == new_state {
            return;
        }
        self.put_section_state(section, new_state);
        let increment = if empty { -1 } else { 1 };
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if dx == 0 && dy == 0 && dz == 0 {
                        continue;
                    }
                    let neighbor = section_offset(section, dx, dy, dz);
                    let neighbor_state = self.section_state(neighbor);
                    let count = i32::from(neighbor_state & NEIGHBOR_COUNT) + increment;
                    assert!(
                        (0..=MAX_NEIGHBORS).contains(&count),
                        "Neighbor count was not within range [0; 26]"
                    );
                    self.put_section_state(
                        neighbor,
                        neighbor_state & !NEIGHBOR_COUNT | count as u8,
                    );
                }
            }
        }
    }

    fn section_state(&self, section: i64) -> u8 {
        self.states.get(&section).copied().unwrap_or(0)
    }

    fn put_section_state(&mut self, section: i64, state: u8) {
        if state != 0 {
            if self.states.insert(section, state).unwrap_or(0) == 0 {
                self.initialize_section(section);
            }
        } else if self.states.remove(&section).unwrap_or(0) != 0 {
            self.to_remove.insert(section);
            self.has_inconsistencies = true;
        }
    }

    fn initialize_section(&mut self, section: i64) {
        if self.to_remove.remove(&section) {
            return;
        }
        let layer = match K::create_data_layer(self, section) {
            NewLayer::Fresh(layer) => layer,
            NewLayer::Queued => match self.queued.insert(section, Queued::Shared) {
                Some(Queued::Own(layer)) => layer,
                _ => unreachable!("a queued layer is shared with at most one stored section"),
            },
        };
        self.insert_layer(section, layer);
        K::on_node_added(self, section);
        self.mark_section_and_neighbors_affected(section);
        self.has_inconsistencies = true;
    }

    pub(crate) fn mark_new_inconsistencies(&mut self) {
        if !self.has_inconsistencies {
            return;
        }
        self.has_inconsistencies = false;
        self.collect_affected();
        let removed: Vec<i64> = self.to_remove.iter().copied().collect();
        for &section in &removed {
            let queued = self.queued.remove(&section);
            let stored = self.remove_layer(section);
            if !self.retained.contains(&zero_node(section)) {
                continue;
            }
            let kept = match queued {
                Some(Queued::Own(layer)) => Some(layer),
                Some(Queued::Shared) | None => stored,
            };
            if let Some(layer) = kept {
                self.queued.insert(section, Queued::Own(layer));
            }
        }
        self.clear_cache();
        for &section in &removed {
            K::on_node_removed(self, section);
        }
        self.to_remove.clear();
        let installable: Vec<i64> = self
            .queued
            .keys()
            .copied()
            .filter(|&section| self.layer(section).is_some())
            .collect();
        for section in installable {
            if let Some(Queued::Own(layer)) = self.queued.remove(&section) {
                self.insert_layer(section, layer);
            }
        }
        self.clear_cache();
    }
}
