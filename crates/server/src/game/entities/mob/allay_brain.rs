use calcite_ai::brain::behaviors::{
    AnimalPanic, CountDownCooldownTicks, GoAndGiveItemsToTarget, GoToWantedItem, LookAtTargetSink,
    Lookable, MoveToTargetSink, RandomStroll, SetEntityLookTargetSometimes,
    SetWalkTargetFromLookTarget, StayCloseToTarget, Swim,
};
use calcite_ai::brain::keys::{ITEM_PICKUP_COOLDOWN_TICKS, LIKED_NOTEBLOCK_COOLDOWN_TICKS};
use calcite_ai::brain::mobs::allay::AllayView;
use calcite_ai::brain::mobs::allay::{
    CLOSE_ENOUGH_TO_TARGET, DEPOSIT_SPEED, GIVE_ITEM_TIMEOUT, IDLE_SPEED, LOOK_INTERVAL,
    LOOK_WALK_CLOSE_ENOUGH, MAX_LOOK_DISTANCE, PANIC_SPEED, PICKUP_COOLDOWN, RETRIEVE_SPEED,
    SWIM_CHANCE, TOO_FAR_FROM_TARGET, WAIT_DURATION, WANTED_ITEM_DISTANCE, deposit_position,
    lacks_wanted_item,
};
use calcite_ai::brain::sensors::{
    HurtBySensor, NearestItemSensor, NearestLivingEntitySensor, PlayerSensor,
};
use calcite_ai::brain::{
    Activity, ActivityData, Brain, DoNothing, Fixed, GateBehavior, MemoryKind, OneShot,
    PackedMemory, PositionTracker, Timed,
};
use calcite_random::LegacyRandom;

use super::brain_build::timed;
use super::thinker::Thinker;
use super::view::MobCtx;
use super::{MobBehavior, MobSensor as BoxedSensor};

const PANIC_DURATION: (i32, i32) = (100, 120);
const LOOK_DURATION: (i32, i32) = (45, 90);
const WALK_DURATION: (i32, i32) = (150, 250);
const REMEMBERED: [MemoryKind; 3] = [
    MemoryKind::LikedPlayer,
    MemoryKind::LikedNoteblock,
    MemoryKind::LikedNoteblockCooldownTicks,
];

fn deposit(mob: &mut MobCtx) -> Option<PositionTracker> {
    deposit_position(mob)
}

fn has_item_to_throw(mob: &MobCtx) -> bool {
    mob.has_item_to_throw()
}

fn not_seeing_wanted(mob: &MobCtx) -> bool {
    lacks_wanted_item(mob)
}

fn throw(mob: &mut MobCtx, target: [f64; 3]) {
    super::allay_view::throw_item(mob, target);
}

fn one_shot<T: for<'a> calcite_ai::brain::Trigger<MobCtx<'a>> + 'static>(
    trigger: T,
) -> Box<MobBehavior> {
    Box::new(OneShot::new(trigger))
}

fn core() -> ActivityData<MobBehavior> {
    let default = (Timed::<()>::DEFAULT_DURATION, Timed::<()>::DEFAULT_DURATION);
    let behaviors: Vec<Box<MobBehavior>> = vec![
        timed(Swim::new(SWIM_CHANCE), default),
        timed(AnimalPanic::new(PANIC_SPEED), PANIC_DURATION),
        timed(LookAtTargetSink, LOOK_DURATION),
        timed(MoveToTargetSink::default(), WALK_DURATION),
        timed(
            CountDownCooldownTicks::new(LIKED_NOTEBLOCK_COOLDOWN_TICKS),
            default,
        ),
        timed(
            CountDownCooldownTicks::new(ITEM_PICKUP_COOLDOWN_TICKS),
            default,
        ),
    ];
    ActivityData::ranked(Activity::Core, 0, behaviors)
}

fn idle() -> ActivityData<MobBehavior> {
    let wandering: Vec<(Box<MobBehavior>, i32)> = vec![
        (one_shot(RandomStroll::fly(IDLE_SPEED)), 2),
        (
            one_shot(SetWalkTargetFromLookTarget::new(
                Fixed(IDLE_SPEED),
                LOOK_WALK_CLOSE_ENOUGH,
            )),
            2,
        ),
        (
            Box::new(DoNothing::new(WAIT_DURATION.0, WAIT_DURATION.1)),
            1,
        ),
    ];
    let giving = GoAndGiveItemsToTarget::new(
        deposit,
        DEPOSIT_SPEED,
        throw,
        PICKUP_COOLDOWN,
        has_item_to_throw,
    );
    let behaviors: Vec<Box<MobBehavior>> = vec![
        one_shot(GoToWantedItem::new(
            Fixed(true),
            RETRIEVE_SPEED,
            true,
            WANTED_ITEM_DISTANCE,
        )),
        timed(giving, (GIVE_ITEM_TIMEOUT, GIVE_ITEM_TIMEOUT)),
        one_shot(StayCloseToTarget::new(
            deposit,
            not_seeing_wanted,
            CLOSE_ENOUGH_TO_TARGET,
            TOO_FAR_FROM_TARGET,
            DEPOSIT_SPEED,
        )),
        one_shot(SetEntityLookTargetSometimes::new(
            Lookable::Any,
            MAX_LOOK_DISTANCE,
            LOOK_INTERVAL,
        )),
        Box::new(GateBehavior::run_one(&[], wandering)),
    ];
    ActivityData::ranked(Activity::Idle, 0, behaviors)
}

pub fn make_brain(packed: Vec<PackedMemory>, random: &mut LegacyRandom) -> Thinker {
    let sensors: Vec<Box<BoxedSensor>> = vec![
        Box::new(NearestLivingEntitySensor),
        Box::new(PlayerSensor),
        Box::new(HurtBySensor),
        Box::new(NearestItemSensor),
    ];
    let (brain, mind) = Brain::build_remembering::<MobCtx<'_>>(
        &REMEMBERED,
        sensors,
        vec![core(), idle()],
        packed,
        random,
    );
    Thinker { mind, brain }
}
