use calcite_ai::{HorseView, ItemUserView, Passenger};

use super::bits;
use super::world::World;

pub const MAX_TEMPER: i32 = 100;
pub const STAND_INTERVAL: i32 = 40;
pub const MILK: &str = "milk";
pub const REAPPEARED: &str = "reappeared";

#[derive(Default)]
pub struct Stable {
    pub tamed: bool,
    pub passenger: Option<Passenger>,
    pub mob_controlled: bool,
    pub temper: i32,
    pub immobile: bool,
    pub stand_sound: bool,
    pub drink: bool,
    pub drink_quietly: bool,
}

impl HorseView for World {
    fn mob_controlled(&self) -> bool {
        self.hunt.stable.mob_controlled
    }

    fn tamed(&self) -> bool {
        self.hunt.stable.tamed
    }

    fn is_vehicle(&self) -> bool {
        self.hunt.stable.passenger.is_some()
    }

    fn first_passenger(&self) -> Option<Passenger> {
        self.hunt.stable.passenger
    }

    fn temper(&self) -> i32 {
        self.hunt.stable.temper
    }

    fn max_temper(&self) -> i32 {
        MAX_TEMPER
    }

    fn modify_temper(&mut self, amount: i32) {
        let stable = &mut self.hunt.stable;
        stable.temper = (stable.temper + amount).clamp(0, MAX_TEMPER);
    }

    fn tame_with_name(&mut self, player: i32) {
        self.events.push(format!("tame {player}"));
        self.hunt.stable.tamed = true;
    }

    fn eject_passengers(&mut self) {
        self.events.push("eject".to_owned());
        self.hunt.stable.passenger = None;
    }

    fn make_mad(&mut self) {
        self.events.push("mad".to_owned());
    }

    fn entity_event(&mut self, event: u8) {
        self.events.push(format!("event {event}"));
    }

    fn immobile(&self) -> bool {
        self.hunt.stable.immobile
    }

    fn ambient_stand_interval(&self) -> i32 {
        STAND_INTERVAL
    }

    fn stand_if_possible(&mut self) {
        self.events.push("stand".to_owned());
    }

    fn play_ambient_stand_sound(&mut self) {
        if self.hunt.stable.stand_sound {
            self.events.push(format!("sound {}", bits(1.0)));
        }
    }
}

impl ItemUserView<&'static str, &'static str> for World {
    fn hold_in_main_hand(&mut self, item: Option<&&'static str>) {
        self.events.push(format!(
            "hold mainhand {}",
            item.map_or("empty", |item| *item)
        ));
    }

    fn play_sound(&mut self, _sound: &&'static str, _volume: f32, pitch: f32) {
        self.events.push(format!("sound {}", bits(pitch)));
    }
}
