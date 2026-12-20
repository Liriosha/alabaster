use calcite_java::mth;
use calcite_random::RandomSource;

use super::animal::BreedGoal;
use super::avoid::{AvoidEntityGoal, AvoiderView};
use super::look::Gaze;
use super::melee::MeleeAttackGoal;
use super::panic::PanicGoal;
use super::target::HurtByTargetGoal;
use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::mob::{AnimalView, Threats};
use crate::selector::{Goal, reduced_tick_delay};
use crate::targeting::{Targeting, eye_origin, origin};

pub const PANDA_SNEEZING: u8 = 2;
pub const PANDA_ROLLING: u8 = 4;
pub const PANDA_SITTING: u8 = 8;
pub const PANDA_ON_BACK: u8 = 16;
const UNHAPPY_TICKS: i32 = 32;
const UNHAPPY_COOLDOWN: i32 = 600;
const BREED_LOOK_RANGE: f64 = 8.0;
const BAMBOO_REACH: i32 = 7;
const BAMBOO_HEIGHT: i32 = 3;
const SIT_SCAN: f64 = 6.0;
const SIT_FETCH_SCAN: f64 = 8.0;
const FETCH_SPEED: f64 = 1.2000000476837158;
const STAND_UP_ODDS: i32 = 600;
const GET_UP_ODDS: i32 = 2000;
const LAZY_WAIT: i32 = 50;
const WAIT: i32 = 150;
const MIN_WAIT: i32 = 10;
const TICKS_PER_SECOND: i32 = 20;
const LIE_DOWN_ODDS: i32 = 400;
const LIE_COOLDOWN: i32 = 200;
const WEAK_SNEEZE_ODDS: i32 = 500;
const SNEEZE_ODDS: i32 = 6000;
const PLAYFUL_ROLL_ODDS: i32 = 60;
const ROLL_ODDS: i32 = 500;
const STEP_THRESHOLD: f32 = 0.5;
const LOOK_PROBABILITY: f32 = 0.02;
const NO_IGNORED: &[&str] = &[];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PandaGene {
    Normal,
    Lazy,
    Worried,
    Playful,
    Brown,
    Weak,
    Aggressive,
}

pub trait PandaView: AvoiderView + AnimalView {
    fn panda_flags(&self) -> u8;

    fn set_panda_flag(&mut self, flag: u8, on: bool);

    fn panda_variant(&self) -> PandaGene;

    fn unhappy_counter(&self) -> i32;

    fn set_unhappy_counter(&mut self, ticks: i32);

    fn eating(&self) -> bool;

    fn thundering(&self) -> bool;

    fn holding_item(&self) -> bool;

    fn edible_items(&self, inflate: f64) -> Vec<i32>;

    fn drop_held_item(&mut self);

    fn is_bamboo(&self, block: [i32; 3]) -> bool;

    fn is_air(&self, block: [i32; 3]) -> bool;

    fn panda_look_at(&self) -> Option<i32>;

    fn set_panda_look_at(&mut self, look_at: Option<i32>);

    fn got_bamboo_or_bit(&self) -> bool;

    fn has(&self, flag: u8) -> bool {
        self.panda_flags() & flag != 0
    }

    fn lazy(&self) -> bool {
        self.panda_variant() == PandaGene::Lazy
    }

    fn worried(&self) -> bool {
        self.panda_variant() == PandaGene::Worried
    }

    fn scared(&self) -> bool {
        self.worried() && self.thundering()
    }

    fn can_perform_action(&self) -> bool {
        !self.has(PANDA_ON_BACK)
            && !self.scared()
            && !self.eating()
            && !self.has(PANDA_ROLLING)
            && !self.has(PANDA_SITTING)
    }

    fn try_to_sit(&mut self)
    where
        Self: Sized,
    {
        if self.in_water() {
            return;
        }
        self.parts().0.set_zza(0.0);
        self.stop_navigation();
        self.set_panda_flag(PANDA_SITTING, true);
    }
}

fn baby<C: AnimalView>(mob: &C) -> bool {
    mob.age() < 0
}

pub struct PandaPanicGoal {
    panic: PanicGoal,
}

impl PandaPanicGoal {
    pub fn new(speed_modifier: f64) -> PandaPanicGoal {
        PandaPanicGoal {
            panic: PanicGoal::new(speed_modifier),
        }
    }
}

impl<C: PandaView> Goal<C> for PandaPanicGoal {
    fn flags(&self) -> Flags {
        Goal::<C>::flags(&self.panic)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        self.panic.can_use(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        if mob.has(PANDA_SITTING) {
            mob.stop_navigation();
            return false;
        }
        self.panic.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        self.panic.start(mob);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.panic, mob);
    }

    fn panics(&self) -> bool {
        true
    }
}

pub struct PandaBreedGoal {
    breed: BreedGoal,
    unhappy_cooldown: i32,
}

impl PandaBreedGoal {
    pub fn new(speed_modifier: f64) -> PandaBreedGoal {
        PandaBreedGoal {
            breed: BreedGoal::new(speed_modifier),
            unhappy_cooldown: 0,
        }
    }

