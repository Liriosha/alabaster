use calcite_data::DestroyedRule;
use calcite_java::{Fraction, Overflow};

use crate::components::id_of;
use crate::stack::ItemStack;
use crate::value::Value;

const BUNDLE_CONTENTS: &str = "minecraft:bundle_contents";
const BEES: &str = "minecraft:bees";
const CONTAINER: &str = "minecraft:container";
const NO_SELECTED_ITEM: i32 = -1;
const EXCESSIVE_WEIGHT: &str = "Excessive total bundle weight";
const EXCESSIVE_WEIGHT_THROWN: &str =
    "java.lang.IllegalStateException: Excessive total bundle weight";
const EMPTY_STACK_THROWN: &str = "java.lang.IllegalStateException: Stack must be non-empty";
const ARITHMETIC_THROWN: &str = "java.lang.ArithmeticException";
const BUNDLE_IN_BUNDLE_WEIGHT: Fraction = Fraction::new(1, 16);

pub struct Bundle {
    items: Vec<ItemStack>,
    weight: Fraction,
    selected: i32,
}

fn templates_of(stack: &ItemStack) -> Option<&[Value]> {
    match stack.component(BUNDLE_CONTENTS)? {
        Value::List(items) => Some(items),
        _ => unreachable!("bundle contents are a list"),
    }
}

fn contents_of(stack: &ItemStack) -> Option<Vec<ItemStack>> {
    Some(
        templates_of(stack)?
            .iter()
            .map(ItemStack::from_template)
            .collect(),
    )
}

fn template_weight(templates: &[Value]) -> Result<Fraction, Overflow> {
    let items: Vec<ItemStack> = templates
        .iter()
        .map(|template| ItemStack::from_value(template.clone()))
        .collect();
    content_weight(&items)
}

fn content_weight(items: &[ItemStack]) -> Result<Fraction, Overflow> {
    let mut weight = Fraction::ZERO;
    for stack in items {
        weight = weight.plus(item_weight(stack)?.multiply_by(Fraction::new(stack.count, 1))?)?;
    }
    Ok(weight)
}

fn item_weight(stack: &ItemStack) -> Result<Fraction, Overflow> {
    if let Some(templates) = templates_of(stack) {
        return template_weight(templates)?.plus(BUNDLE_IN_BUNDLE_WEIGHT);
    }
    if matches!(stack.component(BEES), Some(Value::List(bees)) if !bees.is_empty()) {
        return Ok(Fraction::ONE);
    }
    Ok(Fraction::new(1, stack.max_stack_size()))
}

pub(crate) fn check_weight(stack: &ItemStack) -> Result<(), String> {
    match templates_of(stack) {
        Some(templates) => template_weight(templates)
            .map(|_| ())
            .map_err(|_| EXCESSIVE_WEIGHT.to_owned()),
        None => Ok(()),
    }
}

fn arithmetic(_: Overflow) -> &'static str {
    ARITHMETIC_THROWN
}

pub fn can_be_in_bundle(stack: &ItemStack) -> bool {
    !stack.is_empty() && stack.can_fit_inside_containers()
}

impl Bundle {
    pub fn empty() -> Bundle {
        Bundle {
            items: Vec::new(),
            weight: Fraction::ZERO,
            selected: NO_SELECTED_ITEM,
        }
    }

    fn outside(&self, index: i32) -> bool {
        index < 0 || index as usize >= self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn weight(&self) -> Fraction {
        self.weight
    }

    pub fn into_items(self) -> Vec<ItemStack> {
        self.items
    }

    pub(crate) fn into_parts(self) -> (Vec<ItemStack>, Fraction, i32) {
        (self.items, self.weight, self.selected)
    }

    pub(crate) fn from_parts(items: Vec<ItemStack>, weight: Fraction, selected: i32) -> Bundle {
        Bundle {
            items,
            weight,
            selected,
        }
    }

    fn find_stack(&self, stack: &ItemStack) -> Option<usize> {
        if !stack.is_stackable() {
            return None;
        }
        self.items
            .iter()
            .position(|held| held.same_item_same_components(stack))
    }

    pub fn max_amount_to_add(&self, weight: Fraction) -> Result<i32, &'static str> {
        let room = Fraction::ONE
            .minus(self.weight)
            .and_then(|room| room.divide_by(weight))
            .map_err(arithmetic)?;
        Ok(room.int_value().max(0))
    }

