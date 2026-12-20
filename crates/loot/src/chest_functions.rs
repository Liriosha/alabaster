use crate::{IntProvider, ItemFilter, LootFunction, NameTarget};
use calcite_data::{enchantment_rules, mob_effects, registry};
use calcite_items::{ItemStack, Patch, Value};
use calcite_nbt::{Compound, Tag};

use crate::context::LootContext;
use crate::functions::apply;
use crate::numbers::{int, next_int_between};
use crate::random::LootRandom;

const ITEMS: &str = "minecraft:item";
const ENCHANTMENTS: &str = "minecraft:enchantment";
const BOOK: &str = "minecraft:book";
const ENCHANTED_BOOK: &str = "minecraft:enchanted_book";
const SUSPICIOUS_STEW: &str = "minecraft:suspicious_stew";
const AIR: &str = "minecraft:air";
const CUSTOM_NAME: &str = "minecraft:custom_name";
const CUSTOM_DATA: &str = "minecraft:custom_data";
const ITEM_NAME: &str = "minecraft:item_name";
const INSTRUMENT: &str = "minecraft:instrument";
const STEW_EFFECTS: &str = "minecraft:suspicious_stew_effects";
const MAP_ID: &str = "minecraft:map_id";
const MAX_ENCHANTMENT_LEVEL: i32 = 255;
const TICKS_PER_SECOND: i32 = 20;
const TRADE_COST_BASE: i32 = 2;
const TRADE_COST_SPREAD: i32 = 5;
const TRADE_COST_PER_LEVEL_SPREAD: i32 = 10;
const TRADE_COST_PER_LEVEL: i32 = 3;

fn item(name: &str) -> u32 {
    registry(ITEMS)
        .and_then(|items| items.id_of(name))
        .expect("vanilla has this item") as u32
}

pub fn enchant_randomly<R: LootRandom>(
    stack: ItemStack,
    options: Option<&[u32]>,
    only_compatible: bool,
    additional_cost: bool,
    context: &mut LootContext<'_, R>,
) -> ItemStack {
    let book = stack.item == item(BOOK);
    let check = !book && only_compatible;
    let all: Vec<u32>;
    let source = match options {
        Some(options) => options,
        None => {
            let count = calcite_data::synchronized_registries()
                .iter()
                .find(|synced| synced.name == ENCHANTMENTS)
                .map_or(0, |synced| synced.entries.len());
            all = (0..count as u32).collect();
            &all
        }
    };
    let compatible: Vec<u32> = source
        .iter()
        .copied()
        .filter(|&enchantment| !check || stack.can_enchant(enchantment))
        .collect();
    if compatible.is_empty() {
        context.params.level.log_warn(&format!(
            "Couldn't find a compatible enchantment for {}",
            crate::functions::stack_text(&stack)
        ));
        return stack;
    }
    let enchantment = compatible[context.random.next_int_bounded(compatible.len() as i32) as usize];
    let level = next_int_between(context.random, 1, enchantment_rules(enchantment).max_level);
    let mut stack = if book {
        ItemStack::new(item(ENCHANTED_BOOK), 1, Patch::default())
    } else {
        stack
    };
    stack.enchant(enchantment, level);
    if additional_cost && context.params.additional_cost {
        let cost = TRADE_COST_BASE
            + context
                .random
                .next_int_bounded(TRADE_COST_SPREAD + level * TRADE_COST_PER_LEVEL_SPREAD)
            + TRADE_COST_PER_LEVEL * level;
        stack.set_component(crate::functions::ADDITIONAL_TRADE_COST, Value::Int(cost));
    }
    stack
}

