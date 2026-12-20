use crate::support;

use calcite_ai::brain::behaviors::{
    AnimalMakeLove, AnimalPanic, CountDownCooldownTicks, FollowTemptation, LongJumpMidJump,
    LongJumpToRandomPos, LookAtTargetSink, Lookable, MID_JUMP_TIME_OUT, MoveToTargetSink,
    RANDOM_JUMP_TIME_OUT, RandomStroll, SetEntityLookTargetSometimes, SetWalkTargetFromLookTarget,
    StartAttacking, StopAttackingIfTargetInvalid, SwimStroll, TriggerIf, TryFindLand,
    TryFindLandNearLiquid, TryLaySpawnOnFluidNearLand,
};
use calcite_ai::brain::keys::{
    IS_PANICKING, IS_PREGNANT, LONG_JUMP_COOLDOWN_TICKS, LONG_JUMP_MID_JUMP, NEAREST_ATTACKABLE,
    TEMPTATION_COOLDOWN_TICKS, UNREACHABLE_TONGUE_TARGETS,
};
use calcite_ai::brain::mobs::frog::{
    CROAK_TIME_OUT, Croak, FROG_TRIES_TO_FIND_LAND_NEAR, FrogAttackablesSensor, FrogLanding,
    IDLE_REQUIREMENTS, LAY_SPAWN_REQUIREMENTS, LONG_JUMP_REQUIREMENTS,
    MAX_JUMP_VELOCITY_MULTIPLIER, MAX_LONG_JUMP_HEIGHT, MAX_LONG_JUMP_WIDTH,
    PREFERRED_BLOCKS_CHANCE, SWIM_REQUIREMENTS, ShootTongue, TIME_BETWEEN_LONG_JUMPS,
    TONGUE_ERASED, TONGUE_REQUIREMENTS, TONGUE_TIME_OUT, can_attack, nearest_attackable,
    update_activity,
};
use calcite_ai::brain::sensors::{HurtBySensor, NearestLivingEntitySensor, TemptingSensor};
use calcite_ai::brain::village_sensors::IsInWaterSensor;
use calcite_ai::brain::{
    Activity, ActivityData, Brain, BrainView, Fixed, GateBehavior, MemoryKind, MemoryStatus,
    OrderPolicy, RunningPolicy, Sensor, Timed,
};
use calcite_ai::{
    BodyRotationControl, Controlled, Goal, MoveStyle, Selectors, SmoothSwimming, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::brain::PLAYER_KIND;
use support::brain_script::{Boxed, memories, one_shot, setup};
use support::frog::{FROG_KIND, SLIME_BALL, SLIME_KIND};
use support::world::{Player, World, bits64};
use support::{bits, offset};

const SEEDS: [i64; 6] = [3, 77, 2024, -9, 31_337, 500];
const TICKS: i32 = 1500;
const WALK_ABSENT: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::WalkTarget, MemoryStatus::ValueAbsent)];
const FROG_HEAD_SPEED: i32 = 35;
const FROG_MAX_HEAD_Y_ROT: i32 = 5;

fn on_ground(world: &World) -> bool {
    world.body.on_ground()
}

fn in_water(world: &World) -> bool {
    world.body.in_water()
}

fn look_at_players() -> Boxed {
    one_shot(SetEntityLookTargetSometimes::new(
        Lookable::Kind(PLAYER_KIND),
        6.0,
        (30, 60),
    ))
}

fn start_attacking() -> Boxed {
    one_shot(StartAttacking::when(
        can_attack::<World>,
        nearest_attackable::<World>,
    ))
}

fn core() -> ActivityData<dyn calcite_ai::brain::Behavior<World>> {
    let behaviors: Vec<Boxed> = vec![
        Box::new(Timed::lasting(AnimalPanic::new(2.0), 100, 120)),
        Box::new(Timed::lasting(LookAtTargetSink, 45, 90)),
        Box::new(Timed::lasting(MoveToTargetSink::default(), 150, 250)),
        Box::new(Timed::new(CountDownCooldownTicks::new(
            TEMPTATION_COOLDOWN_TICKS,
        ))),
        Box::new(Timed::new(CountDownCooldownTicks::new(
            LONG_JUMP_COOLDOWN_TICKS,
        ))),
    ];
    ActivityData::ranked(Activity::Core, 0, behaviors)
}

