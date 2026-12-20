use calcite_ai::{Hand, ItemHands};

use super::world::World;

impl ItemHands for World {
    fn using_item(&self) -> bool {
        self.hunt.using
    }

    fn start_using_item(&mut self, hand: Hand) {
        if self.hunt.using {
            return;
        }
        self.hunt.using = true;
        self.hunt.using_ticks = 0;
        let hand = match hand {
            Hand::Main => "MAIN_HAND",
            Hand::Off => "OFF_HAND",
        };
        self.events.push(format!("startUsing {hand}"));
    }

    fn stop_using_item(&mut self) {
        self.hunt.using = false;
        self.hunt.using_ticks = 0;
        self.events.push("stopUsing".to_owned());
    }

    fn ticks_using_item(&self) -> i32 {
        if self.hunt.using {
            self.hunt.using_ticks
        } else {
            0
        }
    }
}
