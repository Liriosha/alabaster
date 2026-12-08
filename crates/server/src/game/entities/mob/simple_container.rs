use calcite_items::ItemStack;
use calcite_nbt::Tag;

const MAX_STACK: i32 = 99;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SimpleContainer {
    items: Vec<Option<ItemStack>>,
}

impl SimpleContainer {
    pub fn new(size: usize) -> SimpleContainer {
        SimpleContainer {
            items: vec![None; size],
        }
    }

    pub fn size(&self) -> usize {
        self.items.len()
    }

    pub fn get(&self, slot: usize) -> Option<&ItemStack> {
        self.items
            .get(slot)?
            .as_ref()
            .filter(|stack| !stack.is_empty())
    }

    pub fn set(&mut self, slot: usize, stack: Option<ItemStack>) {
        self.items[slot] = stack.filter(|stack| !stack.is_empty());
    }

    pub fn stacks(&self) -> impl Iterator<Item = Option<&ItemStack>> {
        self.items
            .iter()
            .map(|slot| slot.as_ref().filter(|stack| !stack.is_empty()))
    }

    pub fn can_add(&self, stack: &ItemStack) -> bool {
        self.stacks().any(|target| {
            target.is_none_or(|target| {
                target.same_item_same_components(stack) && target.count < target.max_stack_size()
            })
        })
    }

    pub fn add(&mut self, stack: &ItemStack) -> Option<ItemStack> {
        if stack.is_empty() {
            return None;
        }
        let mut remaining = stack.clone();
        for target in self
            .items
            .iter_mut()
            .flatten()
            .filter(|target| !target.is_empty())
        {
            if target.same_item_same_components(&remaining) {
                let moved = remaining
                    .count
                    .min(target.max_stack_size().min(MAX_STACK) - target.count);
                if moved > 0 {
                    target.count += moved;
                    remaining.count -= moved;
                }
                if remaining.count <= 0 {
                    return None;
                }
            }
        }
        if let Some(empty) = self
            .items
            .iter_mut()
            .find(|slot| slot.as_ref().is_none_or(ItemStack::is_empty))
        {
            *empty = Some(remaining);
            return None;
        }
        Some(remaining)
    }

    pub fn remove(&mut self, slot: usize, count: i32) -> Option<ItemStack> {
        let stack = self
            .items
            .get_mut(slot)?
            .as_mut()
            .filter(|stack| !stack.is_empty() && count > 0)?;
        let taken = count.min(stack.count);
        let mut removed = stack.clone();
        removed.count = taken;
        stack.count -= taken;
        if stack.count <= 0 {
            self.items[slot] = None;
        }
        Some(removed)
    }

    pub fn remove_item_type(&mut self, item: u32, count: i32) -> i32 {
        let mut removed = 0;
        for slot in (0..self.items.len()).rev() {
            if self.get(slot).is_some_and(|stack| stack.item == item) {
                removed += self
                    .remove(slot, count - removed)
                    .map_or(0, |taken| taken.count);
                if removed == count {
                    break;
                }
            }
        }
        removed
    }

    pub fn slots_mut(&mut self) -> &mut [Option<ItemStack>] {
        &mut self.items
    }

    pub fn count_of(&self, item: u32) -> i32 {
        self.stacks()
            .flatten()
            .filter(|stack| stack.item == item)
            .map(|stack| stack.count)
            .sum()
    }

    pub fn save(&self) -> Tag {
        Tag::List(self.stacks().flatten().map(ItemStack::encode).collect())
    }

    pub fn load(&mut self, saved: &[Tag]) {
        self.items.iter_mut().for_each(|slot| *slot = None);
        for stack in saved.iter().filter_map(ItemStack::decode) {
            self.add(&stack);
        }
    }
}
