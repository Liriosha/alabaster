use crate::support;

use std::collections::HashSet;

use calcite_ai::{
    BegGoal, BodyRotationControl, BreedGoal, CombatView, Combatant, Controlled, Controls,
    FloatGoal, FollowOwnerGoal, Goal, HurtByTargetGoal, LeapAtTargetGoal, LookAtPlayerGoal,
    MeleeAttackGoal, MobView, NearestAttackableTargetGoal, NonTameRandomTargetGoal,
    OwnerTargetGoal, Prey, RandomLookAroundGoal, RandomStrollGoal, ResetUniversalAngerTargetGoal,
    Selectors, Sensing, SitWhenOrderedToGoal, TamablePanicGoal, WolfAvoidEntityGoal,
    server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::pack::{BONE, OWNER};
use support::world::{Hunt, Player, World, bits64};
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 4] = [5, 81, 2026, -411];
const TICKS: i32 = 3000;
const GOALS: [&str; 12] = [
    "float",
    "panic",
    "sit",
    "avoid",
    "leap",
    "melee",
    "follow",
    "breed",
    "stroll",
    "beg",
    "lookAtPlayer",
    "lookAround",
];
const TARGETS: [&str; 8] = [
    "ownerHurtBy",
    "ownerHurt",
    "hurtBy",
    "angry",
    "prey",
    "turtle",
    "skeleton",
    "reset",
];
const OWNER_SPREAD: f64 = 16.0;
const OWNER_REACH_SQR: f64 = 132.25;
const FOLLOW_RANGE: f64 = 16.0;
const PREY: &[&str] = &["minecraft:sheep", "minecraft:rabbit", "minecraft:fox"];
const TURTLES: &[&str] = &["minecraft:turtle"];
const SKELETONS: &[&str] = &[
    "minecraft:skeleton",
    "minecraft:stray",
    "minecraft:wither_skeleton",
    "minecraft:bogged",
    "minecraft:parched",
];

fn baby_on_land(target: &Combatant) -> bool {
    target.baby && !target.in_water
}

fn player(id: i32, x: f64, z: f64) -> Player {
    Player {
        id,
        position: [x, 0.0, z],
        rotation: [0.0; 2],
        spectator: false,
        alive: true,
        visibility: 1.0,
        hands: [0, 0],
        creative: false,
    }
}

fn owner_mut(world: &mut World) -> &mut Player {
    world
        .players
        .iter_mut()
        .find(|player| player.id == OWNER)
        .expect("the owner plays")
}

fn place_owner(world: &mut World) {
    let [x, _, z] = world.body.position;
    let x = x + offset(&mut world.script, OWNER_SPREAD);
    let z = z + offset(&mut world.script, OWNER_SPREAD);
    owner_mut(world).position = [x, 0.0, z];
}

fn change(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(20) {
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
            player.hands[0] = if script.next_boolean() { BONE } else { 0 };
        }
        5 => place_owner(world),
        6 => {
            let culprit = world.players[script.next_int_bounded(2) as usize].id;
            let den = &mut world.hunt.den;
            den.owner_hurt_by = Some(culprit);
            den.owner_hurt_by_time = world.tick_count;
            den.retaliates = script.next_int_bounded(4) != 0;
        }
        7 => {
            let victim = world.players[script.next_int_bounded(2) as usize].id;
            world.hunt.den.owner_hurt = Some(victim);
            world.hunt.den.owner_hurt_time = world.tick_count;
        }
        8 => {
            let tame = script.next_int_bounded(3) != 0;
            world.hunt.den.tame = tame;
            world.hunt.den.owned = tame;
        }
        9 => world.hunt.den.ordered = script.next_boolean(),
        10 => {
            let culprit = world.players[script.next_int_bounded(2) as usize].id;
            world.hunt.last_hurt_by = Some((culprit, world.tick_count));
        }
        11 => world.hunt.universal_anger = script.next_int_bounded(4) == 0,
        12 => {
            world.hunt.den.anger_end = if script.next_boolean() {
                world.hunt.game_time + i64::from(script.next_int_bounded(200))
            } else {
                -1
            };
            let target = script.next_int_bounded(3);
            world.hunt.den.anger_target = (target != 2).then(|| world.players[target as usize].id);
        }
        13 => world.body.ground = script.next_int_bounded(6) != 0,
        14 => {
            let water = script.next_int_bounded(8) == 0;
            world.hunt.den.water = water;
            world.body.in_liquid = water;
        }
        15 => world.hunt.den.leashed = script.next_int_bounded(6) == 0,
        16 => {
            let spectator = script.next_int_bounded(8) == 0;
            owner_mut(world).spectator = spectator;
        }
        17 => world.hunt.peaceful = script.next_int_bounded(8) == 0,
        _ => {}
    }
    let owner = world
        .players
        .iter()
        .find(|player| player.id == OWNER)
        .expect("the owner plays")
        .position;
    if world.distance_to_sqr(owner) >= OWNER_REACH_SQR {
        place_owner(world);
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.ground = true;
    body.only_stone = true;
    body.movement_speed = 0.3;
    body.eye_height = 0.68;
    body.width = 0.6;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let mut players: Vec<Player> = (0..2)
        .map(|index| {
            let x = offset(&mut script, 24.0);
            let z = offset(&mut script, 24.0);
            player(20 + index, x, z)
        })
        .collect();
    players.push(player(OWNER, 0.0, 0.0));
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
        hunt: Hunt::default(),
        thinking: Default::default(),
    };
    world.hunt.den.tame = true;
    world.hunt.den.owned = true;
    world.hunt.follow_range = Some(FOLLOW_RANGE);
    place_owner(&mut world);
    world
}

