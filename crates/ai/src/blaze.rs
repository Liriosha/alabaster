use calcite_random::RandomSource;

use crate::combat::{CombatView, can_attack};
use crate::controls::Controlled;

const HEIGHT_OFFSET_INTERVAL: i32 = 100;
const HEIGHT_OFFSET_MEAN: f64 = 0.5;
const HEIGHT_OFFSET_SPREAD: f64 = 6.891;
const DEFAULT_HEIGHT_OFFSET: f32 = 0.5;
const RISE_SPEED: f64 = 0.3f32 as f64;
const RISE_RATE: f64 = 0.3f32 as f64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlazeHover {
    pub next_height_offset_change_tick: i32,
    pub allowed_height_offset: f32,
}

impl Default for BlazeHover {
    fn default() -> BlazeHover {
        BlazeHover {
            next_height_offset_change_tick: 0,
            allowed_height_offset: DEFAULT_HEIGHT_OFFSET,
        }
    }
}

impl BlazeHover {
    pub fn custom_server_ai_step<C: CombatView>(&mut self, mob: &mut C) -> bool {
        self.next_height_offset_change_tick -= 1;
        if self.next_height_offset_change_tick <= 0 {
            self.next_height_offset_change_tick = HEIGHT_OFFSET_INTERVAL;
            self.allowed_height_offset =
                mob.random()
                    .triangle(HEIGHT_OFFSET_MEAN, HEIGHT_OFFSET_SPREAD) as f32;
        }
        let Some(target) = mob.target().and_then(|id| mob.combatant(id)) else {
            return false;
        };
        let body = mob.body();
        if target.glimpse.eye_y > body.eye_y() + f64::from(self.allowed_height_offset)
            && can_attack(mob, &target)
        {
            let rise = (RISE_SPEED - body.delta_movement()[1]) * RISE_RATE;
            mob.parts().0.push([0.0, rise, 0.0]);
            return true;
        }
        false
    }
}
