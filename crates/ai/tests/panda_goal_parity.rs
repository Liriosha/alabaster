use crate::support;

use std::collections::{HashMap, HashSet};

use calcite_ai::{
    BodyRotationControl, CombatView, Controlled, Controls, FloatGoal, FollowParentGoal, Goal,
    PandaAttackGoal, PandaAvoidGoal, PandaBreedGoal, PandaHurtByTargetGoal, PandaLieOnBackGoal,
    PandaLookAtPlayerGoal, PandaPanicGoal, PandaRollGoal, PandaSitGoal, PandaSneezeGoal,
    RandomLookAroundGoal, RandomStrollGoal, Selectors, Sensing, TemptGoal, Threats, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::items::Item;
use support::snow::Monster;
use support::world::{Hunt, Pig, Player, World, bits64};
use support::{STICK, TestMob, angle, bits, offset, pitch};

const SEEDS: [i64; 4] = [8, 61, 2203, -415];
const TICKS: i32 = 4000;
const LABELS: [&str; 15] = [
    "float",
    "panic",
    "breed",
    "attack",
    "tempt",
    "avoidPlayer",
    "avoidMonster",
    "sit",
    "lieOnBack",
    "sneeze",
    "lookAtPlayer",
    "lookAround",
    "roll",
    "followParent",
    "stroll",
];
const TARGETS: [&str; 1] = ["hurtBy"];
const BAMBOO: u32 = 5;
const FOLLOW_RANGE: f64 = 16.0;
const BABY_AGE: i32 = -24000;
const ATTACK_SPEED: f64 = 1.2000000476837158;
const ITEM: i32 = 40;
const PANDA_ON_BACK: u8 = calcite_ai::PANDA_ON_BACK;

type Goals = Selectors<dyn Goal<World>>;

fn held(kind: i32) -> u32 {
    match kind {
        0 => 0,
        1 => BAMBOO,
        _ => STICK,
    }
}

fn change(world: &mut World) {
    let own = world.body.position;
    let script = &mut world.script;
    match script.next_int_bounded(32) {
        0 => world.panic = script.next_int_bounded(6) == 0,
        1 => world.floating = script.next_int_bounded(8) == 0,
        2 => world.in_love = script.next_int_bounded(4) == 0,
        3 => {
            let other = &mut world.pigs[script.next_int_bounded(3) as usize];
            other.in_love = script.next_boolean();
        }
        4 => {
            world.hunt.last_hurt_by = match script.next_int_bounded(3) {
                0 => {
                    let culprit = match script.next_int_bounded(4) as usize {
                        index @ (0 | 1) => world.players[index].id,
                        index => world.hunt.monsters[index - 2].id,
                    };
                    Some((culprit, world.tick_count))
                }
                _ => None,
            };
        }
        5 => {
            let other = &mut world.pigs[script.next_int_bounded(3) as usize];
            other.alive = script.next_int_bounded(5) != 0;
        }
        6 | 7 => {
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
                held(script.next_int_bounded(3)),
                held(script.next_int_bounded(3)),
            ];
        }
        9 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.spectator = script.next_int_bounded(6) == 0;
        }
        10 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.creative = script.next_int_bounded(5) == 0;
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
        13 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.visibility = if script.next_boolean() { 1.0 } else { 0.3 };
        }
        14 => world.hunt.peaceful = script.next_int_bounded(8) == 0,
        15 => {
            let monster = &mut world.hunt.monsters[script.next_int_bounded(2) as usize];
            let (base, spread) = if script.next_int_bounded(3) == 0 {
                (own, 10.0)
            } else {
                (monster.position, 2.0)
            };
            let x = base[0] + offset(script, spread);
            let z = base[2] + offset(script, spread);
            monster.position = [x, 0.0, z];
        }
        16 => world.no_action_time = 0,
        17 => {
            let monster = &mut world.hunt.monsters[script.next_int_bounded(2) as usize];
            monster.alive = script.next_int_bounded(4) != 0;
        }
        18 => world.hunt.grove.thunder = script.next_int_bounded(6) == 0,
        19 => world.hunt.grove.gene = script.next_int_bounded(7) as usize,
        20 => world.hunt.grove.holding = script.next_int_bounded(3) == 0,
        21 => {
            world.hunt.grove.item_ready = script.next_int_bounded(3) != 0;
            let x = own[0] + offset(script, 10.0);
            let z = own[2] + offset(script, 10.0);
            world.hunt.loot.items[0].position = [x, 0.0, z];
        }
        22 => world.hunt.grove.eating = script.next_int_bounded(4) == 0,
        23 => {
            if world.hunt.target.is_some() {
                world.hunt.grove.got_bamboo = true;
            }
        }
        24 => world.hunt.grove.flags &= !PANDA_ON_BACK,
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.ground = true;
    body.only_stone = true;
    body.movement_speed = 0.15;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let age = if script.next_int_bounded(3) == 0 {
        BABY_AGE
    } else {
        0
    };
    let gene = script.next_int_bounded(7) as usize;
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
    let monsters = (0..2)
        .map(|index| {
            let x = offset(&mut script, 20.0);
            let z = offset(&mut script, 20.0);
            Monster::zombie(30 + index, [x, 0.0, z])
        })
        .collect();
    let item_x = offset(&mut script, 10.0);
    let item_z = offset(&mut script, 10.0);
    let mut world = World {
        id: 7,
        tick_count: 0,
        no_action_time: 0,
        body,
        controls: Controls::default(),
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
        home: None,
        grassy: false,
        eaten: HashSet::new(),
        hops: Default::default(),
        garden: false,
        placed: HashMap::new(),
        lava: false,
        in_lava: false,
        hunt: Hunt::default(),
        thinking: Default::default(),
    };
    world.hunt.follow_range = Some(FOLLOW_RANGE);
    world.hunt.monsters = monsters;
    world.hunt.loot.items.push(Item {
        id: ITEM,
        position: [item_x, 0.0, item_z],
    });
    world.hunt.grove.on = true;
    world.hunt.grove.gene = gene;
    world
}

