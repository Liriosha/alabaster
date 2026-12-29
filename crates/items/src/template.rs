use std::sync::OnceLock;

use crate::component_name;
use crate::stack::ItemStack;
use crate::value::{Patch, Value};

const ITEMS: &str = "minecraft:item";

pub struct Logger {
    pub warn: fn(&str),
    pub error: fn(&str),
}

static LOGGER: OnceLock<Logger> = OnceLock::new();

pub fn install_logger(logger: Logger) {
    let _ = LOGGER.set(logger);
}

pub fn validated(stack: ItemStack, item: u32, count: i32, template: &Patch) -> Option<ItemStack> {
    match stack.validate_strict() {
        Ok(()) => Some(stack),
        Err(message) => {
            if let Some(logger) = LOGGER.get() {
                (logger.warn)(&format!(
                    "Can't create item stack with properties {}, error: {message}",
                    text(item, count, template)
                ));
            }
            None
        }
    }
}

impl ItemStack {
    pub fn apply_components_and_validate(&mut self, patch: &Patch) {
        let old = self.patch.clone();
        self.apply_components(patch);
        if let Err(message) = self.validate_strict() {
            if let Some(logger) = LOGGER.get() {
                (logger.error)(&format!(
                    "Failed to apply component patch '{}' to item: '{message}'",
                    patch_text(patch)
                ));
            }
            self.patch = old;
        }
    }
}

impl ItemStack {
    pub(crate) fn from_template(value: &Value) -> ItemStack {
        let (Value::Reference(item), Value::Int(count), Value::Patch(template)) =
            (value.field(0), value.field(1), value.field(2))
        else {
            unreachable!("a template holds an item, a count and a patch");
        };
        validated(
            ItemStack::from_value(value.clone()),
            *item,
            *count,
            template,
        )
        .unwrap_or_else(ItemStack::empty)
    }
}

fn text(item: u32, count: i32, template: &Patch) -> String {
    let name = calcite_data::registry(ITEMS)
        .and_then(|items| items.name_of(item as usize))
        .unwrap_or_default();
    format!(
        "ItemStackTemplate[item=Reference{{ResourceKey[{ITEMS} / {name}]={name}}}, count={count}, components={}]",
        patch_text(template)
    )
}

fn patch_text(patch: &Patch) -> String {
    let entries: Vec<String> = patch
        .0
        .iter()
        .map(|(id, value)| match value {
            Some(value) => format!("{}=>{value:?}", component_name(*id)),
            None => format!("!{}", component_name(*id)),
        })
        .collect();
    format!("{{{}}}", entries.join(", "))
}
