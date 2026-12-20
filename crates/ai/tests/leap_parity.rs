use crate::support;

use calcite_ai::brain::behaviors::{
    CountDownCooldownTicks, LongJumpMidJump, LongJumpToRandomPos, LookAtTargetSink, Lookable,
    MID_JUMP_TIME_OUT, MoveToTargetSink, PREPARE_RAM_TIME_OUT, PrepareRamNearestTarget,
    RANDOM_JUMP_TIME_OUT, RandomStroll, SetEntityLookTargetSometimes, SetWalkTargetFromLookTarget,
};
use calcite_ai::brain::keys::{LONG_JUMP_COOLDOWN_TICKS, RAM_COOLDOWN_TICKS};
use calcite_ai::brain::mobs::goat::{IDLE_REQUIREMENTS, update_activity};
use calcite_ai::brain::sensors::{NearestLivingEntitySensor, PlayerSensor};
use calcite_ai::brain::{
    Activity, ActivityData, Brain, BrainView, DoNothing, Fixed, GateBehavior, MemoryKind,
    MemoryStatus, Sensor, Timed,
};
use calcite_ai::{BodyRotationControl, Goal, Selectors, server_ai_step};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::brain::PLAYER_KIND;
use support::brain_script::{Boxed, memories, one_shot, setup};
use support::leaper::{leaps, ram_targetable};
use support::world::{Player, World};
use support::{bits, offset};

const SEEDS: [i64; 6] = [3, 77, 2024, -9, 31_337, 500];
const TICKS: i32 = 1500;
const TIME_BETWEEN_JUMPS: (i32, i32) = (20, 60);
const RAM_COOLDOWN_ON_FAIL: i32 = 30;
const LONG_JUMP_REQUIREMENTS: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::LongJumpCoolingDown, MemoryStatus::ValueAbsent),
];
const RAM_REQUIREMENTS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::RamCooldownTicks, MemoryStatus::ValueAbsent)];

fn ram_cooldown(_world: &World) -> i32 {
    RAM_COOLDOWN_ON_FAIL
}

fn install(world: &mut World) {
    let strolls: Vec<(Boxed, i32)> = vec![
        (one_shot(RandomStroll::stroll(1.0)), 2),
        (one_shot(SetWalkTargetFromLookTarget::new(Fixed(1.0), 3)), 2),
        (Box::new(DoNothing::new(30, 60)), 1),
    ];
    let mut strolling = GateBehavior::run_one(&[], strolls);
    strolling.reseed(world.script.next_long());
    let core: Vec<Boxed> = vec![
        Box::new(Timed::lasting(LookAtTargetSink, 45, 90)),
        Box::new(Timed::lasting(MoveToTargetSink::default(), 150, 250)),
        Box::new(Timed::new(CountDownCooldownTicks::new(
            LONG_JUMP_COOLDOWN_TICKS,
        ))),
        Box::new(Timed::new(CountDownCooldownTicks::new(RAM_COOLDOWN_TICKS))),
    ];
    let idle: Vec<(i32, Boxed)> = vec![
        (
            0,
            one_shot(SetEntityLookTargetSometimes::new(
                Lookable::Kind(PLAYER_KIND),
                6.0,
                (30, 60),
            )),
        ),
        (3, Box::new(strolling)),
    ];
    let jumping: Vec<(i32, Boxed)> = vec![
        (
            0,
            Box::new(Timed::lasting(
                LongJumpMidJump::new(TIME_BETWEEN_JUMPS),
                MID_JUMP_TIME_OUT,
                MID_JUMP_TIME_OUT,
            )),
        ),
        (
            1,
            Box::new(Timed::lasting(
                LongJumpToRandomPos::new(TIME_BETWEEN_JUMPS, 5, 5, 3.571_428_8),
                RANDOM_JUMP_TIME_OUT,
                RANDOM_JUMP_TIME_OUT,
            )),
        ),
    ];
    let prepare = PrepareRamNearestTarget::new(ram_cooldown, (4, 7), 1.25, ram_targetable, 20);
    let ramming: Vec<(i32, Boxed)> = vec![(
        1,
        Box::new(Timed::lasting(
            prepare,
            PREPARE_RAM_TIME_OUT,
            PREPARE_RAM_TIME_OUT,
        )),
    )];
    let sensors: Vec<Box<dyn Sensor<World>>> =
        vec![Box::new(NearestLivingEntitySensor), Box::new(PlayerSensor)];
    let activities = vec![
        ActivityData::ranked(Activity::Core, 0, core),
        ActivityData::prioritized(Activity::Idle, idle).requiring(&IDLE_REQUIREMENTS),
        ActivityData::prioritized(Activity::LongJump, jumping).requiring(&LONG_JUMP_REQUIREMENTS),
        ActivityData::prioritized(Activity::Ram, ramming).requiring(&RAM_REQUIREMENTS),
    ];
    let (brain, mind) = Brain::build::<World>(sensors, activities, Vec::new(), &mut world.random);
    world.thinking.brain = Some(brain);
    world.thinking.mind = mind;
    let jump_cooldown = world.script.next_int_bounded(40);
    world
        .memories_mut()
        .set(LONG_JUMP_COOLDOWN_TICKS, jump_cooldown);
    let ram_cooldown = world.script.next_int_bounded(40);
    world.memories_mut().set(RAM_COOLDOWN_TICKS, ram_cooldown);
}

