use crate::support;

use calcite_ai::brain::behaviors::{
    AnimalMakeLove, AnimalPanic, BabyFollowAdult, BackUpIfTooClose, BecomePassiveIfMemoryPresent,
    CopyMemoryWithExpiry, CountDownCooldownTicks, FollowTemptation, LookAtTargetSink, Lookable,
    MeleeAttack, MoveToTargetSink, RandomStroll, SetEntityLookTarget, SetEntityLookTargetSometimes,
    SetWalkTargetFromAttackTargetIfTargetOutOfReach, SetWalkTargetFromLookTarget, StartAttacking,
    StopAttackingIfTargetInvalid, Swim, SwimStroll,
};
use calcite_ai::brain::keys::{
    AVOID_TARGET, GAZE_COOLDOWN_TICKS, IS_PANICKING, LOOK_TARGET,
    NEAREST_VISIBLE_ATTACKABLE_PLAYER, TEMPTATION_COOLDOWN_TICKS, WALK_TARGET,
};
use calcite_ai::brain::sensors::{
    AdultSensor, NearestLivingEntitySensor, PlayerSensor, TemptingSensor,
};
use calcite_ai::brain::village_sensors::{
    GolemSensor, IsInWaterSensor, VillagerBabiesSensor, VillagerHostilesSensor,
};
use calcite_ai::brain::{
    Activity, ActivityData, Brain, BrainView, Category, DoNothing, EntityRef, Fixed, GateBehavior,
    MemoryKind, PositionTracker, Sensor, Timed, WalkTarget,
};
use calcite_ai::{BodyRotationControl, Goal, Home, Selectors, server_ai_step};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::brain::{GOLEM_KIND, PIG_KIND, PLAYER_KIND, VILLAGER_KIND, ZOMBIE_KIND};
use support::brain_script::{Boxed, memories, one_shot, setup};
use support::world::{Player, World};
use support::{bits, item, offset};

const SEEDS: [i64; 6] = [3, 77, 2024, -9, 31_337, 500];
const TICKS: i32 = 1500;
const FOLLOW_SPEED: f32 = 1.0;

fn install(world: &mut World) {
    let members: Vec<(Boxed, i32)> = vec![
        (
            one_shot(SetEntityLookTarget::new(Lookable::Kind(PLAYER_KIND), 8.0)),
            2,
        ),
        (
            one_shot(SetEntityLookTarget::new(
                Lookable::Category(Category::Creature),
                8.0,
            )),
            1,
        ),
        (
            one_shot(SetEntityLookTargetSometimes::new(
                Lookable::Any,
                8.0,
                (30, 60),
            )),
            1,
        ),
        (one_shot(RandomStroll::stroll(1.0)), 2),
        (
            one_shot(SetWalkTargetFromLookTarget::new(Fixed(FOLLOW_SPEED), 2)),
            1,
        ),
        (Box::new(DoNothing::new(30, 60)), 1),
    ];
    let mut idle = GateBehavior::run_one(&[], members);
    idle.reseed(world.script.next_long());
    let core: Vec<(i32, Boxed)> = vec![
        (0, Box::new(Timed::new(Swim::new(0.8)))),
        (0, Box::new(Timed::lasting(LookAtTargetSink, 45, 90))),
        (
            1,
            Box::new(Timed::lasting(MoveToTargetSink::default(), 150, 250)),
        ),
        (
            2,
            Box::new(Timed::new(CountDownCooldownTicks::new(GAZE_COOLDOWN_TICKS))),
        ),
    ];
    let idle: Vec<(i32, Boxed)> = vec![(5, Box::new(idle))];
    let sensors: Vec<Box<dyn Sensor<World>>> =
        vec![Box::new(NearestLivingEntitySensor), Box::new(PlayerSensor)];
    let activities = vec![
        ActivityData::prioritized(Activity::Core, core),
        ActivityData::prioritized(Activity::Idle, idle),
    ];
    let (brain, mind) = Brain::build::<World>(sensors, activities, Vec::new(), &mut world.random);
    world.thinking.brain = Some(brain);
    world.thinking.mind = mind;
}

