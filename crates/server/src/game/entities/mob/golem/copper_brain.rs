use calcite_ai::brain::behaviors::{
    AnimalPanic, CountDownCooldownTicks, InteractWithDoor, LookAtTargetSink, Lookable,
    MoveToTargetSink, RandomStroll, SetEntityLookTargetSometimes, TransportItems,
};
use calcite_ai::brain::keys::{GAZE_COOLDOWN_TICKS, TRANSPORT_ITEMS_COOLDOWN_TICKS};
use calcite_ai::brain::mobs::copper_golem::{
    IDLE_SPEED, PANIC_SPEED, SEARCH_HORIZONTAL, SEARCH_VERTICAL, STROLL_DISTANCE, update_activity,
};
use calcite_ai::brain::sensors::{HurtBySensor, NearestLivingEntitySensor};
use calcite_ai::brain::{
    Activity, ActivityData, Brain, DoNothing, GateBehavior, MemoryKind, MemoryStatus, OneShot,
    PackedMemory, Timed,
};
use calcite_random::LegacyRandom;

use super::super::brain_build::{default_timed, timed, type_id};
use super::super::thinker::Thinker;
use super::super::view::MobCtx;
use super::super::{MobBehavior, MobSensor};

const PLAYER: &str = "minecraft:player";
const PANIC_DURATION: (i32, i32) = (100, 120);
const LOOK_DURATION: (i32, i32) = (45, 90);
const WALK_DURATION: (i32, i32) = (150, 250);
const PLAYER_LOOK_DISTANCE: f32 = 6.0;
const PLAYER_LOOK_INTERVAL: (i32, i32) = (40, 80);
const IDLE_DURATION: (i32, i32) = (30, 60);
const STROLL_CONDITIONS: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (
        MemoryKind::TransportItemsCooldownTicks,
        MemoryStatus::ValuePresent,
    ),
];

fn core() -> ActivityData<MobBehavior> {
    let behaviors: Vec<Box<MobBehavior>> = vec![
        timed(AnimalPanic::new(PANIC_SPEED), PANIC_DURATION),
        timed(LookAtTargetSink, LOOK_DURATION),
        timed(MoveToTargetSink::default(), WALK_DURATION),
        Box::new(OneShot::new(InteractWithDoor::default())),
        default_timed(CountDownCooldownTicks::new(GAZE_COOLDOWN_TICKS)),
        default_timed(CountDownCooldownTicks::new(TRANSPORT_ITEMS_COOLDOWN_TICKS)),
    ];
    ActivityData::ranked(Activity::Core, 0, behaviors)
}

fn idle() -> ActivityData<MobBehavior> {
    let default = (Timed::<()>::DEFAULT_DURATION, Timed::<()>::DEFAULT_DURATION);
    let player = Lookable::Kind(type_id(PLAYER));
    let strolling: Vec<(Box<MobBehavior>, i32)> = vec![
        (
            Box::new(OneShot::new(RandomStroll::stroll_within(
                IDLE_SPEED,
                STROLL_DISTANCE,
                STROLL_DISTANCE,
            ))),
            1,
        ),
        (
            Box::new(DoNothing::new(IDLE_DURATION.0, IDLE_DURATION.1)),
            1,
        ),
    ];
    let behaviors: Vec<(i32, Box<MobBehavior>)> = vec![
        (
            0,
            timed(
                TransportItems::new(IDLE_SPEED, SEARCH_HORIZONTAL, SEARCH_VERTICAL),
                default,
            ),
        ),
        (
            1,
            Box::new(OneShot::new(SetEntityLookTargetSometimes::new(
                player,
                PLAYER_LOOK_DISTANCE,
                PLAYER_LOOK_INTERVAL,
            ))),
        ),
        (
            2,
            Box::new(GateBehavior::run_one(&STROLL_CONDITIONS, strolling)),
        ),
    ];
    ActivityData::prioritized(Activity::Idle, behaviors)
}

pub fn make_brain(packed: Vec<PackedMemory>, random: &mut LegacyRandom) -> Thinker {
    let sensors: Vec<Box<MobSensor>> =
        vec![Box::new(NearestLivingEntitySensor), Box::new(HurtBySensor)];
    let (brain, mind) = Brain::build::<MobCtx<'_>>(sensors, vec![core(), idle()], packed, random);
    Thinker { mind, brain }
}

pub fn after_brain(mob: &mut MobCtx<'_>) {
    update_activity(mob);
}
