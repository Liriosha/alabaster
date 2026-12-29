use crate::brain::Activity;
use crate::brain::behavior::{BrainView, Conditions, Task, Trigger};
use crate::brain::behaviors::is_breeding;
use crate::brain::keys::{HAS_HUNTING_COOLDOWN, LOOK_TARGET, NEAREST_ATTACKABLE, PLAY_DEAD_TICKS};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{EntityRef, MemoryStatus};
use crate::brain::sensor::Sensor;
use crate::brain::sensors::attackable;
use crate::brain::view::{BrainMob, Living, tracker_block, visible_closest};
use crate::controls::Controlled;
use crate::mob::MobView;

pub const PLAY_DEAD_TIME: i32 = 200;
pub const ADULT_FOLLOW_RANGE: (i32, i32) = (5, 16);
pub const LOVE_SPEED: f32 = 0.2;
pub const LOVE_CLOSE_ENOUGH: i32 = 2;
pub const ON_LAND_SPEED: f32 = 0.15;
pub const IDLE_IN_WATER_SPEED: f32 = 0.5;
pub const CHASING_IN_WATER_SPEED: f32 = 0.6;
pub const FOLLOWING_ADULT_IN_WATER_SPEED: f32 = 0.6;
pub const MELEE_COOLDOWN: i32 = 20;
pub const FIND_LIQUID_RANGE: i32 = 6;
pub const TRIES_TO_FIND: &str = "minecraft:axolotl_tries_to_find";
pub const PLAY_DEAD_REQUIREMENTS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::PlayDeadTicks, MemoryStatus::ValuePresent)];
pub const PLAY_DEAD_ERASED: [MemoryKind; 1] = [MemoryKind::PlayDeadTicks];
pub const FIGHT_REQUIREMENTS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::AttackTarget, MemoryStatus::ValuePresent)];
pub const FIGHT_ERASED: [MemoryKind; 1] = [MemoryKind::AttackTarget];
const HUNTING_COOLDOWN: i64 = 2400;
const PLAYER_REGEN_DETECTION_RANGE: f64 = 20.0;
const TARGET_DETECTION_DISTANCE: f64 = 8.0;
const HUNT_TARGETS: &str = "minecraft:axolotl_hunt_targets";
const ALWAYS_HOSTILES: &str = "minecraft:axolotl_always_hostiles";
const PLAY_DEAD_CONDITIONS: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::PlayDeadTicks, MemoryStatus::ValuePresent),
    (MemoryKind::HurtByEntity, MemoryStatus::ValuePresent),
];
const VALIDATE_CONDITIONS: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::PlayDeadTicks, MemoryStatus::ValuePresent),
    (MemoryKind::HurtByEntity, MemoryStatus::Registered),
];

pub trait AxolotlView: BrainMob {
    fn living_in_water(&self, id: i32) -> bool;

    fn kind_in_tag(&self, kind: u32, tag: &str) -> bool;

    fn water_at(&self, block: [i32; 3]) -> bool;

    fn regenerate(&mut self);

    fn slaying_player(&self, target: i32) -> Option<i32>;

    fn player_within(&self, player: i32, inflate: f64) -> bool;

    fn apply_supporting_effects(&mut self, player: i32);
}

#[derive(Default)]
pub struct PlayDead;

impl<C: AxolotlView> Task<C> for PlayDead {
    fn entry_condition(&self) -> &Conditions {
        &PLAY_DEAD_CONDITIONS
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        MobView::in_water(mob)
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        MobView::in_water(mob) && mob.memories().has(MemoryKind::PlayDeadTicks)
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        mob.memories_mut().erase(MemoryKind::WalkTarget);
        mob.memories_mut().erase(MemoryKind::LookTarget);
        mob.regenerate();
    }
}

pub struct ValidatePlayDead;

impl<C: BrainView> Trigger<C> for ValidatePlayDead {
    fn conditions(&self) -> &Conditions {
        &VALIDATE_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let ticks = mob
            .memories()
            .get_copy(PLAY_DEAD_TICKS)
            .expect("the play dead memory is present");
        if ticks <= 0 {
            mob.memories_mut().erase(MemoryKind::PlayDeadTicks);
            mob.memories_mut().erase(MemoryKind::HurtByEntity);
            mob.mind_mut().use_default_activity();
        } else {
            mob.memories_mut().set(PLAY_DEAD_TICKS, ticks - 1);
        }
        true
    }
}

