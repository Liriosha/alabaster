use crate::brain::Activity;
use crate::brain::behavior::{BrainView, Conditions, Task, draw_duration};
use crate::brain::behaviors::{
    DefaultLanding, JumperView, LandingSpot, ShoreView, is_breeding, look_at_entity,
};
use crate::brain::keys::{
    ATTACK_TARGET, LONG_JUMP_COOLDOWN_TICKS, NEAREST_ATTACKABLE, UNREACHABLE_TONGUE_TARGETS,
    WALK_TARGET,
};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{EntityRef, Memories, MemoryStatus, PositionTracker, Uuids, WalkTarget};
use crate::brain::sensor::Sensor;
use crate::brain::sensors::attackable;
use crate::brain::vec::{block_of, normalize, scale};
use crate::brain::view::{BrainMob, Living, visible_closest};
use crate::controls::Controlled;
use crate::mob::MobView;

pub const TIME_BETWEEN_LONG_JUMPS: (i32, i32) = (100, 140);
pub const MAX_LONG_JUMP_HEIGHT: i32 = 2;
pub const MAX_LONG_JUMP_WIDTH: i32 = 4;
pub const MAX_JUMP_VELOCITY_MULTIPLIER: f32 = 3.571_428_8;
pub const PREFERRED_BLOCKS_CHANCE: f32 = 0.5;
pub const PANIC_SPEED: f32 = 2.0;
pub const IDLE_SPEED: f32 = 1.0;
pub const TEMPTED_SPEED: f32 = 1.25;
pub const IN_WATER_SPEED: f32 = 0.75;
pub const STANDING_POSE: i32 = 0;
pub const LONG_JUMPING_POSE: i32 = 6;
pub const CROAKING_POSE: i32 = 8;
pub const USING_TONGUE_POSE: i32 = 9;
pub const CROAK_TIME_OUT: i32 = 100;
pub const TONGUE_TIME_OUT: i32 = 100;
pub const FROG_TRIES_TO_FIND_LAND_NEAR: &str = "minecraft:frog_tries_to_find_land_near";
const CROAK_TICKS: i32 = 60;
const EATING_DISTANCE: f32 = 1.75;
const EATING_MOVEMENT_FACTOR: f64 = 0.75;
const TONGUE_WALK_SPEED: f32 = 2.0;
const PATH_RECALCULATION: i32 = 10;
const CATCH_ANIMATION_DURATION: i32 = 6;
const TONGUE_ANIMATION_DURATION: i32 = 10;
const UNREACHABLE_COOLDOWN: i64 = 100;
const MAX_UNREACHABLE_TARGETS: usize = 5;
const TARGET_DETECTION_DISTANCE: f64 = 10.0;
const NO_WALK: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::WalkTarget, MemoryStatus::ValueAbsent)];
const TONGUE_ENTRY: [(MemoryKind, MemoryStatus); 4] = [
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::AttackTarget, MemoryStatus::ValuePresent),
    (MemoryKind::IsPanicking, MemoryStatus::ValueAbsent),
];
pub const IDLE_REQUIREMENTS: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::LongJumpMidJump, MemoryStatus::ValueAbsent),
    (MemoryKind::IsInWater, MemoryStatus::ValueAbsent),
];
pub const SWIM_REQUIREMENTS: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::LongJumpMidJump, MemoryStatus::ValueAbsent),
    (MemoryKind::IsInWater, MemoryStatus::ValuePresent),
];
pub const LAY_SPAWN_REQUIREMENTS: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::LongJumpMidJump, MemoryStatus::ValueAbsent),
    (MemoryKind::IsPregnant, MemoryStatus::ValuePresent),
];
pub const LONG_JUMP_REQUIREMENTS: [(MemoryKind, MemoryStatus); 4] = [
    (MemoryKind::TemptingPlayer, MemoryStatus::ValueAbsent),
    (MemoryKind::BreedTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::LongJumpCoolingDown, MemoryStatus::ValueAbsent),
    (MemoryKind::IsInWater, MemoryStatus::ValueAbsent),
];
pub const TONGUE_REQUIREMENTS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::AttackTarget, MemoryStatus::ValuePresent)];
pub const TONGUE_ERASED: [MemoryKind; 1] = [MemoryKind::AttackTarget];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrogSound {
    Tongue,
    Eat,
}

pub trait FrogView: JumperView + ShoreView {
    fn pose(&self) -> i32;

    fn set_pose(&mut self, pose: i32);

    fn set_tongue_target(&mut self, target: Option<i32>);

    fn can_eat(&self, target: i32) -> bool;

    fn tongue_path_distance(&mut self, target: i32) -> Option<f32>;

    fn uuid_of(&self, id: i32) -> Option<u128>;

