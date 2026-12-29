use calcite_ai::SpearUserView;

use super::world::World;

pub const SPEAR_USE_DURATION: i32 = 35;
const SLOW_CHARGE: f32 = 0.8;

#[derive(Default)]
pub struct Lance {
    pub armed: bool,
    pub mounted: bool,
    pub slow: bool,
}

impl SpearUserView for World {
    fn kinetic_use_duration(&self) -> Option<i32> {
        self.hunt.lance.armed.then_some(SPEAR_USE_DURATION)
    }

    fn charge_speed_modifier(&self) -> f32 {
        if self.hunt.lance.slow {
            SLOW_CHARGE
        } else {
            1.0
        }
    }

    fn is_passenger(&self) -> bool {
        self.hunt.lance.mounted
    }
}
