use calcite_nbt::{Compound, Tag};

use super::container::Container;
use super::int_or;

pub const CRAFTER_SIZE: usize = 9;

#[derive(Clone, Debug, PartialEq)]
pub struct Crafter {
    pub container: Container,
    pub disabled: [bool; CRAFTER_SIZE],
    pub triggered: i32,
    pub crafting_ticks: i32,
}

impl Crafter {
    pub fn new(triggered: bool) -> Crafter {
        Crafter {
            container: Container::new(CRAFTER_SIZE, true),
            disabled: [false; CRAFTER_SIZE],
            triggered: i32::from(triggered),
            crafting_ticks: 0,
        }
    }

    pub fn load(tag: &Compound) -> Crafter {
        let container = Container::load(tag, CRAFTER_SIZE, true);
        let mut disabled = [false; CRAFTER_SIZE];
        if let Some(Tag::IntArray(slots)) = tag.get("disabled_slots") {
            for &slot in slots {
                if let Ok(slot) = usize::try_from(slot)
                    && slot < CRAFTER_SIZE
                    && container.items[slot].is_none()
                {
                    disabled[slot] = true;
                }
            }
        }
        Crafter {
            disabled,
            triggered: int_or(tag, "triggered", 0),
            crafting_ticks: int_or(tag, "crafting_ticks_remaining", 0),
            container,
        }
    }

    pub fn save(&self, tag: &mut Compound) {
        tag.insert(
            "crafting_ticks_remaining".to_owned(),
            Tag::Int(self.crafting_ticks),
        );
        self.container.save(tag);
        let disabled: Vec<i32> = (0..CRAFTER_SIZE)
            .filter(|&slot| self.disabled[slot])
            .map(|slot| slot as i32)
            .collect();
        tag.insert("disabled_slots".to_owned(), Tag::IntArray(disabled));
        tag.insert("triggered".to_owned(), Tag::Int(self.triggered));
    }

    pub fn data(&self) -> Vec<i32> {
        let mut data: Vec<i32> = self
            .disabled
            .iter()
            .map(|&disabled| i32::from(disabled))
            .collect();
        data.push(self.triggered);
        data
    }

    pub fn is_triggered(&self) -> bool {
        self.triggered == 1
    }

    pub fn can_place(&self, slot: usize) -> bool {
        if self.disabled[slot] {
            return false;
        }
        let Some(current) = &self.container.items[slot] else {
            return true;
        };
        if current.count >= current.max_stack_size() {
            return false;
        }
        !(slot + 1..CRAFTER_SIZE).any(|other| {
            !self.disabled[other]
                && self.container.items[other].as_ref().is_none_or(|item| {
                    item.count < current.count && item.same_item_same_components(current)
                })
        })
    }

    pub fn redstone_signal(&self) -> i32 {
        (0..CRAFTER_SIZE)
            .filter(|&slot| self.container.items[slot].is_some() || self.disabled[slot])
            .count() as i32
    }
}
