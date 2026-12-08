use calcite_random::RandomSource;

use crate::brain::behavior::{BrainView, Conditions, Task, Trigger};
use crate::brain::by_mob::{ByMob, Fixed};
use crate::brain::keys::{
    BREED_TARGET, HURT_BY, IS_PANICKING, LOOK_TARGET, NEAREST_VISIBLE_ADULT,
    TEMPTATION_COOLDOWN_TICKS, TEMPTING_PLAYER, WALK_TARGET,
};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{
    EntityRef, Memory, MemoryStatus, MemoryType, PositionTracker, WalkTarget,
};
use crate::brain::view::{BrainMob, DamageTag, is_visible, visible_closest_of_kind};
use crate::controls::Controlled;
use crate::goals::{air_and_water_pos, land_random_pos};
use crate::mob::AnimalView;
use crate::rotation::tick_start_view_vector;

use super::utils::{closer_than, entity_tracker, lock_gaze_and_walk_to_each_other};

const PANIC_HORIZONTAL: i32 = 5;
const PANIC_VERTICAL: i32 = 4;
const PANIC_FLY_SPREAD: f64 = std::f32::consts::FRAC_PI_2 as f64;
const PANIC_ENTRY: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::IsPanicking, MemoryStatus::Registered),
    (MemoryKind::HurtBy, MemoryStatus::Registered),
];
const LOVE_ENTRY: [(MemoryKind, MemoryStatus); 5] = [
    (MemoryKind::VisibleMobs, MemoryStatus::ValuePresent),
    (MemoryKind::BreedTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::WalkTarget, MemoryStatus::Registered),
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::IsPanicking, MemoryStatus::ValueAbsent),
];
const LOVE_MIN: i32 = 60;
const LOVE_SPREAD: i32 = 50;
const BREED_RANGE: f64 = 3.0;
const TEMPT_ENTRY: [(MemoryKind, MemoryStatus); 6] = [
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::WalkTarget, MemoryStatus::Registered),
    (
        MemoryKind::TemptationCooldownTicks,
        MemoryStatus::ValueAbsent,
    ),
    (MemoryKind::TemptingPlayer, MemoryStatus::ValuePresent),
    (MemoryKind::BreedTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::IsPanicking, MemoryStatus::ValueAbsent),
];
const TEMPTATION_COOLDOWN: i32 = 100;
const TEMPT_WALK_CLOSE_ENOUGH: i32 = 2;
pub const DEFAULT_TEMPT_CLOSE_ENOUGH: f64 = 2.5;

pub struct AnimalPanic {
    speed: f32,
    causes: DamageTag,
    fly_height: Option<i32>,
}

impl AnimalPanic {
    pub fn new(speed: f32) -> AnimalPanic {
        AnimalPanic {
            speed,
            causes: DamageTag::PanicCauses,
            fly_height: None,
        }
    }

    pub fn caused_by(speed: f32, causes: DamageTag) -> AnimalPanic {
        AnimalPanic {
            speed,
            causes,
            fly_height: None,
        }
    }

    pub fn flying(speed: f32, fly_height: i32) -> AnimalPanic {
        AnimalPanic {
            speed,
            causes: DamageTag::PanicCauses,
            fly_height: Some(fly_height),
        }
    }

    fn panic_pos<C: BrainMob>(&self, mob: &mut C) -> Option<[f64; 3]> {
        if mob.on_fire()
            && let Some([x, y, z]) = mob.panic_water()
        {
            return Some([f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]);
        }
        match self.fly_height {
            Some(fly_height) => {
                let [x, _, z] = tick_start_view_vector(mob.body());
                air_and_water_pos(
                    mob,
                    [PANIC_HORIZONTAL, PANIC_VERTICAL],
                    fly_height,
                    [x, z],
                    PANIC_FLY_SPREAD,
                )
            }
            None => land_random_pos(mob, PANIC_HORIZONTAL, PANIC_VERTICAL),
        }
    }
}

impl<C: BrainMob> Task<C> for AnimalPanic {
    fn entry_condition(&self) -> &Conditions {
        &PANIC_ENTRY
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        let hurt = mob
            .memories()
            .get_copy(HURT_BY)
            .is_some_and(|hurt| mob.damage_is(hurt.damage_type, self.causes));
        hurt || mob.memories().has(MemoryKind::IsPanicking)
    }

    fn can_still_use(&mut self, _mob: &mut C, _time: i64) -> bool {
        true
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        mob.memories_mut().set(IS_PANICKING, true);
        mob.memories_mut().erase(MemoryKind::WalkTarget);
        mob.stop_navigation();
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        mob.memories_mut().erase(MemoryKind::IsPanicking);
    }