fn install_animals(world: &mut World) {
    let members: Vec<(Boxed, i32)> = vec![
        (
            one_shot(SetEntityLookTarget::new(Lookable::Kind(PLAYER_KIND), 6.0)),
            1,
        ),
        (one_shot(RandomStroll::stroll(1.0)), 2),
        (Box::new(DoNothing::new(30, 60)), 1),
    ];
    let mut idle = GateBehavior::run_one(&[], members);
    idle.reseed(world.script.next_long());
    let core: Vec<(i32, Boxed)> = vec![
        (0, Box::new(Timed::new(Swim::new(0.8)))),
        (1, Box::new(Timed::lasting(AnimalPanic::new(2.0), 100, 120))),
        (2, Box::new(Timed::lasting(LookAtTargetSink, 45, 90))),
        (
            3,
            Box::new(Timed::lasting(MoveToTargetSink::default(), 150, 250)),
        ),
        (
            4,
            Box::new(Timed::new(CountDownCooldownTicks::new(
                TEMPTATION_COOLDOWN_TICKS,
            ))),
        ),
    ];
    let idle: Vec<(i32, Boxed)> = vec![
        (
            0,
            Box::new(Timed::lasting(AnimalMakeLove::new(PIG_KIND), 110, 110)),
        ),
        (1, Box::new(Timed::new(FollowTemptation::new(Fixed(1.25))))),
        (2, one_shot(BabyFollowAdult::new((5, 16), Fixed(1.25)))),
        (3, Box::new(idle)),
    ];
    let sensors: Vec<Box<dyn Sensor<World>>> = vec![
        Box::new(NearestLivingEntitySensor),
        Box::new(PlayerSensor),
        Box::new(AdultSensor),
        Box::new(TemptingSensor),
    ];
    let activities = vec![
        ActivityData::prioritized(Activity::Core, core),
        ActivityData::prioritized(Activity::Idle, idle),
    ];
    let (brain, mind) = Brain::build::<World>(sensors, activities, Vec::new(), &mut world.random);
    world.thinking.brain = Some(brain);
    world.thinking.mind = mind;
}

fn install_fights(world: &mut World) {
    let core: Vec<(i32, Boxed)> = vec![
        (0, Box::new(Timed::lasting(LookAtTargetSink, 45, 90))),
        (
            1,
            Box::new(Timed::lasting(MoveToTargetSink::default(), 150, 250)),
        ),
        (2, one_shot(StopAttackingIfTargetInvalid::new())),
    ];
    let fighting: Vec<(i32, Boxed)> = vec![
        (
            0,
            one_shot(BecomePassiveIfMemoryPresent::new(
                MemoryKind::GazeCooldownTicks,
                40,
            )),
        ),
        (
            1,
            one_shot(StartAttacking::new(|world: &mut World| {
                world
                    .memories()
                    .get_copy(NEAREST_VISIBLE_ATTACKABLE_PLAYER)
                    .map(|EntityRef(id)| id)
            })),
        ),
        (2, one_shot(BackUpIfTooClose::new(2, 0.5))),
        (
            3,
            one_shot(SetWalkTargetFromAttackTargetIfTargetOutOfReach::new(Fixed(
                1.0,
            ))),
        ),
        (4, one_shot(MeleeAttack::new(20))),
        (
            5,
            one_shot(CopyMemoryWithExpiry::new(
                Fixed(true),
                NEAREST_VISIBLE_ATTACKABLE_PLAYER,
                AVOID_TARGET,
                (5, 20),
            )),
        ),
    ];
    let sensors: Vec<Box<dyn Sensor<World>>> =
        vec![Box::new(NearestLivingEntitySensor), Box::new(PlayerSensor)];
    let activities = vec![
        ActivityData::prioritized(Activity::Core, core),
        ActivityData::prioritized(Activity::Idle, fighting),
    ];
    let (brain, mind) = Brain::build::<World>(sensors, activities, Vec::new(), &mut world.random);
    world.thinking.brain = Some(brain);
    world.thinking.mind = mind;
}

fn install_village(world: &mut World) {
    let members: Vec<(Boxed, i32)> = vec![
        (one_shot(RandomStroll::fly(1.0)), 2),
        (one_shot(SwimStroll::new(0.75)), 3),
        (Box::new(DoNothing::new(20, 40)), 1),
    ];
    let mut idle = GateBehavior::run_one(&[], members);
    idle.reseed(world.script.next_long());
    let core: Vec<(i32, Boxed)> = vec![
        (0, Box::new(Timed::lasting(LookAtTargetSink, 45, 90))),
        (
            1,
            Box::new(Timed::lasting(MoveToTargetSink::default(), 150, 250)),
        ),
    ];
    let idle: Vec<(i32, Boxed)> = vec![(0, Box::new(idle))];
    let hostiles = VillagerHostilesSensor::new(vec![(ZOMBIE_KIND, 8.0)]);
    let sensors: Vec<Box<dyn Sensor<World>>> = vec![
        Box::new(NearestLivingEntitySensor),
        Box::new(IsInWaterSensor),
        Box::new(hostiles),
        Box::new(VillagerBabiesSensor::new(VILLAGER_KIND)),
        Box::new(GolemSensor::new(GOLEM_KIND)),
    ];
    let activities = vec![
        ActivityData::prioritized(Activity::Core, core),
        ActivityData::prioritized(Activity::Idle, idle),
    ];
    let (brain, mind) = Brain::build::<World>(sensors, activities, Vec::new(), &mut world.random);
    world.thinking.brain = Some(brain);
    world.thinking.mind = mind;
    world.hunt.wading = true;
    world
        .hunt
        .kinds
        .extend([(10, ZOMBIE_KIND), (11, VILLAGER_KIND), (12, GOLEM_KIND)]);
}