fn idle(seed: i64) -> ActivityData<dyn calcite_ai::brain::Behavior<World>> {
    let choices: Vec<(Boxed, i32)> = vec![
        (one_shot(RandomStroll::stroll(1.0)), 1),
        (one_shot(SetWalkTargetFromLookTarget::new(Fixed(1.0), 3)), 1),
        (
            Box::new(Timed::lasting(
                Croak::default(),
                CROAK_TIME_OUT,
                CROAK_TIME_OUT,
            )),
            3,
        ),
        (one_shot(TriggerIf::new(on_ground)), 2),
    ];
    let mut choose = GateBehavior::run_one(&WALK_ABSENT, choices);
    choose.reseed(seed);
    let behaviors: Vec<(i32, Boxed)> = vec![
        (0, look_at_players()),
        (
            0,
            Box::new(Timed::lasting(AnimalMakeLove::new(FROG_KIND), 110, 110)),
        ),
        (1, Box::new(Timed::new(FollowTemptation::new(Fixed(1.25))))),
        (2, start_attacking()),
        (3, one_shot(TryFindLand::new(6, 1.0))),
        (4, Box::new(choose)),
    ];
    ActivityData::prioritized(Activity::Idle, behaviors).requiring(&IDLE_REQUIREMENTS)
}

fn swim(seed: i64) -> ActivityData<dyn calcite_ai::brain::Behavior<World>> {
    let choices: Vec<(Boxed, i32)> = vec![
        (one_shot(SwimStroll::new(0.75)), 1),
        (one_shot(RandomStroll::stroll_on_land(1.0, true)), 1),
        (one_shot(SetWalkTargetFromLookTarget::new(Fixed(1.0), 3)), 1),
        (one_shot(TriggerIf::new(in_water)), 5),
    ];
    let mut choose = GateBehavior::new(
        &WALK_ABSENT,
        &[],
        OrderPolicy::Ordered,
        RunningPolicy::TryAll,
        choices,
    );
    choose.reseed(seed);
    let behaviors: Vec<(i32, Boxed)> = vec![
        (0, look_at_players()),
        (1, Box::new(Timed::new(FollowTemptation::new(Fixed(1.25))))),
        (2, start_attacking()),
        (3, one_shot(TryFindLand::new(8, 1.5))),
        (5, Box::new(choose)),
    ];
    ActivityData::prioritized(Activity::Swim, behaviors).requiring(&SWIM_REQUIREMENTS)
}

fn lay_spawn(seed: i64) -> ActivityData<dyn calcite_ai::brain::Behavior<World>> {
    let choices: Vec<(Boxed, i32)> = vec![
        (one_shot(RandomStroll::stroll(1.0)), 2),
        (one_shot(SetWalkTargetFromLookTarget::new(Fixed(1.0), 3)), 1),
        (
            Box::new(Timed::lasting(
                Croak::default(),
                CROAK_TIME_OUT,
                CROAK_TIME_OUT,
            )),
            2,
        ),
        (one_shot(TriggerIf::new(on_ground)), 1),
    ];
    let mut choose = GateBehavior::run_one(&[], choices);
    choose.reseed(seed);
    let behaviors: Vec<(i32, Boxed)> = vec![
        (0, look_at_players()),
        (1, start_attacking()),
        (
            2,
            one_shot(TryFindLandNearLiquid::new(
                8,
                1.0,
                FROG_TRIES_TO_FIND_LAND_NEAR,
            )),
        ),
        (3, one_shot(TryLaySpawnOnFluidNearLand)),
        (4, Box::new(choose)),
    ];
    ActivityData::prioritized(Activity::LaySpawn, behaviors).requiring(&LAY_SPAWN_REQUIREMENTS)
}

fn tongue() -> ActivityData<dyn calcite_ai::brain::Behavior<World>> {
    let behaviors: Vec<Boxed> = vec![
        one_shot(StopAttackingIfTargetInvalid::new()),
        Box::new(Timed::lasting(
            ShootTongue::default(),
            TONGUE_TIME_OUT,
            TONGUE_TIME_OUT,
        )),
    ];
    ActivityData::ranked(Activity::Tongue, 0, behaviors)
        .requiring(&TONGUE_REQUIREMENTS)
        .erasing(&TONGUE_ERASED)
}