    fn tick(&mut self, mob: &mut C, _time: i64) {
        if !mob.navigation_done() {
            return;
        }
        if let Some(target) = self.panic_pos(mob) {
            let walk = WalkTarget {
                target: PositionTracker::Block(target.map(|axis| axis.floor() as i32)),
                speed: self.speed,
                close_enough: 0,
            };
            mob.memories_mut().set(WALK_TARGET, walk);
        }
    }
}

pub struct AnimalMakeLove {
    partner_kind: u32,
    speed: f32,
    close_enough: i32,
    spawn_child_at: i64,
}

impl AnimalMakeLove {
    pub fn new(partner_kind: u32) -> AnimalMakeLove {
        AnimalMakeLove::with(partner_kind, 1.0, 2)
    }

    pub fn with(partner_kind: u32, speed: f32, close_enough: i32) -> AnimalMakeLove {
        AnimalMakeLove {
            partner_kind,
            speed,
            close_enough,
            spawn_child_at: 0,
        }
    }

    fn partner<C: BrainMob + AnimalView>(&self, mob: &mut C) -> Option<i32> {
        let kind = self.partner_kind;
        visible_closest_of_kind(mob, kind, |mob, living| {
            living.kind == kind && mob.can_mate(living.id()) && !living.panicking
        })
        .map(|living| living.id())
    }

    fn breed_target<C: BrainMob>(&self, mob: &C) -> Option<i32> {
        mob.memories()
            .get_copy(BREED_TARGET)
            .map(|EntityRef(id)| id)
    }
}

impl<C: BrainMob + AnimalView> Task<C> for AnimalMakeLove {
    fn entry_condition(&self) -> &Conditions {
        &LOVE_ENTRY
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        mob.in_love() && self.partner(mob).is_some()
    }

    fn start(&mut self, mob: &mut C, time: i64) {
        let partner = self
            .partner(mob)
            .expect("the start conditions found a partner");
        let me = mob.id();
        mob.memories_mut().set(BREED_TARGET, EntityRef(partner));
        mob.remember_for(partner, MemoryKind::BreedTarget, Some(EntityRef(me).wrap()));
        lock_gaze_and_walk_to_each_other(mob, partner, self.speed, self.close_enough);
        let duration = LOVE_MIN + mob.random().next_int_bounded(LOVE_SPREAD);
        self.spawn_child_at = time + i64::from(duration);
    }

    fn can_still_use(&mut self, mob: &mut C, time: i64) -> bool {
        let Some(partner) = self
            .breed_target(mob)
            .and_then(|id| mob.living(id))
            .filter(|living| living.kind == self.partner_kind)
        else {
            return false;
        };
        partner.glimpse.alive
            && mob.can_mate(partner.id())
            && is_visible(mob, partner.id())
            && time <= self.spawn_child_at
            && !mob.memories().has(MemoryKind::IsPanicking)
            && !partner.panicking
    }

    fn tick(&mut self, mob: &mut C, time: i64) {
        let Some(partner) = self.breed_target(mob) else {
            return;
        };
        lock_gaze_and_walk_to_each_other(mob, partner, self.speed, self.close_enough);
        let near = mob.living(partner).is_some_and(|living| {
            closer_than(mob.body().position(), living.glimpse.position, BREED_RANGE)
        });
        if near && time >= self.spawn_child_at {
            mob.breed(partner);
            mob.memories_mut().erase(MemoryKind::BreedTarget);
            mob.remember_for(partner, MemoryKind::BreedTarget, None);
        }
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        mob.memories_mut().erase(MemoryKind::BreedTarget);
        mob.memories_mut().erase(MemoryKind::WalkTarget);
        mob.memories_mut().erase(MemoryKind::LookTarget);
        self.spawn_child_at = 0;
    }
}

pub struct FollowTemptation<S, D> {
    speed: S,
    close_enough: D,
    look_in_the_eyes: bool,
}

impl<S> FollowTemptation<S, Fixed<f64>> {
    pub fn new(speed: S) -> FollowTemptation<S, Fixed<f64>> {
        FollowTemptation {
            speed,
            close_enough: Fixed(DEFAULT_TEMPT_CLOSE_ENOUGH),
            look_in_the_eyes: false,
        }
    }
}

impl<S, D> FollowTemptation<S, D> {
    pub fn with(speed: S, close_enough: D, look_in_the_eyes: bool) -> FollowTemptation<S, D> {
        FollowTemptation {
            speed,
            close_enough,
            look_in_the_eyes,
        }
    }
}

