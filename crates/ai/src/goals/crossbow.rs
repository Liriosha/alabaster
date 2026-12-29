use calcite_random::RandomSource;

use crate::flags::{Flag, Flags};
use crate::goals::ranged::RangedAttackMob;
use crate::hands::{Hand, ItemHands};
use crate::mob::Glimpse;
use crate::selector::Goal;

const PATH_DELAY_MIN: i32 = 20;
const PATH_DELAY_MAX: i32 = 40;
const SEE_TIME_TO_STOP: i32 = 5;
const ATTACK_DELAY: i32 = 20;
const ATTACK_DELAY_SPREAD: i32 = 20;
const LOOK_SPEED: f32 = 30.0;
const WALK_SHARE: f64 = 0.5;
const SHOT_POWER: f32 = 1.0;

pub trait CrossbowView: RangedAttackMob + ItemHands {
    fn holding_crossbow(&self) -> bool;

    fn crossbow_hand(&self) -> Hand;

    fn charge_duration(&mut self) -> i32;

    fn release_using_item(&mut self);

    fn set_charging_crossbow(&mut self, charging: bool);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CrossbowState {
    Uncharged,
    Charging,
    Charged,
    ReadyToAttack,
}

pub struct RangedCrossbowAttackGoal {
    state: CrossbowState,
    speed_modifier: f64,
    attack_radius_sqr: f32,
    see_time: i32,
    attack_delay: i32,
    update_path_delay: i32,
}

impl RangedCrossbowAttackGoal {
    pub fn new(speed_modifier: f64, attack_radius: f32) -> RangedCrossbowAttackGoal {
        RangedCrossbowAttackGoal {
            state: CrossbowState::Uncharged,
            speed_modifier,
            attack_radius_sqr: attack_radius * attack_radius,
            see_time: 0,
            attack_delay: 0,
            update_path_delay: 0,
        }
    }

    fn target<C: CrossbowView>(mob: &C) -> Option<Glimpse> {
        mob.target()
            .and_then(|id| mob.glimpse(id))
            .filter(|target| target.alive)
    }

    fn update_sight(&mut self, sees: bool) {
        if sees != (self.see_time > 0) {
            self.see_time = 0;
        }
        self.see_time += if sees { 1 } else { -1 };
    }

    fn approach<C: CrossbowView>(&mut self, mob: &mut C, target: &Glimpse) -> bool {
        let distance = mob.distance_to_sqr(target.position);
        let needs_to_move = (distance > f64::from(self.attack_radius_sqr)
            || self.see_time < SEE_TIME_TO_STOP)
            && self.attack_delay == 0;
        if needs_to_move {
            self.update_path_delay -= 1;
            if self.update_path_delay <= 0 {
                let speed = if self.state == CrossbowState::Uncharged {
                    self.speed_modifier
                } else {
                    self.speed_modifier * WALK_SHARE
                };
                mob.move_to_entity(target.id, speed);
                self.update_path_delay = mob
                    .random()
                    .next_int_bounded(PATH_DELAY_MAX - PATH_DELAY_MIN + 1)
                    + PATH_DELAY_MIN;
            }
        } else {
            self.update_path_delay = 0;
            mob.stop_navigation();
        }
        needs_to_move
    }

    fn load<C: CrossbowView>(
        &mut self,
        mob: &mut C,
        target: &Glimpse,
        needs_to_move: bool,
        sees: bool,
    ) {
        match self.state {
            CrossbowState::Uncharged => {
                if !needs_to_move {
                    let hand = mob.crossbow_hand();
                    mob.start_using_item(hand);
                    self.state = CrossbowState::Charging;
                    mob.set_charging_crossbow(true);
                }
            }
            CrossbowState::Charging => {
                if !mob.using_item() {
                    self.state = CrossbowState::Uncharged;
                }
                if mob.ticks_using_item() >= mob.charge_duration() {
                    mob.release_using_item();
                    self.state = CrossbowState::Charged;
                    self.attack_delay =
                        ATTACK_DELAY + mob.random().next_int_bounded(ATTACK_DELAY_SPREAD);
                    mob.set_charging_crossbow(false);
                }
            }
            CrossbowState::Charged => {
                self.attack_delay -= 1;
                if self.attack_delay == 0 {
                    self.state = CrossbowState::ReadyToAttack;
                }
            }
            CrossbowState::ReadyToAttack => {
                if sees {
                    mob.perform_ranged_attack(target.id, SHOT_POWER);
                    self.state = CrossbowState::Uncharged;
                }
            }
        }
    }
}

impl<C: CrossbowView> Goal<C> for RangedCrossbowAttackGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        RangedCrossbowAttackGoal::target(mob).is_some() && mob.holding_crossbow()
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        RangedCrossbowAttackGoal::target(mob).is_some()
            && (self.can_use(mob) || !mob.navigation_done())
            && mob.holding_crossbow()
    }

    fn stop(&mut self, mob: &mut C) {
        mob.set_aggressive(false);
        mob.set_target(None);
        self.see_time = 0;
        if mob.using_item() {
            mob.stop_using_item();
            mob.set_charging_crossbow(false);
        }
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        let Some(target) = mob.target().and_then(|id| mob.glimpse(id)) else {
            return;
        };
        let sees = mob.has_line_of_sight(&target);
        self.update_sight(sees);
        let needs_to_move = self.approach(mob, &target);
        mob.controls().look.set_look_at_with(
            [target.position[0], target.eye_y, target.position[2]],
            LOOK_SPEED,
            LOOK_SPEED,
        );
        self.load(mob, &target, needs_to_move, sees);
    }
}
