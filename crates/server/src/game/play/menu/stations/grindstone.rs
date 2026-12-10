use calcite_items::{ItemStack, Value};
use calcite_random::RandomSource;

use super::super::super::PlayListener;
use super::super::Acting;
use super::enchantments::{has_any, is_book, is_curse, min_cost, set};
use crate::world::cooking::item_id;
use crate::world::interaction::Experience;

const MAX_DAMAGE: &str = "minecraft:max_damage";
const DAMAGE: &str = "minecraft:damage";
const REPAIR_COST: &str = "minecraft:repair_cost";
const BOOK: &str = "minecraft:book";
const GRINDSTONE_USED: i32 = 1042;
const BONUS_PERCENT: i32 = 5;

pub(super) fn may_place(stack: &ItemStack) -> bool {
    stack.is_damageable() || has_any(stack)
}

pub(super) fn increased_repair_cost(cost: i32) -> i32 {
    (i64::from(cost) * 2 + 1).min(i64::from(i32::MAX)) as i32
}

fn without_non_curses(mut item: ItemStack) -> ItemStack {
    let mut kept = item.enchantments_for_crafting();
    if super::enchantments::can_store(&item) {
        kept.retain(|&(enchantment, _)| is_curse(enchantment));
        set(&mut item, &kept);
    }
    if is_book(&item) && kept.is_empty() {
        item = item.transmute_copy(item_id(BOOK), item.count);
    }
    let repair_cost = (0..kept.len()).fold(0, |cost, _| increased_repair_cost(cost));
    item.set_component(REPAIR_COST, Value::Int(repair_cost));
    item
}

fn merged(input: &ItemStack, additional: &ItemStack) -> Option<ItemStack> {
    if input.item != additional.item {
        return None;
    }
    let durability = input
        .max_damage_or_zero()
        .max(additional.max_damage_or_zero());
    let left = |stack: &ItemStack| stack.max_damage_or_zero() - stack.damage_value();
    let remaining = left(input) + left(additional) + durability * BONUS_PERCENT / 100;
    let mut count = 1;
    if !input.is_damageable() {
        let same = input.count == additional.count && input.same_item_same_components(additional);
        if input.max_stack_size() < 2 || !same {
            return None;
        }
        count = 2;
    }
    let mut item = input.copy_with_count(count);
    if item.is_damageable() {
        item.set_component(MAX_DAMAGE, Value::Int(durability));
        let damage = (durability - remaining)
            .max(0)
            .clamp(0, item.max_damage_or_zero());
        item.set_component(DAMAGE, Value::Int(damage));
    }
    for (enchantment, level) in additional.enchantments_for_crafting() {
        let present = item
            .enchantments_for_crafting()
            .iter()
            .any(|&(known, _)| known == enchantment);
        if !is_curse(enchantment) || !present {
            item.enchant(enchantment, level);
        }
    }
    Some(without_non_curses(item))
}

fn result(input: Option<&ItemStack>, additional: Option<&ItemStack>) -> Option<ItemStack> {
    let count = |stack: Option<&ItemStack>| stack.map_or(0, |stack| stack.count);
    if count(input) > 1 || count(additional) > 1 {
        return None;
    }
    match (input, additional) {
        (None, None) => None,
        (Some(input), Some(additional)) => merged(input, additional),
        (Some(item), None) | (None, Some(item)) => {
            has_any(item).then(|| without_non_curses(item.clone()))
        }
    }
}

fn experience_from(item: Option<&ItemStack>) -> i32 {
    item.map_or(0, |item| {
        item.enchantments_for_crafting()
            .into_iter()
            .filter(|&(enchantment, _)| !is_curse(enchantment))
            .map(|(enchantment, level)| min_cost(enchantment, level))
            .sum()
    })
}

impl PlayListener {
    pub(super) fn grindstone_changed(&mut self) {
        let product = result(self.input(0), self.input(1));
        self.set_product(product);
    }

    pub(super) fn take_ground(&mut self, acting: &mut Acting) {
        let Some((pos, _)) = self.station() else {
            return;
        };
        let amount = experience_from(self.input(0)) + experience_from(self.input(1));
        let reward = if amount > 0 {
            let half = (f64::from(amount) / 2.0).ceil() as i32;
            half + acting.world_level_mut().random.next_int_bounded(half)
        } else {
            0
        };
        acting.pop_experience(Experience {
            position: pos.map(|axis| f64::from(axis) + 0.5),
            count: reward,
            experience: 1.0,
        });
        self.station_event(pos, GRINDSTONE_USED, acting);
        self.set_input(0, None, acting);
        self.set_input(1, None, acting);
    }
}