fn baby_age(script: &mut LegacyRandom) -> i32 {
    if script.next_int_bounded(3) == 0 {
        -24000
    } else {
        0
    }
}

fn change(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(16) {
        0 => world.body.ground = script.next_int_bounded(3) != 0,
        1 => world.hunt.den.water = script.next_int_bounded(6) == 0,
        2 => {
            if script.next_int_bounded(3) == 0 {
                world.memories_mut().erase(MemoryKind::LongJumpCoolingDown);
            }
        }
        3 => {
            if script.next_int_bounded(3) == 0 {
                world.memories_mut().erase(MemoryKind::RamCooldownTicks);
            }
        }
        4 => world.memories_mut().erase(MemoryKind::RamTarget),
        5 | 6 => {
            let [x, _, z] = world.body.position;
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            let x = x + offset(script, 8.0);
            let z = z + offset(script, 8.0);
            pig.position = [x, 0.0, z];
        }
        7 => {
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            pig.alive = script.next_int_bounded(5) != 0;
        }
        8 => world.thinking.reaches = script.next_boolean(),
        9 => {
            world.thinking.jump_boost = if script.next_int_bounded(3) == 0 {
                0.2
            } else {
                0.0
            }
        }
        10 => {
            let [x, _, z] = world.body.position;
            let x = x + offset(script, 2.0);
            let z = z + offset(script, 2.0);
            world.body.position = [x, 0.0, z];
        }
        11 => world.memories_mut().erase(MemoryKind::WalkTarget),
        12 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let x = player.position[0] + offset(script, 4.0);
            let z = player.position[2] + offset(script, 4.0);
            player.position = [x, 0.0, z];
        }
        13 => world.age = baby_age(script),
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn ours(seed: i64) -> Vec<String> {
    let mut world = setup(seed);
    world.thinking.shuffle = LegacyRandom::new(seed + 5);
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
            leaps(&world),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn long_jumps_and_ram_preparation_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/LeapParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
    for feature in [
        "pose LONG_JUMPING",
        "sound entity.goat.long_jump",
        "sound entity.goat.step",
        "event 58",
        "event 59",
        "sound entity.goat.prepare_ram",
        " active=ram",
        " active=long_jump",
    ] {
        assert!(
            ours.iter().any(|line| line.contains(feature)),
            "no line shows {feature}"
        );
    }
}