    fn can_find_bamboo<C: PandaView>(mob: &C) -> bool {
        let [x, y, z] = mob.body().block_position();
        (0..BAMBOO_HEIGHT).any(|dy| {
            (-BAMBOO_REACH..=BAMBOO_REACH).any(|dx| {
                (-BAMBOO_REACH..=BAMBOO_REACH).any(|dz| mob.is_bamboo([x + dx, y + dy, z + dz]))
            })
        })
    }
}

impl<C: PandaView> Goal<C> for PandaBreedGoal {
    fn flags(&self) -> Flags {
        Goal::<C>::flags(&self.breed)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if !self.breed.can_use(mob) || mob.unhappy_counter() != 0 {
            return false;
        }
        if PandaBreedGoal::can_find_bamboo(mob) {
            return true;
        }
        if self.unhappy_cooldown <= mob.tick_count() {
            mob.set_unhappy_counter(UNHAPPY_TICKS);
            self.unhappy_cooldown = mob.tick_count() + UNHAPPY_COOLDOWN;
            let from = origin(mob);
            let player = Targeting::non_combat()
                .range(BREED_LOOK_RANGE)
                .nearest_player(mob, from, |_| true);
            mob.set_panda_look_at(player.map(|player| player.glimpse.id));
        }
        false
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.breed.can_continue_to_use(mob)
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.breed, mob);
    }

    fn tick(&mut self, mob: &mut C) {
        self.breed.tick(mob);
    }
}

pub struct PandaAttackGoal {
    melee: MeleeAttackGoal,
}

impl PandaAttackGoal {
    pub fn new(speed: f64, following_even_if_not_seen: bool) -> PandaAttackGoal {
        PandaAttackGoal {
            melee: MeleeAttackGoal::new(speed, following_even_if_not_seen),
        }
    }
}

impl<C: PandaView> Goal<C> for PandaAttackGoal {
    fn flags(&self) -> Flags {
        Goal::<C>::flags(&self.melee)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.can_perform_action() && self.melee.can_use(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.melee.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        self.melee.start(mob);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.melee, mob);
    }

    fn requires_update_every_tick(&self) -> bool {
        Goal::<C>::requires_update_every_tick(&self.melee)
    }

    fn tick(&mut self, mob: &mut C) {
        self.melee.tick(mob);
    }
}

pub struct PandaAvoidGoal {
    avoid: AvoidEntityGoal,
}

impl PandaAvoidGoal {
    pub fn new(
        threats: Threats,
        max_dist: f32,
        walk_speed_modifier: f64,
        sprint_speed_modifier: f64,
    ) -> PandaAvoidGoal {
        PandaAvoidGoal {
            avoid: AvoidEntityGoal::new(
                threats,
                max_dist,
                walk_speed_modifier,
                sprint_speed_modifier,
            ),
        }
    }
}

impl<C: PandaView> Goal<C> for PandaAvoidGoal {
    fn flags(&self) -> Flags {
        Goal::<C>::flags(&self.avoid)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.worried() && mob.can_perform_action() && self.avoid.can_use(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.avoid.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        self.avoid.start(mob);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.avoid, mob);
    }

    fn tick(&mut self, mob: &mut C) {
        self.avoid.tick(mob);
    }
}

fn stays_down<C: PandaView>(mob: &mut C) -> bool {
    if mob.in_water() {
        return false;
    }
    if !mob.lazy()
        && mob
            .random()
            .next_int_bounded(reduced_tick_delay(STAND_UP_ODDS))
            == 1
    {
        return false;
    }
    mob.random()
        .next_int_bounded(reduced_tick_delay(GET_UP_ODDS))
        != 1
}

#[derive(Default)]
pub struct PandaSitGoal {
    cooldown: i32,
}

impl<C: PandaView> Goal<C> for PandaSitGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if self.cooldown > mob.tick_count()
            || baby(mob)
            || mob.in_water()
            || !mob.can_perform_action()
            || mob.unhappy_counter() > 0
        {
            return false;
        }
        mob.holding_item() || !mob.edible_items(SIT_SCAN).is_empty()
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        stays_down(mob)
    }

    fn tick(&mut self, mob: &mut C) {
        if !mob.has(PANDA_SITTING) && mob.holding_item() {
            mob.try_to_sit();
        }
    }

    fn start(&mut self, mob: &mut C) {
        if mob.holding_item() {
            mob.try_to_sit();
        } else if let Some(first) = mob.edible_items(SIT_FETCH_SCAN).first() {
            mob.move_to_entity(*first, FETCH_SPEED);
        }
        self.cooldown = 0;
    }

    fn stop(&mut self, mob: &mut C) {
        if mob.holding_item() {
            mob.drop_held_item();
            let wait = if mob.lazy() { LAZY_WAIT } else { WAIT };
            let seconds = mob.random().next_int_bounded(wait) + MIN_WAIT;
            self.cooldown = mob.tick_count() + seconds * TICKS_PER_SECOND;
        }
        mob.set_panda_flag(PANDA_SITTING, false);
    }
}

#[derive(Default)]
pub struct PandaLieOnBackGoal {
    cooldown: i32,
}

