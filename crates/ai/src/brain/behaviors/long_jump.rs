use calcite_java::mth;
use calcite_random::RandomSource;

use crate::brain::behavior::{Conditions, Task, draw_duration};
use crate::brain::keys::{LONG_JUMP_COOLDOWN_TICKS, LONG_JUMP_MID_JUMP, LOOK_TARGET};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{MemoryStatus, PositionTracker};
use crate::brain::vec::{length, scale};
use crate::brain::view::BrainMob;
use crate::controls::Controlled;

use super::jump_util::jump_vector_for_angle;

const MID_JUMP_ENTRY: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::LongJumpMidJump, MemoryStatus::ValuePresent),
];
const RANDOM_JUMP_ENTRY: [(MemoryKind, MemoryStatus); 3] = [
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::LongJumpCoolingDown, MemoryStatus::ValueAbsent),
    (MemoryKind::LongJumpMidJump, MemoryStatus::ValueAbsent),
];
pub const MID_JUMP_TIME_OUT: i32 = 100;
pub const RANDOM_JUMP_TIME_OUT: i32 = 200;
const LANDING_FRICTION: f64 = 0.1f32 as f64;
const FIND_JUMP_TRIES: i32 = 20;
const PREPARE_JUMP_DURATION: i64 = 40;
const MIN_PATHFIND_DISTANCE_TO_VALID_JUMP: i32 = 8;
const ALLOWED_ANGLES: [i32; 4] = [65, 70, 75, 80];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JumpSound {
    Takeoff,
    Landing,
}

pub trait JumperView: BrainMob {
    fn on_honey(&self) -> bool;

    fn jump_strength(&self) -> f64;

    fn jump_boost_power(&self) -> f32;

    fn gravity(&self) -> f64;

    fn set_delta_movement(&mut self, delta: [f64; 3]);

    fn set_discard_friction(&mut self, discard: bool);

    fn set_long_jumping(&mut self, long_jumping: bool);

    fn long_jumping_size(&self) -> [f32; 2];

    fn no_collision(&self, area: [f64; 6]) -> bool;

    fn solid_render(&self, block: [i32; 3]) -> bool;

    fn path_with_length(
        &mut self,
        target: [i32; 3],
        accuracy: i32,
        max_length: i32,
    ) -> Option<bool>;

    fn play_jump_sound(&mut self, sound: JumpSound);

    fn shuffle_angles(&mut self, angles: &mut [i32]);

    fn prefers_jump_to(&self, below: [i32; 3]) -> bool;
}

fn set_cooldown<C: BrainMob>(mob: &mut C, (min, max): (i32, i32), divisor: i32) {
    let ticks = draw_duration(mob.level_random(), min, max) / divisor;
    mob.memories_mut().set(LONG_JUMP_COOLDOWN_TICKS, ticks);
}

pub struct LongJumpMidJump {
    time_between_jumps: (i32, i32),
}

impl LongJumpMidJump {
    pub fn new(time_between_jumps: (i32, i32)) -> LongJumpMidJump {
        LongJumpMidJump { time_between_jumps }
    }
}

impl<C: JumperView> Task<C> for LongJumpMidJump {
    fn entry_condition(&self) -> &Conditions {
        &MID_JUMP_ENTRY
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        !mob.body().on_ground()
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        mob.set_discard_friction(true);
        mob.set_long_jumping(true);
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        if mob.body().on_ground() {
            let [x, y, z] = mob.body().delta_movement();
            mob.set_delta_movement([x * LANDING_FRICTION, y, z * LANDING_FRICTION]);
            mob.play_jump_sound(JumpSound::Landing);
        }
        mob.set_discard_friction(false);
        mob.set_long_jumping(false);
        mob.memories_mut().erase(MemoryKind::LongJumpMidJump);
        set_cooldown(mob, self.time_between_jumps, 1);
    }
}

pub trait LandingSpot<C: ?Sized> {
    fn acceptable(&self, mob: &mut C, block: [i32; 3]) -> bool;
}

