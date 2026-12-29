use std::cmp::Ordering;

use calcite_data::ContainerKind;
use calcite_java::Fraction;

use crate::bundle::{Bundle, can_be_in_bundle};
use crate::stack::ItemStack;

const MAX_CONTAINER_SLOTS: usize = 256;
const MAX_CHARGED_PROJECTILES: usize = 1024;

pub struct MutableContents {
    kind: ContainerKind,
    items: Vec<ItemStack>,
    weight: Fraction,
    selected: i32,
    needs_flattening: bool,
}

fn stacked_weight(stack: &ItemStack) -> Option<Fraction> {
    Bundle::weight_of(stack)?
        .multiply_by(Fraction::new(stack.count, 1))
        .ok()
}

fn weight_with_added(weight: Fraction, added: &ItemStack) -> Option<Fraction> {
    if !can_be_in_bundle(added) {
        return None;
    }
    let total = weight.plus(stacked_weight(added)?).ok()?;
    (total.compare(Fraction::ONE) != Ordering::Greater).then_some(total)
}

impl MutableContents {
    pub fn of(stack: &ItemStack, kind: ContainerKind) -> MutableContents {
        let (items, weight, selected) = match kind {
            ContainerKind::BundleContents => {
                stack.bundle().unwrap_or_else(Bundle::empty).into_parts()
            }
            _ => (
                stack.container_items(kind).unwrap_or_default(),
                Fraction::ZERO,
                -1,
            ),
        };
        MutableContents {
            kind,
            items,
            weight,
            selected,
            needs_flattening: false,
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, index: usize) -> &ItemStack {
        &self.items[index]
    }

    pub fn begin_edit(&mut self) {
        if self.kind == ContainerKind::BundleContents {
            self.merge_identical_stacks();
        }
    }

    pub fn set_item(&mut self, index: usize, stack: ItemStack) -> bool {
        if self.kind != ContainerKind::BundleContents {
            self.items[index] = stack;
            return true;
        }
        let current = &self.items[index];
        let adjusted = if current.is_empty() {
            Some(self.weight)
        } else {
            stacked_weight(current).and_then(|current| self.weight.minus(current).ok())
        };
        let weight = match adjusted {
            Some(adjusted) if stack.is_empty() => Some(adjusted),
            Some(adjusted) => weight_with_added(adjusted, &stack),
            None => None,
        };
        let Some(weight) = weight else {
            return false;
        };
        self.items[index] = stack;
        self.weight = weight;
        self.needs_flattening = true;
        true
    }

    pub fn replace_in_place(&mut self, index: usize, stack: ItemStack) {
        self.items[index] = stack;
    }

    pub fn can_insert_new_slots(&self) -> bool {
        match self.kind {
            ContainerKind::Container => self.items.len() < MAX_CONTAINER_SLOTS,
            ContainerKind::ChargedProjectiles => self.items.len() < MAX_CHARGED_PROJECTILES,
            ContainerKind::BundleContents => self.weight.compare(Fraction::ONE) == Ordering::Less,
        }
    }

    pub fn inserts_only_non_empty(&self) -> bool {
        self.kind != ContainerKind::Container
    }

    pub fn try_add(&mut self, stack: ItemStack) -> bool {
        if self.kind == ContainerKind::BundleContents {
            let Some(weight) = weight_with_added(self.weight, &stack) else {
                return false;
            };
            self.weight = weight;
            self.needs_flattening = true;
        }
        self.items.push(stack);
        true
    }

    pub fn accepts_added(&self, stack: &ItemStack) -> bool {
        self.kind != ContainerKind::BundleContents
            || weight_with_added(self.weight, stack).is_some()
    }

    fn merge_identical_stacks(&mut self) {
        if !self.needs_flattening {
            return;
        }
        let mut index = 0;
        while index < self.items.len() {
            let stack = &self.items[index];
            if stack.is_empty() {
                self.items.remove(index);
                continue;
            }
            let later = (index + 1..self.items.len()).find(|&other| {
                stack.is_stackable() && self.items[other].same_item_same_components(stack)
            });
            match later {
                Some(other) => {
                    let merged = self.items[index].count + self.items[other].count;
                    self.items[other] = self.items[index].copy_with_count(merged);
                    self.items.remove(index);
                }
                None => index += 1,
            }
        }
        self.needs_flattening = false;
    }

    pub fn store(mut self, stack: &mut ItemStack) -> Result<(), &'static str> {
        match self.kind {
            ContainerKind::BundleContents => {
                self.merge_identical_stacks();
                return stack.set_bundle(Bundle::from_parts(
                    self.items,
                    self.weight,
                    self.selected,
                ));
            }
            ContainerKind::Container => stack.set_container_slots(&self.items),
            ContainerKind::ChargedProjectiles => stack.set_charged_projectiles(&self.items),
        }
        Ok(())
    }
}
