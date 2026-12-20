use calcite_ai::brain::behaviors::{
    AnimalMakeLove, BabyFollowAdult, BecomePassiveIfMemoryPresent, EraseMemoryIf, Gated,
    LookAtTargetSink, Lookable, MeleeAttack, MoveToTargetSink, RandomStroll,
    SetEntityLookTargetSometimes, SetWalkTargetAwayFrom,
    SetWalkTargetFromAttackTargetIfTargetOutOfReach, SetWalkTargetFromLookTarget, StartAttacking,
    StopAttackingIfTargetInvalid,
};
use calcite_ai::brain::keys::{AVOID_TARGET, NEAREST_REPELLENT, NEAREST_VISIBLE_ADULT_PIGLIN};
use calcite_ai::brain::mobs::hoglin::{
    ADULT_FOLLOW_RANGE, ATTACK_INTERVAL, AVOID_ERASED, AVOID_REQUIREMENTS,
    AVOIDING_REPELLENT_SPEED, BABY_ATTACK_INTERVAL, FIGHT_ERASED, FIGHT_REQUIREMENTS,
    FOLLOWING_ADULT_SPEED, IDLE_PIGLIN_DISTANCE, IDLING_SPEED, MAKING_LOVE_SPEED,
    REPELLENT_PACIFY_TIME, RETREAT_PIGLIN_DISTANCE, RETREATING_SPEED,
    find_nearest_valid_attack_target, is_breeding, wants_to_stop_fleeing, zoglin_target,
};
use calcite_ai::brain::sensors::{AdultSensor, NearestLivingEntitySensor, PlayerSensor};
use calcite_ai::brain::{
    Activity, ActivityData, Brain, DoNothing, Fixed, GateBehavior, MemoryKind, OneShot,
    PackedMemory, Trigger,
};
use calcite_random::LegacyRandom;

use super::super::brain_build::{timed, type_id};
use super::super::thinker::Thinker;
use super::super::view::MobCtx;
use super::super::{MobBehavior, MobSensor as BoxedSensor};
use super::hoglin::HOGLIN;
use calcite_ai::brain::mobs::hoglin::HoglinSpecificSensor;

const LOOK_DURATION: (i32, i32) = (45, 90);
const WALK_DURATION: (i32, i32) = (150, 250);
const LOVE_DURATION: i32 = 110;
const LOVE_CLOSE_ENOUGH: i32 = 2;
const LOOK_DISTANCE: f32 = 8.0;
const LOOK_INTERVAL: (i32, i32) = (30, 60);
const LOOK_WALK_CLOSE_ENOUGH: i32 = 3;
const IDLE_DURATION: (i32, i32) = (30, 60);
const ATTACK_SPEED: f32 = 1.0;

fn one_shot<T: for<'a> Trigger<MobCtx<'a>> + 'static>(trigger: T) -> Box<MobBehavior> {
    Box::new(OneShot::new(trigger))
}

fn adult(mob: &MobCtx) -> bool {
    !mob.baby
}

fn baby(mob: &MobCtx) -> bool {
    mob.baby
}

fn breeding(mob: &MobCtx) -> bool {
    is_breeding(mob)
}

fn stops_fleeing(mob: &MobCtx) -> bool {
    wants_to_stop_fleeing(mob)
}

fn hoglin_target(mob: &mut MobCtx) -> Option<i32> {
    find_nearest_valid_attack_target(mob)
}

fn zoglin_attack_target(mob: &mut MobCtx) -> Option<i32> {
    zoglin_target(mob)
}

fn core() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        timed(LookAtTargetSink, LOOK_DURATION),
        timed(MoveToTargetSink::default(), WALK_DURATION),
    ];
    ActivityData::ranked(Activity::Core, 0, behaviors)
}

fn idle_movement() -> Box<MobBehavior> {
    let strolling: Vec<(Box<MobBehavior>, i32)> = vec![
        (one_shot(RandomStroll::stroll(IDLING_SPEED)), 2),
        (
            one_shot(SetWalkTargetFromLookTarget::new(
                Fixed(IDLING_SPEED),
                LOOK_WALK_CLOSE_ENOUGH,
            )),
            2,
        ),
        (
            Box::new(DoNothing::new(IDLE_DURATION.0, IDLE_DURATION.1)),
            1,
        ),
    ];
    Box::new(GateBehavior::run_one(&[], strolling))
}

fn look_around() -> Box<MobBehavior> {
    one_shot(SetEntityLookTargetSometimes::new(
        Lookable::Any,
        LOOK_DISTANCE,
        LOOK_INTERVAL,
    ))
}

