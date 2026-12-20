use crate::support;

use std::collections::{HashMap, HashSet};

use calcite_ai::{
    BodyRotationControl, CombatView, Controlled, Controls, DefendVillageTargetGoal, Goal,
    GolemRandomStrollInVillageGoal, Hops, LookAtPlayerGoal, MoveBackToVillageGoal,
    MoveThroughVillageGoal, OfferFlowerGoal, OpenDoorGoal, RandomLookAroundGoal, Selectors,
    Sensing, StrollThroughVillageGoal, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::village::{Poi, Town, Villager};
use support::world::{Hunt, Player, World};
use support::{TestMob, angle, bits, offset};

const GOLEM_SEEDS: [i64; 6] = [262, 71, 905, -1717, 356, 8];
const WALKER_SEEDS: [i64; 6] = [12, 333, -5150, 2026, 77, 1];
const TICKS: i32 = 6000;
const GOLEM_GOALS: [&str; 5] = ["back", "stroll", "flower", "lookAtPlayer", "lookAround"];
const WALKER_GOALS: [&str; 4] = ["through", "wander", "door", "lookAround"];
const TARGETS: [&str; 1] = ["defend"];
const VILLAGERS: usize = 3;
const POIS: usize = 10;
const REPUTATIONS: [i32; 4] = [0, -40, -100, -160];
const FOLLOW_RANGE: f64 = 16.0;
const TICKETLESS: i32 = 2;

fn around(script: &mut LegacyRandom, spread: i32) -> i32 {
    script.next_int_bounded(spread * 2 + 1) - spread
}

fn poi(script: &mut LegacyRandom) -> Poi {
    let x = around(script, 40);
    let y = script.next_int_bounded(3);
    let z = around(script, 40);
    let kind = script.next_int_bounded(3);
    let occupied = script.next_int_bounded(3) != 0 && kind != TICKETLESS;
    Poi {
        pos: [x, y, z],
        kind,
        occupied,
    }
}

fn center(script: &mut LegacyRandom) -> [i32; 3] {
    let x = around(script, 3);
    [x, 0, around(script, 3)]
}

fn moved(position: [f64; 3], script: &mut LegacyRandom, spread: f64) -> [f64; 3] {
    let x = position[0] + offset(script, spread);
    [x, 0.0, position[2] + offset(script, spread)]
}

fn change(world: &mut World) {
    let script = &mut world.script;
    let town = &mut world.hunt.town;
    match script.next_int_bounded(30) {
        0 => {
            let villager = &mut town.villagers[script.next_int_bounded(VILLAGERS as i32) as usize];
            villager.position = moved(villager.position, script, 8.0);
        }
        1 => {
            let villager = script.next_int_bounded(VILLAGERS as i32) as usize;
            town.villagers[villager].wants_golem = script.next_boolean();
        }
        2 => {
            let villager = script.next_int_bounded(VILLAGERS as i32) as usize;
            let player = 20 + script.next_int_bounded(2);
            let reputation =
                REPUTATIONS[script.next_int_bounded(REPUTATIONS.len() as i32) as usize];
            town.villagers[villager]
                .reputation
                .insert(player, reputation);
        }
        3 => {
            let villager = script.next_int_bounded(VILLAGERS as i32) as usize;
            town.villagers[villager].alive = script.next_int_bounded(6) != 0;
        }
        4 | 5 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.position = moved(player.position, script, 8.0);
        }
        6 => {
            let player = script.next_int_bounded(2) as usize;
            world.players[player].creative = script.next_int_bounded(5) == 0;
        }
        7 => world.hunt.dark = script.next_int_bounded(3) == 0,
        8 => {
            let index = script.next_int_bounded(town.centers.len() as i32) as usize;
            town.centers[index] = center(script);
        }
        9 => {
            let index = script.next_int_bounded(town.pois.len() as i32) as usize;
            town.pois.remove(index);
            town.pois.push(poi(script));
        }
        10 => world.hunt.target = None,
        11 => world.body.position = moved(world.body.position, script, 24.0),
        12 => world.hunt.collision = script.next_int_bounded(3) != 0,
        13 => {
            let [x, _, z] = world.body.block_position();
            let dx = around(script, 2);
            world.hunt.door = Some([x + dx, 1, z + around(script, 2)]);
            world.hunt.door_open = script.next_int_bounded(4) == 0;
        }
        14 => town.doors = script.next_boolean(),
        15 => world.no_action_time = 0,
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.ground = true;
    body.only_stone = true;
    body.eye_height = 2.295;
    body.width = 1.4;
    body.height = 2.7;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let centers = (0..2).map(|_| center(&mut script)).collect();
    let pois = (0..POIS).map(|_| poi(&mut script)).collect();
    let villagers = (0..VILLAGERS)
        .map(|index| {
            let x = offset(&mut script, 8.0);
            let z = offset(&mut script, 8.0);
            let wants_golem = script.next_boolean();
            Villager {
                id: 30 + index as i32,
                position: [x, 0.0, z],
                alive: true,
                wants_golem,
                reputation: HashMap::new(),
            }
        })
        .collect();
    let players = (0..2)
        .map(|index| {
            let x = offset(&mut script, 16.0);
            let z = offset(&mut script, 16.0);
            Player {
                id: 20 + index,
                position: [x, 0.0, z],
                rotation: [0.0; 2],
                spectator: false,
                alive: true,
                visibility: 1.0,
                hands: [0, 0],
                creative: false,
            }
        })
        .collect();
    let town = Town {
        villagers,
        pois,
        centers,
        level_random: Some(LegacyRandom::new(seed + 2)),
        ..Town::default()
    };
    World {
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
        pigs: Vec::new(),
        navigating: false,
        target: [0.0; 3],
        speed: 0.0,
        events: Vec::new(),
        panic: false,
        fire: false,
        floating: false,
        in_love: false,
        age: 0,
        home: None,
        grassy: false,
        eaten: HashSet::new(),
        hops: Hops::default(),
        garden: false,
        placed: HashMap::new(),
        lava: false,
        in_lava: false,
        hunt: Hunt {
            follow_range: Some(FOLLOW_RANGE),
            town,
            ..Hunt::default()
        },
        thinking: Default::default(),
    }
}

fn selectors(golem: bool, seed: i64) -> Selectors<dyn Goal<World>> {
    let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
    let goals = &mut selectors.goals;
    if golem {
        goals.add_goal(2, Box::new(MoveBackToVillageGoal::new(0.6, false)));
        goals.add_goal(4, Box::new(GolemRandomStrollInVillageGoal::new(0.6)));
        goals.add_goal(5, Box::new(OfferFlowerGoal::default()));
        goals.add_goal(7, Box::new(LookAtPlayerGoal::new(6.0)));
        goals.add_goal(8, Box::new(RandomLookAroundGoal::default()));
        selectors
            .targets
            .add_goal(1, Box::new(DefendVillageTargetGoal::default()));
    } else {
        goals.add_goal(1, Box::new(MoveThroughVillageGoal::new(1.0, true, 4)));
        goals.add_goal(2, Box::new(StrollThroughVillageGoal::new(30)));
        goals.add_goal(3, Box::new(OpenDoorGoal::new(seed % 2 == 0)));
        goals.add_goal(8, Box::new(RandomLookAroundGoal::default()));
    }
    selectors
}

fn running(selectors: &Selectors<dyn Goal<World>>, labels: &[&'static str]) -> Vec<&'static str> {
    let goals = (0..selectors.goals.len())
        .filter(|&index| selectors.goals.is_running(index))
        .map(|index| labels[index]);
    let targets = (0..selectors.targets.len())
        .filter(|&index| selectors.targets.is_running(index))
        .map(|index| TARGETS[index]);
    goals.chain(targets).collect()
}

fn ours(golem: bool, seed: i64) -> Vec<String> {
    let mut world = setup(seed);
    let mut selectors = selectors(golem, seed);
    let labels: &[&'static str] = if golem { &GOLEM_GOALS } else { &WALKER_GOALS };
    let mut body = BodyRotationControl::default();
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut world);
        world.hunt.game_time += 1;
        world.tick_count += 1;
        world.body.old = world.body.position;
        server_ai_step(&mut selectors, &mut world);
        if world.body.zza != 0.0 {
            world.body.position = moved(world.body.position, &mut world.script, 0.6);
        }
        body.tick(&mut world.body);
        let mob = &world.body;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {} {} | {}",
            bits(mob.y_rot),
            bits(mob.x_rot),
            bits(mob.y_head_rot),
            bits(mob.y_body_rot),
            bits(mob.speed),
            bits(mob.zza),
            bits(mob.xxa),
            mob.jumping,
            world.no_action_time,
            world.target().unwrap_or(-1),
            running(&selectors, labels).join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

fn compare(mode: &str, seeds: &[i64], expected: &[&str]) {
    let mut args = vec![mode.to_owned(), TICKS.to_string()];
    args.extend(seeds.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/VillageGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = seeds
        .iter()
        .flat_map(|&seed| ours(mode == "golem", seed))
        .collect();
    for wanted in expected {
        assert!(
            ours.iter().any(|line| line.contains(wanted)),
            "nothing matched {wanted}"
        );
    }
    compare_lines(&vanilla, &ours);
}

#[test]
fn golem_village_goals_match_vanilla() {
    compare(
        "golem",
        &GOLEM_SEEDS,
        &[" back", "stroll", "defend", "event 11", "event 34"],
    );
}

#[test]
fn village_walking_goals_match_vanilla() {
    compare(
        "walker",
        &WALKER_SEEDS,
        &["through", "wander", "door", "setBlock"],
    );
}
