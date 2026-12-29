use calcite_data::{enchantment_rules, entry_id};
use calcite_java::round_float;
use calcite_random::RandomSource;

use crate::registries;
use crate::stack::ItemStack;
use crate::value::Value;

const ITEMS: &str = "minecraft:item";
const ENCHANTMENT_REGISTRY: &str = "minecraft:enchantment";
const ENCHANTED_BOOK: &str = "minecraft:enchanted_book";
const ENCHANTABLE: &str = "minecraft:enchantable";
const ENCHANTMENTS: &str = "minecraft:enchantments";
const STORED_ENCHANTMENTS: &str = "minecraft:stored_enchantments";
const BOOK: &str = "minecraft:book";
const MAX_LEVEL: i32 = 255;
const MIN_LEVEL: i32 = 1;
const MAX_BOOKCASES: i32 = 15;
const BASE_ROLL: i32 = 8;
const COST_SPAN: f32 = 0.15;
const MORE_ENCHANTMENTS_BOUND: i32 = 50;

pub fn compatible(enchantment: u32, other: u32) -> bool {
    enchantment != other
        && !enchantment_rules(enchantment)
            .exclusive_set
            .contains(ENCHANTMENT_REGISTRY, other)
        && !enchantment_rules(other)
            .exclusive_set
            .contains(ENCHANTMENT_REGISTRY, enchantment)
}

pub fn is_primary_item(enchantment: u32, stack: &ItemStack) -> bool {
    stack.can_enchant(enchantment)
        && enchantment_rules(enchantment)
            .primary_items
            .as_ref()
            .is_none_or(|primary| primary.contains(ITEMS, stack.item))
}

pub fn min_cost(enchantment: u32, level: i32) -> i32 {
    let (base, per_level) = enchantment_rules(enchantment).min_cost;
    base + per_level * (level - 1)
}

fn max_cost(enchantment: u32, level: i32) -> i32 {
    let (base, per_level) = enchantment_rules(enchantment).max_cost;
    base + per_level * (level - 1)
}

impl ItemStack {
    fn enchantments_kind(&self) -> &'static str {
        if registries::id_of(ITEMS, ENCHANTED_BOOK) == Some(self.item) {
            STORED_ENCHANTMENTS
        } else {
            ENCHANTMENTS
        }
    }

    pub fn can_enchant(&self, enchantment: u32) -> bool {
        enchantment_rules(enchantment)
            .supported_items
            .contains(ITEMS, self.item)
    }

    pub fn enchantments_for_crafting(&self) -> Vec<(u32, i32)> {
        match self.component(self.enchantments_kind()) {
            Some(Value::Map(entries)) => entries.iter().map(enchantment_entry).collect(),
            _ => Vec::new(),
        }
    }

    pub fn enchant(&mut self, enchantment: u32, level: i32) {
        let kind = self.enchantments_kind();
        let Some(Value::Map(entries)) = self.component(kind) else {
            return;
        };
        let mut entries: Vec<(u32, i32)> = entries.iter().map(enchantment_entry).collect();
        if level > 0 {
            let level = level.min(MAX_LEVEL);
            match entries.iter_mut().find(|(id, _)| *id == enchantment) {
                Some((_, existing)) => *existing = (*existing).max(level),
                None => entries.push((enchantment, level)),
            }
        }
        self.store_enchantments(kind, entries);
    }

    pub fn set_enchantment(&mut self, enchantment: u32, level: i32) {
        let kind = self.enchantments_kind();
        let Some(Value::Map(entries)) = self.component(kind) else {
            return;
        };
        let mut entries: Vec<(u32, i32)> = entries.iter().map(enchantment_entry).collect();
        let level = level.min(MAX_LEVEL);
        match entries.iter().position(|(id, _)| *id == enchantment) {
            Some(index) if level <= 0 => {
                entries.remove(index);
            }
            Some(index) => entries[index].1 = level,
            None if level > 0 => entries.push((enchantment, level)),
            None => {}
        }
        self.store_enchantments(kind, entries);
    }

    pub fn clear_enchantments(&mut self) {
        self.store_enchantments(ENCHANTMENTS, Vec::new());
    }

    fn store_enchantments(&mut self, kind: &str, entries: Vec<(u32, i32)>) {
        let map = entries
            .into_iter()
            .map(|(id, level)| (Value::Reference(id), Value::Int(level)))
            .collect();
        self.set_component(kind, Value::Map(map));
    }
}

