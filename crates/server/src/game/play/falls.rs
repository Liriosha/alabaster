use calcite_loot::EntityFacts;

use super::PlayListener;
use super::combat::Arena;

#[derive(Default)]
pub struct Falls {
    start: Option<[f64; 3]>,
    explosion_cause: Option<Box<EntityFacts>>,
    lava_ride: Option<[f64; 3]>,
}

impl Falls {
    pub fn blasted_by(&mut self, cause: Option<EntityFacts>) {
        self.explosion_cause = cause.map(Box::new);
    }

    pub fn forget_body(&mut self) {
        self.start = None;
        self.lava_ride = None;
    }

    pub fn ride(&mut self, position: [f64; 3], in_lava: bool) -> Option<[f64; 3]> {
        if !in_lava {
            self.lava_ride = None;
            return None;
        }
        match self.lava_ride {
            Some(start) => Some(start),
            None => {
                self.lava_ride = Some(position);
                None
            }
        }
    }
}

impl PlayListener {
    pub(super) fn take_fall(&mut self) -> Option<[f64; 3]> {
        if !self.movement.body.take_fall_reset() {
            return None;
        }
        let start = self.falls.start.take();
        start.filter(|_| self.entity_data.health() > 0.0)
    }

    pub(super) fn settle_fall(&mut self, arena: &mut Arena) {
        if let Some(start) = self.take_fall() {
            let position = self.movement.body.position;
            self.trigger(arena, |advancements, rewards| {
                advancements.fall_from_height(start, position, rewards)
            });
        }
    }

    pub(super) fn track_start_falling(&mut self) -> Option<([f64; 3], Option<Box<EntityFacts>>)> {
        if self.movement.body.fall_distance <= 0.0 || self.falls.start.is_some() {
            return None;
        }
        let position = self.movement.body.position;
        self.falls.start = Some(position);
        let impact = self.take_explosion_impact();
        let cause = self.falls.explosion_cause.take();
        impact
            .filter(|impact| impact[1] <= position[1])
            .map(|impact| (impact, cause))
    }
}
