use calcite_items::ItemStack;

use crate::empty_slot;

pub enum Distribution {
    Replace,
    Fill,
    Override,
}

pub struct ItemProvider {
    items: Vec<ItemStack>,
    distribution: Distribution,
    position: usize,
    using_fallback: bool,
}

impl ItemProvider {
    pub fn new(items: Vec<ItemStack>, distribution: Distribution) -> ItemProvider {
        ItemProvider {
            items,
            distribution,
            position: 0,
            using_fallback: false,
        }
    }

    fn array_has_next(&self) -> bool {
        match self.distribution {
            Distribution::Fill => !self.items.is_empty(),
            Distribution::Replace | Distribution::Override => self.position < self.items.len(),
        }
    }

    fn array_item(&self) -> ItemStack {
        self.items[self.position % self.items.len()].clone()
    }

    pub fn has_next(&self) -> bool {
        matches!(self.distribution, Distribution::Override) || self.array_has_next()
    }

    pub fn restart(&mut self) {
        self.position = 0;
        self.using_fallback = false;
    }

    pub fn peek(&mut self) -> ItemStack {
        if self.uses_fallback() {
            empty_slot()
        } else {
            self.array_item()
        }
    }

    pub fn take_next(&mut self) -> ItemStack {
        if self.uses_fallback() {
            return empty_slot();
        }
        let next = self.array_item();
        self.position += 1;
        next
    }

    fn uses_fallback(&mut self) -> bool {
        if matches!(self.distribution, Distribution::Override)
            && !self.using_fallback
            && !self.array_has_next()
        {
            self.using_fallback = true;
        }
        self.using_fallback
    }

    pub fn find_next_non_empty(&mut self) -> bool {
        if self.using_fallback {
            return false;
        }
        let length = self.items.len();
        let found = match self.distribution {
            Distribution::Fill => (0..length)
                .map(|offset| self.position + offset)
                .find(|&at| !self.items[at % length].is_empty()),
            Distribution::Replace | Distribution::Override => {
                (self.position..length).find(|&at| !self.items[at].is_empty())
            }
        };
        match found {
            Some(at) => {
                self.position = at;
                true
            }
            None => false,
        }
    }
}
