use calcite_random::RandomSource;

use super::animal::BreedGoal;
use super::move_to_block::MoveToBlock;
use super::random_pos::{default_random_pos, pos_towards};
use super::stroll::RandomStrollGoal;
use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::mob::{AnimalView, MobView};
use crate::selector::{Goal, adjusted_tick_delay, reduced_tick_delay};

const PANIC_WATER_SEARCH: i32 = 7;
const PANIC_HORIZONTAL: i32 = 5;
const PANIC_VERTICAL: i32 = 4;
const LAY_SEARCH: i32 = 16;
const WATER_SEARCH: i32 = 24;
const VERTICAL_SEARCH: i32 = 1;
const WATER_SEARCH_START: i32 = -1;
const NEAR_HOME_FOR_EGGS: f64 = 9.0;
const LAY_RECALCULATE_TICKS: i32 = 40;
const LAY_TICKS: i32 = 200;
const WATER_GIVE_UP_TICKS: i32 = 1200;
const WATER_RECALCULATE_TICKS: i32 = 160;
const HOME_CHANCE: i32 = 700;
const FAR_FROM_HOME: f64 = 64.0;
const AT_HOME: f64 = 7.0;
const CLOSE_TO_HOME: f64 = 16.0;
const HOME_GIVE_UP_TICKS: i32 = 600;
const NARROW_SPREAD: f64 = (std::f64::consts::PI / 10.0) as f32 as f64;
const WIDE_SPREAD: f64 = std::f32::consts::FRAC_PI_2 as f64;
const TRAVEL_XZ: i32 = 512;
const TRAVEL_Y: i32 = 4;
const LOADED_RADIUS: i32 = 34;

pub trait TurtleView: AnimalView {
    fn has_egg(&self) -> bool;

    fn going_home(&self) -> bool;

    fn set_going_home(&mut self, going_home: bool);

    fn turtle_home(&self) -> [i32; 3];

    fn travel_pos(&self) -> Option<[i32; 3]>;

    fn set_travel_pos(&mut self, travel_pos: Option<[i32; 3]>);

    fn sea_level(&self) -> i32;

    fn chunks_loaded(&self, min: [i32; 2], max: [i32; 2]) -> bool;

    fn is_water_block(&self, block: [i32; 3]) -> bool;

    fn is_sand(&self, block: [i32; 3]) -> bool;

    fn is_empty_block(&self, block: [i32; 3]) -> bool;

    fn laying_egg(&self) -> bool;

    fn lay_egg_counter(&self) -> i32;

    fn set_laying_egg(&mut self, laying: bool);

    fn count_laying(&mut self);

    fn lay_egg(&mut self, egg: [i32; 3]);

    fn baby(&self) -> bool {
        self.age() < 0
    }
}

pub fn closer_to_center_than<C: MobView>(mob: &C, [x, y, z]: [i32; 3], distance: f64) -> bool {
    let [px, py, pz] = mob.body().position();
    let [dx, dy, dz] = [
        f64::from(x) + 0.5 - px,
        f64::from(y) + 0.5 - py,
        f64::from(z) + 0.5 - pz,
    ];
    dx * dx + dy * dy + dz * dz < distance * distance
}

fn bottom_center([x, y, z]: [i32; 3]) -> [f64; 3] {
    [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]
}

fn above([x, y, z]: [i32; 3]) -> [i32; 3] {
    [x, y + 1, z]
}

pub struct TurtlePanicGoal {
    speed_modifier: f64,
    position: [f64; 3],
}

impl TurtlePanicGoal {
    pub fn new(speed_modifier: f64) -> TurtlePanicGoal {
        TurtlePanicGoal {
            speed_modifier,
            position: [0.0; 3],
        }
    }
}

impl<C: TurtleView> Goal<C> for TurtlePanicGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if !mob.hurt_by_panic_cause() {
            return false;
        }
        let found = match mob.water_nearby(PANIC_WATER_SEARCH) {
            Some(water) => Some(water.map(f64::from)),
            None => default_random_pos(mob, PANIC_HORIZONTAL, PANIC_VERTICAL),
        };
        found
            .inspect(|&position| self.position = position)
            .is_some()
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        !mob.navigation_done()
    }

    fn start(&mut self, mob: &mut C) {
        mob.move_to(self.position, self.speed_modifier);
    }

    fn panics(&self) -> bool {
        true
    }
}

pub struct TurtleBreedGoal {
    breed: BreedGoal,
}

impl TurtleBreedGoal {
    pub fn new(speed_modifier: f64) -> TurtleBreedGoal {
        TurtleBreedGoal {
            breed: BreedGoal::new(speed_modifier),
        }
    }
}

