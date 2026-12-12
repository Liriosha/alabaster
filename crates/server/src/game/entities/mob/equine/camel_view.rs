use calcite_ai::brain::behaviors::{
    AnimalMakeLove, BabyFollowAdult, CountDownCooldownTicks, FollowTemptation, Gated,
    LookAtTargetSink, Lookable, MoveToTargetSink, RandomLookAround, RandomStroll,
    SetEntityLookTargetSometimes, SetWalkTargetFromLookTarget, Swim,
};
use calcite_ai::brain::keys::{GAZE_COOLDOWN_TICKS, TEMPTATION_COOLDOWN_TICKS};
use calcite_ai::brain::mobs::camel::{
    ADULT_FOLLOW_RANGE, CamelPanic, CamelView, FOLLOWING_ADULT_SPEED, IDLE_SPEED, RandomSitting,
    SWIM_CHANCE, TEMPTED_SPEED, stand_before_moving, tempt_close_enough, update_activity, willing,
};
use calcite_ai::brain::sensors::{
    AdultSensor, HurtBySensor, NearestLivingEntitySensor, TemptingSensor,
};
use calcite_ai::brain::{
    Activity, ActivityData, Brain, BrainView, DoNothing, Fixed, GateBehavior, MemoryKind,
    MemoryStatus, OneShot, PackedMemory, Timed,
};
use calcite_random::LegacyRandom;

use super::super::brain_build::{timed, type_id};
use super::super::thinker::Thinker;
use super::super::view::MobCtx;
use super::super::{MobBehavior, MobSensor, MobState};
use super::camel::{
    CAMEL, ENTITY_ACTION, SIT_SOUND, SITTING_POSE, STAND_SOUND, STANDING_POSE, dimensions,
    full_stand_tick, pose_time, refuses,
};
use super::{Breed, SOUND_VOLUME, SteedCtx};
use crate::physics::{Dimensions, Fluids, no_collision};

const PLAYER: &str = "minecraft:player";
const PANIC_DURATION: (i32, i32) = (100, 120);
const LOOK_DURATION: (i32, i32) = (45, 90);
const WALK_DURATION: (i32, i32) = (150, 250);
const LOVE_DURATION: i32 = 110;
const PLAYER_LOOK_DISTANCE: f32 = 6.0;
const PLAYER_LOOK_INTERVAL: (i32, i32) = (30, 60);
const GAZE_INTERVAL: (i32, i32) = (150, 250);
const GAZE_MAX_YAW: f32 = 30.0;
const LOOK_WALK_CLOSE_ENOUGH: i32 = 3;
const IDLE_DURATION: (i32, i32) = (30, 60);
const WALK_ABSENT: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::WalkTarget, MemoryStatus::ValueAbsent)];

pub fn constructed(mob: &mut MobState) {
    mob.navigation.path.set_can_float(true);
    mob.navigation.path.set_can_walk_over_fences(true);
}

fn willing_to_move(mob: &MobCtx) -> bool {
    willing(mob)
}

fn close_enough(mob: &MobCtx) -> f64 {
    tempt_close_enough(mob)
}

fn core() -> ActivityData<MobBehavior> {
    let default = (Timed::<()>::DEFAULT_DURATION, Timed::<()>::DEFAULT_DURATION);
    let behaviors: Vec<Box<MobBehavior>> = vec![
        timed(Swim::new(SWIM_CHANCE), default),
        timed(CamelPanic::default(), PANIC_DURATION),
        timed(LookAtTargetSink, LOOK_DURATION),
        timed(MoveToTargetSink::default(), WALK_DURATION),
        timed(
            CountDownCooldownTicks::new(TEMPTATION_COOLDOWN_TICKS),
            default,
        ),
        timed(CountDownCooldownTicks::new(GAZE_COOLDOWN_TICKS), default),
    ];
    ActivityData::ranked(Activity::Core, 0, behaviors)
}

