use calcite_advancements::InventoryChange;
use calcite_items::ItemStack;
use calcite_loot::{ToolTest, tool_matches};

pub struct InventoryContents<'a> {
    pub stacks: &'a [ItemStack],
    pub size: usize,
}

pub fn inventory_matches(
    change: &InventoryChange,
    inventory: &InventoryContents,
    changed: &ItemStack,
) -> bool {
    let occupied = inventory.stacks.len();
    let full = inventory
        .stacks
        .iter()
        .filter(|stack| stack.count >= stack.max_stack_size())
        .count();
    if !change.full.matches(full as i32)
        || !change.empty.matches((inventory.size - occupied) as i32)
        || !change.occupied.matches(occupied as i32)
    {
        return false;
    }
    match &*change.items {
        [] => true,
        [single] => !changed.is_empty() && tool_matches(single, changed),
        predicates => {
            let mut remaining: Vec<&ToolTest> = predicates.iter().collect();
            for stack in inventory.stacks {
                remaining.retain(|test| !tool_matches(test, stack));
            }
            remaining.is_empty()
        }
    }
}

pub fn item_match(wanted: &Option<ToolTest>, stack: &ItemStack) -> bool {
    wanted.as_ref().is_none_or(|test| tool_matches(test, stack))
}

pub fn ingredients_match(ingredients: &[ToolTest], used: &[ItemStack]) -> bool {
    let mut remaining: Vec<&ItemStack> = used.iter().collect();
    ingredients.iter().all(|test| {
        match remaining.iter().position(|stack| tool_matches(test, stack)) {
            Some(found) => {
                remaining.remove(found);
                true
            }
            None => false,
        }
    })
}