    pub fn weight_of(stack: &ItemStack) -> Option<Fraction> {
        item_weight(stack).ok()
    }

    pub fn try_insert(&mut self, stack: &mut ItemStack) -> Result<i32, &'static str> {
        if !can_be_in_bundle(stack) {
            return Ok(0);
        }
        let Some(weight) = Bundle::weight_of(stack) else {
            return Ok(0);
        };
        let amount = stack.count.min(self.max_amount_to_add(weight)?);
        if amount == 0 {
            return Ok(0);
        }
        self.weight = weight
            .multiply_by(Fraction::new(amount, 1))
            .and_then(|added| self.weight.plus(added))
            .map_err(arithmetic)?;
        match self.find_stack(stack) {
            Some(index) => {
                let removed = self.items.remove(index);
                let merged = removed.copy_with_count(removed.count + amount);
                stack.count -= amount;
                self.items.insert(0, merged);
            }
            None => self.items.insert(0, stack.split(amount)),
        }
        Ok(amount)
    }

    pub fn toggle_selected(&mut self, index: i32) {
        self.selected = if self.selected != index && !self.outside(index) {
            index
        } else {
            NO_SELECTED_ITEM
        };
    }

    pub fn remove_one(&mut self) -> Result<Option<ItemStack>, &'static str> {
        if self.items.is_empty() {
            return Ok(None);
        }
        let index = if self.outside(self.selected) {
            0
        } else {
            self.selected as usize
        };
        let stack = self.items.remove(index);
        let weight = item_weight(&stack).map_err(|_| EXCESSIVE_WEIGHT_THROWN)?;
        self.weight = weight
            .multiply_by(Fraction::new(stack.count, 1))
            .and_then(|removed| self.weight.minus(removed))
            .map_err(arithmetic)?;
        self.toggle_selected(NO_SELECTED_ITEM);
        Ok(Some(stack))
    }
}

impl ItemStack {
    pub fn bundle(&self) -> Option<Bundle> {
        let templates = templates_of(self)?;
        Some(match template_weight(templates) {
            Ok(weight) => Bundle {
                items: templates.iter().map(ItemStack::from_template).collect(),
                weight,
                selected: self.bundle_selection,
            },
            Err(Overflow) => Bundle {
                items: Vec::new(),
                weight: Fraction::ZERO,
                selected: NO_SELECTED_ITEM,
            },
        })
    }

    pub fn set_bundle(&mut self, bundle: Bundle) -> Result<(), &'static str> {
        if bundle.items.iter().any(ItemStack::is_empty) {
            return Err(EMPTY_STACK_THROWN);
        }
        let items = bundle.items.iter().map(ItemStack::to_value).collect();
        self.set_component(BUNDLE_CONTENTS, Value::List(items));
        self.bundle_selection = bundle.selected;
        Ok(())
    }

    pub fn toggle_bundle_selection(&mut self, index: i32) -> Result<(), &'static str> {
        let Some(mut bundle) = self.bundle() else {
            return Ok(());
        };
        bundle.toggle_selected(index);
        self.set_bundle(bundle)
    }

    pub fn take_destroyed_contents(&mut self) -> Vec<ItemStack> {
        match calcite_data::item_interaction(self.item).destroyed {
            DestroyedRule::None => Vec::new(),
            DestroyedRule::Bundle => {
                let Some(items) = contents_of(self) else {
                    return Vec::new();
                };
                self.set_component(BUNDLE_CONTENTS, Value::List(Vec::new()));
                items
            }
            DestroyedRule::Container => {
                let slots = match self.component(CONTAINER) {
                    Some(Value::List(slots)) => slots
                        .iter()
                        .filter(|slot| !slot.is_absent())
                        .map(ItemStack::from_template)
                        .collect(),
                    _ => Vec::new(),
                };
                self.set_component(CONTAINER, Value::List(Vec::new()));
                slots
            }
        }
    }

    pub(crate) fn touches_bundle(id: u16) -> bool {
        id_of(BUNDLE_CONTENTS) == Some(id)
    }
}
