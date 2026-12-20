use crate::support;

use std::collections::{HashMap, HashSet};

use calcite_ai::{
    AvoiderView, BodyRotationControl, BreedGoal, ClimbOnTopOfPowderSnowGoal, CombatView,
    Controlled, Controls, FloatGoal, Goal, Home, HopperAvoidGoal, HopperPanicGoal, Hops,
    HurtByTargetGoal, LookAtPlayerGoal, MeleeAttackGoal, MoveStyle, NearestAttackableTargetGoal,
    Prey, RaidGardenGoal, RandomStrollGoal, Selectors, Sensing, TemptGoal, Threats, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::world::{Pig, Player, World, bits64};
use support::{CARROT, TestMob, angle, bits, item, offset, pitch};

const SEEDS: [i64; 4] = [9, 77, 2031, -654];
const TICKS: i32 = 2500;
const LABELS: [&str; 12] = [
    "float",
    "climb",
    "panic",
    "breed",
    "tempt",
    "avoidPlayer",
    "avoidWolf",
    "avoidMonster",
    "raid",
    "stroll",
    "lookAtPlayer",
    "melee",
];
const TARGETS: [&str; 3] = ["hurtBy", "player", "wolf"];
const WOLVES: &[&str] = &["minecraft:wolf"];
const FOLLOW_RANGE: f64 = 16.0;
const ATTACK_SPEED: f64 = 1.4;
const BABY_AGE: i32 = -24000;

type Goals = Selectors<dyn Goal<World>>;

fn change(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(20) {
        0 => world.panic = script.next_int_bounded(6) == 0,
        2 => world.floating = script.next_int_bounded(6) == 0,
        3 => world.in_love = script.next_int_bounded(4) == 0,
        4 => {
            let other = &mut world.pigs[script.next_int_bounded(3) as usize];
            other.in_love = script.next_boolean();
        }
        5 => {
            let culprit = world.players[script.next_int_bounded(2) as usize].id;
            world.hunt.last_hurt_by = Some((culprit, world.tick_count));
        }
        6 => {
            let other = &mut world.pigs[script.next_int_bounded(3) as usize];
            other.alive = script.next_int_bounded(5) != 0;
        }
        7 | 13 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let x = player.position[0] + offset(script, 4.0);
            let z = player.position[2] + offset(script, 4.0);
            player.position = [x, 0.0, z];
            player.rotation[0] += (script.next_float() - 0.5) * 20.0;
            player.rotation[1] = pitch(player.rotation[1] + (script.next_float() - 0.5) * 20.0);
        }
        8 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.hands = [
                item(script.next_int_bounded(4)),
                item(script.next_int_bounded(4)),
            ];
        }
        9 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.spectator = script.next_int_bounded(4) == 0;
        }
        10 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.creative = script.next_int_bounded(3) == 0;
        }
        11 => {
            world.age = if script.next_int_bounded(3) == 0 {
                BABY_AGE
            } else {
                0
            }
        }
        12 => {
            let other = &mut world.pigs[script.next_int_bounded(3) as usize];
            let x = other.position[0] + offset(script, 3.0);
            let z = other.position[2] + offset(script, 3.0);
            other.position = [x, 0.0, z];
        }
        14 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.visibility = if script.next_boolean() { 1.0 } else { 0.3 };
        }
        15 => world.hunt.peaceful = script.next_int_bounded(8) == 0,
        16 => world.hunt.universal_anger = script.next_int_bounded(4) == 0,
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.ground = true;
    body.only_stone = true;
    body.garden = true;
    body.movement_speed = 0.3;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let age = if script.next_int_bounded(3) == 0 {
        BABY_AGE
    } else {
        0
    };
    let home = (script.next_int_bounded(4) == 0).then(|| {
        let x = script.next_int_bounded(5) - 2;
        let z = script.next_int_bounded(5) - 2;
        Home {
            center: [x, 0, z],
            radius: 3 + script.next_int_bounded(5),
        }
    });
    let pigs = (0..3)
        .map(|index| {
            let x = offset(&mut script, 12.0);
            let z = offset(&mut script, 12.0);
            Pig {
                id: 10 + index,
                position: [x, 0.0, z],
                age: if index == 1 { -100 } else { 0 },
                in_love: false,
                alive: true,
                panicking: false,
            }
        })
        .collect();
    let players = (0..2)
        .map(|index| {
            let x = offset(&mut script, 20.0);
            let z = offset(&mut script, 20.0);
            let y_rot = angle(&mut script);
            let x_rot = pitch((script.next_float() - 0.5) * 180.0);
            Player {
                id: 20 + index,
                position: [x, 0.0, z],
                rotation: [y_rot, x_rot],
                spectator: false,
                alive: true,
                visibility: 1.0,
                hands: [0, 0],
                creative: false,
            }
        })
        .collect();
    let mut controls = Controls::default();
    controls.movement.style = MoveStyle::Hopping {
        next_jump_speed: 0.0,
        in_water: false,
    };
    let mut world = World {
        id: 7,
        tick_count: 0,
        no_action_time: 0,
        body,
        controls,
        sensing: Sensing::default(),
        random: LegacyRandom::new(seed + 1),
        script,
        players,
        glimpses: Vec::new(),
        pigs,
        navigating: false,
        target: [0.0; 3],
        speed: 0.0,
        events: Vec::new(),
        panic: false,
        fire: false,
        floating: false,
        in_love: false,
        age,
        home,
        grassy: false,
        eaten: HashSet::new(),
        hops: Hops::default(),
        garden: true,
        placed: HashMap::new(),
        lava: false,
        in_lava: false,
        hunt: support::world::Hunt::default(),
        thinking: Default::default(),
    };
    world.hops.evil = true;
    world.hunt.follow_range = Some(FOLLOW_RANGE);
    world
}