fn idle() -> ActivityData<MobBehavior> {
    let default = (Timed::<()>::DEFAULT_DURATION, Timed::<()>::DEFAULT_DURATION);
    let player = Lookable::Kind(type_id(PLAYER));
    let following: Vec<(Box<MobBehavior>, i32)> = vec![
        (
            timed(
                FollowTemptation::with(Fixed(TEMPTED_SPEED), close_enough, false),
                default,
            ),
            1,
        ),
        (
            Box::new(OneShot::new(Gated::new(
                willing_to_move,
                BabyFollowAdult::new(ADULT_FOLLOW_RANGE, Fixed(FOLLOWING_ADULT_SPEED)),
            ))),
            1,
        ),
    ];
    let strolling: Vec<(Box<MobBehavior>, i32)> = vec![
        (
            Box::new(OneShot::new(Gated::new(
                willing_to_move,
                RandomStroll::stroll(IDLE_SPEED),
            ))),
            1,
        ),
        (
            Box::new(OneShot::new(Gated::new(
                willing_to_move,
                SetWalkTargetFromLookTarget::new(Fixed(IDLE_SPEED), LOOK_WALK_CLOSE_ENOUGH),
            ))),
            1,
        ),
        (timed(RandomSitting, default), 1),
        (
            Box::new(DoNothing::new(IDLE_DURATION.0, IDLE_DURATION.1)),
            1,
        ),
    ];
    let behaviors: Vec<(i32, Box<MobBehavior>)> = vec![
        (
            0,
            Box::new(OneShot::new(SetEntityLookTargetSometimes::new(
                player,
                PLAYER_LOOK_DISTANCE,
                PLAYER_LOOK_INTERVAL,
            ))),
        ),
        (
            1,
            timed(
                AnimalMakeLove::new(type_id(CAMEL)),
                (LOVE_DURATION, LOVE_DURATION),
            ),
        ),
        (2, Box::new(GateBehavior::run_one(&[], following))),
        (
            3,
            timed(
                RandomLookAround::new(GAZE_INTERVAL, GAZE_MAX_YAW, 0.0, 0.0),
                default,
            ),
        ),
        (4, Box::new(GateBehavior::run_one(&WALK_ABSENT, strolling))),
    ];
    ActivityData::prioritized(Activity::Idle, behaviors)
}

pub fn make_brain(packed: Vec<PackedMemory>, random: &mut LegacyRandom) -> Thinker {
    let sensors: Vec<Box<MobSensor>> = vec![
        Box::new(NearestLivingEntitySensor),
        Box::new(HurtBySensor),
        Box::new(TemptingSensor),
        Box::new(AdultSensor),
    ];
    let (brain, mind) = Brain::build::<MobCtx<'_>>(sensors, vec![core(), idle()], packed, random);
    Thinker { mind, brain }
}

pub fn after_brain(mob: &mut MobCtx<'_>) {
    update_activity(mob);
}

pub fn controls(mob: &mut MobCtx<'_>) {
    if mob.steed.as_ref().is_some_and(|steed| steed.breed.camel()) {
        stand_before_moving(mob);
        mob.controls.look_paused = mob.controlled;
    }
}

impl<'a> MobCtx<'a> {
    fn camel(&self) -> &SteedCtx<'a> {
        self.steed.as_ref().expect("only camels think as camels")
    }

    fn camel_mut(&mut self) -> &mut SteedCtx<'a> {
        self.steed.as_mut().expect("only camels think as camels")
    }

    fn camel_voiced(&mut self, name: &str) {
        let sound = self.camel().breed.own_sound(name);
        let pitch = self.voice_pitch();
        self.horse_sound(sound, SOUND_VOLUME, pitch);
    }

    fn refresh_camel_size(&mut self, sitting: bool) {
        self.me.size = dimensions(self.camel_type_size(), self.baby, sitting)
            .scaled(self.me.living.applied_scale);
    }

    fn camel_type_size(&self) -> Dimensions {
        let definition = &calcite_data::entity_types()[self.kind];
        Dimensions {
            width: definition.width,
            height: definition.height,
            eye_height: definition.eye_height,
        }
    }
}

impl CamelView for MobCtx<'_> {
    fn camel_sitting(&self) -> bool {
        self.camel().pose_tick < 0
    }

    fn pose_time(&self) -> i64 {
        pose_time(self.camel().pose_tick, self.game_time())
    }

    fn refuses_to_move(&self) -> bool {
        refuses(self.camel().pose_tick, self.game_time())
    }

    fn can_change_pose(&self) -> bool {
        let target = dimensions(self.camel_type_size(), self.baby, !self.camel_sitting());
        no_collision(
            self.me.world,
            self.me.level,
            target.area(self.me.body.position),
            Fluids::Pass,
        )
    }

    fn camel_mob_controlled(&self) -> bool {
        self.camel().breed == Breed::CamelHusk && self.me.carries_mob
    }

    fn stand_up(&mut self) {
        if !self.camel_sitting() {
            return;
        }
        self.camel_voiced(STAND_SOUND);
        self.own_event(ENTITY_ACTION);
        let now = self.game_time();
        let camel = self.camel_mut();
        camel.pose = STANDING_POSE;
        camel.pose_tick = now;
        self.refresh_camel_size(false);
    }

    fn sit_down(&mut self) {
        if self.camel_sitting() {
            return;
        }
        self.camel_voiced(SIT_SOUND);
        self.own_event(ENTITY_ACTION);
        let now = self.game_time();
        let camel = self.camel_mut();
        camel.pose = SITTING_POSE;
        camel.pose_tick = now.wrapping_neg();
        self.refresh_camel_size(true);
    }

    fn stand_up_instantly(&mut self) {
        self.own_event(ENTITY_ACTION);
        let now = self.game_time();
        let camel = self.camel_mut();
        camel.pose = STANDING_POSE;
        camel.pose_tick = full_stand_tick(now);
        self.refresh_camel_size(false);
    }
}