impl<C: TurtleView> Goal<C> for TurtleBreedGoal {
    fn flags(&self) -> Flags {
        Goal::<C>::flags(&self.breed)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        self.breed.can_use(mob) && !mob.has_egg()
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.breed.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        self.breed.start(mob);
    }

    fn stop(&mut self, mob: &mut C) {
        self.breed.stop(mob);
    }

    fn requires_update_every_tick(&self) -> bool {
        Goal::<C>::requires_update_every_tick(&self.breed)
    }

    fn tick(&mut self, mob: &mut C) {
        self.breed.tick(mob);
    }
}

pub struct TurtleLayEggGoal {
    seek: MoveToBlock,
}

impl TurtleLayEggGoal {
    pub fn new(speed_modifier: f64) -> TurtleLayEggGoal {
        TurtleLayEggGoal {
            seek: MoveToBlock::new(speed_modifier, LAY_SEARCH, VERTICAL_SEARCH),
        }
    }

    fn valid<C: TurtleView>(mob: &C, block: [i32; 3]) -> bool {
        mob.is_empty_block(above(block)) && mob.is_sand(block)
    }

    fn near_home<C: TurtleView>(mob: &C) -> bool {
        closer_to_center_than(mob, mob.turtle_home(), NEAR_HOME_FOR_EGGS)
    }
}

impl<C: TurtleView> Goal<C> for TurtleLayEggGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Jump])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.has_egg() && Self::near_home(mob) && self.seek.can_use(mob, Self::valid)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.seek.within_tries()
            && Self::valid(mob, self.seek.block)
            && mob.has_egg()
            && Self::near_home(mob)
    }

    fn start(&mut self, mob: &mut C) {
        self.seek.start(mob);
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        let block = self.seek.block;
        self.seek.tick(mob, above(block), |ticks| {
            ticks % LAY_RECALCULATE_TICKS == 0
        });
        if mob.in_water() || !self.seek.reached_target {
            return;
        }
        if mob.lay_egg_counter() < 1 {
            mob.set_laying_egg(true);
        } else if mob.lay_egg_counter() > adjusted_tick_delay(true, LAY_TICKS) {
            mob.lay_egg(above(block));
        }
        if mob.laying_egg() {
            mob.count_laying();
        }
    }
}

pub struct TurtleGoToWaterGoal {
    seek: MoveToBlock,
}

impl TurtleGoToWaterGoal {
    pub fn new(speed_modifier: f64) -> TurtleGoToWaterGoal {
        TurtleGoToWaterGoal {
            seek: MoveToBlock::new(speed_modifier, WATER_SEARCH, VERTICAL_SEARCH)
                .starting_vertically_at(WATER_SEARCH_START),
        }
    }
}

impl<C: TurtleView> Goal<C> for TurtleGoToWaterGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Jump])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        let wanders =
            mob.baby() && !mob.in_water() || !mob.going_home() && !mob.in_water() && !mob.has_egg();
        wanders && self.seek.can_use(mob, C::is_water_block)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        !mob.in_water()
            && self.seek.try_ticks() <= WATER_GIVE_UP_TICKS
            && mob.is_water_block(self.seek.block)
    }

    fn start(&mut self, mob: &mut C) {
        self.seek.start(mob);
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        let block = self.seek.block;
        self.seek.tick(mob, above(block), |ticks| {
            ticks % WATER_RECALCULATE_TICKS == 0
        });
    }
}

pub struct TurtleGoHomeGoal {
    speed_modifier: f64,
    stuck: bool,
    close_to_home_try_ticks: i32,
}

impl TurtleGoHomeGoal {
    pub fn new(speed_modifier: f64) -> TurtleGoHomeGoal {
        TurtleGoHomeGoal {
            speed_modifier,
            stuck: false,
            close_to_home_try_ticks: 0,
        }
    }

    fn next_pos<C: TurtleView>(
        mob: &mut C,
        home: [f64; 3],
        close_to_home: bool,
    ) -> Option<[f64; 3]> {
        let next = pos_towards(mob, 16, 3, home, NARROW_SPREAD)
            .or_else(|| pos_towards(mob, 8, 7, home, WIDE_SPREAD));
        match next {
            Some(position)
                if !close_to_home
                    && !mob.is_water_block(position.map(|axis| axis.floor() as i32)) =>
            {
                pos_towards(mob, 16, 5, home, WIDE_SPREAD)
            }
            next => next,
        }
    }
}

