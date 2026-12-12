use calcite_random::RandomSource;

use super::archery::look_at_rotation;
use super::target::NearestAttackableTargetGoal;
use crate::combat::{CombatTargeting, CombatView, Combatant, Prey};
use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::mob::Glimpse;
use crate::selector::{Goal, adjusted_tick_delay, reduced_tick_delay};

const FREEZE_RANGE_SQR: f64 = 256.0;
const LEAVE_CHANCE: i32 = 2000;
const TAKE_CHANCE: i32 = 20;
const LEAVE_REACH: f64 = 2.0;
const LEAVE_HEIGHT: f64 = 2.0;
const TAKE_REACH: f64 = 4.0;
const TAKE_HEIGHT: f64 = 3.0;
const AGGRO_DELAY: i32 = 5;
const LOOK_SPEED: f32 = 10.0;
const TOO_CLOSE_SQR: f64 = 16.0;
const TOO_FAR_SQR: f64 = 256.0;
const CHASE_DELAY: i32 = 30;
const SEARCH_INTERVAL: i32 = 10;

pub trait EndermanView: CombatView {
    fn carrying(&self) -> bool;

    fn mob_griefing(&self) -> bool;

    fn stared_at_by(&self, player: i32) -> bool;

    fn set_being_stared_at(&mut self);

    fn passenger(&self) -> bool;

    fn teleport(&mut self) -> bool;

    fn teleport_towards(&mut self, target: &Glimpse) -> bool;

    fn leave_block(&mut self, block: [i32; 3]);

    fn take_block(&mut self, block: [i32; 3]);
}

fn draw_block<C: EndermanView>(mob: &mut C, reach: f64, height: f64) -> [i32; 3] {
    let [x, y, z] = mob.body().position();
    let half = reach / 2.0;
    let block_x = (x - half + mob.random().next_double() * reach).floor() as i32;
    let block_y = (y + mob.random().next_double() * height).floor() as i32;
    let block_z = (z - half + mob.random().next_double() * reach).floor() as i32;
    [block_x, block_y, block_z]
}

#[derive(Default)]
pub struct EndermanFreezeWhenLookedAt {
    target: Option<i32>,
}

impl<C: EndermanView> Goal<C> for EndermanFreezeWhenLookedAt {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Jump, Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        self.target = mob.target();
        let Some(target) = self
            .target
            .and_then(|id| mob.combatant(id))
            .filter(|target| target.player)
        else {
            return false;
        };
        mob.distance_to_sqr(target.glimpse.position) <= FREEZE_RANGE_SQR
            && mob.stared_at_by(target.glimpse.id)
    }

    fn start(&mut self, mob: &mut C) {
        mob.stop_navigation();
    }

    fn tick(&mut self, mob: &mut C) {
        let Some(target) = self.target.and_then(|id| mob.glimpse(id)) else {
            return;
        };
        let (body, controls) = mob.parts();
        controls
            .look
            .set_look_at(body, [target.position[0], target.eye_y, target.position[2]]);
    }
}

#[derive(Default)]
pub struct EndermanLeaveBlockGoal;

impl<C: EndermanView> Goal<C> for EndermanLeaveBlockGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.carrying()
            && mob.mob_griefing()
            && mob
                .random()
                .next_int_bounded(reduced_tick_delay(LEAVE_CHANCE))
                == 0
    }

    fn tick(&mut self, mob: &mut C) {
        let block = draw_block(mob, LEAVE_REACH, LEAVE_HEIGHT);
        mob.leave_block(block);
    }
}

#[derive(Default)]
pub struct EndermanTakeBlockGoal;

impl<C: EndermanView> Goal<C> for EndermanTakeBlockGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        !mob.carrying()
            && mob.mob_griefing()
            && mob
                .random()
                .next_int_bounded(reduced_tick_delay(TAKE_CHANCE))
                == 0
    }

    fn tick(&mut self, mob: &mut C) {
        let block = draw_block(mob, TAKE_REACH, TAKE_HEIGHT);
        mob.take_block(block);
    }
}

