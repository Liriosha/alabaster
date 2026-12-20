use calcite_ai::brain::behaviors::{
    AnimalMakeLove, AnimalPanic, CountDownCooldownTicks, FollowTemptation, LookAtTargetSink,
    Lookable, MoveToTargetSink, OnStart, RandomStroll, SetEntityLookTarget,
    SetWalkTargetFromLookTarget, Swim,
};
use calcite_ai::brain::keys::TEMPTATION_COOLDOWN_TICKS;
use calcite_ai::brain::mobs::sniffer::{
    DIG_REQUIREMENTS, DIGGING_TIME, Digging, FEELING_HAPPY_TIME, FINISHED_DIGGING_TIME,
    FeelingHappy, FinishedDigging, IDLE_REQUIREMENTS, IDLE_SPEED, MOVE_TIME, PANIC_SPEED,
    SCENTING_TIME, SEARCHING_TIME, SNIFF_REQUIREMENTS, SNIFFING_TIME, Scenting, Searching,
    Sniffing, TEMPTED_SPEED, reset_sniffing, tempted_close_enough,
};
use calcite_ai::brain::sensors::{
    HurtBySensor, NearestLivingEntitySensor, PlayerSensor, TemptingSensor,
};
use calcite_ai::brain::{
    Activity, ActivityData, Brain, DoNothing, Fixed, GateBehavior, MemoryKind, OneShot,
    PackedMemory,
};
use calcite_random::LegacyRandom;

use super::brain_build::{default_timed, timed, type_id};
use super::sniffer::SNIFFER;
use super::thinker::Thinker;
use super::view::MobCtx;
use super::{MobBehavior, MobSensor as BoxedSensor};

const PLAYER: &str = "minecraft:player";
const SWIM_CHANCE: f32 = 0.8;
const PANIC_TIME: (i32, i32) = (100, 120);
const LOVE_TIME: i32 = 110;
const LOOK_TIME: (i32, i32) = (45, 90);
const LOOK_WALK_CLOSE_ENOUGH: i32 = 3;
const PLAYER_LOOK_DISTANCE: f32 = 6.0;
const IDLE_TIME: (i32, i32) = (5, 20);

fn reset(mob: &mut MobCtx) {
    reset_sniffing(mob);
}

fn close_enough(mob: &MobCtx) -> f64 {
    tempted_close_enough(mob)
}

fn core() -> ActivityData<MobBehavior> {
    let behaviors: Vec<Box<MobBehavior>> = vec![
        default_timed(Swim::new(SWIM_CHANCE)),
        timed(
            OnStart::new(AnimalPanic::new(PANIC_SPEED), reset),
            PANIC_TIME,
        ),
        timed(MoveToTargetSink::default(), MOVE_TIME),
        default_timed(CountDownCooldownTicks::new(TEMPTATION_COOLDOWN_TICKS)),
    ];
    ActivityData::ranked(Activity::Core, 0, behaviors)
}

fn idle() -> ActivityData<MobBehavior> {
    let choices: Vec<(Box<MobBehavior>, i32)> = vec![
        (
            Box::new(OneShot::new(SetWalkTargetFromLookTarget::new(
                Fixed(IDLE_SPEED),
                LOOK_WALK_CLOSE_ENOUGH,
            ))),
            2,
        ),
        (timed(Scenting, SCENTING_TIME), 1),
        (timed(Sniffing, SNIFFING_TIME), 1),
        (
            Box::new(OneShot::new(SetEntityLookTarget::new(
                Lookable::Kind(type_id(PLAYER)),
                PLAYER_LOOK_DISTANCE,
            ))),
            1,
        ),
        (Box::new(OneShot::new(RandomStroll::stroll(IDLE_SPEED))), 1),
        (Box::new(DoNothing::new(IDLE_TIME.0, IDLE_TIME.1)), 2),
    ];
    let behaviors: Vec<(i32, Box<MobBehavior>)> = vec![
        (
            0,
            timed(
                OnStart::new(AnimalMakeLove::new(type_id(SNIFFER)), reset),
                (LOVE_TIME, LOVE_TIME),
            ),
        ),
        (
            1,
            default_timed(OnStart::new(
                FollowTemptation::with(Fixed(TEMPTED_SPEED), close_enough, false),
                reset,
            )),
        ),
        (2, timed(LookAtTargetSink, LOOK_TIME)),
        (3, timed(FeelingHappy, FEELING_HAPPY_TIME)),
        (4, Box::new(GateBehavior::run_one(&[], choices))),
    ];
    ActivityData::prioritized(Activity::Idle, behaviors).requiring(&IDLE_REQUIREMENTS)
}

fn sniff() -> ActivityData<MobBehavior> {
    let behaviors: Vec<(i32, Box<MobBehavior>)> =
        vec![(0, timed(Searching, (SEARCHING_TIME, SEARCHING_TIME)))];
    ActivityData::prioritized(Activity::Sniff, behaviors).requiring(&SNIFF_REQUIREMENTS)
}

fn dig() -> ActivityData<MobBehavior> {
    let behaviors: Vec<(i32, Box<MobBehavior>)> = vec![
        (0, timed(Digging, DIGGING_TIME)),
        (
            0,
            timed(
                FinishedDigging,
                (FINISHED_DIGGING_TIME, FINISHED_DIGGING_TIME),
            ),
        ),
    ];
    ActivityData::prioritized(Activity::Dig, behaviors).requiring(&DIG_REQUIREMENTS)
}

pub fn make_brain(packed: Vec<PackedMemory>, random: &mut LegacyRandom) -> Thinker {
    let sensors: Vec<Box<BoxedSensor>> = vec![
        Box::new(NearestLivingEntitySensor),
        Box::new(HurtBySensor),
        Box::new(PlayerSensor),
        Box::new(TemptingSensor),
    ];
    let activities = vec![core(), idle(), sniff(), dig()];
    let (brain, mind) = Brain::build_remembering::<MobCtx<'_>>(
        &[MemoryKind::SnifferExploredPositions],
        sensors,
        activities,
        packed,
        random,
    );
    Thinker { mind, brain }
}
