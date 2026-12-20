use calcite_random::RandomSource;

use super::random_pos::default_random_pos;
use crate::flags::{Flag, Flags};
use crate::mob::MobView;
use crate::selector::{Goal, adjusted_tick_delay};

const CRAZY_HORIZONTAL: i32 = 5;
const CRAZY_VERTICAL: i32 = 4;
const BUCK_CHANCE: i32 = 50;
const TEMPER_GAIN: i32 = 5;
const TAME_FAILED_EVENT: u8 = 6;
const STAND_ROLL: i32 = 1000;
const STAND_CHANCE: i32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passenger {
    Player(i32),
    Other,
}

pub trait HorseView: MobView {
    fn mob_controlled(&self) -> bool;

    fn tamed(&self) -> bool;

    fn is_vehicle(&self) -> bool;

    fn first_passenger(&self) -> Option<Passenger>;

    fn temper(&self) -> i32;

    fn max_temper(&self) -> i32;

    fn modify_temper(&mut self, amount: i32);

    fn tame_with_name(&mut self, player: i32);

    fn eject_passengers(&mut self);

    fn make_mad(&mut self);

    fn entity_event(&mut self, event: u8);

    fn immobile(&self) -> bool;

    fn ambient_stand_interval(&self) -> i32;

    fn stand_if_possible(&mut self);

    fn play_ambient_stand_sound(&mut self);
}

pub struct RunAroundLikeCrazyGoal {
    speed_modifier: f64,
    wanted: [f64; 3],
}

impl RunAroundLikeCrazyGoal {
    pub fn new(speed_modifier: f64) -> RunAroundLikeCrazyGoal {
        RunAroundLikeCrazyGoal {
            speed_modifier,
            wanted: [0.0; 3],
        }
    }

    fn buck<C: HorseView>(mob: &mut C) {
        let Some(passenger) = mob.first_passenger() else {
            return;
        };
        if let Passenger::Player(player) = passenger {
            let temper = mob.temper();
            let max_temper = mob.max_temper();
            if max_temper > 0 && mob.random().next_int_bounded(max_temper) < temper {
                mob.tame_with_name(player);
                return;
            }
            mob.modify_temper(TEMPER_GAIN);
        }
        mob.eject_passengers();
        mob.make_mad();
        mob.entity_event(TAME_FAILED_EVENT);
    }
}

impl<C: HorseView> Goal<C> for RunAroundLikeCrazyGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if mob.mob_controlled() || mob.tamed() || !mob.is_vehicle() {
            return false;
        }
        let Some(wanted) = default_random_pos(mob, CRAZY_HORIZONTAL, CRAZY_VERTICAL) else {
            return false;
        };
        self.wanted = wanted;
        true
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        !mob.tamed() && !mob.navigation_done() && mob.is_vehicle()
    }

    fn start(&mut self, mob: &mut C) {
        mob.move_to(self.wanted, self.speed_modifier);
    }

    fn tick(&mut self, mob: &mut C) {
        if mob.tamed() {
            return;
        }
        let bound = adjusted_tick_delay(false, BUCK_CHANCE);
        if mob.random().next_int_bounded(bound) == 0 {
            RunAroundLikeCrazyGoal::buck(mob);
        }
    }
}

pub struct RandomStandGoal {
    next_stand: i32,
}

impl RandomStandGoal {
    pub fn new(ambient_stand_interval: i32) -> RandomStandGoal {
        RandomStandGoal {
            next_stand: -ambient_stand_interval,
        }
    }
}

impl<C: HorseView> Goal<C> for RandomStandGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        self.next_stand += 1;
        if self.next_stand <= 0 || mob.random().next_int_bounded(STAND_ROLL) >= self.next_stand {
            return false;
        }
        self.next_stand = -mob.ambient_stand_interval();
        !mob.immobile() && mob.random().next_int_bounded(STAND_CHANCE) == 0
    }

    fn can_continue_to_use(&mut self, _mob: &mut C) -> bool {
        false
    }

    fn start(&mut self, mob: &mut C) {
        mob.stand_if_possible();
        mob.play_ambient_stand_sound();
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }
}
