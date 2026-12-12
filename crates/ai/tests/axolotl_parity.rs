use crate::support;

use calcite_ai::brain::behaviors::{
    AnimalMakeLove, BabyFollowAdult, CountDownCooldownTicks, EraseMemoryIf, FollowTemptation,
    LookAtTargetSink, Lookable, MeleeAttack, MoveToTargetSink, RandomStroll,
    SetEntityLookTargetSometimes, SetWalkTargetFromAttackTargetIfTargetOutOfReach,
    SetWalkTargetFromLookTarget, StartAttacking, StopAttackingIfTargetInvalid, SwimStroll,
    TriggerIf, TryFindLiquid, is_breeding,
};
use calcite_ai::brain::keys::{
    BREED_TARGET, HAS_HUNTING_COOLDOWN, HURT_BY_ENTITY, NEAREST_ATTACKABLE, PLAY_DEAD_TICKS,
    TEMPTATION_COOLDOWN_TICKS,
};
use calcite_ai::brain::mobs::axolotl::{
    ADULT_FOLLOW_RANGE, AxolotlAttackablesSensor, FIGHT_ERASED, FIGHT_REQUIREMENTS,
    FIND_LIQUID_RANGE, LOVE_CLOSE_ENOUGH, LOVE_SPEED, MELEE_COOLDOWN, ON_LAND_SPEED,
    PLAY_DEAD_ERASED, PLAY_DEAD_REQUIREMENTS, PLAY_DEAD_TIME, PlayDead, TRIES_TO_FIND,
    ValidatePlayDead, can_set_walk_target_from_look_target, nearest_valid_attack_target,
    on_stop_attacking, speed, speed_chasing, speed_following_adult,
};
use calcite_ai::brain::sensors::{
    AdultSensor, HurtBySensor, NearestLivingEntitySensor, TemptingSensor,
};
use calcite_ai::brain::{
    Activity, ActivityData, Brain, BrainView, EntityRef, Fixed, GateBehavior, MemoryKind,
    MemoryStatus, OrderPolicy, RunningPolicy, Sensor, Timed,
};
use calcite_ai::{
    BodyRotationControl, Controlled, Goal, LookStyle, MoveStyle, Selectors, SmoothSwimming,
    server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::RandomSource;
use support::axolotl::{AXOLOTL_KIND, TROPICAL_FISH_BUCKET};
use support::brain::PLAYER_KIND;
use support::brain_script::{Boxed, memories, one_shot, setup};
use support::frog::SLIME_KIND;
use support::world::World;
use support::{bits, offset};

const SEEDS: [i64; 6] = [3, 77, 2024, -9, 31_337, 500];
const TICKS: i32 = 1500;
const WALK_ABSENT: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::WalkTarget, MemoryStatus::ValueAbsent)];
const AXOLOTL_HEAD_ROT: i32 = 1;
const MAX_Y_ROT_FROM_CENTER: i32 = 20;
const SHORT_PLAY_DEAD: i32 = 3;
const BABY_AGE: i32 = -24000;

type Activities = ActivityData<dyn calcite_ai::brain::Behavior<World>>;

fn on_ground(world: &World) -> bool {
    world.body.on_ground()
}

fn in_water(world: &World) -> bool {
    world.body.in_water()
}

fn core() -> Activities {
    let behaviors: Vec<Boxed> = vec![
        Box::new(Timed::lasting(LookAtTargetSink, 45, 90)),
        Box::new(Timed::lasting(MoveToTargetSink::default(), 150, 250)),
        one_shot(ValidatePlayDead),
        Box::new(Timed::new(CountDownCooldownTicks::new(
            TEMPTATION_COOLDOWN_TICKS,
        ))),
    ];
    ActivityData::ranked(Activity::Core, 0, behaviors)
}