fn selectors() -> Selectors<dyn Goal<World>> {
    let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
    let goals = &mut selectors.goals;
    goals.add_goal(1, Box::new(FloatGoal::new()));
    goals.add_goal(1, Box::new(TamablePanicGoal::new(1.5)));
    goals.add_goal(2, Box::new(SitWhenOrderedToGoal));
    goals.add_goal(3, Box::new(WolfAvoidEntityGoal::new(24.0, 1.5, 1.5)));
    goals.add_goal(4, Box::new(LeapAtTargetGoal::new(0.4)));
    goals.add_goal(5, Box::new(MeleeAttackGoal::new(1.0, true)));
    goals.add_goal(6, Box::new(FollowOwnerGoal::new(1.0, 10.0, 2.0)));
    goals.add_goal(7, Box::new(BreedGoal::new(1.0)));
    goals.add_goal(8, Box::new(RandomStrollGoal::water_avoiding(1.0)));
    goals.add_goal(9, Box::new(BegGoal::new(8.0)));
    goals.add_goal(10, Box::new(LookAtPlayerGoal::new(8.0)));
    goals.add_goal(10, Box::new(RandomLookAroundGoal::default()));
    let targets = &mut selectors.targets;
    targets.add_goal(1, Box::new(OwnerTargetGoal::hurt_by()));
    targets.add_goal(2, Box::new(OwnerTargetGoal::hurt()));
    targets.add_goal(3, Box::new(HurtByTargetGoal::alerting_others(&[])));
    targets.add_goal(
        4,
        Box::new(NearestAttackableTargetGoal::angry(Prey::Players, 10, true)),
    );
    targets.add_goal(
        5,
        Box::new(NonTameRandomTargetGoal::new(
            Prey::Kinds(PREY),
            false,
            None,
            FOLLOW_RANGE,
        )),
    );
    targets.add_goal(
        6,
        Box::new(NonTameRandomTargetGoal::new(
            Prey::Kinds(TURTLES),
            false,
            Some(baby_on_land),
            FOLLOW_RANGE,
        )),
    );
    targets.add_goal(
        7,
        Box::new(NearestAttackableTargetGoal::new(
            Prey::Kinds(SKELETONS),
            false,
        )),
    );
    targets.add_goal(8, Box::new(ResetUniversalAngerTargetGoal::new(true)));
    selectors
}

fn running(selectors: &Selectors<dyn Goal<World>>) -> Vec<&'static str> {
    let goals = (0..selectors.goals.len())
        .filter(|&index| selectors.goals.is_running(index))
        .map(|index| GOALS[index]);
    let targets = (0..selectors.targets.len())
        .filter(|&index| selectors.targets.is_running(index))
        .map(|index| TARGETS[index]);
    goals.chain(targets).collect()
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
        if world.body.zza != 0.0 {
            let [x, y, z] = world.body.position;
            let x = x + offset(&mut world.script, 0.3);
            let z = z + offset(&mut world.script, 0.3);
            world.body.position = [x, y, z];
        }
        body.tick(&mut world.body);
        let mob = &world.body;
        let [dx, dy, dz] = world.hunt.delta;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {} {} {} {} {} | {}",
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
            bits64(dx),
            bits64(dy),
            bits64(dz),
            running(&selectors).join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn wolf_goals_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/WolfGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
