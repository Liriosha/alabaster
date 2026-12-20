use calcite_ai::brain::behaviors::{
    AnimalMakeLove, BabyFollowAdult, CountDownCooldownTicks, EraseMemoryIf, FollowTemptation,
    LookAtTargetSink, Lookable, MeleeAttack, MoveToTargetSink, RandomStroll,
    SetEntityLookTargetSometimes, SetWalkTargetFromAttackTargetIfTargetOutOfReach,
    SetWalkTargetFromLookTarget, StartAttacking, StopAttackingIfTargetInvalid, SwimStroll,
    TriggerIf, TryFindLiquid, is_breeding,
};
use calcite_ai::brain::keys::TEMPTATION_COOLDOWN_TICKS;
use calcite_ai::brain::mobs::axolotl::{
    ADULT_FOLLOW_RANGE, AxolotlAttackablesSensor, FIGHT_ERASED, FIGHT_REQUIREMENTS,
    FIND_LIQUID_RANGE, IDLE_IN_WATER_SPEED, LOVE_CLOSE_ENOUGH, LOVE_SPEED, MELEE_COOLDOWN,
    ON_LAND_SPEED, PLAY_DEAD_ERASED, PLAY_DEAD_REQUIREMENTS, PLAY_DEAD_TIME, PlayDead,
    TRIES_TO_FIND, ValidatePlayDead, can_set_walk_target_from_look_target,
    nearest_valid_attack_target, on_stop_attacking, speed, speed_chasing, speed_following_adult,
};
use calcite_ai::brain::sensors::{
    AdultSensor, HurtBySensor, NearestLivingEntitySensor, TemptingSensor,
};
use calcite_ai::brain::{
    Activity, ActivityData, Brain, Fixed, GateBehavior, MemoryKind, MemoryStatus, OneShot,
    OrderPolicy, PackedMemory, RunningPolicy,
};
use calcite_random::LegacyRandom;

use super::axolotl::AXOLOTL;
use super::brain_build::{default_timed, timed, type_id};
use super::thinker::Thinker;
use super::view::MobCtx;
use super::{MobBehavior, MobSensor as BoxedSensor};

const PLAYER: &str = "minecraft:player";
const LOOK_DURATION: (i32, i32) = (45, 90);
const WALK_DURATION: (i32, i32) = (150, 250);
const LOVE_DURATION: i32 = 110;
const PLAYER_LOOK_DISTANCE: f32 = 6.0;
const PLAYER_LOOK_INTERVAL: (i32, i32) = (30, 60);
const LOOK_WALK_CLOSE_ENOUGH: i32 = 3;
const WALK_ABSENT: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::WalkTarget, MemoryStatus::ValueAbsent)];

fn on_ground(mob: &MobCtx) -> bool {
    mob.me.body.on_ground
}

fn in_water(mob: &MobCtx) -> bool {
    mob.me.in_water
}

fn speed_of(mob: &MobCtx) -> f32 {
    speed(mob)
}

fn following_adult(mob: &MobCtx) -> f32 {
    speed_following_adult(mob)
}

fn chasing(mob: &MobCtx) -> f32 {
    speed_chasing(mob)
}

fn walks_to_look(mob: &MobCtx) -> bool {
    can_set_walk_target_from_look_target(mob)
}

fn attack_target(mob: &mut MobCtx) -> Option<i32> {
    nearest_valid_attack_target(mob)
}

fn stopped_attacking(mob: &mut MobCtx, target: i32) {
    on_stop_attacking(mob, target);
}

fn breeding(mob: &MobCtx) -> bool {
    is_breeding(mob)
}

fn one_shot<T: for<'a> calcite_ai::brain::Trigger<MobCtx<'a>> + 'static>(
    trigger: T,
) -> Box<MobBehavior> {
    Box::new(OneShot::new(trigger))
}

fn core() -> ActivityData<MobBehavior> {
    let behaviors: Vec<Box<MobBehavior>> = vec![
        timed(LookAtTargetSink, LOOK_DURATION),
        timed(MoveToTargetSink::default(), WALK_DURATION),
        one_shot(ValidatePlayDead),
        default_timed(CountDownCooldownTicks::new(TEMPTATION_COOLDOWN_TICKS)),
    ];
    ActivityData::ranked(Activity::Core, 0, behaviors)
}