fn idle(follow_seed: i64, stroll_seed: i64) -> Activities {
    let follow: Vec<(Boxed, i32)> = vec![
        (
            Box::new(Timed::new(FollowTemptation::new(speed::<World>))),
            1,
        ),
        (
            one_shot(BabyFollowAdult::new(
                ADULT_FOLLOW_RANGE,
                speed_following_adult::<World>,
            )),
            1,
        ),
    ];
    let mut follow = GateBehavior::run_one(&[], follow);
    follow.reseed(follow_seed);
    let strolls: Vec<(Boxed, i32)> = vec![
        (one_shot(SwimStroll::new(0.5)), 2),
        (
            one_shot(RandomStroll::stroll_on_land(ON_LAND_SPEED, false)),
            2,
        ),
        (
            one_shot(SetWalkTargetFromLookTarget::when(
                can_set_walk_target_from_look_target::<World>,
                speed::<World>,
                3,
            )),
            3,
        ),
        (one_shot(TriggerIf::new(in_water)), 5),
        (one_shot(TriggerIf::new(on_ground)), 5),
    ];
    let mut strolls = GateBehavior::new(
        &WALK_ABSENT,
        &[],
        OrderPolicy::Ordered,
        RunningPolicy::TryAll,
        strolls,
    );
    strolls.reseed(stroll_seed);
    let behaviors: Vec<(i32, Boxed)> = vec![
        (
            0,
            one_shot(SetEntityLookTargetSometimes::new(
                Lookable::Kind(PLAYER_KIND),
                6.0,
                (30, 60),
            )),
        ),
        (
            1,
            Box::new(Timed::lasting(
                AnimalMakeLove::with(AXOLOTL_KIND, LOVE_SPEED, LOVE_CLOSE_ENOUGH),
                110,
                110,
            )),
        ),
        (2, Box::new(follow)),
        (
            3,
            one_shot(StartAttacking::new(nearest_valid_attack_target::<World>)),
        ),
        (
            3,
            one_shot(TryFindLiquid::new(
                FIND_LIQUID_RANGE,
                ON_LAND_SPEED,
                TRIES_TO_FIND,
            )),
        ),
        (4, Box::new(strolls)),
    ];
    ActivityData::prioritized(Activity::Idle, behaviors)
}

fn fight() -> Activities {
    let behaviors: Vec<Boxed> = vec![
        one_shot(StopAttackingIfTargetInvalid::with(
            Fixed(false),
            on_stop_attacking::<World>,
            true,
        )),
        one_shot(SetWalkTargetFromAttackTargetIfTargetOutOfReach::new(
            speed_chasing::<World>,
        )),
        one_shot(MeleeAttack::new(MELEE_COOLDOWN)),
        one_shot(EraseMemoryIf::new(
            is_breeding::<World>,
            MemoryKind::AttackTarget,
        )),
    ];
    ActivityData::ranked(Activity::Fight, 0, behaviors)
        .requiring(&FIGHT_REQUIREMENTS)
        .erasing(&FIGHT_ERASED)
}

fn play_dead() -> Activities {
    let behaviors: Vec<(i32, Boxed)> = vec![
        (
            0,
            Box::new(Timed::lasting(PlayDead, PLAY_DEAD_TIME, PLAY_DEAD_TIME)),
        ),
        (
            1,
            one_shot(EraseMemoryIf::new(
                is_breeding::<World>,
                MemoryKind::PlayDeadTicks,
            )),
        ),
    ];
    ActivityData::prioritized(Activity::PlayDead, behaviors)
        .requiring(&PLAY_DEAD_REQUIREMENTS)
        .erasing(&PLAY_DEAD_ERASED)
}

fn install(world: &mut World) {
    let follow_seed = world.script.next_long();
    let stroll_seed = world.script.next_long();
    let activities = vec![core(), idle(follow_seed, stroll_seed), fight(), play_dead()];
    let sensors: Vec<Box<dyn Sensor<World>>> = vec![
        Box::new(NearestLivingEntitySensor),
        Box::new(AdultSensor),
        Box::new(HurtBySensor),
        Box::new(AxolotlAttackablesSensor),
        Box::new(TemptingSensor),
    ];
    let (brain, mind) = Brain::build::<World>(sensors, activities, Vec::new(), &mut world.random);
    world.thinking.brain = Some(brain);
    world.thinking.mind = mind;
}

