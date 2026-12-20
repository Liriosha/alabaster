use crate::support;

use std::collections::{HashMap, HashSet};

use calcite_ai::{
    BodyRotationControl, ClimbOnTopOfPowderSnowGoal, CombatView, Combatant, Controlled, Controls,
    DefendTrustedTargetGoal, FaceplantGoal, FoxAvoidGoal, FoxBreedGoal, FoxEatBerriesGoal,
    FoxFloatGoal, FoxFollowParentGoal, FoxLookAtPlayerGoal, FoxMeleeAttackGoal, FoxPanicGoal,
    FoxPounceGoal, FoxSearchForItemsGoal, FoxStrollThroughVillageGoal, Goal, LeapAtTargetGoal,
    NearestAttackableTargetGoal, PerchAndSearchGoal, Prey, RandomStrollGoal, SeekShelterGoal,
    Selectors, Sensing, SleepGoal, StalkPreyGoal, Threats, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::fox::{CHICKEN, REST};
use support::items::Item;
use support::snow::Monster;
use support::world::{Hunt, Pig, Player, World, bits64};
use support::{TestMob, angle, bits, offset, pitch};

const SEEDS: [i64; 4] = [3, 58, 2114, -907];
const TICKS: i32 = 4000;
const LABELS: [&str; 21] = [
    "float",
    "climb",
    "faceplant",
    "panic",
    "breed",
    "avoidPlayer",
    "avoidWolf",
    "avoidBear",
    "stalk",
    "pounce",
    "shelter",
    "melee",
    "sleep",
    "followParent",
    "village",
    "berries",
    "leap",
    "stroll",
    "items",
    "lookAtPlayer",
    "perch",
];
const TARGETS: [&str; 4] = ["defend", "land", "turtle", "fish"];
const PREY: &[&str] = &[CHICKEN, "minecraft:rabbit"];
const TURTLES: &[&str] = &["minecraft:turtle"];
const FOLLOW_RANGE: f64 = 32.0;
const WALK_SHIFT: f32 = 3.0;
const BABY_AGE: i32 = -24000;
const MELEE_SPEED: f64 = 1.2000000476837158;
const JUMP: f64 = 0.42;
const GRAVITY: f64 = 0.08;
const AIR_DRAG: f64 = 0.98;
const DRAG: f64 = 0.91;
const ITEM: i32 = 40;
const TRUSTED: i32 = 20;

type Goals = Selectors<dyn Goal<World>>;

fn baby_on_land(target: &Combatant) -> bool {
    target.baby && !target.in_water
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
                0 => Some((
                    world.players[script.next_int_bounded(2) as usize].id,
                    world.tick_count,
                )),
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
            player.spectator = script.next_int_bounded(6) == 0;
        }
        9 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.creative = script.next_int_bounded(5) == 0;
        }
        10 => {
            world.age = if script.next_int_bounded(3) == 0 {
                BABY_AGE
            } else {
                0
            }
        }
        11 => {
            let other = &mut world.pigs[script.next_int_bounded(3) as usize];
            let x = other.position[0] + offset(script, 3.0);
            let z = other.position[2] + offset(script, 3.0);
            other.position = [x, 0.0, z];
        }
        12 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.visibility = if script.next_boolean() { 1.0 } else { 0.3 };
        }
        13 => world.hunt.peaceful = script.next_int_bounded(8) == 0,
        14 | 15 => {
            let hen = &mut world.hunt.monsters[script.next_int_bounded(2) as usize];
            let (base, spread) = if script.next_int_bounded(4) == 0 {
                (own, 24.0)
            } else {
                (hen.position, 2.0)
            };
            let x = base[0] + offset(script, spread);
            let z = base[2] + offset(script, spread);
            hen.position = [x, 0.0, z];
        }
        17 => {
            let hen = &mut world.hunt.monsters[script.next_int_bounded(2) as usize];
            hen.alive = script.next_int_bounded(3) == 0;
        }
        18 => world.hunt.skulk.thunder = script.next_int_bounded(10) == 0,
        19 => world.hunt.dark = script.next_int_bounded(3) == 0,
        20 => world.hunt.skulk.mouth_full = script.next_int_bounded(3) == 0,
        21 => {
            world.hunt.skulk.item_ready = script.next_int_bounded(3) != 0;
            let x = own[0] + offset(script, 12.0);
            let z = own[2] + offset(script, 12.0);
            world.hunt.loot.items[0].position = [x, 0.0, z];
        }
        22 => world.hunt.skulk.picked.clear(),
        23 => {
            let player = world.players[script.next_int_bounded(2) as usize].id;
            if script.next_int_bounded(3) == 0 {
                world.hunt.skulk.discrete.insert(player);
            } else {
                world.hunt.skulk.discrete.remove(&player);
            }
        }
        24 => {
            let culprit = match script.next_int_bounded(3) {
                0 => world.hunt.monsters[0].id,
                1 => world.hunt.monsters[1].id,
                _ => world.players[1].id,
            };
            let hurt = script.next_boolean();
            world.hunt.skulk.trusted_hurt_by = Some((culprit, world.hunt.game_time as i32));
            if hurt {
                world.hunt.skulk.hurters.insert(culprit);
            }
        }
        25 => {
            let x = script.next_int_bounded(5) - 2;
            let z = script.next_int_bounded(5) - 2;
            world.hunt.town.centers[0] = [x, 0, z];
        }
        16 => world.no_action_time = 0,
        26 => world.hunt.skulk.trusted = (script.next_int_bounded(4) != 0).then_some(TRUSTED),
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.ground = true;
    body.only_stone = true;
    body.movement_speed = 0.3;
    body.delta = [0.0, REST, 0.0];
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let age = if script.next_int_bounded(3) == 0 {
        BABY_AGE
    } else {
        0
    };
    let trusted = script.next_boolean().then_some(TRUSTED);
    let center = [
        script.next_int_bounded(5) - 2,
        0,
        script.next_int_bounded(5) - 2,
    ];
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
    let hens = (0..2)
        .map(|index| {
            let x = offset(&mut script, 30.0);
            let z = offset(&mut script, 30.0);
            Monster::pig(30 + index, [x, 0.0, z])
        })
        .collect();
    let item_x = offset(&mut script, 12.0);
    let item_z = offset(&mut script, 12.0);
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
    world.hunt.walk_shift = WALK_SHIFT;
    world.hunt.monsters = hens;
    world.hunt.loot.items.push(Item {
        id: ITEM,
        position: [item_x, 0.0, item_z],
    });
    world.hunt.town.centers.push(center);
    world.hunt.town.level_random = Some(LegacyRandom::new(seed + 2));
    world.hunt.skulk.on = true;
    world.hunt.skulk.trusted = trusted;
    world
}