impl<C: TurtleView> Goal<C> for TurtleGoHomeGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if mob.baby() {
            return false;
        }
        if mob.has_egg() {
            return true;
        }
        mob.random()
            .next_int_bounded(reduced_tick_delay(HOME_CHANCE))
            == 0
            && !closer_to_center_than(mob, mob.turtle_home(), FAR_FROM_HOME)
    }

    fn start(&mut self, mob: &mut C) {
        mob.set_going_home(true);
        self.stuck = false;
        self.close_to_home_try_ticks = 0;
    }

    fn stop(&mut self, mob: &mut C) {
        mob.set_going_home(false);
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        !closer_to_center_than(mob, mob.turtle_home(), AT_HOME)
            && !self.stuck
            && self.close_to_home_try_ticks <= adjusted_tick_delay(false, HOME_GIVE_UP_TICKS)
    }

    fn tick(&mut self, mob: &mut C) {
        let home = mob.turtle_home();
        let close_to_home = closer_to_center_than(mob, home, CLOSE_TO_HOME);
        if close_to_home {
            self.close_to_home_try_ticks += 1;
        }
        if !mob.navigation_done() {
            return;
        }
        match Self::next_pos(mob, bottom_center(home), close_to_home) {
            Some(next) => {
                mob.move_to(next, self.speed_modifier);
            }
            None => self.stuck = true,
        }
    }
}

pub struct TurtleTravelGoal {
    speed_modifier: f64,
    stuck: bool,
}

impl TurtleTravelGoal {
    pub fn new(speed_modifier: f64) -> TurtleTravelGoal {
        TurtleTravelGoal {
            speed_modifier,
            stuck: false,
        }
    }

    fn next_pos<C: TurtleView>(mob: &mut C, target: [f64; 3]) -> Option<[f64; 3]> {
        let next = pos_towards(mob, 16, 3, target, NARROW_SPREAD)
            .or_else(|| pos_towards(mob, 8, 7, target, WIDE_SPREAD))?;
        let [x, z] = [next[0].floor() as i32, next[2].floor() as i32];
        mob.chunks_loaded(
            [x - LOADED_RADIUS, z - LOADED_RADIUS],
            [x + LOADED_RADIUS, z + LOADED_RADIUS],
        )
        .then_some(next)
    }
}

impl<C: TurtleView> Goal<C> for TurtleTravelGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        !mob.going_home() && !mob.has_egg() && mob.in_water()
    }

    fn start(&mut self, mob: &mut C) {
        let random = mob.random();
        let xt = random.next_int_bounded(2 * TRAVEL_XZ + 1) - TRAVEL_XZ;
        let mut yt = random.next_int_bounded(2 * TRAVEL_Y + 1) - TRAVEL_Y;
        let zt = random.next_int_bounded(2 * TRAVEL_XZ + 1) - TRAVEL_XZ;
        let [x, y, z] = mob.body().position();
        if f64::from(yt) + y > f64::from(mob.sea_level() - 1) {
            yt = 0;
        }
        let travel = [f64::from(xt) + x, f64::from(yt) + y, f64::from(zt) + z]
            .map(|axis| axis.floor() as i32);
        mob.set_travel_pos(Some(travel));
        self.stuck = false;
    }

    fn tick(&mut self, mob: &mut C) {
        let Some(travel) = mob.travel_pos() else {
            self.stuck = true;
            return;
        };
        if !mob.navigation_done() {
            return;
        }
        match Self::next_pos(mob, bottom_center(travel)) {
            Some(next) => {
                mob.move_to(next, self.speed_modifier);
            }
            None => self.stuck = true,
        }
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        !mob.navigation_done()
            && !self.stuck
            && !mob.going_home()
            && !mob.in_love()
            && !mob.has_egg()
    }

    fn stop(&mut self, mob: &mut C) {
        mob.set_travel_pos(None);
    }
}

pub struct TurtleRandomStrollGoal {
    stroll: RandomStrollGoal,
}

impl TurtleRandomStrollGoal {
    pub fn new(speed_modifier: f64, interval: i32) -> TurtleRandomStrollGoal {
        TurtleRandomStrollGoal {
            stroll: RandomStrollGoal::with(speed_modifier, interval, true),
        }
    }
}

impl<C: TurtleView> Goal<C> for TurtleRandomStrollGoal {
    fn flags(&self) -> Flags {
        Goal::<C>::flags(&self.stroll)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        !mob.in_water() && !mob.going_home() && !mob.has_egg() && self.stroll.can_use(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.stroll.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        self.stroll.start(mob);
    }

    fn stop(&mut self, mob: &mut C) {
        self.stroll.stop(mob);
    }
}
