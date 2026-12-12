use calcite_random::RandomSource;

use super::melee::MeleeAttackGoal;
use super::move_to_block::MoveToBlock;
use super::random_pos::pos_towards;
use super::ranged::{RangedAttackGoal, RangedAttackMob};
use crate::combat::CombatView;
use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::selector::Goal;

const WATER_TRIES: i32 = 10;
const WATER_SPREAD: i32 = 20;
const WATER_REACH: i32 = 10;
const WATER_RISE: i32 = 2;
const WATER_DEPTH: i32 = 8;
const CENTER: f64 = 0.5;
const BEACH_SEARCH: i32 = 8;
const BEACH_VERTICAL_SEARCH: i32 = 2;
const BEACH_DEPTH: i32 = 3;
const BEACH_RECALCULATE_TICKS: i32 = 40;
const SWIM_UP_DEPTH: i32 = 2;
const SWIM_UP_HORIZONTAL: i32 = 4;
const SWIM_UP_VERTICAL: i32 = 8;
const SWIM_UP_SPREAD: f64 = std::f32::consts::FRAC_PI_2 as f64;
const NEAR_NEXT_POS: f64 = 4.0;
const TRIDENT_INTERVAL: i32 = 40;
const TRIDENT_RADIUS: f32 = 10.0;

pub trait DrownedView: CombatView + RangedAttackMob {
    fn sea_level(&self) -> i32;

    fn searching_for_land(&self) -> bool;

    fn set_searching_for_land(&mut self, searching: bool);

    fn holds_trident(&self) -> bool;

    fn is_water_block(&self, block: [i32; 3]) -> bool;

    fn is_beach(&self, block: [i32; 3]) -> bool;

    fn path_target(&self) -> Option<[i32; 3]>;

    fn start_using_main_hand(&mut self);

    fn stop_using_item(&mut self);
}

fn ok_target<C: DrownedView>(mob: &C) -> bool {
    match mob.target() {
        Some(id) => {
            !mob.bright_outside() || mob.combatant(id).is_some_and(|target| target.in_water)
        }
        None => false,
    }
}

pub struct DrownedGoToWaterGoal {
    wanted: [f64; 3],
    speed_modifier: f64,
}

impl DrownedGoToWaterGoal {
    pub fn new(speed_modifier: f64) -> DrownedGoToWaterGoal {
        DrownedGoToWaterGoal {
            wanted: [0.0; 3],
            speed_modifier,
        }
    }
}

fn water_pos<C: DrownedView>(mob: &mut C) -> Option<[f64; 3]> {
    let [x, y, z] = mob.body().block_position();
    for _ in 0..WATER_TRIES {
        let dx = mob.random().next_int_bounded(WATER_SPREAD) - WATER_REACH;
        let dy = WATER_RISE - mob.random().next_int_bounded(WATER_DEPTH);
        let dz = mob.random().next_int_bounded(WATER_SPREAD) - WATER_REACH;
        let block = [x + dx, y + dy, z + dz];
        if mob.is_water_block(block) {
            return Some([
                f64::from(block[0]) + CENTER,
                f64::from(block[1]),
                f64::from(block[2]) + CENTER,
            ]);
        }
    }
    None
}

impl<C: DrownedView> Goal<C> for DrownedGoToWaterGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if !mob.bright_outside() || mob.in_water() {
            return false;
        }
        let Some(wanted) = water_pos(mob) else {
            return false;
        };
        self.wanted = wanted;
        true
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        !mob.navigation_done()
    }

    fn start(&mut self, mob: &mut C) {
        mob.move_to(self.wanted, self.speed_modifier);
    }
}

pub struct DrownedTridentAttackGoal {
    ranged: RangedAttackGoal,
}

impl DrownedTridentAttackGoal {
    pub fn new(speed_modifier: f64) -> DrownedTridentAttackGoal {
        DrownedTridentAttackGoal {
            ranged: RangedAttackGoal::new(speed_modifier, TRIDENT_INTERVAL, TRIDENT_RADIUS),
        }
    }
}

impl<C: DrownedView> Goal<C> for DrownedTridentAttackGoal {
    fn flags(&self) -> Flags {
        Goal::<C>::flags(&self.ranged)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_use(&mut self.ranged, mob) && mob.holds_trident()
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.can_use(mob) || self.ranged.target_alive(mob) && !mob.navigation_done()
    }