fn selectors(world: &mut World) -> Goals {
    let mut selectors: Goals = Selectors::default();
    let goals = &mut selectors.goals;
    goals.add_goal(0, Box::new(FoxFloatGoal));
    goals.add_goal(0, Box::new(ClimbOnTopOfPowderSnowGoal));
    goals.add_goal(1, Box::new(FaceplantGoal::default()));
    goals.add_goal(2, Box::new(FoxPanicGoal::new(2.2)));
    goals.add_goal(3, Box::new(FoxBreedGoal::new(1.0)));
    goals.add_goal(
        4,
        Box::new(FoxAvoidGoal::new(Threats::Players, 16.0, 1.6, 1.4)),
    );
    goals.add_goal(
        4,
        Box::new(FoxAvoidGoal::new(Threats::Wolves, 8.0, 1.6, 1.4)),
    );
    goals.add_goal(
        4,
        Box::new(FoxAvoidGoal::new(Threats::PolarBears, 8.0, 1.6, 1.4)),
    );
    goals.add_goal(5, Box::new(StalkPreyGoal));
    goals.add_goal(6, Box::new(FoxPounceGoal));
    goals.add_goal(6, Box::new(SeekShelterGoal::new(1.25)));
    goals.add_goal(7, Box::new(FoxMeleeAttackGoal::new(MELEE_SPEED, true)));
    goals.add_goal(7, Box::new(SleepGoal::new(&mut world.random)));
    goals.add_goal(8, Box::new(FoxFollowParentGoal::new(1.25)));
    goals.add_goal(9, Box::new(FoxStrollThroughVillageGoal::new(200)));
    goals.add_goal(10, Box::new(FoxEatBerriesGoal::new(MELEE_SPEED, 12, 1)));
    goals.add_goal(10, Box::new(LeapAtTargetGoal::new(0.4)));
    goals.add_goal(11, Box::new(RandomStrollGoal::water_avoiding(1.0)));
    goals.add_goal(11, Box::new(FoxSearchForItemsGoal));
    goals.add_goal(12, Box::new(FoxLookAtPlayerGoal::new(24.0)));
    goals.add_goal(13, Box::new(PerchAndSearchGoal::default()));
    let targets = &mut selectors.targets;
    targets.add_goal(3, Box::new(DefendTrustedTargetGoal::new(FOLLOW_RANGE)));
    targets.add_goal(
        4,
        Box::new(NearestAttackableTargetGoal::with(
            Prey::Kinds(PREY),
            10,
            false,
            None,
        )),
    );
    targets.add_goal(
        4,
        Box::new(NearestAttackableTargetGoal::with(
            Prey::Kinds(TURTLES),
            10,
            false,
            Some(baby_on_land),
        )),
    );
    targets.add_goal(
        6,
        Box::new(NearestAttackableTargetGoal::with(
            Prey::Class("AbstractSchoolingFish"),
            20,
            false,
            None,
        )),
    );
    selectors
}

