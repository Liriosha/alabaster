use calcite_data::{CraftedStack, CraftingRule, crafting_remainder, dye_diffuse_color, recipes};
use calcite_items::{ItemStack, Patch, Value, registry_tag};

use super::extending::{Extending, extended};
use super::{DYE, Grid, MapScales, find, repair_pair, special, table, test};
pub(super) use crate::world::cooking::{created, validated};

const DYED_COLOR: &str = "minecraft:dyed_color";
const MAX_DAMAGE: &str = "minecraft:max_damage";
const DAMAGE: &str = "minecraft:damage";
const ENCHANTMENTS: &str = "minecraft:enchantments";
const STORED_ENCHANTMENTS: &str = "minecraft:stored_enchantments";
const ENCHANTMENTS_REGISTRY: &str = "minecraft:enchantment";
const CURSE: &str = "minecraft:curse";
const ITEMS: &str = "minecraft:item";
const ENCHANTED_BOOK: &str = "minecraft:enchanted_book";

pub(super) fn transmuted(rule: &CraftingRule, input: &ItemStack, extra: i32) -> Option<ItemStack> {
    let CraftingRule::Transmute {
        item, count, patch, ..
    } = rule
    else {
        return None;
    };
    with_template(input, item.unwrap_or(input.item), *count, extra, patch)
}

pub(super) fn with_template(
    input: &ItemStack,
    item: u32,
    count: i32,
    extra: i32,
    patch: &[u8],
) -> Option<ItemStack> {
    let template = ItemStack::wire_patch(patch).expect("recipe results are valid patches");
    let mut result = input.transmute_copy(item, count + extra);
    result.apply_components(&template);
    validated(result, item, count, patch)
}

pub fn with_original(result: &CraftedStack, input: &ItemStack, extra: i32) -> Option<ItemStack> {
    with_template(input, result.item, result.count, extra, &result.patch)
}

pub(super) fn applied(result: &CraftedStack, additional: Patch) -> Option<ItemStack> {
    let template = ItemStack::wire_patch(&result.patch).expect("recipe results are valid patches");
    let mut stack = ItemStack::new(result.item, result.count, additional);
    stack.apply_components(&template);
    validated(stack, result.item, result.count, &result.patch)
}

pub fn assemble(id: u16, grid: &Grid) -> Option<ItemStack> {
    let data = recipes();
    let rule = data.rule(id);
    match rule {
        CraftingRule::Shaped { result, .. } | CraftingRule::Shapeless { result, .. } => {
            created(result)
        }
        CraftingRule::Transmute {
            input,
            material,
            add_count: true,
            ..
        } => {
            let mut found = None;
            let mut materials = 0;
            for stack in grid.stacks() {
                if test(input, stack) {
                    found = Some(stack);
                } else if test(material, stack) {
                    materials += 1;
                }
            }
            transmuted(rule, found?, materials)
        }
        CraftingRule::Transmute { input, .. } => {
            let found = grid.stacks().find(|stack| test(input, stack))?;
            transmuted(rule, found, 0)
        }
        CraftingRule::Dye {
            target,
            dye,
            result,
        } => dyed(target, dye, result, grid),
        CraftingRule::MapExtending {
            map,
            material,
            item,
            count,
            patch,
        } => extended(
            &Extending {
                map,
                material,
                item: *item,
                count: *count,
                patch,
            },
            grid,
        ),
        CraftingRule::Repair => {
            let (first, second) = repair_pair(grid)?;
            Some(repaired(first, second))
        }
        CraftingRule::FireworkRocket {
            fuel, star, result, ..
        } => special::rocket(fuel, star, result, grid),
        CraftingRule::FireworkStar {
            shapes,
            trail,
            twinkle,
            fuel,
            dye,
            result,
        } => {
            let star = special::StarIngredients {
                shapes,
                trail,
                twinkle,
                fuel,
                dye,
            };
            special::star(&star, result, grid)
        }
        CraftingRule::FireworkStarFade {
            target,
            dye,
            result,
        } => special::faded(target, dye, result, grid),
        CraftingRule::BookCloning {
            source,
            material,
            result,
            ..
        } => special::book(source, material, result, grid),
        CraftingRule::ShieldDecoration {
            banner,
            target,
            result,
        } => special::shield(banner, target, result, grid),
        CraftingRule::BannerDuplicate { result, .. } => special::banner(result, grid),
        CraftingRule::Imbue { result, .. } => table::imbued(result, grid),
        CraftingRule::DecoratedPot { result, .. } => table::pot(result, grid),
        CraftingRule::None => None,
    }
}