    fn play_frog_sound(&mut self, sound: FrogSound);

    fn pull(&mut self, target: i32, delta: [f64; 3]);

    fn eat(&mut self);

    fn trapdoor_path(&mut self, block: [i32; 3]) -> bool;
}

pub fn init_memories(memories: &mut Memories, random: &mut impl calcite_random::RandomSource) {
    let (min, max) = TIME_BETWEEN_LONG_JUMPS;
    let cooldown = draw_duration(random, min, max);
    memories.set(LONG_JUMP_COOLDOWN_TICKS, cooldown);
}

pub fn update_activity<C: BrainView>(mob: &mut C) {
    mob.mind_mut().set_active_activity_to_first_valid(&[
        Activity::Tongue,
        Activity::LaySpawn,
        Activity::LongJump,
        Activity::Swim,
        Activity::Idle,
    ]);
}

pub fn can_attack<C: BrainView>(mob: &C) -> bool {
    !is_breeding(mob)
}

pub fn nearest_attackable<C: BrainView>(mob: &mut C) -> Option<i32> {
    mob.memories()
        .get_copy(NEAREST_ATTACKABLE)
        .map(|EntityRef(id)| id)
}

#[derive(Default)]
pub struct Croak {
    croak_counter: i32,
}

impl<C: FrogView> Task<C> for Croak {
    fn entry_condition(&self) -> &Conditions {
        &NO_WALK
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        mob.pose() == STANDING_POSE
    }

    fn can_still_use(&mut self, _mob: &mut C, _time: i64) -> bool {
        self.croak_counter < CROAK_TICKS
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        if !MobView::in_water(mob) && !mob.in_lava() {
            mob.set_pose(CROAKING_POSE);
            self.croak_counter = 0;
        }
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        mob.set_pose(STANDING_POSE);
    }

