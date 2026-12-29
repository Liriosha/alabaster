use calcite_ai::{ArcherView, Glimpse, Hand, SunView};

use super::world::World;

const NORMAL_INTERVAL: i32 = 40;
const HARD_INTERVAL: i32 = 20;

impl World {
    pub fn bow_interval_now(&self) -> i32 {
        if self.hunt.hard {
            HARD_INTERVAL
        } else {
            NORMAL_INTERVAL
        }
    }
}

impl ArcherView for World {
    fn holding_bow(&self) -> bool {
        self.hunt.bow
    }

    fn bow_hand(&self) -> Hand {
        if self.hunt.bow { Hand::Main } else { Hand::Off }
    }

    fn bow_interval(&self) -> i32 {
        self.hunt.bow_interval
    }

    fn vehicle_look_at(&mut self, _target: &Glimpse) {}
}

impl SunView for World {
    fn head_empty(&self) -> bool {
        !self.hunt.helmet
    }

    fn set_avoid_sun(&mut self, avoid: bool) {
        self.events.push(format!("avoidSun {avoid}"));
    }

    fn can_see_sky(&self, [x, y, z]: [i32; 3]) -> bool {
        (x.wrapping_mul(3)
            .wrapping_add(z.wrapping_mul(5))
            .wrapping_add(y))
        .rem_euclid(4)
            != 0
    }
}
