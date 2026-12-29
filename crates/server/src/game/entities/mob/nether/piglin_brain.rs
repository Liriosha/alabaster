use calcite_ai::CombatView;
use calcite_ai::brain::Seer;
use calcite_ai::brain::behaviors::{
    BackUpIfTooClose, CROSSBOW_ATTACK_TIME_OUT, CopyMemoryWithExpiry, CrossbowAttack,
    DismountOrSkipMounting, EraseMemoryIf, Gated, GoToTargetLocation, GoToWantedItem,
    InteractWithDoor, LookAtTargetSink, Lookable, MeleeAttack, Mount, MoveToTargetSink,
    RandomStroll, SPEAR_RETREAT_DURATION, SetEntityLookTarget, SetEntityLookTargetIf,
    SetWalkTargetAwayFrom, SetWalkTargetFromAttackTargetIfTargetOutOfReach,
    SetWalkTargetFromLookTarget, SpearApproach, SpearAttack, SpearRetreat, StartAttacking,
    StartCelebratingIfTargetDead, StopAttackingIfTargetInvalid, StopBeingAngryIfTargetDead,
    TriggerIf,
};
use calcite_ai::brain::keys::{AVOID_TARGET, INTERACTION_TARGET, NEAREST_REPELLENT};
use calcite_ai::brain::mobs::piglin::PiglinSpecificSensor;
use calcite_ai::brain::mobs::piglin::{
    ADMIRE_DURATION, ADMIRE_ERASED, ADMIRE_REQUIREMENTS, ATTACK_SPEED, AVOID_ERASED,
    AVOID_REQUIREMENTS, AVOID_ZOMBIFIED_DURATION, AVOIDING_DISTANCE, AVOIDING_SPEED,
    BABY_AVOID_NEMESIS_DURATION, BabySometimesRideBabyHoglin, CELEBRATE_CLOSE_ENOUGH,
    CELEBRATE_ERASED, CELEBRATE_IDLE_DURATION, CELEBRATE_LOCATION, CELEBRATE_REQUIREMENTS,
    CELEBRATE_SPEED, CELEBRATE_STROLL, CELEBRATION_TIME, CROSSBOW_TOO_CLOSE, DANCE_CLOSE_ENOUGH,
    DANCING, DANCING_SPEED, DISABLE_ADMIRE_WALKING, FIGHT_ERASED, FIGHT_REQUIREMENTS,
    GOING_TO_ITEM_SPEED, IDLE_LOOK_DURATION, IDLING_SPEED, INTERACT_STOP_DISTANCE,
    INTERACTION_RANGE, LOOK_DISTANCE, LOOK_WALK_CLOSE_ENOUGH, LOVED_ITEM_LOOK_DISTANCE,
    MAX_DISTANCE_TO_WALK_TO_ITEM, MAX_TIME_TO_WALK_TO_ITEM, MAX_WALK_DISTANCE_TO_RIDE_TARGET,
    MELEE_ATTACK_COOLDOWN, MOUNT_SPEED, NEAREST_VISIBLE_NEMESIS, NEAREST_VISIBLE_ZOMBIFIED,
    PLAYER_INTERACTION_RANGE, PiglinView, REPELLENT_DISTANCE, RIDE_ERASED, RIDE_LOOK_DISTANCE,
    RIDE_REQUIREMENTS, RememberIfHoglinWasKilled, STRAFE_SPEED, StartAdmiringItemIfSeen,
    StartHuntingHoglin, StopAdmiringIfItemTooFarAway, StopAdmiringIfTiredOfTryingToReachItem,
    StopHoldingItemIfNoLongerAdmiring, find_nearest_valid_attack_target, is_near_zombified,
    is_nearest_valid_attack_target, not_holding_loved_item_in_off_hand,
    sees_player_holding_loved_item, wants_to_dance, wants_to_stop_fleeing, wants_to_stop_riding,
};
use calcite_ai::brain::mobs::villager::interact::{InteractWith, SetLookAndInteract};
use calcite_ai::brain::sensors::{
    HurtBySensor, NearestItemSensor, NearestLivingEntitySensor, PlayerSensor,
};
use calcite_ai::brain::{
    Activity, ActivityData, Brain, DoNothing, Fixed, GateBehavior, MemoryKind, OneShot,
    PackedMemory, Trigger, TriggerGate,
};
use calcite_random::LegacyRandom;