pub struct DefaultLanding;

impl<C: JumperView> LandingSpot<C> for DefaultLanding {
    fn acceptable(&self, mob: &mut C, [x, y, z]: [i32; 3]) -> bool {
        mob.solid_render([x, y - 1, z]) && !mob.has_malus([x, y, z])
    }
}

pub struct LongJumpToRandomPos<L> {
    time_between_jumps: (i32, i32),
    max_height: i32,
    max_width: i32,
    max_velocity_multiplier: f32,
    landing: L,
    candidates: Vec<([i32; 3], i32)>,
    initial_position: Option<[f64; 3]>,
    chosen_jump: Option<[f64; 3]>,
    find_jump_tries: i32,
    prepare_jump_start: i64,
    preference: Option<Preference>,
}

struct Preference {
    chance: f32,
    wanting: bool,
    not_preferred: Vec<[i32; 3]>,
}

impl LongJumpToRandomPos<DefaultLanding> {
    pub fn new(
        time_between_jumps: (i32, i32),
        max_height: i32,
        max_width: i32,
        max_velocity_multiplier: f32,
    ) -> LongJumpToRandomPos<DefaultLanding> {
        LongJumpToRandomPos::landing_on(
            time_between_jumps,
            max_height,
            max_width,
            max_velocity_multiplier,
            DefaultLanding,
        )
    }
}

impl<L> LongJumpToRandomPos<L> {
    pub fn landing_on(
        time_between_jumps: (i32, i32),
        max_height: i32,
        max_width: i32,
        max_velocity_multiplier: f32,
        landing: L,
    ) -> LongJumpToRandomPos<L> {
        LongJumpToRandomPos {
            time_between_jumps,
            max_height,
            max_width,
            max_velocity_multiplier,
            landing,
            candidates: Vec::new(),
            initial_position: None,
            chosen_jump: None,
            find_jump_tries: 0,
            prepare_jump_start: 0,
            preference: None,
        }
    }

    pub fn preferring(mut self, chance: f32) -> LongJumpToRandomPos<L> {
        self.preference = Some(Preference {
            chance,
            wanting: false,
            not_preferred: Vec::new(),
        });
        self
    }

    fn jump_candidate<C: JumperView>(&mut self, mob: &mut C) -> Option<[i32; 3]> {
        if !self
            .preference
            .as_ref()
            .is_some_and(|preference| preference.wanting)
        {
            return self.take_candidate(mob);
        }
        while !self.candidates.is_empty() {
            let Some(target) = self.take_candidate(mob) else {
                continue;
            };
            if mob.prefers_jump_to([target[0], target[1] - 1, target[2]]) {
                return Some(target);
            }
            let preference = self
                .preference
                .as_mut()
                .expect("a preferring jump has a preference");
            preference.not_preferred.push(target);
        }
        let preference = self
            .preference
            .as_mut()
            .expect("a preferring jump has a preference");
        (!preference.not_preferred.is_empty()).then(|| preference.not_preferred.remove(0))
    }

    fn take_candidate<C: BrainMob>(&mut self, mob: &mut C) -> Option<[i32; 3]> {
        let total: i64 = self
            .candidates
            .iter()
            .map(|&(_, weight)| i64::from(weight))
            .sum();
        let total = i32::try_from(total).expect("jump weights stay within an int");
        if total == 0 {
            return None;
        }
        let mut selection = mob.level_random().next_int_bounded(total);
        let index = self.candidates.iter().position(|&(_, weight)| {
            selection -= weight;
            selection < 0
        })?;
        Some(self.candidates.remove(index).0)
    }

    fn optimal_jump_vector<C: JumperView>(
        &self,
        mob: &mut C,
        target: [f64; 3],
    ) -> Option<[f64; 3]> {
        let mut angles = ALLOWED_ANGLES;
        mob.shuffle_angles(&mut angles);
        let max_velocity = (mob.jump_strength() * f64::from(self.max_velocity_multiplier)) as f32;
        angles
            .into_iter()
            .find_map(|angle| jump_vector_for_angle(mob, target, max_velocity, angle, true))
    }