fn long_jump() -> ActivityData<dyn calcite_ai::brain::Behavior<World>> {
    let jump = LongJumpToRandomPos::landing_on(
        TIME_BETWEEN_LONG_JUMPS,
        MAX_LONG_JUMP_HEIGHT,
        MAX_LONG_JUMP_WIDTH,
        MAX_JUMP_VELOCITY_MULTIPLIER,
        FrogLanding,
    )
    .preferring(PREFERRED_BLOCKS_CHANCE);
    let behaviors: Vec<(i32, Boxed)> = vec![
        (
            0,
            Box::new(Timed::lasting(
                LongJumpMidJump::new(TIME_BETWEEN_LONG_JUMPS),
                MID_JUMP_TIME_OUT,
                MID_JUMP_TIME_OUT,
            )),
        ),
        (
            1,
            Box::new(Timed::lasting(
                jump,
                RANDOM_JUMP_TIME_OUT,
                RANDOM_JUMP_TIME_OUT,
            )),
        ),
    ];
    ActivityData::prioritized(Activity::LongJump, behaviors).requiring(&LONG_JUMP_REQUIREMENTS)
}

fn install(world: &mut World) {
    let idle_seed = world.script.next_long();
    let swim_seed = world.script.next_long();
    let lay_seed = world.script.next_long();
    let activities = vec![
        core(),
        idle(idle_seed),
        swim(swim_seed),
        lay_spawn(lay_seed),
        tongue(),
        long_jump(),
    ];
    let sensors: Vec<Box<dyn Sensor<World>>> = vec![
        Box::new(NearestLivingEntitySensor),
        Box::new(HurtBySensor),
        Box::new(FrogAttackablesSensor),
        Box::new(TemptingSensor),
        Box::new(IsInWaterSensor),
    ];
    let (brain, mind) = Brain::build::<World>(sensors, activities, Vec::new(), &mut world.random);
    world.thinking.brain = Some(brain);
    world.thinking.mind = mind;
    let cooldown = world.script.next_int_bounded(40);
    world.memories_mut().set(LONG_JUMP_COOLDOWN_TICKS, cooldown);
}

fn shape(world: &mut World) {
    world.thinking.pond.on = true;
    world.body.head_speed = FROG_HEAD_SPEED;
    world.body.head_y_limit = FROG_MAX_HEAD_Y_ROT;
    world.controls.movement.style = MoveStyle::SmoothSwimming(SmoothSwimming {
        max_turn_x: 85,
        max_turn_y: 10,
        in_water_speed_modifier: 0.02,
        outside_water_speed_modifier: 0.1,
        apply_gravity: true,
    });
    world.hunt.kinds.insert(10, SLIME_KIND);
}

fn change(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(18) {
        0 => world.body.ground = script.next_int_bounded(3) != 0,
        1 => {
            let water = script.next_int_bounded(3) == 0;
            world.hunt.den.water = water;
            world.body.water = water;
            world.body.position[1] = if water { -1.0 } else { 0.0 };
        }
        2 => {
            if script.next_int_bounded(3) == 0 {
                world.memories_mut().erase(MemoryKind::LongJumpCoolingDown);
            }
        }
        3 | 4 => {
            let [x, _, z] = world.body.position;
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            let x = x + offset(script, 6.0);
            let z = z + offset(script, 6.0);
            pig.position = [x, 0.0, z];
        }
        5 => {
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            pig.alive = script.next_int_bounded(5) != 0;
        }
        6 => world.thinking.reaches = script.next_boolean(),
        7 => {
            if script.next_int_bounded(4) == 0 {
                world.memories_mut().set(IS_PREGNANT, ());
            }
        }
        8 => world.in_love = script.next_int_bounded(5) == 0,
        9 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.hands[0] = if script.next_int_bounded(4) == 0 {
                SLIME_BALL
            } else {
                0
            };
        }
        10 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let x = player.position[0] + offset(script, 4.0);
            let z = player.position[2] + offset(script, 4.0);
            player.position = [x, 0.0, z];
        }
        11 => {
            if script.next_int_bounded(4) == 0 {
                world.memories_mut().set(IS_PANICKING, true);
            }
        }
        12 => world.memories_mut().erase(MemoryKind::WalkTarget),
        13 => {
            world.thinking.jump_boost = if script.next_int_bounded(3) == 0 {
                0.2
            } else {
                0.0
            }
        }
        14 => {
            if script.next_int_bounded(3) == 0 {
                world.memories_mut().erase(MemoryKind::AttackTarget);
            }
        }
        15 => {
            let [x, y, z] = world.body.position;
            let x = x + offset(script, 2.0);
            let z = z + offset(script, 2.0);
            world.body.position = [x, y, z];
        }
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn vector([x, y, z]: [f64; 3]) -> String {
    format!("{},{},{}", bits64(x), bits64(y), bits64(z))
}

