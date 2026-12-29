use std::cell::Cell;

const SLOTS: usize = 1024;
const SLOT_BITS: u32 = 10;
const MULTIPLIER: u64 = 0x9E37_79B9_7F4A_7C15;

pub struct Memo {
    slots: [Cell<u32>; SLOTS],
}

impl Memo {
    pub const fn new() -> Memo {
        Memo {
            slots: [const { Cell::new(0) }; SLOTS],
        }
    }

    pub fn slot(&self, owner: usize, name: &str) -> &Cell<u32> {
        let mixed = (owner as u64 ^ (name.as_ptr() as u64).rotate_left(17) ^ name.len() as u64)
            .wrapping_mul(MULTIPLIER);
        &self.slots[(mixed >> (64 - SLOT_BITS)) as usize]
    }
}

thread_local! {
    static NAMES: Memo = const { Memo::new() };
}

pub const ATTRIBUTE_NAMES: usize = 1;
pub const DAMAGE_TYPE_NAMES: usize = 2;
pub const MOB_EFFECT_NAMES: usize = 3;
pub const ENTITY_TYPE_NAMES: usize = 4;

pub fn remembered(
    owner: usize,
    name: &str,
    named: impl Fn(usize) -> bool,
    find: impl FnOnce() -> Option<usize>,
) -> Option<usize> {
    NAMES.with(|memo| {
        let slot = memo.slot(owner, name);
        let guess = slot.get() as usize;
        if named(guess) {
            return Some(guess);
        }
        let found = find();
        if let Some(id) = found {
            slot.set(id as u32);
        }
        found
    })
}
