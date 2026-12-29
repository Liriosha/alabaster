use calcite_ai::brain::behaviors::{
    AnimalPanic, BabyFollowAdult, CountDownCooldownTicks, FollowTemptation, LookAtTargetSink,
    MoveToTargetSink, RandomStroll, SetWalkTargetFromLookTarget, Swim,
};
use calcite_ai::brain::keys::{
    NEAREST_VISIBLE_ADULT, NEAREST_VISIBLE_PLAYER, TEMPTATION_COOLDOWN_TICKS,
};
use calcite_ai::brain::sensors::{
    AdultSensorAnyType, HurtBySensor, NearestLivingEntitySensor, PlayerSensor, TemptingSensor,
};
use calcite_ai::brain::{
    Activity, ActivityData, Brain, BrainView, Fixed, GateBehavior, MemoryKind, MemoryStatus,
    OneShot, PackedMemory,
};
use calcite_random::LegacyRandom;

use super::brain_build::{default_timed, timed};
use super::thinker::Thinker;
use super::view::MobCtx;
use super::{MobBehavior, MobSensor as BoxedSensor};

const SWIM_CHANCE: f32 = 0.8;
const PANIC_SPEED: f32 = 2.0;
const PANIC_FLY_HEIGHT: i32 = 0;
const PANIC_TIME: (i32, i32) = (100, 120);
const LOOK_TIME: (i32, i32) = (45, 90);
const WALK_TIME: (i32, i32) = (150, 250);
const IDLE_SPEED: f32 = 1.0;
const TEMPTED_SPEED: f32 = 1.25;
const FOLLOWING_ADULT_SPEED: f32 = 1.1;
const TEMPTED_CLOSE_ENOUGH: f64 = 3.0;
const ADULT_FOLLOW_RANGE: (i32, i32) = (3, 16);
const LOOK_WALK_CLOSE_ENOUGH: i32 = 3;
const PANICKING: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::IsPanicking, MemoryStatus::ValuePresent)];

fn core() -> ActivityData<MobBehavior> {
    let behaviors: Vec<Box<MobBehavior>> = vec![
        default_timed(Swim::new(SWIM_CHANCE)),
        timed(
            AnimalPanic::flying(PANIC_SPEED, PANIC_FLY_HEIGHT),
            PANIC_TIME,
        ),
        timed(LookAtTargetSink, LOOK_TIME),
        timed(MoveToTargetSink::default(), WALK_TIME),
        default_timed(CountDownCooldownTicks::new(TEMPTATION_COOLDOWN_TICKS)),
    ];
    ActivityData::ranked(Activity::Core, 0, behaviors)
}

fn idle() -> ActivityData<MobBehavior> {
    let wandering: Vec<(Box<MobBehavior>, i32)> = vec![
        (Box::new(OneShot::new(RandomStroll::fly(IDLE_SPEED))), 1),
        (
            Box::new(OneShot::new(SetWalkTargetFromLookTarget::new(
                Fixed(IDLE_SPEED),
                LOOK_WALK_CLOSE_ENOUGH,
            ))),
            1,
        ),
    ];
    let behaviors: Vec<(i32, Box<MobBehavior>)> = vec![
        (
            1,
            default_timed(FollowTemptation::with(
                Fixed(TEMPTED_SPEED),
                Fixed(TEMPTED_CLOSE_ENOUGH),
                true,
            )),
        ),
        (
            2,
            Box::new(OneShot::new(BabyFollowAdult::following(
                ADULT_FOLLOW_RANGE,
                Fixed(FOLLOWING_ADULT_SPEED),
                NEAREST_VISIBLE_PLAYER,
                true,
            ))),
        ),
        (
            3,
            Box::new(OneShot::new(BabyFollowAdult::following(
                ADULT_FOLLOW_RANGE,
                Fixed(FOLLOWING_ADULT_SPEED),
                NEAREST_VISIBLE_ADULT,
                true,
            ))),
        ),
        (4, Box::new(GateBehavior::run_one(&[], wandering))),
    ];
    ActivityData::prioritized(Activity::Idle, behaviors)
}

fn panic() -> ActivityData<MobBehavior> {
    ActivityData::prioritized(Activity::Panic, Vec::new()).requiring(&PANICKING)
}

pub fn make_brain(packed: Vec<PackedMemory>, random: &mut LegacyRandom) -> Thinker {
    let sensors: Vec<Box<BoxedSensor>> = vec![
        Box::new(NearestLivingEntitySensor),
        Box::new(HurtBySensor),
        Box::new(TemptingSensor),
        Box::new(AdultSensorAnyType),
        Box::new(PlayerSensor),
    ];
    let (brain, mind) =
        Brain::build::<MobCtx<'_>>(sensors, vec![core(), idle(), panic()], packed, random);
    Thinker { mind, brain }
}

pub fn update_activity(ctx: &mut MobCtx<'_>) {
    ctx.mind_mut()
        .set_active_activity_to_first_valid(&[Activity::Panic, Activity::Idle]);
}
