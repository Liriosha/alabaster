use calcite_ai::brain::behaviors::{
    InteractWithDoor, LookAtTargetSink, Lookable, MeleeAttack, MoveToTargetSink, RandomStroll,
    SetEntityLookTarget, SetWalkTargetFromAttackTargetIfTargetOutOfReach, StartAttacking,
    StopAttackingIfTargetInvalid, StopBeingAngryIfTargetDead,
};
use calcite_ai::brain::keys::{HOME, INTERACTION_TARGET};
use calcite_ai::brain::mobs::piglin::{
    FIGHT_ERASED, FIGHT_REQUIREMENTS, IDLE_LOOK_DURATION, IDLING_SPEED, INTERACT_STOP_DISTANCE,
    INTERACTION_RANGE, LOOK_DISTANCE, MELEE_ATTACK_COOLDOWN, PLAYER_INTERACTION_RANGE,
    PiglinBruteSpecificSensor, find_nearest_valid_brute_target, is_nearest_valid_brute_target,
};
use calcite_ai::brain::mobs::villager::interact::{InteractWith, SetLookAndInteract};
use calcite_ai::brain::mobs::villager::{StrollAroundPoi, StrollToPoi};
use calcite_ai::brain::sensors::{
    HurtBySensor, NearestItemSensor, NearestLivingEntitySensor, PlayerSensor,
};
use calcite_ai::brain::{
    Activity, ActivityData, Brain, DoNothing, Fixed, GateBehavior, MemoryKind, OneShot,
    PackedMemory, Trigger,
};
use calcite_random::LegacyRandom;

use super::super::brain_build::{timed, type_id};
use super::super::thinker::Thinker;
use super::super::view::MobCtx;
use super::super::{MobBehavior, MobSensor as BoxedSensor};
use super::brute::PIGLIN_BRUTE;
use super::piglin::PIGLIN;

const LOOK_DURATION: (i32, i32) = (45, 90);
const WALK_DURATION: (i32, i32) = (150, 250);
const PLAYER: &str = "minecraft:player";
const ATTACK_SPEED: f32 = 1.0;
const HOME_CLOSE_ENOUGH: i32 = 2;
const HOME_TOO_FAR: i32 = 100;
const HOME_STROLL_AROUND: i32 = 5;
const PROVIDED: [MemoryKind; 1] = [MemoryKind::NearestVisibleAdultPiglins];

fn one_shot<T: for<'a> Trigger<MobCtx<'a>> + 'static>(trigger: T) -> Box<MobBehavior> {
    Box::new(OneShot::new(trigger))
}

fn target(mob: &mut MobCtx) -> Option<i32> {
    find_nearest_valid_brute_target(mob)
}

fn no_longer_nearest(mob: &mut MobCtx, target: i32) -> bool {
    !is_nearest_valid_brute_target(mob, target)
}

fn core() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        timed(LookAtTargetSink, LOOK_DURATION),
        timed(MoveToTargetSink::default(), WALK_DURATION),
        one_shot(InteractWithDoor::default()),
        one_shot(StopBeingAngryIfTargetDead),
    ];
    ActivityData::ranked(Activity::Core, 0, behaviors)
}

fn idle_look() -> Box<MobBehavior> {
    let looks: Vec<(Box<MobBehavior>, i32)> = vec![
        (
            one_shot(SetEntityLookTarget::new(
                Lookable::Kind(type_id(PLAYER)),
                LOOK_DISTANCE,
            )),
            1,
        ),
        (
            one_shot(SetEntityLookTarget::new(
                Lookable::Kind(type_id(PIGLIN)),
                LOOK_DISTANCE,
            )),
            1,
        ),
        (
            one_shot(SetEntityLookTarget::new(
                Lookable::Kind(type_id(PIGLIN_BRUTE)),
                LOOK_DISTANCE,
            )),
            1,
        ),
        (
            one_shot(SetEntityLookTarget::new(Lookable::Any, LOOK_DISTANCE)),
            1,
        ),
        (
            Box::new(DoNothing::new(IDLE_LOOK_DURATION.0, IDLE_LOOK_DURATION.1)),
            1,
        ),
    ];
    Box::new(GateBehavior::run_one(&[], looks))
}

fn interact_with(kind: &str) -> Box<MobBehavior> {
    one_shot(InteractWith::new(
        type_id(kind),
        INTERACTION_RANGE,
        Fixed(true),
        INTERACTION_TARGET,
        IDLING_SPEED,
        INTERACT_STOP_DISTANCE,
    ))
}

fn idle_movement() -> Box<MobBehavior> {
    let moves: Vec<(Box<MobBehavior>, i32)> = vec![
        (one_shot(RandomStroll::stroll(IDLING_SPEED)), 2),
        (interact_with(PIGLIN), 2),
        (interact_with(PIGLIN_BRUTE), 2),
        (
            one_shot(StrollToPoi::new(
                HOME,
                IDLING_SPEED,
                HOME_CLOSE_ENOUGH,
                HOME_TOO_FAR,
            )),
            2,
        ),
        (
            one_shot(StrollAroundPoi::new(HOME, IDLING_SPEED, HOME_STROLL_AROUND)),
            2,
        ),
        (
            Box::new(DoNothing::new(IDLE_LOOK_DURATION.0, IDLE_LOOK_DURATION.1)),
            1,
        ),
    ];
    Box::new(GateBehavior::run_one(&[], moves))
}

fn idle() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        one_shot(StartAttacking::new(target)),
        idle_look(),
        idle_movement(),
        one_shot(SetLookAndInteract::new(
            type_id(PLAYER),
            PLAYER_INTERACTION_RANGE,
        )),
    ];
    ActivityData::ranked(Activity::Idle, 10, behaviors)
}

fn fight() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        one_shot(StopAttackingIfTargetInvalid::with(
            no_longer_nearest,
            calcite_ai::brain::Ignore,
            true,
        )),
        one_shot(SetWalkTargetFromAttackTargetIfTargetOutOfReach::new(Fixed(
            ATTACK_SPEED,
        ))),
        one_shot(MeleeAttack::new(MELEE_ATTACK_COOLDOWN)),
    ];
    ActivityData::ranked(Activity::Fight, 10, behaviors)
        .requiring(&FIGHT_REQUIREMENTS)
        .erasing(&FIGHT_ERASED)
}

pub fn make_brute_brain(packed: Vec<PackedMemory>, random: &mut LegacyRandom) -> Thinker {
    let sensors: Vec<Box<BoxedSensor>> = vec![
        Box::new(NearestLivingEntitySensor),
        Box::new(PlayerSensor),
        Box::new(NearestItemSensor),
        Box::new(HurtBySensor),
        Box::new(PiglinBruteSpecificSensor),
    ];
    let activities = vec![core(), idle(), fight()];
    let (brain, mind) =
        Brain::build_remembering::<MobCtx<'_>>(&PROVIDED, sensors, activities, packed, random);
    Thinker { mind, brain }
}