fn make_love() -> Box<MobBehavior> {
    timed(
        AnimalMakeLove::with(type_id(HOGLIN), MAKING_LOVE_SPEED, LOVE_CLOSE_ENOUGH),
        (LOVE_DURATION, LOVE_DURATION),
    )
}

fn hoglin_idle() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        one_shot(BecomePassiveIfMemoryPresent::new(
            MemoryKind::NearestRepellent,
            REPELLENT_PACIFY_TIME,
        )),
        make_love(),
        one_shot(SetWalkTargetAwayFrom::pos(
            NEAREST_REPELLENT,
            AVOIDING_REPELLENT_SPEED,
            IDLE_PIGLIN_DISTANCE,
            true,
        )),
        one_shot(StartAttacking::new(hoglin_target)),
        one_shot(Gated::new(
            adult,
            SetWalkTargetAwayFrom::entity(
                NEAREST_VISIBLE_ADULT_PIGLIN,
                IDLING_SPEED,
                IDLE_PIGLIN_DISTANCE,
                false,
            ),
        )),
        look_around(),
        one_shot(BabyFollowAdult::new(
            ADULT_FOLLOW_RANGE,
            Fixed(FOLLOWING_ADULT_SPEED),
        )),
        idle_movement(),
    ];
    ActivityData::ranked(Activity::Idle, 10, behaviors)
}

fn hoglin_fight() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        one_shot(BecomePassiveIfMemoryPresent::new(
            MemoryKind::NearestRepellent,
            REPELLENT_PACIFY_TIME,
        )),
        make_love(),
        one_shot(SetWalkTargetFromAttackTargetIfTargetOutOfReach::new(Fixed(
            ATTACK_SPEED,
        ))),
        one_shot(MeleeAttack::when(adult, ATTACK_INTERVAL)),
        one_shot(MeleeAttack::when(baby, BABY_ATTACK_INTERVAL)),
        one_shot(StopAttackingIfTargetInvalid::new()),
        one_shot(EraseMemoryIf::new(breeding, MemoryKind::AttackTarget)),
    ];
    ActivityData::ranked(Activity::Fight, 10, behaviors)
        .requiring(&FIGHT_REQUIREMENTS)
        .erasing(&FIGHT_ERASED)
}

fn hoglin_retreat() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        one_shot(SetWalkTargetAwayFrom::entity(
            AVOID_TARGET,
            RETREATING_SPEED,
            RETREAT_PIGLIN_DISTANCE,
            false,
        )),
        idle_movement(),
        look_around(),
        one_shot(EraseMemoryIf::new(stops_fleeing, MemoryKind::AvoidTarget)),
    ];
    ActivityData::ranked(Activity::Avoid, 10, behaviors)
        .requiring(&AVOID_REQUIREMENTS)
        .erasing(&AVOID_ERASED)
}

pub fn make_hoglin_brain(packed: Vec<PackedMemory>, random: &mut LegacyRandom) -> Thinker {
    let sensors: Vec<Box<BoxedSensor>> = vec![
        Box::new(NearestLivingEntitySensor),
        Box::new(PlayerSensor),
        Box::new(AdultSensor),
        Box::new(HoglinSpecificSensor),
    ];
    let activities = vec![core(), hoglin_idle(), hoglin_fight(), hoglin_retreat()];
    let (brain, mind) = Brain::build::<MobCtx<'_>>(sensors, activities, packed, random);
    Thinker { mind, brain }
}

fn zoglin_idle() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        one_shot(StartAttacking::new(zoglin_attack_target)),
        look_around(),
        idle_movement(),
    ];
    ActivityData::ranked(Activity::Idle, 10, behaviors)
}

fn zoglin_fight() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        one_shot(SetWalkTargetFromAttackTargetIfTargetOutOfReach::new(Fixed(
            ATTACK_SPEED,
        ))),
        one_shot(MeleeAttack::when(adult, ATTACK_INTERVAL)),
        one_shot(MeleeAttack::when(baby, BABY_ATTACK_INTERVAL)),
        one_shot(StopAttackingIfTargetInvalid::new()),
    ];
    ActivityData::ranked(Activity::Fight, 10, behaviors)
        .requiring(&FIGHT_REQUIREMENTS)
        .erasing(&FIGHT_ERASED)
}

pub fn make_zoglin_brain(packed: Vec<PackedMemory>, random: &mut LegacyRandom) -> Thinker {
    let sensors: Vec<Box<BoxedSensor>> =
        vec![Box::new(NearestLivingEntitySensor), Box::new(PlayerSensor)];
    let activities = vec![core(), zoglin_idle(), zoglin_fight()];
    let (brain, mind) = Brain::build::<MobCtx<'_>>(sensors, activities, packed, random);
    Thinker { mind, brain }
}
