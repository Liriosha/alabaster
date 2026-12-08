use crate::support;

use calcite_ai::brain::behaviors::{
    AnimalMakeLove, AnimalPanic, CountDownCooldownTicks, FollowTemptation, LookAtTargetSink,
    Lookable, MoveToTargetSink, OnStart, RandomStroll, SetEntityLookTarget,
    SetWalkTargetFromLookTarget, Swim,
};
use calcite_ai::brain::keys::{
    IS_PANICKING, SNIFF_COOLDOWN, SNIFFER_DIGGING, SNIFFER_EXPLORED_POSITIONS, SNIFFER_HAPPY,
    SNIFFER_SNIFFING_TARGET, TEMPTATION_COOLDOWN_TICKS,
};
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
    Activity, ActivityData, Brain, BrainView, DoNothing, Fixed, GateBehavior, MemoryKind,
    Positions, Sensor, Timed,
};
use calcite_ai::{BodyRotationControl, Goal, Selectors, server_ai_step};
use calcite_parity::{compare_lines, run_java};
use calcite_random::RandomSource;
use support::brain::PLAYER_KIND;
use support::brain_script::{Boxed, memories, one_shot, setup};
use support::sniffer::{SNIFFER_KIND, TORCHFLOWER_SEEDS, state_name};
use support::world::World;
use support::{angle, bits, offset};

const SEEDS: [i64; 6] = [3, 77, 2024, -9, 31_337, 500];
const TICKS: i32 = 3000;
const SNIFFER_HEAD_Y_ROT: i32 = 50;
const SWIM_CHANCE: f32 = 0.8;
const SNIFFER_SPEED: f64 = 0.1;
const BABY_AGE: i32 = -48000;
const PANIC_TIME: (i32, i32) = (100, 120);
const LOVE_TIME: i32 = 110;

type Activities = ActivityData<dyn calcite_ai::brain::Behavior<World>>;

fn reset(world: &mut World) {
    reset_sniffing(world);
}

fn close_enough(world: &World) -> f64 {
    tempted_close_enough(world)
}

fn core() -> Activities {
    let behaviors: Vec<Boxed> = vec![
        Box::new(Timed::new(Swim::new(SWIM_CHANCE))),
        Box::new(Timed::lasting(
            OnStart::new(AnimalPanic::new(PANIC_SPEED), reset),
            PANIC_TIME.0,
            PANIC_TIME.1,
        )),
        Box::new(Timed::lasting(
            MoveToTargetSink::default(),
            MOVE_TIME.0,
            MOVE_TIME.1,
        )),
        Box::new(Timed::new(CountDownCooldownTicks::new(
            TEMPTATION_COOLDOWN_TICKS,
        ))),
    ];
    ActivityData::ranked(Activity::Core, 0, behaviors)
}

fn idle(seed: i64) -> Activities {
    let choices: Vec<(Boxed, i32)> = vec![
        (
            one_shot(SetWalkTargetFromLookTarget::new(Fixed(IDLE_SPEED), 3)),
            2,
        ),
        (
            Box::new(Timed::lasting(Scenting, SCENTING_TIME.0, SCENTING_TIME.1)),
            1,
        ),
        (
            Box::new(Timed::lasting(Sniffing, SNIFFING_TIME.0, SNIFFING_TIME.1)),
            1,
        ),
        (
            one_shot(SetEntityLookTarget::new(Lookable::Kind(PLAYER_KIND), 6.0)),
            1,
        ),
        (one_shot(RandomStroll::stroll(IDLE_SPEED)), 1),
        (Box::new(DoNothing::new(5, 20)), 2),
    ];
    let mut choose = GateBehavior::run_one(&[], choices);
    choose.reseed(seed);
    let behaviors: Vec<(i32, Boxed)> = vec![
        (
            0,
            Box::new(Timed::lasting(
                OnStart::new(AnimalMakeLove::new(SNIFFER_KIND), reset),
                LOVE_TIME,
                LOVE_TIME,
            )),
        ),
        (
            1,
            Box::new(Timed::new(OnStart::new(
                FollowTemptation::with(Fixed(TEMPTED_SPEED), close_enough, false),
                reset,
            ))),
        ),
        (2, Box::new(Timed::lasting(LookAtTargetSink, 45, 90))),
        (
            3,
            Box::new(Timed::lasting(
                FeelingHappy,
                FEELING_HAPPY_TIME.0,
                FEELING_HAPPY_TIME.1,
            )),
        ),
        (4, Box::new(choose)),
    ];
    ActivityData::prioritized(Activity::Idle, behaviors).requiring(&IDLE_REQUIREMENTS)
}

fn sniff() -> Activities {
    let behaviors: Vec<(i32, Boxed)> = vec![(
        0,
        Box::new(Timed::lasting(Searching, SEARCHING_TIME, SEARCHING_TIME)),
    )];
    ActivityData::prioritized(Activity::Sniff, behaviors).requiring(&SNIFF_REQUIREMENTS)
}

fn dig() -> Activities {
    let behaviors: Vec<(i32, Boxed)> = vec![
        (
            0,
            Box::new(Timed::lasting(Digging, DIGGING_TIME.0, DIGGING_TIME.1)),
        ),
        (
            0,
            Box::new(Timed::lasting(
                FinishedDigging,
                FINISHED_DIGGING_TIME,
                FINISHED_DIGGING_TIME,
            )),
        ),
    ];
    ActivityData::prioritized(Activity::Dig, behaviors).requiring(&DIG_REQUIREMENTS)
}

