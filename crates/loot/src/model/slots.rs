use calcite_items::{ItemStack, Patch};

use super::items::ContainerKind;
use super::tables::{EntityTarget, ToolTest};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SlotHolder {
    Entity(EntityTarget),
    BlockEntity,
    Container,
}

pub enum SlotSource {
    Empty,
    Group(Box<[SlotSource]>),
    Filtered(Box<SlotSource>, Box<ToolTest>),
    Limit(Box<SlotSource>, i32),
    Range {
        holder: SlotHolder,
        slots: &'static [i32],
    },
    Contents(Box<SlotSource>, ContainerKind),
    Reference(Box<str>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PackedHolder {
    Block([i32; 3]),
    Entity(i32),
}

#[derive(Clone, Debug)]
pub struct PackedLoot {
    pub holder: PackedHolder,
    pub table: Box<str>,
    pub seed: i64,
    pub origin: [f64; 3],
}

#[derive(Clone, Debug, Default)]
pub struct SlotItems {
    slots: Vec<(i32, ItemStack)>,
    packed: Option<Box<PackedLoot>>,
}

impl SlotItems {
    pub fn new(mut slots: Vec<(i32, ItemStack)>) -> SlotItems {
        slots.sort_by_key(|(slot, _)| *slot);
        SlotItems {
            slots,
            packed: None,
        }
    }

    pub fn of_container(items: &[Option<ItemStack>]) -> SlotItems {
        let slots = items
            .iter()
            .enumerate()
            .map(|(slot, stack)| (slot as i32, stack.clone().unwrap_or_else(empty_slot)))
            .collect();
        SlotItems {
            slots,
            packed: None,
        }
    }

    pub fn packed_with(self, loot: Option<PackedLoot>) -> SlotItems {
        SlotItems {
            packed: loot.map(Box::new),
            ..self
        }
    }

    pub fn packed(&self) -> Option<&PackedLoot> {
        self.packed.as_deref()
    }

    pub fn container_items(&self) -> Vec<Option<ItemStack>> {
        self.slots
            .iter()
            .map(|(_, stack)| (!stack.is_empty()).then(|| stack.clone()))
            .collect()
    }

    pub fn get(&self, slot: i32) -> Option<&ItemStack> {
        let index = self
            .slots
            .binary_search_by_key(&slot, |(known, _)| *known)
            .ok()?;
        Some(&self.slots[index].1)
    }
}

pub fn empty_slot() -> ItemStack {
    ItemStack::new(0, 0, Patch::default())
}
