use calcite_items::{ItemStack, Value, registry_tag};

use super::super::super::PlayListener;
use super::super::Acting;

const ITEM_REGISTRY: &str = "minecraft:item";
const PATTERN_REGISTRY: &str = "minecraft:banner_pattern";
const BANNERS: &str = "minecraft:banners";
const LOOM_DYES: &str = "minecraft:loom_dyes";
const LOOM_PATTERNS: &str = "minecraft:loom_patterns";
const NO_ITEM_REQUIRED: &str = "minecraft:no_item_required";
const DYE: &str = "minecraft:dye";
const PROVIDES_PATTERNS: &str = "minecraft:provides_banner_patterns";
const BANNER_PATTERNS: &str = "minecraft:banner_patterns";
const TAKE_RESULT: &str = "minecraft:ui.loom.take_result";
const NOT_SELECTED: i32 = -1;
const MAX_LAYERS: usize = 6;

fn tagged(stack: &ItemStack, tag: &str) -> bool {
    registry_tag(ITEM_REGISTRY, tag).is_some_and(|items| items.contains(&stack.item))
}

pub(super) fn is_banner(stack: &ItemStack) -> bool {
    tagged(stack, BANNERS)
}

pub(super) fn is_dye(stack: &ItemStack) -> bool {
    tagged(stack, LOOM_DYES) && stack.component(DYE).is_some()
}

pub(super) fn is_pattern(stack: &ItemStack) -> bool {
    tagged(stack, LOOM_PATTERNS) && stack.component(PROVIDES_PATTERNS).is_some()
}

pub(super) fn may_place(slot: usize, stack: &ItemStack) -> bool {
    match slot {
        0 => is_banner(stack),
        1 => is_dye(stack),
        _ => is_pattern(stack),
    }
}

fn selectable(pattern: Option<&ItemStack>) -> Vec<u32> {
    let Some(pattern) = pattern else {
        return registry_tag(PATTERN_REGISTRY, NO_ITEM_REQUIRED).unwrap_or_default();
    };
    match pattern.component(PROVIDES_PATTERNS) {
        Some(Value::Named(tag)) => registry_tag(PATTERN_REGISTRY, tag).unwrap_or_default(),
        Some(Value::List(entries)) => entries
            .iter()
            .filter_map(|entry| match entry {
                Value::Reference(id) => Some(*id),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn layered(banner: &ItemStack, dye: &ItemStack, pattern: u32) -> Option<ItemStack> {
    let color = dye.component(DYE)?.clone();
    let mut result = banner.copy_with_count(1);
    let mut layers = match banner.component(BANNER_PATTERNS) {
        Some(Value::List(layers)) => layers.clone(),
        _ => Vec::new(),
    };
    layers.push(Value::Record(vec![Value::Reference(pattern), color]));
    result.set_component(BANNER_PATTERNS, Value::List(layers));
    Some(result)
}

fn layer_count(banner: &ItemStack) -> usize {
    match banner.component(BANNER_PATTERNS) {
        Some(Value::List(layers)) => layers.len(),
        _ => 0,
    }
}

impl PlayListener {
    pub(super) fn loom_changed(&mut self, acting: &mut Acting) {
        let (Some(banner), Some(_)) = (self.input(0).cloned(), self.input(1)) else {
            self.set_product(None);
            self.state().choices.clear();
            self.state().selected = NOT_SELECTED;
            return;
        };
        let selected = self.state().selected;
        let previous: Vec<u32> = self.state().choices.iter().map(|&id| id as u32).collect();
        let patterns = selectable(self.input(2));
        self.state().choices = patterns.iter().map(|&id| id as usize).collect();
        let shown = if patterns.len() == 1 {
            self.state().selected = 0;
            Some(patterns[0])
        } else {
            let kept = usize::try_from(selected)
                .ok()
                .and_then(|index| previous.get(index))
                .and_then(|pattern| patterns.iter().position(|id| id == pattern));
            self.state().selected = kept.map_or(NOT_SELECTED, |index| index as i32);
            kept.map(|index| patterns[index])
        };
        match shown {
            Some(_) if layer_count(&banner) >= MAX_LAYERS => {
                self.state().selected = NOT_SELECTED;
                self.set_product(None);
            }
            Some(pattern) => self.setup_layer(pattern),
            None => self.set_product(None),
        }
        self.broadcast_open_menu(acting);
    }

    fn setup_layer(&mut self, pattern: u32) {
        let result = match (self.input(0), self.input(1)) {
            (Some(banner), Some(dye)) => layered(banner, dye, pattern),
            _ => None,
        };
        let current = self.menus.active().contents.result.as_ref();
        let same = match (&result, current) {
            (Some(result), Some(current)) => {
                result.count == current.count && result.same_item_same_components(current)
            }
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.set_product(result);
        }
    }

    pub(super) fn select_pattern(&mut self, button: i32) -> bool {
        let Some(&pattern) = usize::try_from(button)
            .ok()
            .and_then(|index| self.state().choices.get(index))
        else {
            return false;
        };
        self.state().selected = button;
        self.setup_layer(pattern as u32);
        true
    }

    pub(super) fn take_layered(&mut self, acting: &mut Acting) {
        let Some((pos, _)) = self.station() else {
            return;
        };
        self.remove(0, 1, acting);
        self.remove(1, 1, acting);
        if self.input(0).is_none() || self.input(1).is_none() {
            self.state().selected = NOT_SELECTED;
        }
        self.station_sound(pos, TAKE_RESULT, true, acting);
    }
}
