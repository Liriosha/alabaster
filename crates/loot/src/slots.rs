use std::borrow::Cow;

use calcite_items::ItemStack;

use crate::conditions::tool_matches;
use crate::random::LootRandom;
use crate::{LootParams, SlotHolder, SlotItems, SlotSource, slot_source};

struct Visit<'p, 'r> {
    params: &'p LootParams<'p>,
    container_read: bool,
    rolling: Option<&'r mut dyn LootRandom>,
}

impl<'p> Visit<'p, '_> {
    fn holder_slots(&self, holder: SlotHolder) -> Option<&'p SlotItems> {
        let params = self.params;
        match holder {
            SlotHolder::Entity(target) => params
                .entity
                .and_then(|entity| entity.target(target))
                .map(|facts| &facts.slots),
            SlotHolder::BlockEntity => params.block_entity.map(|facts| &facts.slots),
            SlotHolder::Container => params.container,
        }
    }

    fn copies(&mut self, source: &SlotSource, take: &mut dyn FnMut(ItemStack) -> bool) -> bool {
        match source {
            SlotSource::Empty => true,
            SlotSource::Group(terms) => terms.iter().all(|term| self.copies(term, take)),
            SlotSource::Filtered(inner, filter) => self.copies(inner, &mut |stack| {
                !tool_matches(filter, &stack) || take(stack)
            }),
            SlotSource::Limit(inner, limit) => {
                let mut left = *limit;
                let mut going = true;
                self.copies(inner, &mut |stack| {
                    left -= 1;
                    going = take(stack);
                    going && left > 0
                });
                going
            }
            SlotSource::Range { holder, slots } => self.range(*holder, slots, take),
            SlotSource::Contents(inner, kind) => self.copies(inner, &mut |stack| {
                stack
                    .container_items(*kind)
                    .unwrap_or_default()
                    .into_iter()
                    .all(&mut *take)
            }),
            SlotSource::Reference(name) => {
                slot_source(name).is_none_or(|found| self.copies(&found, take))
            }
        }
    }

    fn range(
        &mut self,
        holder: SlotHolder,
        slots: &[i32],
        take: &mut dyn FnMut(ItemStack) -> bool,
    ) -> bool {
        let Some(items) = self.holder_slots(holder) else {
            return true;
        };
        let items = self.unpacked(items, slots);
        for stack in slots.iter().filter_map(|slot| items.get(*slot)) {
            self.container_read |= holder == SlotHolder::Container;
            if !take(stack.clone()) {
                return false;
            }
        }
        true
    }

    fn unpacked(&mut self, items: &'p SlotItems, slots: &[i32]) -> Cow<'p, SlotItems> {
        let read = slots.iter().any(|slot| items.get(*slot).is_some());
        match (items.packed(), self.rolling.as_deref_mut()) {
            (Some(packed), Some(random)) if read => {
                Cow::Owned(self.params.level.unpacked_slots(packed, items, random))
            }
            _ => Cow::Borrowed(items),
        }
    }

    fn size(&mut self, source: &SlotSource) -> usize {
        match source {
            SlotSource::Empty => 0,
            SlotSource::Group(terms) => terms.iter().map(|term| self.size(term)).sum(),
            SlotSource::Filtered(..) => {
                let mut count = 0;
                self.copies(source, &mut |_| {
                    count += 1;
                    true
                });
                count
            }
            SlotSource::Limit(inner, limit) => self.size(inner).min(*limit as usize),
            SlotSource::Range { holder, slots } => self.holder_slots(*holder).map_or(0, |items| {
                slots
                    .iter()
                    .filter(|slot| items.get(**slot).is_some())
                    .count()
            }),
            SlotSource::Contents(inner, kind) => {
                let mut count = 0;
                self.copies(inner, &mut |stack| {
                    count += stack.container_items(*kind).map_or(0, |items| items.len());
                    true
                });
                count
            }
            SlotSource::Reference(name) => slot_source(name).map_or(0, |found| self.size(&found)),
        }
    }
}

pub fn slot_copies(source: &SlotSource, params: &LootParams<'_>) -> Vec<ItemStack> {
    copies_with(source, params, None)
}

pub(crate) fn rolled_slot_copies(
    source: &SlotSource,
    params: &LootParams<'_>,
    random: &mut dyn LootRandom,
) -> Vec<ItemStack> {
    copies_with(source, params, Some(random))
}

fn copies_with(
    source: &SlotSource,
    params: &LootParams<'_>,
    rolling: Option<&mut dyn LootRandom>,
) -> Vec<ItemStack> {
    let mut copies = Vec::new();
    Visit {
        params,
        container_read: false,
        rolling,
    }
    .copies(source, &mut |stack| {
        copies.push(stack);
        true
    });
    copies
}

pub fn slot_count(source: &SlotSource, params: &LootParams<'_>) -> usize {
    Visit {
        params,
        container_read: false,
        rolling: None,
    }
    .size(source)
}

pub fn reads_container(source: &SlotSource, params: &LootParams<'_>, counting: bool) -> bool {
    let mut visit = Visit {
        params,
        container_read: false,
        rolling: None,
    };
    match counting {
        true => {
            visit.size(source);
        }
        false => {
            visit.copies(source, &mut |_| true);
        }
    }
    visit.container_read
}