pub struct EndermanLookForPlayerGoal {
    nearest: NearestAttackableTargetGoal,
    pending: Option<i32>,
    aggro_time: i32,
    teleport_time: i32,
}

impl Default for EndermanLookForPlayerGoal {
    fn default() -> EndermanLookForPlayerGoal {
        EndermanLookForPlayerGoal {
            nearest: NearestAttackableTargetGoal::with(Prey::Players, SEARCH_INTERVAL, false, None),
            pending: None,
            aggro_time: 0,
            teleport_time: 0,
        }
    }
}

impl EndermanLookForPlayerGoal {
    fn anger_inducing<C: EndermanView>(mob: &C, target: &Combatant) -> bool {
        (mob.stared_at_by(target.glimpse.id) || mob.angry_at(target))
            && !Self::carries(mob, target.glimpse.id)
    }

    fn carries<C: EndermanView>(mob: &C, target: i32) -> bool {
        mob.players()
            .iter()
            .find(|player| player.glimpse.id == target)
            .is_some_and(|player| mob.carries(player))
    }
}

impl<C: EndermanView> Goal<C> for EndermanLookForPlayerGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Target])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        let range = self.nearest.tracking.follow_distance(mob);
        let candidates: Vec<Combatant> = mob
            .players()
            .iter()
            .map(Combatant::of_player)
            .filter(|target| Self::anger_inducing(mob, target))
            .collect();
        let at = mob.body().position();
        self.pending = CombatTargeting::new()
            .range(range)
            .nearest(mob, candidates, at, |_| true)
            .map(|target| target.glimpse.id);
        self.pending.is_some()
    }

    fn start(&mut self, mob: &mut C) {
        self.aggro_time = adjusted_tick_delay(false, AGGRO_DELAY);
        self.teleport_time = 0;
        mob.set_being_stared_at();
    }

    fn stop(&mut self, mob: &mut C) {
        self.pending = None;
        Goal::<C>::stop(&mut self.nearest, mob);
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        if let Some(pending) = self.pending {
            let Some(target) = mob
                .combatant(pending)
                .filter(|target| Self::anger_inducing(mob, target))
            else {
                return false;
            };
            let body = mob.body();
            let rotation = look_at_rotation(
                body.position(),
                body.eye_y(),
                &target.glimpse,
                [body.y_rot(), body.x_rot()],
                LOOK_SPEED,
            );
            let (body, _) = mob.parts();
            body.set_x_rot(rotation[1]);
            body.set_y_rot(rotation[0]);
            return true;
        }
        if let Some(target) = self.nearest.target {
            if Self::carries(mob, target) {
                return false;
            }
            let held = mob.combatant(target).is_some_and(|combatant| {
                CombatTargeting::new()
                    .ignore_line_of_sight()
                    .test(mob, &combatant, |_| true)
            });
            if held {
                return true;
            }
        }
        Goal::<C>::can_continue_to_use(&mut self.nearest, mob)
    }

    fn tick(&mut self, mob: &mut C) {
        if mob.target().is_none() {
            self.nearest.target = None;
        }
        if self.pending.is_some() {
            self.aggro_time -= 1;
            if self.aggro_time <= 0 {
                self.nearest.target = self.pending.take();
                Goal::<C>::start(&mut self.nearest, mob);
            }
            return;
        }
        let Some(target) = self.nearest.target.and_then(|id| mob.glimpse(id)) else {
            return;
        };
        if mob.passenger() {
            return;
        }
        let distance = mob.distance_to_sqr(target.position);
        if mob.stared_at_by(target.id) {
            if distance < TOO_CLOSE_SQR {
                mob.teleport();
            }
            self.teleport_time = 0;
        } else if distance > TOO_FAR_SQR {
            let waited = self.teleport_time;
            self.teleport_time += 1;
            if waited >= adjusted_tick_delay(false, CHASE_DELAY) && mob.teleport_towards(&target) {
                self.teleport_time = 0;
            }
        }
    }
}
