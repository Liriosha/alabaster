use crate::support;

use calcite_ai::brain::behaviors::{
    CountDownCooldownTicks, GoAndGiveItemsToTarget, GoToWantedItem, LookAtTargetSink,
    MoveToTargetSink, StayCloseToTarget,
};
use calcite_ai::brain::keys::{
    CANT_REACH_WALK_TARGET_SINCE, ITEM_PICKUP_COOLDOWN_TICKS, LOOK_TARGET,
    NEAREST_VISIBLE_WANTED_ITEM, WALK_TARGET,
};
use calcite_ai::brain::sensors::{NearestItemSensor, NearestLivingEntitySensor};
use calcite_ai::brain::{
    Activity, ActivityData, Brain, BrainView, Fixed, MemoryKind, PositionTracker, Sensor, Timed,
    WalkTarget,
};
use calcite_ai::{BodyRotationControl, Goal, Selectors, server_ai_step};
use calcite_parity::{compare_lines, run_java};
use calcite_random::RandomSource;
use support::brain_script::{Boxed, one_shot, setup, single, tracker};
use support::items::{GiveTarget, Item, carrying, give_target, not_seeing_wanted, throw, wanting};
use support::world::{Player, World};
use support::{bits, offset};

const SEEDS: [i64; 6] = [3, 77, 2024, -9, 31_337, 500];
const TICKS: i32 = 1500;
const ITEMS: i32 = 4;
const FIRST_ITEM: i32 = 30;

fn install(world: &mut World) {
    let core: Vec<(i32, Boxed)> = vec![
        (0, Box::new(Timed::lasting(LookAtTargetSink, 45, 90))),
        (
            1,
            Box::new(Timed::lasting(MoveToTargetSink::default(), 150, 250)),
        ),
        (
            2,
            Box::new(Timed::new(CountDownCooldownTicks::new(
                ITEM_PICKUP_COOLDOWN_TICKS,
            ))),
        ),
    ];
    let giving = GoAndGiveItemsToTarget::new(give_target, 2.25, throw, 60, carrying);
    let idle: Vec<(i32, Boxed)> = vec![
        (0, one_shot(GoToWantedItem::new(wanting, 1.75, true, 32))),
        (1, one_shot(GoToWantedItem::new(Fixed(true), 1.0, false, 9))),
        (2, Box::new(Timed::lasting(giving, 20, 20))),
        (
            3,
            one_shot(StayCloseToTarget::new(
                give_target,
                not_seeing_wanted,
                4,
                16,
                2.25,
            )),
        ),
    ];
    let sensors: Vec<Box<dyn Sensor<World>>> = vec![
        Box::new(NearestLivingEntitySensor),
        Box::new(NearestItemSensor),
    ];
    let activities = vec![
        ActivityData::prioritized(Activity::Core, core),
        ActivityData::prioritized(Activity::Idle, idle),
    ];
    let (brain, mind) = Brain::build::<World>(sensors, activities, Vec::new(), &mut world.random);
    world.thinking.brain = Some(brain);
    world.thinking.mind = mind;
}

fn memories(world: &World) -> String {
    let memories = world.memories();
    let look = memories
        .get_copy(LOOK_TARGET)
        .map_or("-".to_owned(), |target| tracker(world, target));
    let walk = memories
        .get_copy(WALK_TARGET)
        .map_or("-".to_owned(), |walk| {
            format!(
                "{}/{}/{}",
                tracker(world, walk.target),
                bits(walk.speed),
                walk.close_enough
            )
        });
    let cant = memories
        .get_copy(CANT_REACH_WALK_TARGET_SINCE)
        .map_or("-".to_owned(), |time| time.to_string());
    let pickup = memories
        .get_copy(ITEM_PICKUP_COOLDOWN_TICKS)
        .map_or("-".to_owned(), |ticks| ticks.to_string());
    let wanted = single(memories.get_copy(NEAREST_VISIBLE_WANTED_ITEM));
    format!(
        " look={look} walk={walk} path={} cant={cant} pickup={pickup} wanted={wanted}",
        memories.has(MemoryKind::Path)
    )
}

fn change(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(16) {
        0 | 1 => {
            let [x, _, z] = world.body.position;
            let item = &mut world.hunt.loot.items[script.next_int_bounded(ITEMS) as usize];
            let x = x + offset(script, 40.0);
            let z = z + offset(script, 40.0);
            item.position = [x, 0.0, z];
        }
        2 => world.hunt.loot.can_pick_up = script.next_int_bounded(4) != 0,
        3 => world.hunt.loot.wanting = script.next_int_bounded(3) != 0,
        4 => world.hunt.loot.carrying = script.next_boolean(),
        5 => {
            let give = script.next_int_bounded(3);
            let x = script.next_int_bounded(41) - 20;
            let z = script.next_int_bounded(41) - 20;
            world.hunt.loot.give = match give {
                1 => GiveTarget::Player(world.players[0].id),
                2 => GiveTarget::Block([x, 0, z]),
                _ => GiveTarget::None,
            };
        }
        6 => {
            let ticks = script.next_int_bounded(40);
            world.memories_mut().set(ITEM_PICKUP_COOLDOWN_TICKS, ticks);
        }
        7 => {
            let [x, _, z] = world.body.position;
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let x = x + offset(script, 30.0);
            let z = z + offset(script, 30.0);
            player.position = [x, 0.0, z];
        }
        8 => world.thinking.reaches = script.next_boolean(),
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
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn ours(seed: i64) -> Vec<String> {
    let mut world = setup(seed);
    world.hunt.loot.can_pick_up = true;
    world.hunt.loot.wanting = true;
    for index in 0..ITEMS {
        let x = offset(&mut world.script, 30.0);
        let z = offset(&mut world.script, 30.0);
        world.hunt.loot.items.push(Item {
            id: FIRST_ITEM + index,
            position: [x, 0.0, z],
        });
    }
    install(&mut world);
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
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

#[test]
fn item_behaviors_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/ItemParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    for feature in [" wanted=3", " walk=e3", "throw ", " pickup=5", " walk=e20/"] {
        assert!(
            ours.iter().any(|line| line.contains(feature)),
            "no line shows {feature}"
        );
    }
    compare_lines(&vanilla, &ours);
}