pub fn set_enchantments<R: LootRandom>(
    stack: ItemStack,
    enchantments: &[(u32, IntProvider)],
    add: bool,
    context: &mut LootContext<'_, R>,
) -> ItemStack {
    let mut stack = if stack.item == item(BOOK) {
        stack.transmute_copy(item(ENCHANTED_BOOK), stack.count)
    } else {
        stack
    };
    for (enchantment, level) in enchantments {
        let enchantment = *enchantment;
        let base = if add {
            stack.enchantment_level(enchantment)
        } else {
            0
        };
        let level = base
            .wrapping_add(int(level, context))
            .clamp(0, MAX_ENCHANTMENT_LEVEL);
        stack.set_enchantment(enchantment, level);
    }
    stack
}

pub fn set_instrument<R: LootRandom>(
    mut stack: ItemStack,
    options: &[u32],
    context: &mut LootContext<'_, R>,
) -> ItemStack {
    if !options.is_empty() {
        let instrument = options[context.random.next_int_bounded(options.len() as i32) as usize];
        stack.set_component(INSTRUMENT, Value::Reference(instrument));
    }
    stack
}

pub fn set_name(mut stack: ItemStack, name: &Tag, target: NameTarget) -> ItemStack {
    let component = match target {
        NameTarget::CustomName => CUSTOM_NAME,
        NameTarget::ItemName => ITEM_NAME,
    };
    stack.set_component(component, Value::Nbt(name.clone()));
    stack
}

pub fn set_stew_effect<R: LootRandom>(
    mut stack: ItemStack,
    effects: &[(u32, IntProvider)],
    context: &mut LootContext<'_, R>,
) -> ItemStack {
    if stack.item != item(SUSPICIOUS_STEW) || effects.is_empty() {
        return stack;
    }
    let (effect, duration) =
        &effects[context.random.next_int_bounded(effects.len() as i32) as usize];
    let effect = *effect;
    let mut duration = int(duration, context);
    if !is_instantaneous(effect) {
        duration = duration.wrapping_mul(TICKS_PER_SECOND);
    }
    let mut entries = match stack.component(STEW_EFFECTS) {
        Some(Value::List(entries)) => entries.clone(),
        _ => Vec::new(),
    };
    entries.push(Value::Record(vec![
        Value::Reference(effect),
        Value::Int(duration),
    ]));
    stack.set_component(STEW_EFFECTS, Value::List(entries));
    stack
}

fn is_instantaneous(effect: u32) -> bool {
    mob_effects()
        .get(effect as usize)
        .is_some_and(|definition| definition.instantaneous)
}

pub fn filtered<R: LootRandom>(
    stack: ItemStack,
    filter: &ItemFilter,
    (on_pass, on_fail): (Option<&LootFunction>, Option<&LootFunction>),
    context: &mut LootContext<'_, R>,
) -> ItemStack {
    let passes = match filter {
        ItemFilter::MapId => stack.component(MAP_ID).is_some(),
        ItemFilter::Test(test) => crate::tool_matches(test, &stack),
    };
    let function = if passes { on_pass } else { on_fail };
    match function {
        Some(function) => apply(function, stack, context),
        None => stack,
    }
}

pub fn set_components(mut stack: ItemStack, patch: &Patch) -> ItemStack {
    stack.apply_components_and_validate(patch);
    stack
}

pub fn custom_data(stack: &ItemStack) -> Option<&Compound> {
    match stack.component(CUSTOM_DATA) {
        Some(Value::Nbt(Tag::Compound(existing))) => Some(existing),
        _ => None,
    }
}

pub fn set_custom_data(stack: ItemStack, tag: &Compound) -> ItemStack {
    let mut data = custom_data(&stack).map_or_else(Compound::new, Compound::copy);
    data.merge(tag);
    store_custom_data(stack, data)
}

pub fn store_custom_data(mut stack: ItemStack, data: Compound) -> ItemStack {
    if data.is_empty() {
        stack.remove_component(CUSTOM_DATA);
    } else {
        stack.set_component(
            CUSTOM_DATA,
            Value::Nbt(Tag::Compound(data.into_java_order())),
        );
    }
    stack
}

pub fn discard() -> ItemStack {
    ItemStack::new(item(AIR), 0, Patch::default())
}