fn shape(world: &mut World) {
    world.thinking.pond.on = true;
    world.thinking.tank.on = true;
    world.body.head_x_limit = AXOLOTL_HEAD_ROT;
    world.body.head_y_limit = AXOLOTL_HEAD_ROT;
    world.controls.look.style = LookStyle::SmoothSwimming {
        max_y_rot_from_center: MAX_Y_ROT_FROM_CENTER,
    };
    world.controls.movement.style = MoveStyle::SmoothSwimming(SmoothSwimming {
        max_turn_x: 85,
        max_turn_y: 10,
        in_water_speed_modifier: 0.1,
        outside_water_speed_modifier: 0.5,
        apply_gravity: false,
    });
    world.hunt.kinds.insert(10, SLIME_KIND);
    world.hunt.kinds.insert(12, AXOLOTL_KIND);
}

fn change(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(18) {
        0 => world.body.ground = script.next_int_bounded(3) != 0,
        1 => {
            let water = script.next_int_bounded(3) != 0;
            world.hunt.den.water = water;
            world.body.water = water;
            world.body.position[1] = if water { -1.0 } else { 0.0 };
        }
        2 => {
            if script.next_int_bounded(3) == 0 {
                let pig = world.pigs[script.next_int_bounded(3) as usize].id;
                let ticks = if script.next_int_bounded(3) == 0 {
                    SHORT_PLAY_DEAD
                } else {
                    PLAY_DEAD_TIME
                };
                world.memories_mut().set(HURT_BY_ENTITY, EntityRef(pig));
                world.memories_mut().set(PLAY_DEAD_TICKS, ticks);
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
            let pig = world.pigs[script.next_int_bounded(3) as usize].id;
            if script.next_int_bounded(3) != 0 {
                world.thinking.tank.water.insert(pig);
            } else {
                world.thinking.tank.water.remove(&pig);
            }
        }
        8 => world.in_love = script.next_int_bounded(5) == 0,
        9 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.hands[0] = if script.next_int_bounded(4) == 0 {
                TROPICAL_FISH_BUCKET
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
            if script.next_int_bounded(3) == 0 {
                world.memories_mut().erase(MemoryKind::HasHuntingCooldown);
            }
        }
        12 => world.memories_mut().erase(MemoryKind::WalkTarget),
        13 => {
            world.age = if script.next_int_bounded(3) == 0 {
                BABY_AGE
            } else {
                0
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
        16 => {
            if script.next_int_bounded(4) == 0 {
                let pig = world.pigs[script.next_int_bounded(3) as usize].id;
                world.memories_mut().set(BREED_TARGET, EntityRef(pig));
            } else {
                world.memories_mut().erase(MemoryKind::BreedTarget);
            }
        }
        _ => {}
    }
    world.glimpses = world
        .players
        .iter()
        .map(support::world::Player::glimpse)
        .collect();
}

fn axolotled(world: &World) -> String {
    let memories = world.memories();
    let hunting = memories.has(HAS_HUNTING_COOLDOWN.kind);
    let expiry = if hunting {
        memories.time_until_expiry(MemoryKind::HasHuntingCooldown)
    } else {
        -1
    };
    format!(
        " dead={} hurtby={} hunting={hunting}/{expiry} attackable={} active={} playing={}",
        memories
            .get_copy(PLAY_DEAD_TICKS)
            .map_or("-".to_owned(), |ticks| ticks.to_string()),
        support::brain_script::single(memories.get_copy(HURT_BY_ENTITY)),
        support::brain_script::single(memories.get_copy(NEAREST_ATTACKABLE)),
        world
            .mind()
            .active_non_core_activity()
            .map_or("-", |activity| activity.name()),
        world.thinking.tank.playing_dead,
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
            axolotled(&world),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn axolotl_brain_matches_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/AxolotlParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
    let features = [
        "playingDead true",
        "playingDead false",
        "effect minecraft:regeneration 200 0",
        "hurt ",
        " active=fight",
        " active=play_dead",
        "hunting=true",
        " attackable=1",
        " adult=12",
    ];
    let missing: Vec<&str> = features
        .into_iter()
        .filter(|feature| !ours.iter().any(|line| line.contains(feature)))
        .collect();
    assert!(missing.is_empty(), "no line shows {missing:?}");
}