    fn tick(&mut self, _mob: &mut C, _time: i64) {
        self.croak_counter += 1;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum TongueState {
    MoveToTarget,
    CatchAnimation,
    EatAnimation,
    #[default]
    Done,
}

#[derive(Default)]
pub struct ShootTongue {
    eat_animation_timer: i32,
    calculate_path_counter: i32,
    state: TongueState,
}

fn attack_target<C: BrainView>(mob: &C) -> i32 {
    let EntityRef(target) = mob
        .memories()
        .get_copy(ATTACK_TARGET)
        .expect("the tongue runs with an attack target");
    target
}

fn walk_to<C: BrainMob>(mob: &mut C, position: [f64; 3]) {
    let walk = WalkTarget {
        target: PositionTracker::Block(block_of(position)),
        speed: TONGUE_WALK_SPEED,
        close_enough: 0,
    };
    mob.memories_mut().set(WALK_TARGET, walk);
}

fn distance_to(a: [f64; 3], b: [f64; 3]) -> f32 {
    let [xd, yd, zd] = [
        (a[0] - b[0]) as f32,
        (a[1] - b[1]) as f32,
        (a[2] - b[2]) as f32,
    ];
    (xd * xd + yd * yd + zd * zd).sqrt()
}

impl ShootTongue {
    fn add_unreachable_target<C: FrogView>(mob: &mut C, target: i32) {
        let mut unreachable = mob
            .memories()
            .get(UNREACHABLE_TONGUE_TARGETS)
            .cloned()
            .unwrap_or_default();
        let Some(uuid) = mob.uuid_of(target) else {
            return;
        };
        let should_add = !unreachable.0.contains(&uuid);
        if unreachable.0.len() == MAX_UNREACHABLE_TARGETS && should_add {
            unreachable.0.remove(0);
        }
        if should_add {
            unreachable.0.push(uuid);
        }
        mob.memories_mut().set_with_expiry(
            UNREACHABLE_TONGUE_TARGETS,
            unreachable,
            UNREACHABLE_COOLDOWN,
        );
    }

    fn move_to_target<C: FrogView>(&mut self, mob: &mut C, target: &Living) {
        let own = mob.body().position();
        if distance_to(target.glimpse.position, own) < EATING_DISTANCE {
            mob.play_frog_sound(FrogSound::Tongue);
            mob.set_pose(USING_TONGUE_POSE);
            let toward = [
                own[0] - target.glimpse.position[0],
                own[1] - target.glimpse.position[1],
                own[2] - target.glimpse.position[2],
            ];
            mob.pull(
                target.id(),
                scale(normalize(toward), EATING_MOVEMENT_FACTOR),
            );
            self.eat_animation_timer = 0;
            self.state = TongueState::CatchAnimation;
        } else if self.calculate_path_counter <= 0 {
            walk_to(mob, target.glimpse.position);
            self.calculate_path_counter = PATH_RECALCULATION;
        } else {
            self.calculate_path_counter -= 1;
        }
    }
}

impl<C: FrogView> Task<C> for ShootTongue {
    fn entry_condition(&self) -> &Conditions {
        &TONGUE_ENTRY
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        let target = attack_target(mob);
        let reachable = mob
            .tongue_path_distance(target)
            .is_some_and(|distance| distance < EATING_DISTANCE);
        if !reachable {
            mob.memories_mut().erase(MemoryKind::AttackTarget);
            ShootTongue::add_unreachable_target(mob, target);
        }
        reachable && mob.pose() != CROAKING_POSE && mob.can_eat(target)
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        mob.memories().has(MemoryKind::AttackTarget)
            && self.state != TongueState::Done
            && !mob.memories().has(MemoryKind::IsPanicking)
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        let target = attack_target(mob);
        let me = mob.id();
        look_at_entity(mob, me, target);
        mob.set_tongue_target(Some(target));
        if let Some(living) = mob.living(target) {
            walk_to(mob, living.glimpse.position);
        }
        self.calculate_path_counter = PATH_RECALCULATION;
        self.state = TongueState::MoveToTarget;
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        mob.memories_mut().erase(MemoryKind::AttackTarget);
        mob.set_tongue_target(None);
        mob.set_pose(STANDING_POSE);
    }

    fn tick(&mut self, mob: &mut C, _time: i64) {
        let target = attack_target(mob);
        mob.set_tongue_target(Some(target));
        match self.state {
            TongueState::MoveToTarget => {
                if let Some(living) = mob.living(target) {
                    self.move_to_target(mob, &living);
                }
            }
            TongueState::CatchAnimation => {
                let timer = self.eat_animation_timer;
                self.eat_animation_timer += 1;
                if timer >= CATCH_ANIMATION_DURATION {
                    self.state = TongueState::EatAnimation;
                    mob.play_frog_sound(FrogSound::Eat);
                    mob.eat();
                }
            }
            TongueState::EatAnimation => {
                if self.eat_animation_timer >= TONGUE_ANIMATION_DURATION {
                    self.state = TongueState::Done;
                } else {
                    self.eat_animation_timer += 1;
                }
            }
            TongueState::Done => {}
        }
    }
}

pub struct FrogAttackablesSensor;

impl FrogAttackablesSensor {
    fn matching<C: FrogView>(mob: &mut C, living: &Living) -> bool {
        let Some(combatant) = mob.combatant(living.id()) else {
            return false;
        };
        if !attackable(mob, &combatant)
            || !mob.can_eat(living.id())
            || FrogAttackablesSensor::unreachable(mob, living.id())
        {
            return false;
        }
        living.glimpse.distance_to_sqr(mob.body().position())
            < TARGET_DETECTION_DISTANCE * TARGET_DETECTION_DISTANCE
    }

    fn unreachable<C: FrogView>(mob: &C, id: i32) -> bool {
        let unreachable = mob
            .memories()
            .get(UNREACHABLE_TONGUE_TARGETS)
            .map_or(&[][..], |Uuids(uuids)| uuids.as_slice());
        mob.uuid_of(id)
            .is_some_and(|uuid| unreachable.contains(&uuid))
    }
}

impl<C: FrogView> Sensor<C> for FrogAttackablesSensor {
    fn requires(&self) -> Vec<MemoryKind> {
        vec![
            MemoryKind::NearestAttackable,
            MemoryKind::VisibleMobs,
            MemoryKind::UnreachableTongueTargets,
        ]
    }

    fn sense(&mut self, mob: &mut C) {
        let nearest = if mob.memories().has(MemoryKind::VisibleMobs) {
            visible_closest(mob, FrogAttackablesSensor::matching)
        } else {
            None
        };
        mob.memories_mut().set_or_erase(
            NEAREST_ATTACKABLE,
            nearest.map(|living| EntityRef(living.id())),
        );
    }
}

pub struct FrogLanding;

impl<C: FrogView> LandingSpot<C> for FrogLanding {
    fn acceptable(&self, mob: &mut C, [x, y, z]: [i32; 3]) -> bool {
        let (target, below, above) = ([x, y, z], [x, y - 1, z], [x, y + 1, z]);
        if !mob.fluid_empty(target) || !mob.fluid_empty(below) || !mob.fluid_empty(above) {
            return false;
        }
        if mob.prefers_jump_to(target) || mob.prefers_jump_to(below) {
            return true;
        }
        let trapdoor = mob.trapdoor_path(target);
        let trapdoor_below = mob.trapdoor_path(below);
        trapdoor || mob.is_air(target) && trapdoor_below || DefaultLanding.acceptable(mob, target)
    }
}