pub struct AxolotlAttackablesSensor;

impl AxolotlAttackablesSensor {
    fn matching<C: AxolotlView>(mob: &mut C, living: &Living) -> bool {
        let close = living.glimpse.distance_to_sqr(mob.body().position())
            <= TARGET_DETECTION_DISTANCE * TARGET_DETECTION_DISTANCE;
        if !close || !mob.living_in_water(living.id()) {
            return false;
        }
        let hostile = mob.kind_in_tag(living.kind, ALWAYS_HOSTILES);
        let hunted = !mob.memories().has(MemoryKind::HasHuntingCooldown)
            && mob.kind_in_tag(living.kind, HUNT_TARGETS);
        if !hostile && !hunted {
            return false;
        }
        mob.combatant(living.id())
            .is_some_and(|combatant| attackable(mob, &combatant))
    }
}

impl<C: AxolotlView> Sensor<C> for AxolotlAttackablesSensor {
    fn requires(&self) -> Vec<MemoryKind> {
        vec![
            MemoryKind::NearestAttackable,
            MemoryKind::VisibleMobs,
            MemoryKind::HasHuntingCooldown,
        ]
    }

    fn sense(&mut self, mob: &mut C) {
        let nearest = if mob.memories().has(MemoryKind::VisibleMobs) {
            visible_closest(mob, AxolotlAttackablesSensor::matching)
        } else {
            None
        };
        mob.memories_mut().set_or_erase(
            NEAREST_ATTACKABLE,
            nearest.map(|living| EntityRef(living.id())),
        );
    }
}

pub fn update_activity<C: BrainView>(mob: &mut C) {
    let old = mob.mind().active_non_core_activity();
    if old == Some(Activity::PlayDead) {
        return;
    }
    mob.mind_mut().set_active_activity_to_first_valid(&[
        Activity::PlayDead,
        Activity::Fight,
        Activity::Idle,
    ]);
    if old == Some(Activity::Fight)
        && mob.mind().active_non_core_activity() != Some(Activity::Fight)
    {
        mob.memories_mut()
            .set_with_expiry(HAS_HUNTING_COOLDOWN, true, HUNTING_COOLDOWN);
    }
}

pub fn can_set_walk_target_from_look_target<C: AxolotlView>(mob: &C) -> bool {
    let Some(look) = mob.memories().get_copy(LOOK_TARGET) else {
        return false;
    };
    tracker_block(mob, look).is_some_and(|block| mob.water_at(block) == MobView::in_water(mob))
}

fn in_water_or(mob: &impl MobView, in_water: f32) -> f32 {
    if mob.body().in_water() {
        in_water
    } else {
        ON_LAND_SPEED
    }
}

pub fn speed_chasing<C: MobView>(mob: &C) -> f32 {
    in_water_or(mob, CHASING_IN_WATER_SPEED)
}

pub fn speed_following_adult<C: MobView>(mob: &C) -> f32 {
    in_water_or(mob, FOLLOWING_ADULT_IN_WATER_SPEED)
}

pub fn speed<C: MobView>(mob: &C) -> f32 {
    in_water_or(mob, IDLE_IN_WATER_SPEED)
}

pub fn nearest_valid_attack_target<C: BrainView>(mob: &mut C) -> Option<i32> {
    if is_breeding(mob) {
        return None;
    }
    mob.memories()
        .get_copy(NEAREST_ATTACKABLE)
        .map(|EntityRef(id)| id)
}

pub fn playing_dead<C: BrainView>(mob: &C) -> bool {
    mob.memories()
        .get_copy(PLAY_DEAD_TICKS)
        .is_some_and(|ticks| ticks > 0)
}

pub fn start_playing_dead<C: BrainView>(mob: &mut C) {
    mob.memories_mut().set(PLAY_DEAD_TICKS, PLAY_DEAD_TIME);
}

pub fn on_stop_attacking<C: AxolotlView>(mob: &mut C, target: i32) {
    let Some(player) = mob.slaying_player(target) else {
        return;
    };
    if mob.player_within(player, PLAYER_REGEN_DETECTION_RANGE) {
        mob.apply_supporting_effects(player);
    }
}