use super::super::brain_build::{default_timed, timed, type_id};
use super::super::thinker::Thinker;
use super::super::view::MobCtx;
use super::super::{MobBehavior, MobSensor as BoxedSensor};
use super::piglin::PIGLIN;

const LOOK_DURATION: (i32, i32) = (45, 90);
const WALK_DURATION: (i32, i32) = (150, 250);
const SPEAR_SPEED: f64 = 1.0;
const SPEAR_APPROACH: f32 = 10.0;
const SPEAR_RANGE: f32 = 2.0;
const PLAYER: &str = "minecraft:player";
const PROVIDED: [MemoryKind; 6] = [
    MemoryKind::UniversalAnger,
    MemoryKind::AteRecently,
    MemoryKind::SpearFleeingTime,
    MemoryKind::SpearFleeingPosition,
    MemoryKind::SpearChargePosition,
    MemoryKind::SpearEngageTime,
];

type MobTrigger = dyn for<'a> Trigger<MobCtx<'a>>;

fn one_shot<T: for<'a> Trigger<MobCtx<'a>> + 'static>(trigger: T) -> Box<MobBehavior> {
    Box::new(OneShot::new(trigger))
}

fn trigger<T: for<'a> Trigger<MobCtx<'a>> + 'static>(trigger: T) -> Box<MobTrigger> {
    Box::new(trigger)
}

fn adult(mob: &MobCtx) -> bool {
    !mob.baby
}

fn baby(mob: &MobCtx) -> bool {
    mob.baby
}

fn hunts(mob: &MobCtx) -> bool {
    mob.hunts(mob.id)
}

fn dancing(mob: &MobCtx) -> bool {
    mob.dancing()
}

fn not_dancing(mob: &MobCtx) -> bool {
    !mob.dancing()
}

fn has_crossbow(mob: &MobCtx) -> bool {
    mob.has_crossbow()
}

fn near_zombified(mob: &MobCtx) -> bool {
    is_near_zombified(mob)
}

fn stops_fleeing(mob: &MobCtx) -> bool {
    wants_to_stop_fleeing(mob)
}

fn not_holding_loved(mob: &MobCtx) -> bool {
    not_holding_loved_item_in_off_hand(mob)
}

fn sees_nobody_with_loved_item(mob: &MobCtx) -> bool {
    !sees_player_holding_loved_item(mob)
}

fn holds_loved_item(mob: &MobCtx, target: i32) -> bool {
    mob.holds_loved_item(target)
}

fn dances(mob: &MobCtx, target: i32) -> bool {
    mob.living(target)
        .is_some_and(|living| living.kind == type_id("minecraft:hoglin"))
        && wants_to_dance(CombatView::game_time(mob))
}

fn target(mob: &mut MobCtx) -> Option<i32> {
    find_nearest_valid_attack_target(mob)
}

fn no_longer_nearest(mob: &mut MobCtx, target: i32) -> bool {
    !is_nearest_valid_attack_target(mob, target)
}

fn passenger(mob: &MobCtx) -> bool {
    mob.vehicle.is_some()
}

fn stops_riding(mob: &MobCtx, vehicle: i32) -> bool {
    wants_to_stop_riding(mob, vehicle)
}

fn looks() -> [SetEntityLookTarget; 3] {
    [
        SetEntityLookTarget::new(Lookable::Kind(type_id(PLAYER)), LOOK_DISTANCE),
        SetEntityLookTarget::new(Lookable::Kind(type_id(PIGLIN)), LOOK_DISTANCE),
        SetEntityLookTarget::new(Lookable::Any, LOOK_DISTANCE),
    ]
}

fn look_behaviors() -> Vec<(Box<MobBehavior>, i32)> {
    looks()
        .into_iter()
        .map(|look| (one_shot(look), 1))
        .collect()
}

fn idle_look() -> Box<MobBehavior> {
    let mut looks = look_behaviors();
    looks.push((
        Box::new(DoNothing::new(IDLE_LOOK_DURATION.0, IDLE_LOOK_DURATION.1)),
        1,
    ));
    Box::new(GateBehavior::run_one(&[], looks))
}

