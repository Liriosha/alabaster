mod provider;
mod selector;

use calcite_data::ContainerKind;
use calcite_items::{ItemStack, MutableContents};

use crate::{SlotHolder, SlotSource, empty_slot, slot_source};

pub use provider::{Distribution, ItemProvider};
pub use selector::{Counters, Selector};

pub trait SlotHost {
    fn has_slot(&self, holder: SlotHolder, slot: i32) -> bool;
    fn slot(&mut self, holder: SlotHolder, slot: i32) -> ItemStack;
    fn set_slot(&mut self, holder: SlotHolder, slot: i32, stack: ItemStack) -> bool;
    fn update_slot(&mut self, holder: SlotHolder, slot: i32, stack: ItemStack);
    fn modified(&mut self, stack: ItemStack) -> ItemStack;
    fn throw(&mut self, exception: &str);
}

pub enum Access<'m> {
    Root(SlotHolder, i32),
    Nested(&'m mut MutableContents, usize),
}

impl Access<'_> {
    pub fn get(&mut self, host: &mut dyn SlotHost) -> ItemStack {
        match self {
            Access::Root(holder, slot) => host.slot(*holder, *slot),
            Access::Nested(contents, index) => contents.get(*index).clone(),
        }
    }

    pub fn set(&mut self, host: &mut dyn SlotHost, stack: ItemStack) -> bool {
        match self {
            Access::Root(holder, slot) => host.set_slot(*holder, *slot, stack),
            Access::Nested(contents, index) => contents.set_item(*index, stack),
        }
    }

    fn update(&mut self, host: &mut dyn SlotHost, stack: ItemStack) {
        match self {
            Access::Root(holder, slot) => host.update_slot(*holder, *slot, stack),
            Access::Nested(contents, index) => contents.replace_in_place(*index, stack),
        }
    }
}

pub type Visitor<'v> = dyn FnMut(&mut Access<'_>, &mut dyn SlotHost, &mut Counters) + 'v;

fn present_slots(host: &dyn SlotHost, holder: SlotHolder, slots: &[i32]) -> Vec<i32> {
    slots
        .iter()
        .copied()
        .filter(|&slot| host.has_slot(holder, slot))
        .collect()
}

pub fn replace_slots(
    source: &SlotSource,
    host: &mut dyn SlotHost,
    items: &mut ItemProvider,
    selector: &Selector<'_>,
    counters: &mut Counters,
) -> i32 {
    match source {
        SlotSource::Empty => 0,
        SlotSource::Group(terms) => terms
            .iter()
            .map(|term| replace_slots(term, host, items, selector, counters))
            .sum(),
        SlotSource::Filtered(inner, filter) => {
            replace_slots(inner, host, items, &selector.filter(filter), counters)
        }
        SlotSource::Limit(inner, limit) => {
            let limited = selector.limit(*limit, counters);
            replace_slots(inner, host, items, &limited, counters)
        }
        SlotSource::Range { holder, slots } => {
            let mut replaced = 0;
            for slot in present_slots(host, *holder, slots) {
                if !items.has_next() {
                    break;
                }
                let current = host.slot(*holder, slot);
                if selector.try_select(&current, counters)
                    && host.set_slot(*holder, slot, items.take_next())
                {
                    replaced += 1;
                }
            }
            replaced
        }
        SlotSource::Contents(inner, kind) => {
            let mut replaced = 0;
            modify_slots(
                inner,
                host,
                &Selector::any(),
                counters,
                &mut |outer, host, counters| {
                    replaced += edit_contents(outer, host, *kind, |contents, _| {
                        replace_contents(contents, items, selector, counters)
                    });
                },
            );
            replaced
        }
        SlotSource::Reference(name) => slot_source(name).map_or(0, |found| {
            replace_slots(&found, host, items, selector, counters)
        }),
    }
}

pub fn modify_slots(
    source: &SlotSource,
    host: &mut dyn SlotHost,
    selector: &Selector<'_>,
    counters: &mut Counters,
    visit: &mut Visitor<'_>,
) {
    match source {
        SlotSource::Empty => {}
        SlotSource::Group(terms) => terms
            .iter()
            .for_each(|term| modify_slots(term, host, selector, counters, visit)),
        SlotSource::Filtered(inner, filter) => {
            modify_slots(inner, host, &selector.filter(filter), counters, visit)
        }
        SlotSource::Limit(inner, limit) => {
            let limited = selector.limit(*limit, counters);
            modify_slots(inner, host, &limited, counters, visit);
        }
        SlotSource::Range { holder, slots } => {
            for slot in present_slots(host, *holder, slots) {
                let current = host.slot(*holder, slot);
                if selector.try_select(&current, counters) {
                    visit(&mut Access::Root(*holder, slot), host, counters);
                }
            }
        }
        SlotSource::Contents(inner, kind) => {
            modify_slots(
                inner,
                host,
                &Selector::any(),
                counters,
                &mut |outer, host, counters| {
                    edit_contents(outer, host, *kind, |contents, host| {
                        contents.begin_edit();
                        for index in 0..contents.len() {
                            if selector.try_select(contents.get(index), counters) {
                                visit(&mut Access::Nested(contents, index), host, counters);
                            }
                        }
                    });
                },
            );
        }
        SlotSource::Reference(name) => {
            if let Some(found) = slot_source(name) {
                modify_slots(&found, host, selector, counters, visit);
            }
        }
    }
}

pub fn modify_items(
    source: &SlotSource,
    host: &mut dyn SlotHost,
    selector: &Selector<'_>,
    counters: &mut Counters,
) -> i32 {
    let mut updated = 0;
    modify_slots(source, host, selector, counters, &mut |access, host, _| {
        let current = access.get(host);
        let changed = host.modified(current);
        if access.set(host, changed) {
            updated += 1;
        }
    });
    updated
}

fn edit_contents<T>(
    outer: &mut Access<'_>,
    host: &mut dyn SlotHost,
    kind: ContainerKind,
    edit: impl FnOnce(&mut MutableContents, &mut dyn SlotHost) -> T,
) -> T {
    let mut stack = outer.get(host);
    let mut contents = MutableContents::of(&stack, kind);
    let edited = edit(&mut contents, host);
    match contents.store(&mut stack) {
        Ok(()) => outer.update(host, stack),
        Err(thrown) => host.throw(thrown),
    }
    edited
}

fn replace_contents(
    contents: &mut MutableContents,
    items: &mut ItemProvider,
    selector: &Selector<'_>,
    counters: &mut Counters,
) -> i32 {
    contents.begin_edit();
    let mut replaced = 0;
    let mut index = 0;
    while index < contents.len() && items.has_next() {
        if selector.try_select(contents.get(index), counters)
            && contents.set_item(index, items.take_next())
        {
            replaced += 1;
        }
        index += 1;
    }
    while items.has_next()
        && contents.can_insert_new_slots()
        && selector.try_select(&empty_slot(), counters)
        && add_slot(contents, items)
    {
        replaced += 1;
    }
    replaced
}

fn add_slot(contents: &mut MutableContents, items: &mut ItemProvider) -> bool {
    if contents.inserts_only_non_empty() && !items.find_next_non_empty() {
        return false;
    }
    if !contents.accepts_added(&items.peek()) {
        return false;
    }
    contents.try_add(items.take_next())
}