fn change_village(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(12) {
        0 => world.hunt.den.water = script.next_int_bounded(3) == 0,
        1 => world.hunt.flooded = script.next_int_bounded(3) == 0,
        2 => {
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            pig.age = if script.next_int_bounded(2) == 0 {
                -24000
            } else {
                0
            };
        }
        3 | 4 => {
            let [x, _, z] = world.body.position;
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            let x = x + offset(script, 10.0);
            let z = z + offset(script, 10.0);
            pig.position = [x, 0.0, z];
        }
        5 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let x = player.position[0] + offset(script, 4.0);
            let z = player.position[2] + offset(script, 4.0);
            player.position = [x, 0.0, z];
        }
        6 => {
            world.home = if script.next_int_bounded(3) == 0 {
                let x = script.next_int_bounded(9) - 4;
                let z = script.next_int_bounded(9) - 4;
                Some(Home {
                    center: [x, 0, z],
                    radius: 2 + script.next_int_bounded(8),
                })
            } else {
                None
            };
        }
        7 => {
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            pig.alive = script.next_int_bounded(5) != 0;
        }
        8 => {
            let x = script.next_int_bounded(21) - 10;
            let z = script.next_int_bounded(21) - 10;
            let close_enough = script.next_int_bounded(3);
            world.memories_mut().set(
                WALK_TARGET,
                WalkTarget {
                    target: PositionTracker::Block([x, 0, z]),
                    speed: 0.7,
                    close_enough,
                },
            );
        }
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn change_fights(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(14) {
        0 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.alive = script.next_int_bounded(5) != 0;
        }
        1 | 2 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let x = player.position[0] + offset(script, 4.0);
            let z = player.position[2] + offset(script, 4.0);
            player.position = [x, 0.0, z];
        }
        3 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.spectator = script.next_int_bounded(4) == 0;
        }
        4 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.visibility = if script.next_boolean() { 1.0 } else { 0.3 };
        }
        5 => world.thinking.reaches = script.next_boolean(),
        6 => world.hunt.peaceful = script.next_int_bounded(4) == 0,
        7 => {
            if script.next_int_bounded(4) == 0 {
                let ticks = 1 + script.next_int_bounded(10);
                world.memories_mut().set(GAZE_COOLDOWN_TICKS, ticks);
            }
        }
        8 | 9 => {
            let [x, _, z] = world.body.position;
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let x = x + offset(script, 3.0);
            let z = z + offset(script, 3.0);
            player.position = [x, 0.0, z];
        }
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn baby_age(script: &mut LegacyRandom) -> i32 {
    if script.next_int_bounded(3) == 0 {
        -24000
    } else {
        0
    }
}