fn idle_movement() -> Box<MobBehavior> {
    let piglin = type_id(PIGLIN);
    let moves: Vec<(Box<MobBehavior>, i32)> = vec![
        (one_shot(RandomStroll::stroll(IDLING_SPEED)), 2),
        (
            one_shot(InteractWith::new(
                piglin,
                INTERACTION_RANGE,
                Fixed(true),
                INTERACTION_TARGET,
                IDLING_SPEED,
                INTERACT_STOP_DISTANCE,
            )),
            2,
        ),
        (
            one_shot(Gated::new(
                sees_nobody_with_loved_item,
                SetWalkTargetFromLookTarget::new(Fixed(IDLING_SPEED), LOOK_WALK_CLOSE_ENOUGH),
            )),
            2,
        ),
        (
            Box::new(DoNothing::new(IDLE_LOOK_DURATION.0, IDLE_LOOK_DURATION.1)),
            1,
        ),
    ];
    Box::new(GateBehavior::run_one(&[], moves))
}

fn avoid_repellent() -> Box<MobBehavior> {
    one_shot(SetWalkTargetAwayFrom::pos(
        NEAREST_REPELLENT,
        AVOIDING_SPEED,
        REPELLENT_DISTANCE,
        false,
    ))
}

fn look_at_loved_item_holder(distance: f32) -> Box<MobBehavior> {
    one_shot(SetEntityLookTargetIf::new(holds_loved_item, distance))
}

fn core() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        timed(LookAtTargetSink, LOOK_DURATION),
        timed(MoveToTargetSink::default(), WALK_DURATION),
        one_shot(InteractWithDoor::default()),
        one_shot(CopyMemoryWithExpiry::new(
            baby,
            NEAREST_VISIBLE_NEMESIS,
            AVOID_TARGET,
            BABY_AVOID_NEMESIS_DURATION,
        )),
        one_shot(CopyMemoryWithExpiry::new(
            near_zombified,
            NEAREST_VISIBLE_ZOMBIFIED,
            AVOID_TARGET,
            AVOID_ZOMBIFIED_DURATION,
        )),
        one_shot(StopHoldingItemIfNoLongerAdmiring),
        one_shot(StartAdmiringItemIfSeen::new(ADMIRE_DURATION)),
        one_shot(StartCelebratingIfTargetDead::new(
            CELEBRATION_TIME,
            dances,
            CELEBRATE_LOCATION,
            DANCING,
        )),
        one_shot(StopBeingAngryIfTargetDead),
    ];
    ActivityData::ranked(Activity::Core, 0, behaviors)
}

fn idle() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        look_at_loved_item_holder(LOVED_ITEM_LOOK_DISTANCE),
        one_shot(StartAttacking::when(adult, target)),
        one_shot(Gated::new(hunts, StartHuntingHoglin)),
        avoid_repellent(),
        one_shot(BabySometimesRideBabyHoglin::default()),
        idle_look(),
        idle_movement(),
        one_shot(SetLookAndInteract::new(
            type_id(PLAYER),
            PLAYER_INTERACTION_RANGE,
        )),
    ];
    ActivityData::ranked(Activity::Idle, 10, behaviors)
}

fn ride() -> ActivityData<MobBehavior> {
    let mut riding_looks: Vec<(Box<MobTrigger>, i32)> =
        looks().into_iter().map(|look| (trigger(look), 1)).collect();
    riding_looks.push((trigger(TriggerIf::new(Fixed(true))), 1));
    let behaviors = vec![
        one_shot(Mount::new(MOUNT_SPEED)),
        look_at_loved_item_holder(RIDE_LOOK_DISTANCE),
        one_shot(Gated::new(
            passenger,
            TriggerGate::one_shuffled(riding_looks),
        )),
        one_shot(DismountOrSkipMounting::new(
            MAX_WALK_DISTANCE_TO_RIDE_TARGET,
            stops_riding,
        )),
    ];
    ActivityData::ranked(Activity::Ride, 10, behaviors)
        .requiring(&RIDE_REQUIREMENTS)
        .erasing(&RIDE_ERASED)
}

fn admire_item() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        one_shot(GoToWantedItem::new(
            not_holding_loved,
            GOING_TO_ITEM_SPEED,
            true,
            MAX_DISTANCE_TO_WALK_TO_ITEM,
        )),
        one_shot(StopAdmiringIfItemTooFarAway::new(
            MAX_DISTANCE_TO_WALK_TO_ITEM,
        )),
        one_shot(StopAdmiringIfTiredOfTryingToReachItem::new(
            MAX_TIME_TO_WALK_TO_ITEM,
            DISABLE_ADMIRE_WALKING,
        )),
    ];
    ActivityData::ranked(Activity::AdmireItem, 10, behaviors)
        .requiring(&ADMIRE_REQUIREMENTS)
        .erasing(&ADMIRE_ERASED)
}