fn travel(world: &mut World) {
    let mut delta = world.body.delta;
    let [mut x, mut y, mut z] = world.body.position;
    if world.body.jumping && world.body.ground && delta[1] <= 0.0 {
        delta[1] = JUMP;
    }
    if !world.body.ground || delta[1] > 0.0 {
        x += delta[0];
        y += delta[1];
        z += delta[2];
        if y <= 0.0 {
            y = 0.0;
            world.body.ground = true;
            delta = [0.0, REST, 0.0];
        } else {
            world.body.ground = false;
            delta = [
                delta[0] * DRAG,
                (delta[1] - GRAVITY) * AIR_DRAG,
                delta[2] * DRAG,
            ];
        }
    } else if world.body.zza != 0.0 {
        if world.navigating {
            x += (world.target[0] - x) * 0.25;
            z += (world.target[2] - z) * 0.25;
        }
        x += offset(&mut world.script, 0.3);
        z += offset(&mut world.script, 0.3);
    }
    world.body.delta = delta;
    world.body.position = [x, y, z];
}

fn ours(seed: i64) -> Vec<String> {
    let mut world = setup(seed);
    let mut selectors = selectors(&mut world);
    let mut body = BodyRotationControl::default();
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut world);
        world.hunt.game_time += 1;
        world.tick_count += 1;
        world.body.old = world.body.position;
        world.fox_before();
        server_ai_step(&mut selectors, &mut world);
        world.fox_after();
        travel(&mut world);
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
        let skulk = &world.hunt.skulk;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} | {}",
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
            skulk.flags,
            bits(skulk.crouch),
            bits64(mob.delta[0]),
            bits64(mob.delta[1]),
            bits64(mob.delta[2]),
            bits64(mob.position[0]),
            bits64(mob.position[1]),
            bits64(mob.position[2]),
            mob.ground,
            world.target().unwrap_or(-1),
            running.join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn fox_goals_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/FoxGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