fn change_animals(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(14) {
        0 => world.in_love = script.next_int_bounded(5) != 0,
        1 => {
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            pig.in_love = script.next_int_bounded(5) != 0;
        }
        2 => {
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            pig.panicking = script.next_int_bounded(4) == 0;
        }
        3 => {
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            pig.age = baby_age(script);
        }
        4 => world.age = baby_age(script),
        5 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.hands[0] = item(script.next_int_bounded(2));
        }
        6 => {
            if script.next_int_bounded(4) == 0 {
                world.memories_mut().set(IS_PANICKING, true);
            }
        }
        7 | 8 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let x = player.position[0] + offset(script, 4.0);
            let z = player.position[2] + offset(script, 4.0);
            player.position = [x, 0.0, z];
        }
        9 => {
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            let x = pig.position[0] + offset(script, 3.0);
            let z = pig.position[2] + offset(script, 3.0);
            pig.position = [x, 0.0, z];
        }
        10 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.spectator = script.next_int_bounded(4) == 0;
        }
        11 => {
            let [x, _, z] = world.body.position;
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            let x = x + offset(script, 2.0);
            let z = z + offset(script, 2.0);
            pig.position = [x, 0.0, z];
        }
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn change(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(14) {
        0 => world.floating = script.next_int_bounded(4) == 0,
        1 => {
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            pig.alive = script.next_int_bounded(5) != 0;
        }
        2 | 3 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let x = player.position[0] + offset(script, 4.0);
            let z = player.position[2] + offset(script, 4.0);
            player.position = [x, 0.0, z];
        }
        4 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.spectator = script.next_int_bounded(4) == 0;
        }
        5 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.visibility = if script.next_boolean() { 1.0 } else { 0.3 };
        }
        6 => {
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            let x = pig.position[0] + offset(script, 3.0);
            let z = pig.position[2] + offset(script, 3.0);
            pig.position = [x, 0.0, z];
        }
        7 => world.thinking.reaches = script.next_boolean(),
        8 => {
            let ticks = script.next_int_bounded(40);
            world.memories_mut().set(GAZE_COOLDOWN_TICKS, ticks);
        }
        9 => {
            let x = script.next_int_bounded(21) - 10;
            let z = script.next_int_bounded(21) - 10;
            let close_enough = script.next_int_bounded(3);
            world.memories_mut().set(
                WALK_TARGET,
                WalkTarget {
                    target: PositionTracker::Block([x, 0, z]),
                    speed: 0.7,
                    close_enough,
                },
            );
        }
        10 => {
            let x = script.next_int_bounded(21) - 10;
            let z = script.next_int_bounded(21) - 10;
            world
                .memories_mut()
                .set(LOOK_TARGET, PositionTracker::Block([x, 1, z]));
        }
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn ours(seed: i64, mode: &str) -> Vec<String> {
    let mut world = setup(seed);
    match mode {
        "animal" => install_animals(&mut world),
        "combat" => install_fights(&mut world),
        "village" => install_village(&mut world),
        _ => install(&mut world),
    }
    let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
    let mut body = BodyRotationControl::default();
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        world.thinking.time = i64::from(tick);
        match mode {
            "animal" => change_animals(&mut world),
            "combat" => change_fights(&mut world),
            "village" => change_village(&mut world),
            _ => change(&mut world),
        }
        world.tick_count += 1;
        world.body.old = world.body.position;
        server_ai_step(&mut selectors, &mut world);
        if world.body.zza != 0.0 {
            let [x, y, z] = world.body.position;
            let x = x + offset(&mut world.script, 0.3);
            let z = z + offset(&mut world.script, 0.3);
            world.body.position = [x, y, z];
        }
        body.tick(&mut world.body);
        let mob = &world.body;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {}{} | {}",
            bits(mob.y_rot),
            bits(mob.x_rot),
            bits(mob.y_head_rot),
            bits(mob.y_body_rot),
            bits(mob.speed),
            bits(mob.zza),
            mob.jumping,
            memories(&world),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

fn compare(mode: &str, features: &[&str]) {
    let mut args = vec![mode.to_owned(), TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/BehaviorParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed, mode)).collect();
    compare_lines(&vanilla, &ours);
    for feature in features {
        assert!(
            ours.iter().any(|line| line.contains(feature)),
            "no line shows {feature}"
        );
    }
}

#[test]
fn combat_behaviors_match_vanilla() {
    compare(
        "combat",
        &[
            " attack=2",
            " cooling=true",
            " pacified=true",
            " avoid=2",
            "hurt 2",
            " walk=e2",
        ],
    );
}

#[test]
fn village_sensors_and_strolls_match_vanilla() {
    compare(
        "village",
        &[
            " water=true",
            " hostile=10",
            " babies=11",
            " golem=true",
            " walk=b",
        ],
    );
}

#[test]
fn animal_behaviors_match_vanilla() {
    compare(
        "animal",
        &[
            " panic=true",
            " breed=1",
            " tempt=2",
            " cool=9",
            " adult=1",
            "breed 1",
            " walk=e2",
        ],
    );
}

#[test]
fn core_behaviors_match_vanilla() {
    let mut args = vec!["core".to_owned(), TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/BehaviorParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed, "core")).collect();
    for feature in [
        " look=e2",
        " look=e1",
        " look=b",
        " walk=e",
        " walk=b",
        " seen=2",
        " prey=2",
        " path=true",
        "gaze=1",
        "stop",
    ] {
        assert!(
            ours.iter().any(|line| line.contains(feature)),
            "no line shows {feature}"
        );
    }
    assert!(
        ours.iter().any(|line| !line.contains(" cant=-")),
        "no walk target was out of reach"
    );
    compare_lines(&vanilla, &ours);
}
