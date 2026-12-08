use calcite_items::ItemStack;

use super::Game;
use super::enchanted_conditions::tool_checks;
use super::entities::{Member, mob};
use crate::physics::Aabb;
use crate::world::dispensing::Source;

const CHEST: &str = "minecraft:chest";
const BRUSH: &str = "minecraft:brush";
const BRUSH_WEAR: i32 = 16;

impl Game {
    pub(super) fn dispense_tool_on_mobs(
        &mut self,
        level: usize,
        area: &Aabb,
        source: Source,
        stack: &ItemStack,
    ) -> bool {
        if mob::held_is(stack, CHEST) {
            self.dispense_chest(level, area, source, stack);
            return true;
        }
        if mob::held_is(stack, BRUSH) {
            self.dispense_brush(level, area, source, stack);
            return true;
        }
        false
    }

    fn mobs_in(
        &self,
        level: usize,
        area: &Aabb,
        wanted: impl Fn(&super::entities::Entity) -> bool,
    ) -> Vec<i32> {
        self.entities[level]
            .members_near(area)
            .into_iter()
            .filter_map(|member| match member {
                Member::Entity(id) => Some(id),
                Member::Player(_) => None,
            })
            .filter(|id| {
                self.entities[level]
                    .get(*id)
                    .is_some_and(|entity| entity.bounding_box().intersects(area) && wanted(entity))
            })
            .collect()
    }

    fn dispense_chest(&mut self, level: usize, area: &Aabb, source: Source, stack: &ItemStack) {
        for id in self.mobs_in(level, area, mob::equine::takes_dispensed_chest) {
            let chested = self.entities[level].get_mut(id).and_then(|entity| {
                mob::equine::set_steed_slot(entity, mob::equine::CHEST_SLOT, stack.clone())
            });
            if chested == Some(true) {
                let mut kept = stack.clone();
                kept.count -= 1;
                self.shared.world.levels[level].finish_dispense(source, kept, true);
                return;
            }
        }
        self.shared.world.levels[level].spit_and_finish(source, stack.clone());
    }

    fn dispense_brush(&mut self, level: usize, area: &Aabb, source: Source, stack: &ItemStack) {
        let armadillos = self.mobs_in(level, area, mob::is_mob);
        let mut kept = stack.clone();
        let brushed = armadillos.into_iter().any(|id| {
            self.affect_mob(level, id, |entity, _, effects| {
                mob::brush_by_dispenser(entity, stack, effects)
            }) == Some(true)
        });
        if brushed {
            let tool = kept.clone();
            kept.hurt_and_break_unowned(
                BRUSH_WEAR,
                &mut tool_checks(&self.shared.world.levels[level], &tool),
            );
        } else {
            self.brush_dispenser_failed = true;
        }
        self.shared.world.levels[level].finish_dispense(source, kept, !self.brush_dispenser_failed);
    }
}
