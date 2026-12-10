use calcite_random::RandomSource;

use crate::brain::behavior::{BrainView, Conditions, Trigger};
use crate::brain::by_mob::{ByMob, ByMobMut, ByTargetMut, Fixed, Ignore, OnTarget};
use crate::brain::keys::{
    ANGRY_AT, ATTACK_COOLING_DOWN, ATTACK_TARGET, CANT_REACH_WALK_TARGET_SINCE, LOOK_TARGET,
    PACIFIED, WALK_TARGET,
};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{EntityRef, Memory, MemoryStatus, MemoryType, WalkTarget};
use crate::brain::view::{BrainMob, is_visible};
use crate::combat::can_attack;

use crate::controls::Controlled;
use crate::rotation::rotate_if_necessary;

use super::utils::{closer_than, entity_tracker};

const TIRED_OF_REACHING: i64 = 200;
const PROJECTILE_RANGE_BUFFER: i32 = 1;
const START_CONDITIONS: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::AttackTarget, MemoryStatus::ValueAbsent),
    (
        MemoryKind::CantReachWalkTargetSince,
        MemoryStatus::Registered,
    ),
];
const STOP_CONDITIONS: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::AttackTarget, MemoryStatus::ValuePresent),
    (
        MemoryKind::CantReachWalkTargetSince,
        MemoryStatus::Registered,
    ),
];
const MELEE_CONDITIONS: [(MemoryKind, MemoryStatus); 4] = [
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::AttackTarget, MemoryStatus::ValuePresent),
    (MemoryKind::AttackCoolingDown, MemoryStatus::ValueAbsent),
    (MemoryKind::VisibleMobs, MemoryStatus::ValuePresent),
];
const REACH_CONDITIONS: [(MemoryKind, MemoryStatus); 4] = [
    (MemoryKind::WalkTarget, MemoryStatus::Registered),
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::AttackTarget, MemoryStatus::ValuePresent),
    (MemoryKind::VisibleMobs, MemoryStatus::Registered),
];
const BACK_UP_CONDITIONS: [(MemoryKind, MemoryStatus); 4] = [
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::AttackTarget, MemoryStatus::ValuePresent),
    (MemoryKind::VisibleMobs, MemoryStatus::ValuePresent),
];
const ANGRY_CONDITIONS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::AngryAt, MemoryStatus::ValuePresent)];

fn attack_target<C: BrainView>(mob: &C) -> Option<i32> {
    mob.memories()
        .get_copy(ATTACK_TARGET)
        .map(|EntityRef(id)| id)
}

pub fn mob_can_attack<C: BrainMob>(mob: &C, target: i32) -> bool {
    mob.combatant(target)
        .is_some_and(|combatant| can_attack(mob, &combatant))
}

pub struct StartAttacking<P, F> {
    can_start: P,
    find: F,
}

impl<F> StartAttacking<Fixed<bool>, F> {
    pub fn new(find: F) -> StartAttacking<Fixed<bool>, F> {
        StartAttacking {
            can_start: Fixed(true),
            find,
        }
    }
}

impl<P, F> StartAttacking<P, F> {
    pub fn when(can_start: P, find: F) -> StartAttacking<P, F> {
        StartAttacking { can_start, find }
    }
}

impl<C: BrainMob, P: ByMob<C, bool>, F: ByMobMut<C, Option<i32>>> Trigger<C>
    for StartAttacking<P, F>
{
    fn conditions(&self) -> &Conditions {
        &START_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if !self.can_start.of(mob) {
            return false;
        }
        let Some(target) = self.find.of_mut(mob) else {
            return false;
        };
        if !mob_can_attack(mob, target) {
            return false;
        }
        mob.memories_mut().set(ATTACK_TARGET, EntityRef(target));
        mob.memories_mut()
            .erase(MemoryKind::CantReachWalkTargetSince);
        true
    }
}

pub struct StopAttackingIfTargetInvalid<S, E> {
    stop_when: S,
    on_erased: E,
    can_grow_tired: bool,
}

impl StopAttackingIfTargetInvalid<Fixed<bool>, Ignore> {
    pub fn new() -> StopAttackingIfTargetInvalid<Fixed<bool>, Ignore> {
        StopAttackingIfTargetInvalid::with(Fixed(false), Ignore, true)
    }
}