    fn start(&mut self, mob: &mut C) {
        Goal::<C>::start(&mut self.ranged, mob);
        mob.set_aggressive(true);
        mob.start_using_main_hand();
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.ranged, mob);
        mob.stop_using_item();
        mob.set_aggressive(false);
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        Goal::<C>::tick(&mut self.ranged, mob);
    }
}

pub struct DrownedAttackGoal {
    melee: MeleeAttackGoal,
}

impl DrownedAttackGoal {
    pub fn new(speed_modifier: f64, following_even_if_not_seen: bool) -> DrownedAttackGoal {
        DrownedAttackGoal {
            melee: MeleeAttackGoal::zombie(speed_modifier, following_even_if_not_seen),
        }
    }
}

impl<C: DrownedView> Goal<C> for DrownedAttackGoal {
    fn flags(&self) -> Flags {
        Goal::<C>::flags(&self.melee)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_use(&mut self.melee, mob) && ok_target(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_continue_to_use(&mut self.melee, mob) && ok_target(mob)
    }

    fn start(&mut self, mob: &mut C) {
        Goal::<C>::start(&mut self.melee, mob);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.melee, mob);
    }

    fn requires_update_every_tick(&self) -> bool {
        Goal::<C>::requires_update_every_tick(&self.melee)
    }

    fn tick(&mut self, mob: &mut C) {
        Goal::<C>::tick(&mut self.melee, mob);
    }
}

pub struct DrownedGoToBeachGoal {
    seek: MoveToBlock,
}

impl DrownedGoToBeachGoal {
    pub fn new(speed_modifier: f64) -> DrownedGoToBeachGoal {
        DrownedGoToBeachGoal {
            seek: MoveToBlock::new(speed_modifier, BEACH_SEARCH, BEACH_VERTICAL_SEARCH),
        }
    }
}

impl<C: DrownedView> Goal<C> for DrownedGoToBeachGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Jump])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        self.seek.can_use(mob, C::is_beach)
            && !mob.bright_outside()
            && mob.in_water()
            && mob.body().position()[1] >= f64::from(mob.sea_level() - BEACH_DEPTH)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.seek.within_tries() && mob.is_beach(self.seek.block)
    }

    fn start(&mut self, mob: &mut C) {
        mob.set_searching_for_land(false);
        self.seek.start(mob);
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        let [x, y, z] = self.seek.block;
        self.seek.tick(mob, [x, y + 1, z], |ticks| {
            ticks % BEACH_RECALCULATE_TICKS == 0
        });
    }
}

pub struct DrownedSwimUpGoal {
    speed_modifier: f64,
    stuck: bool,
}

impl DrownedSwimUpGoal {
    pub fn new(speed_modifier: f64) -> DrownedSwimUpGoal {
        DrownedSwimUpGoal {
            speed_modifier,
            stuck: false,
        }
    }
}

fn close_to_next_pos<C: DrownedView>(mob: &C) -> bool {
    mob.path_target()
        .is_some_and(|target| mob.distance_to_sqr(target.map(f64::from)) < NEAR_NEXT_POS)
}

impl<C: DrownedView> Goal<C> for DrownedSwimUpGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        !mob.bright_outside()
            && mob.in_water()
            && mob.body().position()[1] < f64::from(mob.sea_level() - SWIM_UP_DEPTH)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.can_use(mob) && !self.stuck
    }

    fn start(&mut self, mob: &mut C) {
        mob.set_searching_for_land(true);
        self.stuck = false;
    }

    fn stop(&mut self, mob: &mut C) {
        mob.set_searching_for_land(false);
    }

    fn tick(&mut self, mob: &mut C) {
        let [x, y, z] = mob.body().position();
        let surface = mob.sea_level() - 1;
        if y >= f64::from(surface) || !mob.navigation_done() && !close_to_next_pos(mob) {
            return;
        }
        match pos_towards(
            mob,
            SWIM_UP_HORIZONTAL,
            SWIM_UP_VERTICAL,
            [x, f64::from(surface), z],
            SWIM_UP_SPREAD,
        ) {
            Some(next) => {
                mob.move_to(next, self.speed_modifier);
            }
            None => self.stuck = true,
        }
    }
}
