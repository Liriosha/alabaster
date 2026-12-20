use crate::brain::Activity;
use crate::brain::behavior::BrainView;

pub const PANIC_SPEED: f32 = 2.0;
pub const IDLE_IN_WATER_SPEED: f32 = 0.5;
pub const TEMPTED_SPEED: f32 = 1.25;

pub fn update_activity<C: BrainView>(mob: &mut C) {
    mob.mind_mut()
        .set_active_activity_to_first_valid(&[Activity::Idle]);
}