fn pose_name(pose: i32) -> &'static str {
    match pose {
        6 => "LONG_JUMPING",
        8 => "CROAKING",
        9 => "USING_TONGUE",
        _ => "STANDING",
    }
}

fn frogged(world: &World) -> String {
    let memories = world.memories();
    let numbered = |value: Option<i32>| value.map_or("-".to_owned(), |value| value.to_string());
    let unreachable = memories
        .get(UNREACHABLE_TONGUE_TARGETS)
        .map_or(String::new(), |uuids| {
            uuids
                .0
                .iter()
                .map(u128::to_string)
                .collect::<Vec<_>>()
                .join(",")
        });
    let pond = &world.thinking.pond;
    let pigs: String = world
        .pigs
        .iter()
        .map(|pig| {
            format!(
                " pig={}",
                vector(pond.pulls.get(&pig.id).copied().unwrap_or([0.0; 3]))
            )
        })
        .collect();
    format!(
        " jumpcool={} mid={} pregnant={} attackable={} unreachable={unreachable} active={} pose={} tongue={} delta={}{pigs}",
        numbered(memories.get_copy(LONG_JUMP_COOLDOWN_TICKS)),
        memories
            .get_copy(LONG_JUMP_MID_JUMP)
            .map_or("-".to_owned(), |mid| mid.to_string()),
        memories.has(IS_PREGNANT.kind),
        support::brain_script::single(memories.get_copy(NEAREST_ATTACKABLE)),
        world
            .mind()
            .active_non_core_activity()
            .map_or("-", |activity| activity.name()),
        pose_name(pond.pose),
        pond.tongue.unwrap_or(-1),
        vector(world.body.delta_movement()),
    )
}

fn ours(seed: i64) -> Vec<String> {
    let mut world = setup(seed);
    world.thinking.shuffle = LegacyRandom::new(seed + 5);
    shape(&mut world);
    install(&mut world);
    let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
    let mut body = BodyRotationControl::default();
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        world.thinking.time = i64::from(tick);
        change(&mut world);
        world.tick_count += 1;
        world.body.old = world.body.position;
        server_ai_step(&mut selectors, &mut world);
        update_activity(&mut world);
        if world.body.zza != 0.0 {
            let [x, y, z] = world.body.position;
            let x = x + offset(&mut world.script, 0.3);
            let z = z + offset(&mut world.script, 0.3);
            world.body.position = [x, y, z];
        }
        body.tick(&mut world.body);
        let mob = &world.body;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {}{}{} | {}",
            bits(mob.y_rot),
            bits(mob.x_rot),
            bits(mob.y_head_rot),
            bits(mob.y_body_rot),
            bits(mob.speed),
            bits(mob.zza),
            mob.jumping,
            memories(&world),
            frogged(&world),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn frog_brain_matches_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/FrogParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
    let features = [
        "pose CROAKING",
        "pose LONG_JUMPING",
        "pose USING_TONGUE",
        "sound entity.frog.long_jump",
        "sound entity.frog.eat",
        "sound entity.frog.lay_spawn",
        "createPathTo",
        " active=swim",
        " active=lay_spawn",
        " active=tongue",
    ];
    let missing: Vec<&str> = features
        .into_iter()
        .filter(|feature| !ours.iter().any(|line| line.contains(feature)))
        .collect();
    assert!(missing.is_empty(), "no line shows {missing:?}");
}