fn idle() -> ActivityData<MobBehavior> {
    let follow: Vec<(Box<MobBehavior>, i32)> = vec![
        (default_timed(FollowTemptation::new(speed_of)), 1),
        (
            one_shot(BabyFollowAdult::new(ADULT_FOLLOW_RANGE, following_adult)),
            1,
        ),
    ];
    let strolls: Vec<(Box<MobBehavior>, i32)> = vec![
        (one_shot(SwimStroll::new(IDLE_IN_WATER_SPEED)), 2),
        (
            one_shot(RandomStroll::stroll_on_land(ON_LAND_SPEED, false)),
            2,
        ),
        (
            one_shot(SetWalkTargetFromLookTarget::when(
                walks_to_look,
                speed_of,
                LOOK_WALK_CLOSE_ENOUGH,
            )),
            3,
        ),
        (one_shot(TriggerIf::new(in_water)), 5),
        (one_shot(TriggerIf::new(on_ground)), 5),
    ];
    let behaviors: Vec<(i32, Box<MobBehavior>)> = vec![
        (
            0,
            one_shot(SetEntityLookTargetSometimes::new(
                Lookable::Kind(type_id(PLAYER)),
                PLAYER_LOOK_DISTANCE,
                PLAYER_LOOK_INTERVAL,
            )),
        ),
        (
            1,
            timed(
                AnimalMakeLove::with(type_id(AXOLOTL), LOVE_SPEED, LOVE_CLOSE_ENOUGH),
                (LOVE_DURATION, LOVE_DURATION),
            ),
        ),
        (2, Box::new(GateBehavior::run_one(&[], follow))),
        (3, one_shot(StartAttacking::new(attack_target))),
        (
            3,
            one_shot(TryFindLiquid::new(
                FIND_LIQUID_RANGE,
                ON_LAND_SPEED,
                TRIES_TO_FIND,
            )),
        ),
        (
            4,
            Box::new(GateBehavior::new(
                &WALK_ABSENT,
                &[],
                OrderPolicy::Ordered,
                RunningPolicy::TryAll,
                strolls,
            )),
        ),
    ];
    ActivityData::prioritized(Activity::Idle, behaviors)
}

fn fight() -> ActivityData<MobBehavior> {
    let behaviors: Vec<Box<MobBehavior>> = vec![
        one_shot(StopAttackingIfTargetInvalid::with(
            Fixed(false),
            stopped_attacking,
            true,
        )),
        one_shot(SetWalkTargetFromAttackTargetIfTargetOutOfReach::new(
            chasing,
        )),
        one_shot(MeleeAttack::new(MELEE_COOLDOWN)),
        one_shot(EraseMemoryIf::new(breeding, MemoryKind::AttackTarget)),
    ];
    ActivityData::ranked(Activity::Fight, 0, behaviors)
        .requiring(&FIGHT_REQUIREMENTS)
        .erasing(&FIGHT_ERASED)
}

fn play_dead() -> ActivityData<MobBehavior> {
    let behaviors: Vec<(i32, Box<MobBehavior>)> = vec![
        (0, timed(PlayDead, (PLAY_DEAD_TIME, PLAY_DEAD_TIME))),
        (
            1,
            one_shot(EraseMemoryIf::new(breeding, MemoryKind::PlayDeadTicks)),
        ),
    ];
    ActivityData::prioritized(Activity::PlayDead, behaviors)
        .requiring(&PLAY_DEAD_REQUIREMENTS)
        .erasing(&PLAY_DEAD_ERASED)
}

pub fn make_brain(packed: Vec<PackedMemory>, random: &mut LegacyRandom) -> Thinker {
    let sensors: Vec<Box<BoxedSensor>> = vec![
        Box::new(NearestLivingEntitySensor),
        Box::new(AdultSensor),
        Box::new(HurtBySensor),
        Box::new(AxolotlAttackablesSensor),
        Box::new(TemptingSensor),
    ];
    let activities = vec![core(), idle(), fight(), play_dead()];
    let (brain, mind) = Brain::build::<MobCtx<'_>>(sensors, activities, packed, random);
    Thinker { mind, brain }
}
