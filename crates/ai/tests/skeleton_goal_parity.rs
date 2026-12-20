use crate::support;

use std::collections::HashSet;

use calcite_ai::{
    AvoidEntityGoal, BodyRotationControl, CombatView, Combatant, Controlled, Controls, FleeSunGoal,
    Goal, HurtByTargetGoal, LookAtPlayerGoal, MeleeAttackGoal, NearestAttackableTargetGoal, Prey,
    RandomLookAroundGoal, RandomStrollGoal, RangedBowAttackGoal, RestrictSunGoal, Selectors,
    Sensing, Threats, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::world::{Hunt, Player, World};
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 4] = [4, 58, 2026, -731];
const TICKS: i32 = 3000;
const WEAPON_PRIORITY: i32 = 4;
const TARGETS: [&str; 4] = ["hurtBy", "nearest", "nearest", "nearest"];
const NO_KINDS: &[&str] = &[];

struct Skeleton {
    selectors: Selectors<dyn Goal<World>>,
    labels: Vec<&'static str>,
    spare: Option<(Box<dyn Goal<World>>, &'static str)>,
    bow_in_selector: bool,
}

impl Skeleton {
    fn new(world: &mut World) -> Skeleton {
        let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
        let goals = &mut selectors.goals;
        goals.add_goal(2, Box::new(RestrictSunGoal));
        goals.add_goal(3, Box::new(FleeSunGoal::new(1.0)));
        goals.add_goal(
            3,
            Box::new(AvoidEntityGoal::new(Threats::Wolves, 6.0, 1.0, 1.2)),
        );
        goals.add_goal(5, Box::new(RandomStrollGoal::water_avoiding(1.0)));
        goals.add_goal(6, Box::new(LookAtPlayerGoal::new(8.0)));
        goals.add_goal(6, Box::new(RandomLookAroundGoal::default()));
        goals.add_goal(
            WEAPON_PRIORITY,
            Box::new(MeleeAttackGoal::new(1.2, false).as_weapon()),
        );
        let targets = &mut selectors.targets;
        targets.add_goal(1, Box::new(HurtByTargetGoal::new()));
        targets.add_goal(
            2,
            Box::new(NearestAttackableTargetGoal::new(Prey::Players, true)),
        );
        targets.add_goal(
            3,
            Box::new(NearestAttackableTargetGoal::new(
                Prey::Kinds(NO_KINDS),
                true,
            )),
        );
        targets.add_goal(
            3,
            Box::new(NearestAttackableTargetGoal::with(
                Prey::Kinds(NO_KINDS),
                10,
                true,
                Some(never),
            )),
        );
        let mut skeleton = Skeleton {
            selectors,
            labels: vec![
                "restrictSun",
                "fleeSun",
                "avoid",
                "stroll",
                "lookAtPlayer",
                "lookAround",
                "melee",
            ],
            spare: Some((Box::new(RangedBowAttackGoal::new(1.0, 15.0)), "bow")),
            bow_in_selector: false,
        };
        skeleton.reassess(world);
        skeleton
    }

    fn reassess(&mut self, world: &mut World) {
        let bow = world.hunt.bow;
        if bow {
            world.hunt.bow_interval = world.bow_interval_now();
        }
        let index = self
            .labels
            .iter()
            .position(|label| matches!(*label, "bow" | "melee"))
            .expect("a weapon goal");
        let label = self.labels.remove(index);
        let current = self
            .selectors
            .goals
            .take_stopped(|goal| goal.weapon_goal(), world)
            .expect("a weapon goal");
        let (chosen, label) = if bow == self.bow_in_selector {
            (current, label)
        } else {
            let other = self
                .spare
                .replace((current, label))
                .expect("a spare weapon goal");
            self.bow_in_selector = bow;
            other
        };
        self.selectors.goals.add_goal(WEAPON_PRIORITY, chosen);
        self.labels.push(label);
    }