impl<S, E> StopAttackingIfTargetInvalid<S, E> {
    pub fn with(
        stop_when: S,
        on_erased: E,
        can_grow_tired: bool,
    ) -> StopAttackingIfTargetInvalid<S, E> {
        StopAttackingIfTargetInvalid {
            stop_when,
            on_erased,
            can_grow_tired,
        }
    }
}

impl Default for StopAttackingIfTargetInvalid<Fixed<bool>, Ignore> {
    fn default() -> StopAttackingIfTargetInvalid<Fixed<bool>, Ignore> {
        StopAttackingIfTargetInvalid::new()
    }
}

fn tired_of_reaching<C: BrainView>(mob: &C) -> bool {
    mob.memories()
        .get_copy(CANT_REACH_WALK_TARGET_SINCE)
        .is_some_and(|since| BrainView::game_time(mob) - since > TIRED_OF_REACHING)
}

impl<C: BrainMob, S: ByTargetMut<C, bool>, E: OnTarget<C>> Trigger<C>
    for StopAttackingIfTargetInvalid<S, E>
{
    fn conditions(&self) -> &Conditions {
        &STOP_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let target = attack_target(mob).expect("the attack target is present");
        let alive = mob
            .living(target)
            .is_some_and(|living| living.glimpse.alive);
        let valid = mob_can_attack(mob, target)
            && (!self.can_grow_tired || !tired_of_reaching(mob))
            && alive
            && !self.stop_when.of_mut(mob, target);
        if valid {
            return true;
        }
        self.on_erased.on(mob, target);
        mob.memories_mut().erase(MemoryKind::AttackTarget);
        true
    }
}

pub struct MeleeAttack<P> {
    can_attack: P,
    cooldown: i32,
}

impl MeleeAttack<Fixed<bool>> {
    pub fn new(cooldown: i32) -> MeleeAttack<Fixed<bool>> {
        MeleeAttack {
            can_attack: Fixed(true),
            cooldown,
        }
    }
}

impl<P> MeleeAttack<P> {
    pub fn when(can_attack: P, cooldown: i32) -> MeleeAttack<P> {
        MeleeAttack {
            can_attack,
            cooldown,
        }
    }
}

impl<C: BrainMob, P: ByMob<C, bool>> Trigger<C> for MeleeAttack<P> {
    fn conditions(&self) -> &Conditions {
        &MELEE_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let target = attack_target(mob).expect("the attack target is present");
        let attacks = self.can_attack.of(mob)
            && !mob.holding_usable_ranged_weapon()
            && mob.within_melee_range(target)
            && is_visible(mob, target);
        if !attacks {
            return false;
        }
        mob.memories_mut()
            .set(LOOK_TARGET, entity_tracker(target, true));
        mob.attack(target);
        mob.memories_mut()
            .set_with_expiry(ATTACK_COOLING_DOWN, true, i64::from(self.cooldown));
        true
    }
}

fn within_attack_range<C: BrainMob>(mob: &C, target: i32) -> bool {
    match mob.ranged_weapon_range() {
        Some(range) => mob.glimpse(target).is_some_and(|glimpse| {
            closer_than(
                mob.body().position(),
                glimpse.position,
                f64::from(range - PROJECTILE_RANGE_BUFFER),
            )
        }),
        None => mob.within_melee_range(target),
    }
}

pub struct SetWalkTargetFromAttackTargetIfTargetOutOfReach<S> {
    speed: S,
}

impl<S> SetWalkTargetFromAttackTargetIfTargetOutOfReach<S> {
    pub fn new(speed: S) -> SetWalkTargetFromAttackTargetIfTargetOutOfReach<S> {
        SetWalkTargetFromAttackTargetIfTargetOutOfReach { speed }
    }
}

impl<C: BrainMob, S: ByMob<C, f32>> Trigger<C>
    for SetWalkTargetFromAttackTargetIfTargetOutOfReach<S>
{
    fn conditions(&self) -> &Conditions {
        &REACH_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let target = attack_target(mob).expect("the attack target is present");
        let listed = mob.memories().has(MemoryKind::VisibleMobs);
        if listed && is_visible(mob, target) && within_attack_range(mob, target) {
            mob.memories_mut().erase(MemoryKind::WalkTarget);
            return true;
        }
        mob.memories_mut()
            .set(LOOK_TARGET, entity_tracker(target, true));
        let walk = WalkTarget {
            target: entity_tracker(target, false),
            speed: self.speed.of(mob),
            close_enough: 0,
        };
        mob.memories_mut().set(WALK_TARGET, walk);
        true
    }
}