fn selectors() -> Goals {
    let mut selectors: Goals = Selectors::default();
    let goals = &mut selectors.goals;
    goals.add_goal(0, Box::new(FloatGoal::new()));
    goals.add_goal(2, Box::new(PandaPanicGoal::new(2.0)));
    goals.add_goal(2, Box::new(PandaBreedGoal::new(1.0)));
    goals.add_goal(3, Box::new(PandaAttackGoal::new(ATTACK_SPEED, true)));
    goals.add_goal(
        4,
        Box::new(TemptGoal::new(1.0, Box::new(|item| item == BAMBOO), false)),
    );
    goals.add_goal(
        6,
        Box::new(PandaAvoidGoal::new(Threats::Players, 8.0, 2.0, 2.0)),
    );
    goals.add_goal(
        6,
        Box::new(PandaAvoidGoal::new(Threats::Monsters, 4.0, 2.0, 2.0)),
    );
    goals.add_goal(7, Box::new(PandaSitGoal::default()));
    goals.add_goal(8, Box::new(PandaLieOnBackGoal::default()));
    goals.add_goal(8, Box::new(PandaSneezeGoal));
    goals.add_goal(9, Box::new(PandaLookAtPlayerGoal::new(6.0)));
    goals.add_goal(10, Box::new(RandomLookAroundGoal::default()));
    goals.add_goal(12, Box::new(PandaRollGoal));
    goals.add_goal(13, Box::new(FollowParentGoal::new(1.25)));
    goals.add_goal(14, Box::new(RandomStrollGoal::water_avoiding(1.0)));
    selectors
        .targets
        .add_goal(1, Box::new(PandaHurtByTargetGoal::alerting_others()));
    selectors
}

fn ours(seed: i64) -> Vec<String> {
    let mut world = setup(seed);
    let mut selectors = selectors();
    let mut body = BodyRotationControl::default();
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut world);
        world.hunt.game_time += 1;
        world.tick_count += 1;
        world.body.old = world.body.position;
        server_ai_step(&mut selectors, &mut world);
        world.panda_after();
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
        let grove = &world.hunt.grove;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} | {}",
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
            grove.flags,
            grove.unhappy,
            grove.sneeze,
            grove.roll,
            grove.eating,
            grove.holding,
            world.target().unwrap_or(-1),
            grove.look_at.unwrap_or(-1),
            running.join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn panda_goals_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/PandaGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