fn install(world: &mut World) {
    let idle_seed = world.script.next_long();
    let activities = vec![core(), idle(idle_seed), sniff(), dig()];
    let sensors: Vec<Box<dyn Sensor<World>>> = vec![
        Box::new(NearestLivingEntitySensor),
        Box::new(HurtBySensor),
        Box::new(PlayerSensor),
        Box::new(TemptingSensor),
    ];
    let (brain, mind) = Brain::build_remembering::<World>(
        &[MemoryKind::SnifferExploredPositions],
        sensors,
        activities,
        Vec::new(),
        &mut world.random,
    );
    world.thinking.brain = Some(brain);
    world.thinking.mind = mind;
}

fn shape(world: &mut World) {
    world.thinking.burrow.on = true;
    world.thinking.sure_paths = true;
    world.grassy = true;
    world.body.head_y_limit = SNIFFER_HEAD_Y_ROT;
    world.body.movement_speed = SNIFFER_SPEED;
}

fn change(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(96) {
        0 => world.body.ground = script.next_int_bounded(4) != 0,
        1 => {
            let water = script.next_int_bounded(5) == 0;
            world.hunt.den.water = water;
            world.body.water = water;
            world.body.in_liquid = water;
        }
        2 => {
            let [x, _, z] = world.body.position;
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            let x = x + offset(script, 6.0);
            let z = z + offset(script, 6.0);
            pig.position = [x, 0.0, z];
        }
        3 => {
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            pig.alive = script.next_int_bounded(5) != 0;
        }
        4 => world.thinking.reaches = script.next_int_bounded(8) != 0,
        5 => world.in_love = script.next_int_bounded(6) == 0,
        6 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.hands[0] = if script.next_int_bounded(4) == 0 {
                TORCHFLOWER_SEEDS
            } else {
                0
            };
        }
        7 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let x = player.position[0] + offset(script, 4.0);
            let z = player.position[2] + offset(script, 4.0);
            player.position = [x, 0.0, z];
        }
        8 => {
            if script.next_int_bounded(6) == 0 {
                world.memories_mut().set(IS_PANICKING, true);
            } else {
                world.memories_mut().erase(MemoryKind::IsPanicking);
            }
        }
        9 => {
            if script.next_int_bounded(3) == 0 {
                world.memories_mut().erase(MemoryKind::WalkTarget);
            }
        }
        10 => {
            world.age = if script.next_int_bounded(5) == 0 {
                BABY_AGE
            } else {
                0
            }
        }
        11 => {
            let [x, y, z] = world.body.position;
            let x = x + offset(script, 2.0);
            let z = z + offset(script, 2.0);
            world.body.position = [x, y, z];
        }
        12 => {
            if script.next_int_bounded(4) == 0 {
                world.memories_mut().erase(MemoryKind::SniffCooldown);
            }
        }
        13 => {
            let turned = angle(script);
            calcite_ai::Controlled::set_y_rot(&mut world.body, turned);
        }
        14 if script.next_int_bounded(5) == 0 => world
            .memories_mut()
            .erase(MemoryKind::SnifferExploredPositions),
        _ => {}
    }
    world.glimpses = world
        .players
        .iter()
        .map(support::world::Player::glimpse)
        .collect();
}

fn operation_name(operation: calcite_ai::Operation) -> &'static str {
    match operation {
        calcite_ai::Operation::Wait => "WAIT",
        calcite_ai::Operation::MoveTo => "MOVE_TO",
        calcite_ai::Operation::Strafe => "STRAFE",
        calcite_ai::Operation::Jumping => "JUMPING",
    }
}

fn block([x, y, z]: [i32; 3]) -> String {
    format!("{x},{y},{z}")
}

fn sniffed(world: &World) -> String {
    let memories = world.memories();
    let flag = |value: Option<bool>| value.map_or("-".to_owned(), |value| value.to_string());
    let cooldown = if memories.has(SNIFF_COOLDOWN.kind) {
        memories.time_until_expiry(MemoryKind::SniffCooldown)
    } else {
        -1
    };
    let explored =
        memories
            .get(SNIFFER_EXPLORED_POSITIONS)
            .map_or(String::new(), |Positions(known)| {
                known
                    .iter()
                    .map(|pos| block(pos.pos))
                    .collect::<Vec<_>>()
                    .join(";")
            });
    format!(
        " pos={} op={} sniff={} ground={} love={} state={} digging={} target={} happy={} sniffcool={cooldown} explored={explored} active={}",
        world.body.position.map(support::world::bits64).join(","),
        operation_name(world.controls.movement.operation()),
        calcite_ai::brain::mobs::sniffer::can_sniff(world),
        world.body.ground,
        world.in_love,
        state_name(world.thinking.burrow.state),
        flag(memories.get_copy(SNIFFER_DIGGING)),
        memories
            .get_copy(SNIFFER_SNIFFING_TARGET)
            .map_or("-".to_owned(), block),
        flag(memories.get_copy(SNIFFER_HAPPY)),
        world
            .mind()
            .active_non_core_activity()
            .map_or("-", |activity| activity.name()),
    )
}

fn ours(seed: i64) -> Vec<String> {
    let mut world = setup(seed);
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
            sniffed(&world),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn sniffer_brain_matches_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/SnifferParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
    let features = [
        "transition SCENTING",
        "transition SNIFFING",
        "transition SEARCHING",
        "transition DIGGING",
        "transition RISING",
        "transition FEELING_HAPPY",
        " active=dig",
        " active=sniff",
    ];
    let missing: Vec<&str> = features
        .into_iter()
        .filter(|feature| !ours.iter().any(|line| line.contains(feature)))
        .collect();
    assert!(missing.is_empty(), "no line shows {missing:?}");
    assert!(
        ours.iter()
            .any(|line| line.contains("explored=") && !line.contains("explored= ")),
        "no line shows an explored position"
    );
}