fn enchantment_entry(entry: &(Value, Value)) -> (u32, i32) {
    match entry {
        (Value::Reference(id), Value::Int(level)) => (*id, *level),
        _ => unreachable!("enchantments map ids to levels"),
    }
}

fn is_book(stack: &ItemStack) -> bool {
    entry_id(ITEMS, BOOK) == Some(stack.item)
}

fn enchantable_value(stack: &ItemStack) -> Option<i32> {
    match stack.component(ENCHANTABLE) {
        Some(Value::Record(fields)) => match fields.first() {
            Some(Value::Int(value)) => Some(*value),
            _ => None,
        },
        _ => None,
    }
}

pub fn is_enchantable(stack: &ItemStack) -> bool {
    enchantable_value(stack).is_some()
        && matches!(stack.component(ENCHANTMENTS), Some(Value::Map(entries)) if entries.is_empty())
}

pub trait EnchantRandom {
    fn roll(&mut self, bound: i32) -> i32;

    fn roll_float(&mut self) -> f32;
}

impl<R: RandomSource> EnchantRandom for R {
    fn roll(&mut self, bound: i32) -> i32 {
        self.next_int_bounded(bound)
    }

    fn roll_float(&mut self) -> f32 {
        self.next_float()
    }
}

pub fn enchantment_cost<R: RandomSource>(
    random: &mut R,
    slot: i32,
    bookcases: i32,
    stack: &ItemStack,
) -> i32 {
    if enchantable_value(stack).is_none() {
        return 0;
    }
    let bookcases = bookcases.min(MAX_BOOKCASES);
    let first = random.next_int_bounded(BASE_ROLL);
    let selected = first + 1 + (bookcases >> 1) + random.next_int_bounded(bookcases + 1);
    match slot {
        0 => (selected / 3).max(1),
        1 => selected * 2 / 3 + 1,
        _ => selected.max(bookcases * 2),
    }
}

fn available_results(value: i32, stack: &ItemStack, source: &[u32]) -> Vec<(u32, i32)> {
    let book = is_book(stack);
    source
        .iter()
        .filter(|&&enchantment| book || is_primary_item(enchantment, stack))
        .filter_map(|&enchantment| {
            (MIN_LEVEL..=enchantment_rules(enchantment).max_level)
                .rev()
                .find(|&level| {
                    value >= min_cost(enchantment, level) && value <= max_cost(enchantment, level)
                })
                .map(|level| (enchantment, level))
        })
        .collect()
}

fn weighted_pick<R: EnchantRandom + ?Sized>(
    random: &mut R,
    choices: &[(u32, i32)],
) -> Option<(u32, i32)> {
    let weight = |enchantment: u32| enchantment_rules(enchantment).weight;
    let total: i32 = choices
        .iter()
        .map(|&(enchantment, _)| weight(enchantment))
        .sum();
    if total == 0 {
        return None;
    }
    let mut index = random.roll(total);
    choices.iter().copied().find(|&(enchantment, _)| {
        index -= weight(enchantment);
        index < 0
    })
}

pub fn select_enchantments<R: EnchantRandom + ?Sized>(
    random: &mut R,
    stack: &ItemStack,
    cost: i32,
    source: &[u32],
) -> Vec<(u32, i32)> {
    let mut results = Vec::new();
    let Some(value) = enchantable_value(stack) else {
        return results;
    };
    let first = random.roll(value / 4 + 1);
    let mut cost = cost + 1 + first + random.roll(value / 4 + 1);
    let span = (random.roll_float() + random.roll_float() - 1.0) * COST_SPAN;
    cost = round_float(cost as f32 + cost as f32 * span).max(1);
    let mut choices = available_results(cost, stack, source);
    if choices.is_empty() {
        return results;
    }
    results.extend(weighted_pick(random, &choices));
    while random.roll(MORE_ENCHANTMENTS_BOUND) <= cost {
        if let Some(&(last, _)) = results.last() {
            choices.retain(|&(enchantment, _)| compatible(last, enchantment));
        }
        if choices.is_empty() {
            break;
        }
        results.extend(weighted_pick(random, &choices));
        cost /= 2;
    }
    results
}