impl<C: PandaView> Goal<C> for PandaLieOnBackGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        self.cooldown < mob.tick_count()
            && mob.lazy()
            && mob.can_perform_action()
            && mob
                .random()
                .next_int_bounded(reduced_tick_delay(LIE_DOWN_ODDS))
                == 1
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        stays_down(mob)
    }

    fn start(&mut self, mob: &mut C) {
        mob.set_panda_flag(PANDA_ON_BACK, true);
        self.cooldown = 0;
    }

    fn stop(&mut self, mob: &mut C) {
        mob.set_panda_flag(PANDA_ON_BACK, false);
        self.cooldown = mob.tick_count() + LIE_COOLDOWN;
    }
}

pub struct PandaSneezeGoal;

impl<C: PandaView> Goal<C> for PandaSneezeGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if !baby(mob) || !mob.can_perform_action() {
            return false;
        }
        if mob.panda_variant() == PandaGene::Weak
            && mob
                .random()
                .next_int_bounded(reduced_tick_delay(WEAK_SNEEZE_ODDS))
                == 1
        {
            return true;
        }
        mob.random()
            .next_int_bounded(reduced_tick_delay(SNEEZE_ODDS))
            == 1
    }

    fn can_continue_to_use(&mut self, _mob: &mut C) -> bool {
        false
    }

    fn start(&mut self, mob: &mut C) {
        mob.set_panda_flag(PANDA_SNEEZING, true);
    }
}

pub struct PandaLookAtPlayerGoal {
    gaze: Gaze,
}

impl PandaLookAtPlayerGoal {
    pub fn new(look_distance: f32) -> PandaLookAtPlayerGoal {
        PandaLookAtPlayerGoal {
            gaze: Gaze::new(look_distance, LOOK_PROBABILITY, false),
        }
    }
}

impl<C: PandaView> Goal<C> for PandaLookAtPlayerGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Look])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if mob.random().next_float() >= self.gaze.probability {
            return false;
        }
        if mob.panda_look_at().is_none() {
            let from = eye_origin(mob);
            let riders: Vec<i32> = mob
                .players()
                .iter()
                .filter(|player| mob.carries(player))
                .map(|player| player.glimpse.id)
                .collect();
            let found = self
                .gaze
                .targeting()
                .nearest_player(mob, from, |player| !riders.contains(&player.glimpse.id));
            mob.set_panda_look_at(found.map(|player| player.glimpse.id));
        }
        mob.can_perform_action() && mob.panda_look_at().is_some()
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.gaze.look_at = mob.panda_look_at();
        self.gaze.look_at.is_some() && self.gaze.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        self.gaze.start(mob);
    }

    fn stop(&mut self, mob: &mut C) {
        mob.set_panda_look_at(None);
    }

    fn tick(&mut self, mob: &mut C) {
        self.gaze.look_at = mob.panda_look_at();
        self.gaze.tick(mob);
    }
}

pub struct PandaRollGoal;

impl<C: PandaView> Goal<C> for PandaRollGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look, Flag::Jump])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        let playful = mob.panda_variant() == PandaGene::Playful;
        if !(baby(mob) || playful) || !mob.body().on_ground() || !mob.can_perform_action() {
            return false;
        }
        let angle = mob.body().y_rot() * mth::DEG_TO_RAD;
        let direction = [-mth::sin(f64::from(angle)), mth::cos(f64::from(angle))];
        let [x_step, z_step] = direction.map(|axis| {
            if axis.abs() > STEP_THRESHOLD {
                axis.signum() as i32
            } else {
                0
            }
        });
        let [x, y, z] = mob.body().block_position();
        if mob.is_air([x + x_step, y - 1, z + z_step]) {
            return true;
        }
        if playful
            && mob
                .random()
                .next_int_bounded(reduced_tick_delay(PLAYFUL_ROLL_ODDS))
                == 1
        {
            return true;
        }
        mob.random().next_int_bounded(reduced_tick_delay(ROLL_ODDS)) == 1
    }

    fn can_continue_to_use(&mut self, _mob: &mut C) -> bool {
        false
    }

    fn is_interruptable(&self) -> bool {
        false
    }

    fn start(&mut self, mob: &mut C) {
        mob.set_panda_flag(PANDA_ROLLING, true);
    }
}

#[derive(Default)]
pub struct PandaHurtByTargetGoal {
    hurt_by: HurtByTargetGoal,
}

impl PandaHurtByTargetGoal {
    pub fn alerting_others() -> PandaHurtByTargetGoal {
        PandaHurtByTargetGoal {
            hurt_by: HurtByTargetGoal::alerting_others(NO_IGNORED),
        }
    }
}

impl<C: PandaView> Goal<C> for PandaHurtByTargetGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Target])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_use(&mut self.hurt_by, mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        if mob.got_bamboo_or_bit() {
            mob.set_target(None);
            return false;
        }
        Goal::<C>::can_continue_to_use(&mut self.hurt_by, mob)
    }

    fn start(&mut self, mob: &mut C) {
        Goal::<C>::start(&mut self.hurt_by, mob);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.hurt_by, mob);
    }
}