fn dyed(target: &[u32], dye: &[u32], result: &CraftedStack, grid: &Grid) -> Option<ItemStack> {
    let mut colors = Vec::new();
    let mut found: Option<&ItemStack> = None;
    for stack in grid.stacks() {
        if test(target, stack) {
            if found.is_some() {
                return None;
            }
            found = Some(stack);
        } else if test(dye, stack) {
            let color = match stack.component(DYE) {
                Some(Value::Enum(color)) => usize::from(*color),
                _ => 0,
            };
            colors.push(dye_diffuse_color(color));
        } else {
            return None;
        }
    }
    let found = found?;
    if colors.is_empty() {
        return None;
    }
    let current = match found.component(DYED_COLOR) {
        Some(Value::Int(rgb)) => Some(*rgb),
        _ => None,
    };
    let mut dyed = with_original(result, found, 0)?;
    dyed.set_component(
        DYED_COLOR,
        Value::Int(calcite_items::mix_dyes(current, &colors)),
    );
    Some(dyed)
}

fn repaired(first: &ItemStack, second: &ItemStack) -> ItemStack {
    let durability = first.max_damage_or_zero().max(second.max_damage_or_zero());
    let remaining = (first.max_damage_or_zero() - first.damage_value())
        + (second.max_damage_or_zero() - second.damage_value())
        + durability * 5 / 100;
    let mut repaired = ItemStack::new(first.item, 1, Patch::default());
    repaired.set_component(MAX_DAMAGE, Value::Int(durability));
    let damage = (durability - remaining)
        .max(0)
        .clamp(0, repaired.max_damage_or_zero());
    repaired.set_component(DAMAGE, Value::Int(damage));
    let curses = registry_tag(ENCHANTMENTS_REGISTRY, CURSE).unwrap_or_default();
    let (first_levels, second_levels) =
        (crafting_enchantments(first), crafting_enchantments(second));
    let mut kept: Vec<(Value, Value)> = Vec::new();
    for (enchantment, _) in first_levels.iter().chain(second_levels) {
        let Value::Reference(id) = enchantment else {
            continue;
        };
        if !curses.contains(id) || kept.iter().any(|(known, _)| known == enchantment) {
            continue;
        }
        let level = |levels: &[(Value, Value)]| {
            levels
                .iter()
                .find(|(known, _)| known == enchantment)
                .map_or(0, |(_, level)| match level {
                    Value::Int(level) => *level,
                    _ => 0,
                })
        };
        kept.push((
            enchantment.clone(),
            Value::Int(level(first_levels).max(level(second_levels))),
        ));
    }
    let component = enchantments_of(&repaired);
    if repaired.component(component).is_some() {
        repaired.set_component(component, Value::Map(kept));
    }
    repaired
}

fn enchantments_of(stack: &ItemStack) -> &'static str {
    let book = calcite_data::registry(ITEMS).and_then(|items| items.id_of(ENCHANTED_BOOK))
        == Some(stack.item as usize);
    if book {
        STORED_ENCHANTMENTS
    } else {
        ENCHANTMENTS
    }
}

fn crafting_enchantments(stack: &ItemStack) -> &[(Value, Value)] {
    match stack.component(enchantments_of(stack)) {
        Some(Value::Map(levels)) => levels,
        _ => &[],
    }
}

pub fn remaining(grid: &Grid, maps: &mut dyn MapScales) -> Option<Vec<Option<ItemStack>>> {
    find(grid, maps).map(|id| remaining_for(id, grid))
}

pub fn remaining_for(id: u16, grid: &Grid) -> Vec<Option<ItemStack>> {
    match recipes().rule(id) {
        CraftingRule::BookCloning { .. } => special::book_remaining(grid),
        CraftingRule::BannerDuplicate { .. } => special::banner_remaining(grid),
        _ => grid
            .items
            .iter()
            .map(|item| {
                let (remainder, count) = crafting_remainder((*item)?.item)?;
                Some(ItemStack::new(
                    remainder,
                    count,
                    calcite_items::Patch::default(),
                ))
            })
            .collect(),
    }
}
