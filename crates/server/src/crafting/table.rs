use calcite_data::{CraftedStack, Ingredient};
use calcite_items::{ItemStack, Patch, Value, component_id};

use super::assemble::{applied, created};
use super::{Grid, test};

const POTION_CONTENTS: &str = "minecraft:potion_contents";
const POT_DECORATIONS: &str = "minecraft:pot_decorations";
const TABLE_SIZE: usize = 3;
const IMBUE_SLOTS: usize = 9;
const POT_SLOTS: usize = 4;
const CENTER: usize = 4;
const POT_SIDES: [usize; 4] = [1, 3, 5, 7];

fn full_table(grid: &Grid, count: usize) -> bool {
    grid.width == TABLE_SIZE && grid.height == TABLE_SIZE && grid.ingredient_count() == count
}

pub(super) fn imbue_matches(source: &[u32], material: &[u32], grid: &Grid) -> bool {
    full_table(grid, IMBUE_SLOTS)
        && grid.items.iter().enumerate().all(|(index, stack)| {
            let ingredient = if index == CENTER { source } else { material };
            stack.is_some_and(|stack| test(ingredient, stack))
        })
}

pub(super) fn imbued(result: &CraftedStack, grid: &Grid) -> Option<ItemStack> {
    let source = grid.items[CENTER]?;
    let mut made = created(result)?;
    let id = component_id(POTION_CONTENTS).expect("vanilla has potion contents");
    made.apply_components(&Patch(vec![(
        id,
        source.component(POTION_CONTENTS).cloned(),
    )]));
    Some(made)
}

pub(super) fn pot_matches(sides: &[Ingredient; 4], grid: &Grid) -> bool {
    full_table(grid, POT_SLOTS)
        && POT_SIDES.iter().zip(sides).all(|(&slot, ingredient)| {
            grid.items[slot].is_some_and(|stack| test(ingredient, stack))
        })
}

pub(super) fn pot(result: &CraftedStack, grid: &Grid) -> Option<ItemStack> {
    let sides = POT_SIDES
        .iter()
        .map(|&slot| match grid.items[slot] {
            Some(stack) => Value::Record(vec![
                Value::Reference(stack.item),
                Value::Int(1),
                Value::Patch(stack.patch.clone()),
            ]),
            None => Value::Absent,
        })
        .collect();
    let id = component_id(POT_DECORATIONS).expect("vanilla has pot decorations");
    applied(result, Patch(vec![(id, Some(Value::Record(sides)))]))
}
