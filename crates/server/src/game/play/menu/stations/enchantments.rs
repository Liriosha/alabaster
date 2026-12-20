use calcite_data::entry_id;
use calcite_items::{ItemStack, Value, registry_tag};

pub(super) use calcite_items::enchanting::{compatible, min_cost};

const ENCHANTMENTS: &str = "minecraft:enchantments";
const STORED_ENCHANTMENTS: &str = "minecraft:stored_enchantments";
const ENCHANTMENT_REGISTRY: &str = "minecraft:enchantment";
const ITEM_REGISTRY: &str = "minecraft:item";
const CURSE: &str = "minecraft:curse";
const ENCHANTED_BOOK: &str = "minecraft:enchanted_book";

pub(super) fn is_book(stack: &ItemStack) -> bool {
    entry_id(ITEM_REGISTRY, ENCHANTED_BOOK) == Some(stack.item)
}

fn component_of(stack: &ItemStack) -> &'static str {
    if is_book(stack) {
        STORED_ENCHANTMENTS
    } else {
        ENCHANTMENTS
    }
}

fn levels(value: Option<&Value>) -> Vec<(u32, i32)> {
    let Some(Value::Map(entries)) = value else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|(enchantment, level)| match (enchantment, level) {
            (Value::Reference(id), Value::Int(level)) => Some((*id, *level)),
            _ => None,
        })
        .collect()
}

pub(super) fn can_store(stack: &ItemStack) -> bool {
    stack.component(component_of(stack)).is_some()
}

pub(super) fn has_any(stack: &ItemStack) -> bool {
    !levels(stack.component(ENCHANTMENTS)).is_empty()
        || !levels(stack.component(STORED_ENCHANTMENTS)).is_empty()
}

pub(super) fn set(stack: &mut ItemStack, enchantments: &[(u32, i32)]) {
    let entries = enchantments
        .iter()
        .map(|&(id, level)| (Value::Reference(id), Value::Int(level)))
        .collect();
    stack.set_component(component_of(stack), Value::Map(entries));
}

pub(super) fn is_curse(enchantment: u32) -> bool {
    registry_tag(ENCHANTMENT_REGISTRY, CURSE).is_some_and(|curses| curses.contains(&enchantment))
}
