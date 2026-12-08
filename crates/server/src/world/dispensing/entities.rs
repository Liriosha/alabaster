use calcite_items::ItemStack;

use super::super::Level;
use super::super::interaction::Effect;
use super::{Dispensed, Source};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Equip,
    Shear,
    Place,
    Registered,
    Swallow,
    Tnt,
    Ignite,
}

pub struct EntityDispense {
    pub source: Source,
    pub stack: ItemStack,
    pub reach: Reach,
}

impl Level {
    pub(super) fn defer_to_entities(
        &mut self,
        source: Source,
        stack: ItemStack,
        reach: Reach,
    ) -> Dispensed {
        self.queue_effect(Effect::Dispense(Box::new(EntityDispense {
            source,
            stack,
            reach,
        })));
        Dispensed::Deferred
    }

    pub fn finish_dispense(&mut self, source: Source, kept: ItemStack, success: bool) {
        self.dispensed(source, success);
        self.store_dispensed(source, kept);
    }

    pub fn finish_dispense_with(&mut self, source: Source, kept: ItemStack, event: i32) {
        self.dispense_click(source, event);
        self.store_dispensed(source, kept);
    }

    pub fn spit_and_finish(&mut self, source: Source, stack: ItemStack) {
        let kept = self.spit(source, stack);
        self.finish_dispense(source, kept, true);
    }

    pub fn dispense_unreached(&mut self, request: EntityDispense) {
        match request.reach {
            Reach::Equip | Reach::Swallow => self.spit_and_finish(request.source, request.stack),
            Reach::Shear => self.finish_dispense(request.source, request.stack, false),
            Reach::Tnt => {
                let done = self.dispense_tnt(request.source, request.stack);
                self.finish_dispense(request.source, done.kept, done.success);
            }
            Reach::Ignite => {
                let done = self.dispense_flint_and_steel(request.source, request.stack);
                self.finish_dispense(request.source, done.kept, done.success);
            }
            Reach::Place | Reach::Registered => {}
        }
    }
}

impl Level {
    pub fn dispense_boat_fallback(&mut self, source: Source, stack: ItemStack) {
        let kept = self.dispense_default(source, stack);
        self.finish_dispense(source, kept, true);
    }
}