pub struct BackUpIfTooClose {
    too_close: i32,
    strafe_speed: f32,
}

impl BackUpIfTooClose {
    pub fn new(too_close: i32, strafe_speed: f32) -> BackUpIfTooClose {
        BackUpIfTooClose {
            too_close,
            strafe_speed,
        }
    }
}

impl<C: BrainMob> Trigger<C> for BackUpIfTooClose {
    fn conditions(&self) -> &Conditions {
        &BACK_UP_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let target = attack_target(mob).expect("the attack target is present");
        let close = mob.glimpse(target).is_some_and(|glimpse| {
            closer_than(
                glimpse.position,
                mob.body().position(),
                f64::from(self.too_close),
            )
        });
        if !close || !is_visible(mob, target) {
            return false;
        }
        mob.memories_mut()
            .set(LOOK_TARGET, entity_tracker(target, true));
        let strafe = self.strafe_speed;
        let (body, controls) = mob.parts();
        controls.movement.strafe(-strafe, 0.0);
        let turned = rotate_if_necessary(body.y_rot(), body.y_head_rot(), 0.0);
        body.set_y_rot(turned);
        true
    }
}

pub struct StopBeingAngryIfTargetDead;

impl<C: BrainMob> Trigger<C> for StopBeingAngryIfTargetDead {
    fn conditions(&self) -> &Conditions {
        &ANGRY_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let uuid = mob
            .memories()
            .get_copy(ANGRY_AT)
            .expect("the anger memory is present");
        let forgiven = mob.living_by_uuid(uuid).is_some_and(|(living, player)| {
            !living.glimpse.alive && (!player || mob.forgive_dead_players())
        });
        if forgiven {
            mob.memories_mut().erase(MemoryKind::AngryAt);
        }
        true
    }
}

pub struct CopyMemoryWithExpiry<P, T> {
    copy_if: P,
    source: Memory<T>,
    target: Memory<T>,
    duration: (i32, i32),
    entry: [(MemoryKind, MemoryStatus); 2],
}

impl<P, T> CopyMemoryWithExpiry<P, T> {
    pub fn new(
        copy_if: P,
        source: Memory<T>,
        target: Memory<T>,
        duration: (i32, i32),
    ) -> CopyMemoryWithExpiry<P, T> {
        let entry = [
            (source.kind, MemoryStatus::ValuePresent),
            (target.kind, MemoryStatus::ValueAbsent),
        ];
        CopyMemoryWithExpiry {
            copy_if,
            source,
            target,
            duration,
            entry,
        }
    }
}

impl<C: BrainView, P: ByMob<C, bool>, T: MemoryType + Clone> Trigger<C>
    for CopyMemoryWithExpiry<P, T>
{
    fn conditions(&self) -> &Conditions {
        &self.entry
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if !self.copy_if.of(mob) {
            return false;
        }
        let value = mob
            .memories()
            .get(self.source)
            .cloned()
            .expect("the source memory is present");
        let (min, max) = self.duration;
        let duration = mob.level_random().next_int_bounded(max - min + 1) + min;
        mob.memories_mut()
            .set_with_expiry(self.target, value, i64::from(duration));
        true
    }
}

pub struct BecomePassiveIfMemoryPresent {
    duration: i32,
    entry: [(MemoryKind, MemoryStatus); 3],
}

impl BecomePassiveIfMemoryPresent {
    pub fn new(pacifying: MemoryKind, duration: i32) -> BecomePassiveIfMemoryPresent {
        let entry = [
            (MemoryKind::AttackTarget, MemoryStatus::Registered),
            (MemoryKind::Pacified, MemoryStatus::ValueAbsent),
            (pacifying, MemoryStatus::ValuePresent),
        ];
        BecomePassiveIfMemoryPresent { duration, entry }
    }
}

impl<C: BrainView> Trigger<C> for BecomePassiveIfMemoryPresent {
    fn conditions(&self) -> &Conditions {
        &self.entry
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        mob.memories_mut()
            .set_with_expiry(PACIFIED, true, i64::from(self.duration));
        mob.memories_mut().erase(MemoryKind::AttackTarget);
        true
    }
}