fn fight() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        one_shot(StopAttackingIfTargetInvalid::with(
            no_longer_nearest,
            calcite_ai::brain::Ignore,
            true,
        )),
        one_shot(Gated::new(
            has_crossbow,
            BackUpIfTooClose::new(CROSSBOW_TOO_CLOSE, STRAFE_SPEED),
        )),
        one_shot(SetWalkTargetFromAttackTargetIfTargetOutOfReach::new(Fixed(
            ATTACK_SPEED,
        ))),
        default_timed(SpearApproach::new(SPEAR_SPEED, SPEAR_APPROACH)),
        default_timed(SpearAttack::new(SPEAR_SPEED, SPEAR_SPEED, SPEAR_RANGE)),
        timed(
            SpearRetreat::new(SPEAR_SPEED),
            (SPEAR_RETREAT_DURATION, SPEAR_RETREAT_DURATION),
        ),
        one_shot(MeleeAttack::new(MELEE_ATTACK_COOLDOWN)),
        timed(
            CrossbowAttack::default(),
            (CROSSBOW_ATTACK_TIME_OUT, CROSSBOW_ATTACK_TIME_OUT),
        ),
        one_shot(RememberIfHoglinWasKilled),
        one_shot(EraseMemoryIf::new(near_zombified, MemoryKind::AttackTarget)),
    ];
    ActivityData::ranked(Activity::Fight, 10, behaviors)
        .requiring(&FIGHT_REQUIREMENTS)
        .erasing(&FIGHT_ERASED)
}

fn celebrate() -> ActivityData<MobBehavior> {
    let wander: Vec<(Box<MobBehavior>, i32)> = vec![
        (
            one_shot(SetEntityLookTarget::new(
                Lookable::Kind(type_id(PIGLIN)),
                LOOK_DISTANCE,
            )),
            1,
        ),
        (
            one_shot(RandomStroll::stroll_within(
                IDLING_SPEED,
                CELEBRATE_STROLL.0,
                CELEBRATE_STROLL.1,
            )),
            1,
        ),
        (
            Box::new(DoNothing::new(
                CELEBRATE_IDLE_DURATION.0,
                CELEBRATE_IDLE_DURATION.1,
            )),
            1,
        ),
    ];
    let behaviors = vec![
        avoid_repellent(),
        look_at_loved_item_holder(LOVED_ITEM_LOOK_DISTANCE),
        one_shot(StartAttacking::when(adult, target)),
        one_shot(Gated::new(
            not_dancing,
            GoToTargetLocation::new(CELEBRATE_LOCATION, CELEBRATE_CLOSE_ENOUGH, CELEBRATE_SPEED),
        )),
        one_shot(Gated::new(
            dancing,
            GoToTargetLocation::new(CELEBRATE_LOCATION, DANCE_CLOSE_ENOUGH, DANCING_SPEED),
        )),
        Box::new(GateBehavior::run_one(&[], wander)),
    ];
    ActivityData::ranked(Activity::Celebrate, 10, behaviors)
        .requiring(&CELEBRATE_REQUIREMENTS)
        .erasing(&CELEBRATE_ERASED)
}

fn retreat() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        one_shot(SetWalkTargetAwayFrom::entity(
            AVOID_TARGET,
            AVOIDING_SPEED,
            AVOIDING_DISTANCE,
            true,
        )),
        idle_look(),
        idle_movement(),
        one_shot(EraseMemoryIf::new(stops_fleeing, MemoryKind::AvoidTarget)),
    ];
    ActivityData::ranked(Activity::Avoid, 10, behaviors)
        .requiring(&AVOID_REQUIREMENTS)
        .erasing(&AVOID_ERASED)
}

pub fn make_piglin_brain(packed: Vec<PackedMemory>, random: &mut LegacyRandom) -> Thinker {
    let sensors: Vec<Box<BoxedSensor>> = vec![
        Box::new(NearestLivingEntitySensor),
        Box::new(PlayerSensor),
        Box::new(NearestItemSensor),
        Box::new(HurtBySensor),
        Box::new(PiglinSpecificSensor),
    ];
    let activities = vec![
        core(),
        idle(),
        admire_item(),
        fight(),
        celebrate(),
        retreat(),
        ride(),
    ];
    let (brain, mind) =
        Brain::build_remembering::<MobCtx<'_>>(&PROVIDED, sensors, activities, packed, random);
    Thinker { mind, brain }
}