    fn pick_candidate<C: JumperView>(&mut self, mob: &mut C, time: i64)
    where
        L: LandingSpot<C>,
    {
        while !self.candidates.is_empty() {
            let Some(target) = self.jump_candidate(mob) else {
                continue;
            };
            if !self.acceptable_landing(mob, target) {
                continue;
            }
            let center = target.map(|axis| f64::from(axis) + 0.5);
            let Some(jump) = self.optimal_jump_vector(mob, center) else {
                continue;
            };
            mob.memories_mut()
                .set(LOOK_TARGET, PositionTracker::Block(target));
            let reachable = mob.path_with_length(target, 0, MIN_PATHFIND_DISTANCE_TO_VALID_JUMP);
            if reachable != Some(true) {
                self.chosen_jump = Some(jump);
                self.prepare_jump_start = time;
                return;
            }
        }
    }

    fn acceptable_landing<C: JumperView>(&self, mob: &mut C, target: [i32; 3]) -> bool
    where
        L: LandingSpot<C>,
    {
        let own = mob.body().block_position();
        if own[0] == target[0] && own[2] == target[2] {
            return false;
        }
        self.landing.acceptable(mob, target)
    }
}

fn dist_sqr(a: [i32; 3], b: [i32; 3]) -> f64 {
    let [x, y, z] = [a[0] - b[0], a[1] - b[1], a[2] - b[2]].map(f64::from);
    x * x + y * y + z * z
}

impl<C: JumperView, L: LandingSpot<C>> Task<C> for LongJumpToRandomPos<L> {
    fn entry_condition(&self) -> &Conditions {
        &RANDOM_JUMP_ENTRY
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        let can_start =
            mob.body().on_ground() && !mob.in_water() && !mob.in_lava() && !mob.on_honey();
        if !can_start {
            set_cooldown(mob, self.time_between_jumps, 2);
        }
        can_start
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        let valid = self.initial_position == Some(mob.body().position())
            && self.find_jump_tries > 0
            && !mob.in_water()
            && (self.chosen_jump.is_some() || !self.candidates.is_empty());
        if !valid && !mob.memories().has(MemoryKind::LongJumpMidJump) {
            set_cooldown(mob, self.time_between_jumps, 2);
            mob.memories_mut().erase(MemoryKind::LookTarget);
        }
        valid
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        self.chosen_jump = None;
        self.find_jump_tries = FIND_JUMP_TRIES;
        self.initial_position = Some(mob.body().position());
        let own = mob.body().block_position();
        let (width, height) = (self.max_width, self.max_height);
        self.candidates.clear();
        for z in own[2] - width..=own[2] + width {
            for y in own[1] - height..=own[1] + height {
                for x in own[0] - width..=own[0] + width {
                    let block = [x, y, z];
                    if block != own {
                        self.candidates
                            .push((block, mth::ceil_double(dist_sqr(own, block))));
                    }
                }
            }
        }
        if let Some(preference) = self.preference.as_mut() {
            preference.not_preferred.clear();
            preference.wanting = mob.random().next_float() < preference.chance;
        }
    }

    fn tick(&mut self, mob: &mut C, time: i64) {
        let Some(jump) = self.chosen_jump else {
            self.find_jump_tries -= 1;
            self.pick_candidate(mob, time);
            return;
        };
        if time - self.prepare_jump_start < PREPARE_JUMP_DURATION {
            return;
        }
        let body_rot = mob.body().y_body_rot();
        mob.parts().0.set_y_rot(body_rot);
        mob.set_discard_friction(true);
        let original = length(jump);
        let boosted = original + f64::from(mob.jump_boost_power());
        mob.set_delta_movement(scale(jump, boosted / original));
        mob.memories_mut().set(LONG_JUMP_MID_JUMP, true);
        mob.play_jump_sound(JumpSound::Takeoff);
    }
}