impl<C: BrainMob, S: ByMob<C, f32>, D: ByMob<C, f64>> Task<C> for FollowTemptation<S, D> {
    fn entry_condition(&self) -> &Conditions {
        &TEMPT_ENTRY
    }

    fn times_out(&self) -> bool {
        false
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        let memories = mob.memories();
        memories.has(MemoryKind::TemptingPlayer)
            && !memories.has(MemoryKind::BreedTarget)
            && !memories.has(MemoryKind::IsPanicking)
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        mob.memories_mut()
            .set(TEMPTATION_COOLDOWN_TICKS, TEMPTATION_COOLDOWN);
        mob.memories_mut().erase(MemoryKind::WalkTarget);
        mob.memories_mut().erase(MemoryKind::LookTarget);
    }

    fn tick(&mut self, mob: &mut C, _time: i64) {
        let EntityRef(player) = mob
            .memories()
            .get_copy(TEMPTING_PLAYER)
            .expect("a tempted mob has its player");
        mob.memories_mut()
            .set(LOOK_TARGET, entity_tracker(player, true));
        let close_enough = self.close_enough.of(mob);
        let position = mob
            .glimpse(player)
            .map_or([0.0; 3], |glimpse| glimpse.position);
        if mob.distance_to_sqr(position) < close_enough * close_enough {
            mob.memories_mut().erase(MemoryKind::WalkTarget);
            return;
        }
        let eyes = self.look_in_the_eyes;
        let target = PositionTracker::Entity {
            id: player,
            track_eye_height: eyes,
            target_eye_height: eyes,
        };
        let walk = WalkTarget {
            target,
            speed: self.speed.of(mob),
            close_enough: TEMPT_WALK_CLOSE_ENOUGH,
        };
        mob.memories_mut().set(WALK_TARGET, walk);
    }
}

fn follow_conditions(nearest: MemoryKind) -> [(MemoryKind, MemoryStatus); 3] {
    [
        (nearest, MemoryStatus::ValuePresent),
        (MemoryKind::LookTarget, MemoryStatus::Registered),
        (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    ]
}

pub struct BabyFollowAdult<S> {
    range: (i32, i32),
    speed: S,
    target_eye: bool,
    nearest: Memory<EntityRef>,
    conditions: [(MemoryKind, MemoryStatus); 3],
}

impl<S> BabyFollowAdult<S> {
    pub fn new(range: (i32, i32), speed: S) -> BabyFollowAdult<S> {
        BabyFollowAdult::with_eyes(range, speed, false)
    }

    pub fn with_eyes(range: (i32, i32), speed: S, target_eye: bool) -> BabyFollowAdult<S> {
        BabyFollowAdult::following(range, speed, NEAREST_VISIBLE_ADULT, target_eye)
    }

    pub fn following(
        range: (i32, i32),
        speed: S,
        nearest: Memory<EntityRef>,
        target_eye: bool,
    ) -> BabyFollowAdult<S> {
        BabyFollowAdult {
            range,
            speed,
            target_eye,
            nearest,
            conditions: follow_conditions(nearest.kind),
        }
    }
}

impl<C: BrainMob, S: ByMob<C, f32>> Trigger<C> for BabyFollowAdult<S> {
    fn conditions(&self) -> &Conditions {
        &self.conditions
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if !mob.baby() {
            return false;
        }
        let EntityRef(adult) = mob
            .memories()
            .get_copy(self.nearest)
            .expect("the adult memory is present");
        let Some(position) = mob.glimpse(adult).map(|glimpse| glimpse.position) else {
            return false;
        };
        let own = mob.body().position();
        let (min, max) = self.range;
        if !closer_than(own, position, f64::from(max + 1))
            || closer_than(own, position, f64::from(min))
        {
            return false;
        }
        let eye = self.target_eye;
        let walk = WalkTarget {
            target: PositionTracker::Entity {
                id: adult,
                track_eye_height: eye,
                target_eye_height: eye,
            },
            speed: self.speed.of(mob),
            close_enough: min - 1,
        };
        mob.memories_mut().set(
            LOOK_TARGET,
            PositionTracker::Entity {
                id: adult,
                track_eye_height: true,
                target_eye_height: eye,
            },
        );
        mob.memories_mut().set(WALK_TARGET, walk);
        true
    }
}

pub fn is_breeding<C: BrainView>(mob: &C) -> bool {
    mob.memories().has(MemoryKind::BreedTarget)
}