fn selectors() -> Goals {
    let mut selectors: Goals = Selectors::default();
    let goals = &mut selectors.goals;
    goals.add_goal(1, Box::new(FloatGoal::new()));
    goals.add_goal(1, Box::new(ClimbOnTopOfPowderSnowGoal));
    goals.add_goal(1, Box::new(HopperPanicGoal::new(2.2)));
    goals.add_goal(2, Box::new(BreedGoal::new(0.8)));
    goals.add_goal(
        3,
        Box::new(TemptGoal::new(1.0, Box::new(|item| item == CARROT), false)),
    );
    goals.add_goal(
        4,
        Box::new(HopperAvoidGoal::new(Threats::Players, 8.0, 2.2, 2.2)),
    );
    goals.add_goal(
        4,
        Box::new(HopperAvoidGoal::new(Threats::Wolves, 10.0, 2.2, 2.2)),
    );
    goals.add_goal(
        4,
        Box::new(HopperAvoidGoal::new(Threats::Monsters, 4.0, 2.2, 2.2)),
    );
    goals.add_goal(5, Box::new(RaidGardenGoal::default()));
    goals.add_goal(6, Box::new(RandomStrollGoal::water_avoiding(0.6)));
    let look: Box<dyn Goal<World>> = Box::new(LookAtPlayerGoal::new(10.0));
    goals.add_goal(11, look);
    goals.add_goal(4, Box::new(MeleeAttackGoal::new(ATTACK_SPEED, true)));
    let targets = &mut selectors.targets;
    targets.add_goal(1, Box::new(HurtByTargetGoal::alerting_others(&[])));
    targets.add_goal(
        2,
        Box::new(NearestAttackableTargetGoal::new(Prey::Players, true)),
    );
    targets.add_goal(
        2,
        Box::new(NearestAttackableTargetGoal::new(Prey::Kinds(WOLVES), true)),
    );
    selectors
}

fn ours(seed: i64) -> Vec<String> {
    let mut world = setup(seed);
    let mut selectors = selectors();
    world.set_navigation_speed(0.0);
    let wanted = world.controls.movement.wanted();
    world.controls.movement.set_wanted_position(wanted, 0.0);
    world.events.clear();
    let mut body = BodyRotationControl::default();
    let mut airborne = 0;
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut world);
        world.hunt.game_time += 1;
        world.tick_count += 1;
        world.body.old = world.body.position;
        server_ai_step(&mut selectors, &mut world);
        if world.body.zza != 0.0 {
            let [mut x, y, mut z] = world.body.position;
            if world.navigating {
                x += (world.target[0] - x) * 0.25;
                z += (world.target[2] - z) * 0.25;
            }
            let x = x + offset(&mut world.script, 0.3);
            let z = z + offset(&mut world.script, 0.3);
            world.body.position = [x, y, z];
        }
        if airborne > 0 {
            airborne -= 1;
            world.body.ground = airborne == 0;
        } else if world.body.jumping && world.script.next_int_bounded(3) != 0 {
            airborne = 1 + world.script.next_int_bounded(6);
            world.body.ground = false;
        }
        if world.hops.count_jump() {
            world.body.jumping = false;
        }
        body.tick(&mut world.body);
        let goals = (0..selectors.goals.len())
            .filter(|&index| selectors.goals.is_running(index))
            .map(|index| LABELS[index]);
        let targets = (0..selectors.targets.len())
            .filter(|&index| selectors.targets.is_running(index))
            .map(|index| TARGETS[index]);
        let running: Vec<&str> = goals.chain(targets).collect();
        let mob = &world.body;
        let movement = &world.controls.movement;
        let hops = &world.hops;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} | {}",
            bits(mob.y_rot),
            bits(mob.x_rot),
            bits(mob.y_head_rot),
            bits(mob.y_body_rot),
            bits(mob.speed),
            bits(mob.zza),
            bits(mob.xxa),
            mob.jumping,
            world.no_action_time,
            bits64(movement.speed_modifier()),
            movement.has_wanted(),
            hops.jump_ticks,
            hops.jump_duration,
            hops.jump_delay_ticks,
            hops.more_carrot_ticks,
            hops.was_on_ground,
            hops.can_jump,
            world.target().unwrap_or(-1),
            running.join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn killer_bunny_goals_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/KillerBunnyGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
