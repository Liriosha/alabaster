use calcite_random::RandomSource;

use super::look::Gaze;
use super::restriction::MoveTowardsRestrictionGoal;
use super::stroll::RandomStrollGoal;
use crate::combat::CombatView;
use crate::flags::{Flag, Flags};
use crate::mob::Glimpse;
use crate::selector::Goal;
use crate::targeting::eye_origin;

const WINDUP_TICKS: i32 = -10;
const LASER_LOOK_TURN: f32 = 90.0;
const RELEASE_DISTANCE_SQR: f64 = 9.0;
const LASER_DAMAGE: f32 = 1.0;
const HARD_BONUS: f32 = 2.0;
const ELDER_BONUS: f32 = 2.0;
const KIN_VERTICAL_SCAN: f64 = 3.0;

pub struct Kin {
    pub glimpse: Glimpse,
    pub seen_by_anyone: bool,
    pub visibility: f64,
}

pub trait GuardianView: CombatView {
    fn elder(&self) -> bool;

    fn attack_duration(&self) -> i32;

    fn set_active_attack_target(&mut self, target: i32);

    fn announce_attack(&mut self);

    fn hard(&self) -> bool;

    fn fire_laser(&mut self, target: i32, magic_damage: f32);

    fn need_sync(&mut self);

    fn trigger_stroll(&mut self);

    fn take_stroll_trigger(&mut self) -> bool;

    fn guardians_nearby(&self, inflate: [f64; 3]) -> Vec<Kin>;
}

fn living_target<C: GuardianView>(mob: &C) -> Option<Glimpse> {
    mob.target().and_then(|id| mob.glimpse(id))
}

fn look_at_target<C: GuardianView>(mob: &mut C, target: &Glimpse) {
    let wanted = [target.position[0], target.eye_y, target.position[2]];
    mob.controls()
        .look
        .set_look_at_with(wanted, LASER_LOOK_TURN, LASER_LOOK_TURN);
}

#[derive(Default)]
pub struct GuardianAttackGoal {
    attack_time: i32,
}

impl<C: GuardianView> Goal<C> for GuardianAttackGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        living_target(mob).is_some_and(|target| target.alive)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.can_use(mob)
            && (mob.elder()
                || living_target(mob).is_some_and(|target| {
                    mob.distance_to_sqr(target.position) > RELEASE_DISTANCE_SQR
                }))
    }

    fn start(&mut self, mob: &mut C) {
        self.attack_time = WINDUP_TICKS;
        mob.stop_navigation();
        if let Some(target) = living_target(mob) {
            look_at_target(mob, &target);
        }
        mob.need_sync();
    }

    fn stop(&mut self, mob: &mut C) {
        mob.set_active_attack_target(0);
        mob.set_target(None);
        mob.trigger_stroll();
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        let Some(target) = living_target(mob) else {
            return;
        };
        mob.stop_navigation();
        look_at_target(mob, &target);
        if !mob.has_line_of_sight(&target) {
            mob.set_target(None);
            return;
        }
        self.attack_time += 1;
        if self.attack_time == 0 {
            mob.set_active_attack_target(target.id);
            mob.announce_attack();
        } else if self.attack_time >= mob.attack_duration() {
            mob.fire_laser(target.id, laser_damage(mob.hard(), mob.elder()));
            mob.set_target(None);
        }
    }
}

fn laser_damage(hard: bool, elder: bool) -> f32 {
    let mut damage = LASER_DAMAGE;
    if hard {
        damage += HARD_BONUS;
    }
    if elder {
        damage += ELDER_BONUS;
    }
    damage
}

pub struct GuardianStrollGoal {
    stroll: RandomStrollGoal,
}

impl GuardianStrollGoal {
    pub fn new(speed_modifier: f64, interval: i32) -> GuardianStrollGoal {
        GuardianStrollGoal {
            stroll: RandomStrollGoal::with(speed_modifier, interval, true),
        }
    }
}

impl<C: GuardianView> Goal<C> for GuardianStrollGoal {
    fn debug_name(&self) -> &'static str {
        "RandomStrollGoal"
    }

    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if mob.take_stroll_trigger() {
            self.stroll.trigger();
        }
        Goal::<C>::can_use(&mut self.stroll, mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_continue_to_use(&mut self.stroll, mob)
    }

    fn start(&mut self, mob: &mut C) {
        Goal::<C>::start(&mut self.stroll, mob);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.stroll, mob);
    }
}

pub struct GuardianRestrictionGoal {
    towards: MoveTowardsRestrictionGoal,
}

impl GuardianRestrictionGoal {
    pub fn new(speed_modifier: f64) -> GuardianRestrictionGoal {
        GuardianRestrictionGoal {
            towards: MoveTowardsRestrictionGoal::new(speed_modifier),
        }
    }
}

impl<C: GuardianView> Goal<C> for GuardianRestrictionGoal {
    fn debug_name(&self) -> &'static str {
        "MoveTowardsRestrictionGoal"
    }

    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_use(&mut self.towards, mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_continue_to_use(&mut self.towards, mob)
    }

    fn start(&mut self, mob: &mut C) {
        Goal::<C>::start(&mut self.towards, mob);
    }
}

pub struct LookAtGuardianGoal {
    gaze: Gaze,
}

impl LookAtGuardianGoal {
    pub fn new(look_distance: f32, probability: f32) -> LookAtGuardianGoal {
        LookAtGuardianGoal {
            gaze: Gaze::new(look_distance, probability, false),
        }
    }
}

impl<C: GuardianView> Goal<C> for LookAtGuardianGoal {
    fn debug_name(&self) -> &'static str {
        "LookAtPlayerGoal"
    }

    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Look])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if mob.random().next_float() >= self.gaze.probability {
            return false;
        }
        let distance = f64::from(self.gaze.look_distance);
        let origin = eye_origin(mob);
        let targeting = self.gaze.targeting();
        let mut best: Option<(f64, i32)> = None;
        for kin in mob.guardians_nearby([distance, KIN_VERTICAL_SCAN, distance]) {
            if !targeting.test(mob, &kin.glimpse, kin.seen_by_anyone, kin.visibility) {
                continue;
            }
            let distance = kin.glimpse.distance_to_sqr(origin);
            if best.is_none_or(|(nearest, _)| distance < nearest) {
                best = Some((distance, kin.glimpse.id));
            }
        }
        self.gaze.look_at = best.map(|(_, id)| id);
        self.gaze.look_at.is_some()
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.gaze.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        self.gaze.start(mob);
    }

    fn stop(&mut self, _mob: &mut C) {
        self.gaze.look_at = None;
    }

    fn tick(&mut self, mob: &mut C) {
        self.gaze.tick(mob);
    }
}