    fn running(&self) -> Vec<&'static str> {
        let goals = (0..self.selectors.goals.len())
            .filter(|&index| self.selectors.goals.is_running(index))
            .map(|index| self.labels[index]);
        let targets = (0..self.selectors.targets.len())
            .filter(|&index| self.selectors.targets.is_running(index))
            .map(|index| TARGETS[index]);
        goals.chain(targets).collect()
    }
}

fn never(_target: &Combatant) -> bool {
    false
}

fn change(world: &mut World, skeleton: &mut Skeleton) {
    let script = &mut world.script;
    match script.next_int_bounded(24) {
        0..=2 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let x = player.position[0] + offset(script, 4.0);
            let z = player.position[2] + offset(script, 4.0);
            player.position = [x, 0.0, z];
        }
        3 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.spectator = script.next_int_bounded(6) == 0;
        }
        4 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.visibility = if script.next_boolean() { 1.0 } else { 0.3 };
        }
        5 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.alive = script.next_int_bounded(6) != 0;
        }
        6 => {
            let id = world.players[script.next_int_bounded(2) as usize].id;
            world.hunt.last_hurt_by = Some((id, world.tick_count));
        }
        7 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.creative = script.next_int_bounded(5) == 0;
        }
        8 => {
            world.hunt.peaceful = script.next_int_bounded(8) == 0;
            world.hunt.hard = false;
        }
        9 => {
            world.hunt.bow = script.next_int_bounded(4) != 0;
            skeleton.reassess(world);
        }
        10 => {
            world.hunt.hard = script.next_boolean();
            world.hunt.peaceful = false;
        }
        11 => world.fire = script.next_int_bounded(3) == 0,
        12 => world.hunt.dark = script.next_int_bounded(3) == 0,
        13 => world.hunt.helmet = script.next_int_bounded(4) == 0,
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.ground = true;
    body.only_stone = true;
    body.movement_speed = 0.25;
    body.eye_height = 1.74;
    body.width = 0.6;
    let players = Vec::new();
    let mut world = World {
        id: 7,
        tick_count: 0,
        no_action_time: 0,
        body,
        controls: Controls::default(),
        sensing: Sensing::default(),
        random: LegacyRandom::new(seed + 1),
        script: LegacyRandom::new(0),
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
        hops: Default::default(),
        garden: false,
        placed: Default::default(),
        lava: false,
        in_lava: false,
        hunt: Hunt {
            walk_shift: 5.0,
            bow_interval: 20,
            hunt_navigation: true,
            ..Hunt::default()
        },
        thinking: Default::default(),
    };
    world.body.set_y_rot(angle(&mut script));
    world.body.y_head_rot = angle(&mut script);
    world.body.y_body_rot = angle(&mut script);
    world.script = script;
    world
}

fn place_players(world: &mut World) {
    let script = &mut world.script;
    world.players = (0..2)
        .map(|index| {
            let x = offset(script, 24.0);
            let z = offset(script, 24.0);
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
}

fn ours(seed: i64) -> Vec<String> {
    let mut world = setup(seed);
    let mut skeleton = Skeleton::new(&mut world);
    world.hunt.bow = true;
    skeleton.reassess(&mut world);
    place_players(&mut world);
    let mut body = BodyRotationControl::default();
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut world, &mut skeleton);
        world.hunt.game_time += 1;
        world.tick_count += 1;
        world.body.old = world.body.position;
        if world.hunt.using {
            world.hunt.using_ticks += 1;
        }
        server_ai_step(&mut skeleton.selectors, &mut world);
        if world.body.zza != 0.0 || world.body.xxa != 0.0 {
            let [x, y, z] = world.body.position;
            let x = x + offset(&mut world.script, 0.3);
            let z = z + offset(&mut world.script, 0.3);
            world.body.position = [x, y, z];
        }
        body.tick(&mut world.body);
        let mob = &world.body;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {} {} {} | {}",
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
            skeleton.selectors.goals.len(),
            skeleton.running().join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn skeleton_goals_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/SkeletonGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
