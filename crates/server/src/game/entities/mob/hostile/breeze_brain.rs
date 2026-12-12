use calcite_ai::brain::behaviors::{
    LookAtTargetSink, RandomStroll, StartAttacking, StopAttackingIfTargetInvalid, Swim,
};
use calcite_ai::brain::mobs::breeze::{
    BreezeAttackEntitySensor, FIGHT_REQUIREMENTS, IDLE_DURATION, LONG_JUMP_TIME_OUT, LOOK_DURATION,
    LongJump, SHOOT_TIME_OUT, SLIDE_SINK_DURATION, SLIDE_SPEED, SWIM_CHANCE, Shoot, ShootWhenStuck,
    Slide, SlideToTargetSink, TICKS_TO_REMEMBER_SEEN_TARGET, UnattackableForTicks, hurt_by_living,
    nearest_attackable,
};
use calcite_ai::brain::sensors::{HurtBySensor, NearestLivingEntitySensor, PlayerSensor};
use calcite_ai::brain::{
    Activity, ActivityData, Brain, DoNothing, GateBehavior, Ignore, OneShot, PackedMemory,
};
use calcite_random::LegacyRandom;

use super::super::brain_build::{default_timed, timed};
use super::super::thinker::Thinker;
use super::super::view::MobCtx;
use super::super::{MobBehavior, MobSensor};

fn breeze_target(mob: &mut MobCtx) -> Option<i32> {
    nearest_attackable(mob)
}

fn attacker(mob: &mut MobCtx) -> Option<i32> {
    hurt_by_living(mob)
}

fn core() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        default_timed(Swim::new(SWIM_CHANCE)),
        timed(LookAtTargetSink, LOOK_DURATION),
    ];
    ActivityData::ranked(Activity::Core, 0, behaviors)
}

fn idle() -> ActivityData<MobBehavior> {
    let (min, max) = IDLE_DURATION;
    let wander: Vec<(Box<MobBehavior>, i32)> = vec![
        (Box::new(DoNothing::new(min, max)), 1),
        (Box::new(OneShot::new(RandomStroll::stroll(SLIDE_SPEED))), 2),
    ];
    let behaviors = vec![
        Box::new(OneShot::new(StartAttacking::new(breeze_target))) as Box<MobBehavior>,
        Box::new(OneShot::new(StartAttacking::new(attacker))),
        timed(SlideToTargetSink::default(), SLIDE_SINK_DURATION),
        Box::new(GateBehavior::run_one(&[], wander)),
    ];
    ActivityData::ranked(Activity::Idle, 0, behaviors)
}

fn fight() -> ActivityData<MobBehavior> {
    let behaviors = vec![
        Box::new(OneShot::new(StopAttackingIfTargetInvalid::with(
            UnattackableForTicks::new(TICKS_TO_REMEMBER_SEEN_TARGET),
            Ignore,
            true,
        ))) as Box<MobBehavior>,
        timed(Shoot, (SHOOT_TIME_OUT, SHOOT_TIME_OUT)),
        timed(LongJump, (LONG_JUMP_TIME_OUT, LONG_JUMP_TIME_OUT)),
        default_timed(ShootWhenStuck),
        default_timed(Slide),
    ];
    ActivityData::ranked(Activity::Fight, 0, behaviors).requiring(&FIGHT_REQUIREMENTS)
}

pub fn make_brain(packed: Vec<PackedMemory>, random: &mut LegacyRandom) -> Thinker {
    let sensors: Vec<Box<MobSensor>> = vec![
        Box::new(NearestLivingEntitySensor),
        Box::new(HurtBySensor),
        Box::new(PlayerSensor),
        Box::new(BreezeAttackEntitySensor),
    ];
    let activities = vec![core(), idle(), fight()];
    let (brain, mut mind) = Brain::build::<MobCtx<'_>>(sensors, activities, packed, random);
    mind.set_default_activity(Activity::Fight);
    mind.use_default_activity();
    Thinker { mind, brain }
}
