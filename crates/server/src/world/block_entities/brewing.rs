use calcite_items::{ItemStack, Value};
use calcite_nbt::{Compound, Tag};

use super::components::{Collected, ItemView};
use super::container::{apply_base, collect_base, load_items, save_items};
use super::{custom_name, int_or, lock};
use crate::game::component::{self, Component};
use crate::world::cooking::item_id;

const BREWING_SIZE: usize = 5;
pub const INGREDIENT_SLOT: usize = 3;
const DEFAULT_SPEED_MULTIPLIER: f32 = 1.0;
const LOADED_TOTAL_BREW_TIME: i32 = 400;
const LOADED_TOTAL_FUEL: i32 = 20;
const AIR: &str = "minecraft:air";

#[derive(Clone, Debug)]
pub struct BrewingStand {
    pub name: Option<Box<Component>>,
    pub items: Vec<Option<ItemStack>>,
    pub lock: Option<Value>,
    pub brew_time: i32,
    pub total_brew_time: i32,
    pub fuel: i32,
    pub total_fuel: i32,
    pub speed_multiplier: f32,
    pub ingredient: Option<u32>,
    pub bottles: Option<[bool; 3]>,
    pub last_recipe: Option<std::sync::Arc<str>>,
}

impl PartialEq for BrewingStand {
    fn eq(&self, other: &BrewingStand) -> bool {
        self.name == other.name
            && self.items == other.items
            && self.brew_time == other.brew_time
            && self.total_brew_time == other.total_brew_time
            && self.fuel == other.fuel
            && self.total_fuel == other.total_fuel
            && self.speed_multiplier.to_bits() == other.speed_multiplier.to_bits()
    }
}

impl Default for BrewingStand {
    fn default() -> BrewingStand {
        BrewingStand {
            name: None,
            lock: None,
            items: vec![None; BREWING_SIZE],
            brew_time: 0,
            total_brew_time: 0,
            fuel: 0,
            total_fuel: 0,
            speed_multiplier: DEFAULT_SPEED_MULTIPLIER,
            ingredient: None,
            bottles: None,
            last_recipe: None,
        }
    }
}

impl BrewingStand {
    pub fn load(&self, tag: &Compound) -> BrewingStand {
        let mut stand = BrewingStand {
            name: custom_name(tag, "CustomName"),
            lock: lock::load(tag),
            brew_time: int_or(tag, "BrewTime", 0),
            total_brew_time: int_or(tag, "total_brew_time", LOADED_TOTAL_BREW_TIME),
            fuel: int_or(tag, "Fuel", 0),
            total_fuel: int_or(tag, "total_fuel", LOADED_TOTAL_FUEL),
            speed_multiplier: tag
                .get("speed_multiplier")
                .and_then(Tag::float_value)
                .unwrap_or(DEFAULT_SPEED_MULTIPLIER),
            ingredient: self.ingredient,
            bottles: self.bottles,
            last_recipe: self.last_recipe.clone(),
            ..BrewingStand::default()
        };
        load_items(tag, &mut stand.items);
        if stand.brew_time > 0 {
            stand.ingredient = Some(
                stand.items[INGREDIENT_SLOT]
                    .as_ref()
                    .map_or(item_id(AIR), |stack| stack.item),
            );
        }
        stand
    }

    pub fn apply_implicit(&mut self, view: &mut ItemView) {
        apply_base(view, &mut self.name, &mut self.lock, &mut self.items)
    }

    pub fn collect_implicit(&self, out: &mut Collected) {
        collect_base(out, self.name.as_deref(), self.lock.as_ref(), &self.items);
    }

    pub fn save(&self, tag: &mut Compound) {
        lock::save(self.lock.as_ref(), tag);
        if let Some(name) = &self.name {
            tag.insert("CustomName".to_owned(), component::encode(name));
        }
        tag.insert("BrewTime".to_owned(), Tag::Int(self.brew_time));
        tag.insert("total_brew_time".to_owned(), Tag::Int(self.total_brew_time));
        save_items(tag, &self.items, true);
        tag.insert("Fuel".to_owned(), Tag::Int(self.fuel));
        tag.insert("total_fuel".to_owned(), Tag::Int(self.total_fuel));
        tag.insert(
            "speed_multiplier".to_owned(),
            Tag::Float(self.speed_multiplier),
        );
    }

    pub fn data(&self) -> [i32; 4] {
        [
            self.brew_time,
            self.fuel,
            self.total_brew_time,
            self.total_fuel,
        ]
    }
}
