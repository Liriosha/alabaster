use calcite_ai::brain::behaviors::{
    AnimalMakeLove, AnimalPanic, ChargeAttack, CountDownCooldownTicks, FollowTemptation,
    LookAtTargetSink, MoveToTargetSink, SetWalkTargetFromLookTarget, StartAttacking, SwimStroll,
};
use calcite_ai::brain::keys::{
    ATTACK_TARGET_COOLDOWN, CHARGE_COOLDOWN_TICKS, TEMPTATION_COOLDOWN_TICKS,
};
use calcite_ai::brain::mobs::nautilus::{
    CHARGE_DISTANCES, FIGHT_REQUIREMENTS, KNOCKBACK_FORCE, REMEMBERED, TIME_BETWEEN_ATTACKS,
    find_nearest_valid_attack_target,
};
use calcite_ai::brain::sensors::{
    AdultSensor, HurtBySensor, NearestLivingEntitySensor, PlayerSensor, TemptingSensor,
};
use calcite_ai::brain::{
    Activity, ActivityData, Brain, Fixed, GateBehavior, MemoryKind, MemoryStatus, OneShot,
    OrderPolicy, PackedMemory, RunningPolicy,
};
use calcite_random::LegacyRandom;

use super::super::brain_build::{default_timed, timed, type_id};
use super::super::thinker::Thinker;
use super::super::view::MobCtx;
use super::super::{MobBehavior, MobSensor as BoxedSensor};
use super::NAUTILUS;

const PANIC_SPEED: f32 = 1.6;
const PANIC_DURATION: (i32, i32) = (100, 120);
const LOOK_DURATION: (i32, i32) = (45, 90);
const WALK_DURATION: (i32, i32) = (150, 250);
const LOVE_DURATION: i32 = 110;
const LOVE_SPEED: f32 = 0.4;
const LOVE_CLOSE_ENOUGH: i32 = 2;
const TEMPTED_SPEED: f32 = 1.3;
const ZOMBIE_TEMPTED_SPEED: f32 = 0.9;
const BABY_TEMPT_CLOSE_ENOUGH: f64 = 2.5;
const ADULT_TEMPT_CLOSE_ENOUGH: f64 = 3.5;
const SWIM_SPEED: f32 = 1.0;
const LOOK_WALK_SPEED: f32 = 1.0;
const LOOK_WALK_CLOSE_ENOUGH: i32 = 3;
const CHARGE_SPEED: f32 = 0.6;
const ZOMBIE_CHARGE_SPEED: f32 = 0.5;
const CHARGE_SOUND: &str = "minecraft:entity.nautilus.dash";
const ZOMBIE_CHARGE_SOUND: &str = "minecraft:entity.zombie_nautilus.dash";
const WALK_ABSENT: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::WalkTarget, MemoryStatus::ValueAbsent)];

fn tempt_close_enough(mob: &MobCtx) -> f64 {
    if mob.baby {
        BABY_TEMPT_CLOSE_ENOUGH
    } else {
        ADULT_TEMPT_CLOSE_ENOUGH
    }
}

fn attack_target(mob: &mut MobCtx) -> Option<i32> {
    find_nearest_valid_attack_target(mob)
}

fn core(zombie: bool) -> ActivityData<MobBehavior> {
    let mut behaviors: Vec<Box<MobBehavior>> = Vec::new();
    if !zombie {
        behaviors.push(timed(AnimalPanic::new(PANIC_SPEED), PANIC_DURATION));
    }
    behaviors.extend([
        timed(LookAtTargetSink, LOOK_DURATION),
        timed(MoveToTargetSink::default(), WALK_DURATION),
        default_timed(CountDownCooldownTicks::new(TEMPTATION_COOLDOWN_TICKS)),
        default_timed(CountDownCooldownTicks::new(CHARGE_COOLDOWN_TICKS)),
        default_timed(CountDownCooldownTicks::new(ATTACK_TARGET_COOLDOWN)),
    ]);
    ActivityData::ranked(Activity::Core, 0, behaviors)
}

fn idle(zombie: bool) -> ActivityData<MobBehavior> {
    let strolls: Vec<(Box<MobBehavior>, i32)> = vec![
        (Box::new(OneShot::new(SwimStroll::new(SWIM_SPEED))), 2),
        (
            Box::new(OneShot::new(SetWalkTargetFromLookTarget::new(
                Fixed(LOOK_WALK_SPEED),
                LOOK_WALK_CLOSE_ENOUGH,
            ))),
            3,
        ),
    ];
    let tempted = if zombie {
        ZOMBIE_TEMPTED_SPEED
    } else {
        TEMPTED_SPEED
    };
    let mut behaviors: Vec<(i32, Box<MobBehavior>)> = Vec::new();
    if !zombie {
        behaviors.push((
            1,
            timed(
                AnimalMakeLove::with(type_id(NAUTILUS), LOVE_SPEED, LOVE_CLOSE_ENOUGH),
                (LOVE_DURATION, LOVE_DURATION),
            ),
        ));
    }
    let offset = i32::from(zombie);
    behaviors.extend([
        (
            2 - offset,
            default_timed(FollowTemptation::with(
                Fixed(tempted),
                tempt_close_enough,
                false,
            )),
        ),
        (
            3 - offset,
            Box::new(OneShot::new(StartAttacking::new(attack_target))) as Box<MobBehavior>,
        ),
        (
            4 - offset,
            Box::new(GateBehavior::new(
                &WALK_ABSENT,
                &[],
                OrderPolicy::Ordered,
                RunningPolicy::TryAll,
                strolls,
            )),
        ),
    ]);
    ActivityData::prioritized(Activity::Idle, behaviors)
}

fn fight(zombie: bool) -> ActivityData<MobBehavior> {
    let (speed, sound) = if zombie {
        (ZOMBIE_CHARGE_SPEED, ZOMBIE_CHARGE_SOUND)
    } else {
        (CHARGE_SPEED, CHARGE_SOUND)
    };
    let charge = ChargeAttack::new(
        TIME_BETWEEN_ATTACKS,
        (speed, KNOCKBACK_FORCE),
        CHARGE_DISTANCES,
        sound,
    );
    let behaviors: Vec<(i32, Box<MobBehavior>)> = vec![(0, default_timed(charge))];
    ActivityData::prioritized(Activity::Fight, behaviors).requiring(&FIGHT_REQUIREMENTS)
}

pub fn make_brain(zombie: bool, packed: Vec<PackedMemory>, random: &mut LegacyRandom) -> Thinker {
    let sensors: Vec<Box<BoxedSensor>> = vec![
        Box::new(NearestLivingEntitySensor),
        Box::new(AdultSensor),
        Box::new(PlayerSensor),
        Box::new(HurtBySensor),
        Box::new(TemptingSensor),
    ];
    let activities = vec![core(zombie), idle(zombie), fight(zombie)];
    let (brain, mind) =
        Brain::build_remembering::<MobCtx<'_>>(&REMEMBERED, sensors, activities, packed, random);
    Thinker { mind, brain }
}
