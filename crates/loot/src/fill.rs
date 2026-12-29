use crate::LootTable;
use calcite_items::ItemStack;

use crate::context::{Escaped, LootContext, LootParams};
use crate::numbers::next_int_between;
use crate::random::LootRandom;
use crate::table;

pub struct Filled {
    pub stacks: Vec<(usize, ItemStack)>,
    pub overfilled: bool,
}

pub fn fill<R: LootRandom>(
    table: &LootTable,
    params: &LootParams<'_>,
    random: &mut R,
    empty_slots: Vec<usize>,
) -> Result<Filled, Escaped> {
    let mut context = LootContext::new(params, random);
    let mut stacks = table::roll(table, &mut context);
    if let Some(exception) = context.thrown.take() {
        return Err(Escaped(exception));
    }
    let random = context.random;
    let mut slots = empty_slots;
    shuffle(&mut slots, random);
    shuffle_and_split(&mut stacks, slots.len(), random);
    let mut filled = Vec::with_capacity(stacks.len());
    for stack in stacks {
        let Some(slot) = slots.pop() else {
            return Ok(Filled {
                stacks: filled,
                overfilled: true,
            });
        };
        filled.push((slot, stack));
    }
    Ok(Filled {
        stacks: filled,
        overfilled: false,
    })
}

fn shuffle_and_split<R: LootRandom>(stacks: &mut Vec<ItemStack>, available: usize, random: &mut R) {
    let mut splittable = Vec::new();
    stacks.retain(|stack| {
        if stack.is_empty() {
            return false;
        }
        if stack.count > 1 {
            splittable.push(stack.clone());
            return false;
        }
        true
    });
    while available as i64 - stacks.len() as i64 - splittable.len() as i64 > 0
        && !splittable.is_empty()
    {
        let mut stack =
            splittable.remove(next_int_between(random, 0, splittable.len() as i32 - 1) as usize);
        let removed = next_int_between(random, 1, stack.count / 2);
        let copy = stack.split(removed);
        if stack.count > 1 && random.next_boolean() {
            splittable.push(stack);
        } else {
            stacks.push(stack);
        }
        if copy.count > 1 && random.next_boolean() {
            splittable.push(copy);
        } else {
            stacks.push(copy);
        }
    }
    stacks.append(&mut splittable);
    shuffle(stacks, random);
}

fn shuffle<T, R: LootRandom>(list: &mut [T], random: &mut R) {
    for size in (2..=list.len()).rev() {
        let swap_to = random.next_int_bounded(size as i32) as usize;
        list.swap(size - 1, swap_to);
    }
}
