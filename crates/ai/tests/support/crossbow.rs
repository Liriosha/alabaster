use calcite_ai::{CrossbowView, Hand, ItemHands};

use super::world::World;

const CHARGE_TICKS: i32 = 25;
pub const MAIN_HAND: i32 = 1;

impl CrossbowView for World {
    fn holding_crossbow(&self) -> bool {
        self.hunt.crossbow != 0
    }

    fn crossbow_hand(&self) -> Hand {
        if self.hunt.crossbow == MAIN_HAND {
            Hand::Main
        } else {
            Hand::Off
        }
    }

    fn charge_duration(&mut self) -> i32 {
        CHARGE_TICKS
    }

    fn release_using_item(&mut self) {
        self.events.push("release".to_owned());
        self.stop_using_item();
    }

    fn set_charging_crossbow(&mut self, charging: bool) {
        self.events.push(format!("charging {charging}"));
    }
}
