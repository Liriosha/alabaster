use calcite_ai::Home;
use calcite_items::EquipmentSlot;

use super::happy_ghast_brain;
use super::view::MobCtx;

const UNHARNESSED_RADIUS: i32 = 64;
const HARNESSED_RADIUS: i32 = 32;
const HOME_SLACK: i32 = 16;

pub struct HappyGhastCtx<'a> {
    pub halt_brain: &'a mut bool,
}

impl MobCtx<'_> {
    pub(super) fn happy_ghast_custom_server_ai_step(&mut self) {
        let halt = self
            .happy_ghast
            .as_mut()
            .is_some_and(|ghast| std::mem::take(ghast.halt_brain));
        if let Some(mut brain) = self.brain.take() {
            if self.baby {
                brain.tick(self);
                self.brain = Some(brain);
                happy_ghast_brain::update_activity(self);
            } else {
                if halt {
                    brain.stop_all(self);
                    if let Some(mind) = self.mind.as_deref_mut() {
                        mind.memories.clear();
                    }
                }
                self.brain = Some(brain);
            }
        }
        self.check_happy_ghast_restriction();
        if let Some(animal) = self.animal.as_deref_mut() {
            animal.custom_server_ai_step();
        }
    }

    fn check_happy_ghast_restriction(&mut self) {
        let leashed = self
            .leash
            .as_ref()
            .is_some_and(|leash| leash.holder().is_some());
        if leashed || self.carrying {
            return;
        }
        let radius = if !self.baby && self.equipment.get(EquipmentSlot::Body).is_none() {
            UNHARNESSED_RADIUS
        } else {
            HARNESSED_RADIUS
        };
        let center = self.me.body.block_position();
        let reach = f64::from(radius + HOME_SLACK);
        let kept = self.home.is_some_and(|home| {
            distance_sqr(home.center, center) < reach * reach && home.radius == radius
        });
        if !kept {
            self.home = Some(Home { center, radius });
        }
    }
}

fn distance_sqr(a: [i32; 3], b: [i32; 3]) -> f64 {
    (0..3)
        .map(|axis| f64::from(a[axis] - b[axis]).powi(2))
        .sum()
}
