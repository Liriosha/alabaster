use calcite_ai::brain::behaviors::{
    GoToTargetLocation, LookAtTargetSink, MeleeAttack, MoveToTargetSink, RandomStroll,
    SetEntityLookTargetIf, SetWalkTargetFromAttackTargetIfTargetOutOfReach,
    StopAttackingIfTargetInvalid, Swim,
};
use calcite_ai::brain::keys::DISTURBANCE_LOCATION;
use calcite_ai::brain::mobs::warden::{
    DIGGING_DURATION, DigCooldownSetter, Digging, EMERGE_DURATION, Emerging, FIGHT_SPEED,
    ForceUnmount, IDLE_SPEED, IDLE_WAIT, INVESTIGATE_CLOSE_ENOUGH, INVESTIGATE_SPEED,
    LOOK_DURATION, MELEE_ATTACK_COOLDOWN, ROAR_DURATION, Roar, SNIFFING_DURATION,
    SONIC_BOOM_DURATION, SWIM_CHANCE, SetRoarTarget, SetWardenLookTarget, Sniffing, SonicBoom,
    TryToSniff, WardenEntitySensor, is_attack_target, on_target_invalid, target_invalid,
};
use calcite_ai::brain::sensors::PlayerSensor;
use calcite_ai::brain::{
    Activity, ActivityData, Brain, DoNothing, GateBehavior, MemoryKind, MemoryStatus, OneShot,
    PackedMemory,
};
use calcite_random::LegacyRandom;

use super::super::brain_build::{default_timed, timed};
use super::super::thinker::Thinker;
use super::super::view::MobCtx;
use super::super::{MobBehavior, MobSensor};

const WALK_DURATION: (i32, i32) = (150, 250);
const REMEMBERED: [MemoryKind; 4] = [
    MemoryKind::NearestVisibleNemesis,
    MemoryKind::RecentProjectile,
    MemoryKind::TouchCooldown,
    MemoryKind::VibrationCooldown,
];
const DIG_CONDITIONS: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::RoarTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::DigCooldown, MemoryStatus::ValueAbsent),
];
const NOT_SNIFFING: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::IsSniffing, MemoryStatus::ValueAbsent)];

fn one_shot<T: for<'a> calcite_ai::brain::Trigger<MobCtx<'a>> + 'static>(
    trigger: T,
) -> Box<MobBehavior> {
    Box::new(OneShot::new(trigger))
}

fn fixed(duration: i32) -> (i32, i32) {
    (duration, duration)
}

fn watching(mob: &MobCtx, target: i32) -> bool {
    is_attack_target(mob, target)
}

fn invalid(mob: &mut MobCtx, target: i32) -> bool {
    target_invalid(mob, target)
}

fn erased(mob: &mut MobCtx, target: i32) {
    on_target_invalid(mob, target);
}

fn core() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        default_timed(Swim::new(SWIM_CHANCE)),
        one_shot(SetWardenLookTarget::default()),
        timed(LookAtTargetSink, LOOK_DURATION),
        timed(MoveToTargetSink::default(), WALK_DURATION),
    ];
    ActivityData::ranked(Activity::Core, 0, behaviors)
}

fn emerge() -> ActivityData<MobBehavior> {
    ActivityData::ranked(
        Activity::Emerge,
        5,
        vec![timed(Emerging, fixed(EMERGE_DURATION))],
    )
    .requiring(&[(MemoryKind::IsEmerging, MemoryStatus::ValuePresent)])
    .erasing(&[MemoryKind::IsEmerging])
}

fn dig() -> ActivityData<MobBehavior> {
    ActivityData::prioritized(
        Activity::Dig,
        vec![
            (0, default_timed(ForceUnmount)),
            (1, timed(Digging, fixed(DIGGING_DURATION))),
        ],
    )
    .requiring(&DIG_CONDITIONS)
}

fn idle() -> ActivityData<MobBehavior> {
    let (min, max) = IDLE_WAIT;
    let wander: Vec<(Box<MobBehavior>, i32)> = vec![
        (one_shot(RandomStroll::stroll(IDLE_SPEED)), 2),
        (Box::new(DoNothing::new(min, max)), 1),
    ];
    let behaviors = vec![
        one_shot(SetRoarTarget),
        one_shot(TryToSniff),
        Box::new(GateBehavior::run_one(&NOT_SNIFFING, wander)) as Box<MobBehavior>,
    ];
    ActivityData::ranked(Activity::Idle, 10, behaviors)
}

fn roar() -> ActivityData<MobBehavior> {
    ActivityData::ranked(Activity::Roar, 10, vec![timed(Roar, fixed(ROAR_DURATION))])
        .requiring(&[(MemoryKind::RoarTarget, MemoryStatus::ValuePresent)])
        .erasing(&[MemoryKind::RoarTarget])
}

fn fight(follow_range: f32) -> ActivityData<MobBehavior> {
    let behaviors = vec![
        one_shot(DigCooldownSetter),
        one_shot(StopAttackingIfTargetInvalid::with(invalid, erased, false)),
        one_shot(SetEntityLookTargetIf::new(watching, follow_range)),
        one_shot(SetWalkTargetFromAttackTargetIfTargetOutOfReach::new(
            calcite_ai::brain::Fixed(FIGHT_SPEED),
        )),
        timed(SonicBoom, fixed(SONIC_BOOM_DURATION)),
        one_shot(MeleeAttack::new(MELEE_ATTACK_COOLDOWN)),
    ];
    ActivityData::ranked(Activity::Fight, 10, behaviors)
        .requiring(&[(MemoryKind::AttackTarget, MemoryStatus::ValuePresent)])
        .erasing(&[MemoryKind::AttackTarget])
}

fn investigate() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        one_shot(SetRoarTarget),
        one_shot(GoToTargetLocation::new(
            DISTURBANCE_LOCATION,
            INVESTIGATE_CLOSE_ENOUGH,
            INVESTIGATE_SPEED,
        )),
    ];
    ActivityData::ranked(Activity::Investigate, 5, behaviors)
        .requiring(&[(MemoryKind::DisturbanceLocation, MemoryStatus::ValuePresent)])
        .erasing(&[MemoryKind::DisturbanceLocation])
}

fn sniff() -> ActivityData<MobBehavior> {
    ActivityData::ranked(
        Activity::Sniff,
        5,
        vec![
            one_shot(SetRoarTarget),
            timed(Sniffing, fixed(SNIFFING_DURATION)),
        ],
    )
    .requiring(&[(MemoryKind::IsSniffing, MemoryStatus::ValuePresent)])
    .erasing(&[MemoryKind::IsSniffing])
}

pub fn make_brain(
    packed: Vec<PackedMemory>,
    random: &mut LegacyRandom,
    follow_range: f32,
) -> Thinker {
    let sensors: Vec<Box<MobSensor>> = vec![Box::new(PlayerSensor), Box::new(WardenEntitySensor)];
    let activities = vec![
        core(),
        emerge(),
        dig(),
        idle(),
        roar(),
        fight(follow_range),
        investigate(),
        sniff(),
    ];
    let (brain, mind) =
        Brain::build_remembering::<MobCtx<'_>>(&REMEMBERED, sensors, activities, packed, random);
    Thinker { mind, brain }
}
