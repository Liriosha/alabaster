use calcite_data::{BrewingRecipe, RecipeData, crafting_remainder, recipes};
use calcite_items::{ItemStack, Patch};

use super::{FUEL_SLOT, find_recipe, is_brewing_fuel, is_reagent};
use crate::world::Level;
use crate::world::block_entities::{BrewingStand, Data, INGREDIENT_SLOT};
use crate::world::blocks::{Pos, UPDATE_CLIENTS};
use crate::world::cooking::{created, item_id};
use crate::world::interaction::with_bool;

const BOTTLES: usize = 3;
const BREWING_TIME: f32 = 400.0;
const NORMAL_SPEED: f32 = 1.0;
const BREW_EVENT: i32 = 1035;
const AIR: &str = "minecraft:air";
const HAS_BOTTLE: [&str; BOTTLES] = ["has_bottle_0", "has_bottle_1", "has_bottle_2"];

#[derive(Default)]
struct Step {
    refueled: bool,
    changed: bool,
    brewed: bool,
    bottles: Option<[bool; BOTTLES]>,
    spills: Vec<ItemStack>,
}

fn present(stack: Option<ItemStack>) -> Option<ItemStack> {
    stack.filter(|stack| !stack.is_empty())
}

fn shrink_leaving_remainder(slot: &mut Option<ItemStack>) -> Option<ItemStack> {
    let stack = slot.as_mut()?;
    let remainder = crafting_remainder(stack.item)
        .map(|(item, count)| ItemStack::new(item, count, Patch::default()));
    stack.count -= 1;
    let used_up = stack.count <= 0;
    let spill = match remainder {
        Some(remainder) if used_up => {
            *slot = Some(remainder);
            None
        }
        remainder => remainder,
    };
    *slot = present(slot.take());
    spill
}

struct Fueling {
    uses: i32,
    speed_multiplier: f32,
}

fn next_fuel(stand: &BrewingStand) -> Option<ItemStack> {
    stand.items[FUEL_SLOT]
        .as_ref()
        .filter(|fuel| stand.fuel <= 0 && is_brewing_fuel(fuel))
        .cloned()
}

fn refuel(stand: &mut BrewingStand, fueling: Option<Fueling>, step: &mut Step) {
    let Some(fueling) = fueling else {
        return;
    };
    stand.fuel = fueling.uses;
    stand.total_fuel = stand.fuel;
    stand.speed_multiplier = fueling.speed_multiplier;
    step.spills
        .extend(shrink_leaving_remainder(&mut stand.items[FUEL_SLOT]));
    step.refueled = true;
}

fn recipe_for<'a>(
    stand: &mut BrewingStand,
    data: &'a RecipeData,
    bottle: usize,
) -> Option<&'a BrewingRecipe> {
    let (Some(input), Some(reagent)) = (&stand.items[bottle], &stand.items[INGREDIENT_SLOT]) else {
        return None;
    };
    let recipe = find_recipe(data, input, reagent, stand.last_recipe.as_deref())?;
    stand.last_recipe = Some(data.recipe(recipe.recipe).name.clone());
    Some(recipe)
}

fn brewable(stand: &mut BrewingStand) -> bool {
    if !stand.items[INGREDIENT_SLOT]
        .as_ref()
        .is_some_and(is_reagent)
    {
        return false;
    }
    let data = recipes();
    (0..BOTTLES)
        .any(|bottle| stand.items[bottle].is_some() && recipe_for(stand, &data, bottle).is_some())
}

fn brew(stand: &mut BrewingStand, step: &mut Step) {
    let data = recipes();
    for bottle in 0..BOTTLES {
        if let Some(recipe) = recipe_for(stand, &data, bottle) {
            stand.items[bottle] = created(&recipe.result);
        }
    }
    step.spills
        .extend(shrink_leaving_remainder(&mut stand.items[INGREDIENT_SLOT]));
    step.brewed = true;
}

fn tick(stand: &mut BrewingStand, fueling: Option<Fueling>) -> Step {
    let mut step = Step::default();
    refuel(stand, fueling, &mut step);
    let brewable = brewable(stand);
    let ingredient = stand.items[INGREDIENT_SLOT]
        .as_ref()
        .map_or(item_id(AIR), |stack| stack.item);
    if stand.brew_time > 0 {
        stand.brew_time -= 1;
        if stand.brew_time == 0 && brewable {
            brew(stand, &mut step);
        } else if !brewable || stand.ingredient != Some(ingredient) {
            stand.brew_time = 0;
        }
        step.changed = true;
    } else if brewable && stand.fuel > 0 {
        let speed = if stand.speed_multiplier > 0.0 {
            stand.speed_multiplier
        } else {
            NORMAL_SPEED
        };
        stand.fuel -= 1;
        stand.brew_time = (BREWING_TIME / speed).ceil() as i32;
        stand.total_brew_time = stand.brew_time;
        stand.ingredient = Some(ingredient);
        step.changed = true;
    }
    let bottles = [0, 1, 2].map(|bottle| stand.items[bottle].is_some());
    if stand.bottles != Some(bottles) {
        stand.bottles = Some(bottles);
        step.bottles = Some(bottles);
    }
    step
}

fn stand_at(level: &mut Level, pos: Pos) -> Option<&mut BrewingStand> {
    match &mut level.block_entity_mut(pos)?.data {
        Data::Brewing(stand) => Some(stand),
        _ => None,
    }
}

impl Level {
    pub(in crate::world) fn tick_brewing(&mut self, pos: Pos) {
        let state = self.block(pos);
        let Some(stand) = stand_at(self, pos) else {
            return;
        };
        let fueling = next_fuel(stand).map(|fuel| Fueling {
            uses: self.fuel_uses(&fuel, pos),
            speed_multiplier: self.fuel_speed(&fuel, pos),
        });
        let Some(stand) = stand_at(self, pos) else {
            return;
        };
        let mut step = tick(stand, fueling);
        for spill in std::mem::take(&mut step.spills) {
            self.spill(pos, spill);
        }
        if step.refueled {
            self.block_entity_changed(pos);
        }
        if step.brewed {
            self.level_event(BREW_EVENT, pos, 0);
        }
        if step.changed {
            self.block_entity_changed(pos);
        }
        if let Some(bottles) = step.bottles {
            let updated = HAS_BOTTLE
                .iter()
                .zip(bottles)
                .fold(state, |state, (name, has)| with_bool(state, name, has));
            self.set_block(pos, updated, UPDATE_CLIENTS);
        }
    }
}
