use std::collections::{HashMap, HashSet};

use calcite_ai::brain::keys::{
    ATTACK_COOLING_DOWN, ATTACK_TARGET, AVOID_TARGET, BREED_TARGET, CANT_REACH_WALK_TARGET_SINCE,
    GAZE_COOLDOWN_TICKS, GOLEM_DETECTED_RECENTLY, LOOK_TARGET, NEAREST_HOSTILE,
    NEAREST_LIVING_ENTITIES, NEAREST_PLAYERS, NEAREST_VISIBLE_ADULT,
    NEAREST_VISIBLE_ATTACKABLE_PLAYER, NEAREST_VISIBLE_PLAYER, PACIFIED, TEMPTATION_COOLDOWN_TICKS,
    TEMPTING_PLAYER, VISIBLE_VILLAGER_BABIES, WALK_TARGET,
};
use calcite_ai::brain::{
    Behavior, BrainView, Entities, EntityRef, MemoryKind, OneShot, PositionTracker, Trigger,
};
use calcite_ai::{Controlled, Controls, Hops, Sensing};
use calcite_random::LegacyRandom;

use super::brain::Thinking;
use super::world::{Hunt, Pig, Player, World};
use super::{TestMob, angle, bits, offset};

pub type Boxed = Box<dyn Behavior<World>>;

pub fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.ground = true;
    body.only_stone = true;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let pigs = (0..3)
        .map(|index| {
            let x = offset(&mut script, 12.0);
            let z = offset(&mut script, 12.0);
            Pig {
                id: 10 + index,
                position: [x, 0.0, z],
                age: 0,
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
        pigs,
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
        hunt: Hunt::default(),
        thinking: Thinking {
            level_random: LegacyRandom::new(seed + 2),
            ..Thinking::default()
        },
    }
}

pub fn one_shot<T: Trigger<World> + 'static>(trigger: T) -> Boxed {
    Box::new(OneShot::new(trigger))
}

pub fn tracker(world: &World, tracker: PositionTracker) -> String {
    match tracker {
        PositionTracker::Entity { id, .. } => format!("e{id}"),
        _ => {
            let [x, y, z] = calcite_ai::brain::tracker_block(world, tracker)
                .expect("block trackers have a block");
            format!("b{x},{y},{z}")
        }
    }
}

pub fn ids(entities: Option<&Entities>) -> String {
    entities.map_or("-".to_owned(), |entities| {
        entities
            .0
            .iter()
            .map(i32::to_string)
            .collect::<Vec<_>>()
            .join(",")
    })
}

pub fn single(entity: Option<EntityRef>) -> String {
    entity.map_or("-".to_owned(), |EntityRef(id)| id.to_string())
}

pub fn memories(world: &World) -> String {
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
    let gaze = memories
        .get_copy(GAZE_COOLDOWN_TICKS)
        .map_or("-".to_owned(), |ticks| ticks.to_string());
    let numbered = |value: Option<i32>| value.map_or("-".to_owned(), |value| value.to_string());
    format!(
        " look={look} walk={walk} path={} cant={cant} gaze={gaze} mobs={} players={} seen={} prey={} panic={} breed={} tempt={} cool={} attack={} cooling={} pacified={} avoid={} adult={} water={} hostile={} babies={} golem={}",
        memories.has(MemoryKind::Path),
        ids(memories.get(NEAREST_LIVING_ENTITIES)),
        ids(memories.get(NEAREST_PLAYERS)),
        single(memories.get_copy(NEAREST_VISIBLE_PLAYER)),
        single(memories.get_copy(NEAREST_VISIBLE_ATTACKABLE_PLAYER)),
        memories.has(MemoryKind::IsPanicking),
        single(memories.get_copy(BREED_TARGET)),
        single(memories.get_copy(TEMPTING_PLAYER)),
        numbered(memories.get_copy(TEMPTATION_COOLDOWN_TICKS)),
        single(memories.get_copy(ATTACK_TARGET)),
        memories.has(ATTACK_COOLING_DOWN.kind),
        memories.has(PACIFIED.kind),
        single(memories.get_copy(AVOID_TARGET)),
        single(memories.get_copy(NEAREST_VISIBLE_ADULT)),
        memories.has(MemoryKind::IsInWater),
        single(memories.get_copy(NEAREST_HOSTILE)),
        ids(memories.get(VISIBLE_VILLAGER_BABIES)),
        memories.has(GOLEM_DETECTED_RECENTLY.kind),
    )
}
