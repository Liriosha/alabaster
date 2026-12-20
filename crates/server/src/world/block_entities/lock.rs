use std::sync::LazyLock;

use calcite_items::{ItemStack, Value, encode_component, item_predicate};
use calcite_nbt::{Compound, Tag};

use super::components::{Collected, ItemView, id, read};

const LOCK: &str = "lock";
const LOCK_COMPONENT: &str = "minecraft:lock";

static NO_LOCK: LazyLock<Value> = LazyLock::new(|| {
    read(LOCK_COMPONENT, &Tag::Compound(Compound::new())).expect("an empty item predicate decodes")
});

pub fn load(tag: &Compound) -> Option<Value> {
    read(LOCK_COMPONENT, tag.get(LOCK)?)
}

pub fn save(lock: Option<&Value>, tag: &mut Compound) {
    if let Some(lock) = lock {
        tag.insert(LOCK.to_owned(), encode_component(id(LOCK_COMPONENT), lock));
    }
}

pub fn is_locked(lock: Option<&Value>) -> bool {
    lock.is_some_and(|lock| *lock != *NO_LOCK)
}

pub fn apply(view: &mut ItemView) -> Option<Value> {
    view.get(LOCK_COMPONENT).cloned()
}

pub fn collect(out: &mut Collected, lock: Option<&Value>) {
    if is_locked(lock) {
        out.set(LOCK_COMPONENT, lock.cloned());
    }
}

pub fn unlocks(lock: Option<&Value>, held: &ItemStack) -> Option<bool> {
    match lock {
        None => Some(true),
        Some(lock) => Some(item_predicate(lock)?.matches(held)),
    }
}
