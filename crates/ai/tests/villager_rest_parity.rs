use crate::town;

use std::collections::HashMap;

use calcite_ai::brain::behaviors::InteractWithDoor;
use calcite_ai::brain::keys::{
    CANT_REACH_WALK_TARGET_SINCE, DOORS_TO_CLOSE, HOME, LAST_SLEPT, LAST_WOKEN, NEAREST_BED,
    NEAREST_LIVING_ENTITIES, PATH, WALK_TARGET,
};
use calcite_ai::brain::mobs::villager::{
    InsideBrownianWalk, JumpOnBed, SetClosestHomeAsWalkTarget, SleepInBed, WakeUp,
};
use calcite_ai::brain::{
    Activity, Behavior, Entities, GlobalPos, MemoryKind, OneShot, PositionTracker, Positions,
    Status, Timed,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use town::rest::{PIG, RestBlock};
use town::{HOME as HOME_KIND, NETHER, OVERWORLD, Town, Townie, around};

const SEEDS: [i64; 6] = [3, 77, -512, 4096, 31, 8008];
const TICKS: i32 = 1500;
const SPAN: i32 = 3;
const FIELD: i32 = 8;
const NEIGHBOURS: usize = 2;
const BED_HEIGHT: f64 = 0.6875;
const MEMORIES: [MemoryKind; 9] = [
    MemoryKind::Home,
    MemoryKind::LastWoken,
    MemoryKind::LastSlept,
    MemoryKind::WalkTarget,
    MemoryKind::CantReachWalkTargetSince,
    MemoryKind::Path,
    MemoryKind::DoorsToClose,
    MemoryKind::Mobs,
    MemoryKind::NearestBed,
];

fn behaviors() -> Vec<Box<dyn Behavior<Town>>> {
    vec![
        Box::new(OneShot::new(InteractWithDoor::default())),
        Box::new(OneShot::new(WakeUp)),
        Box::new(Timed::new(SleepInBed::default())),
        Box::new(OneShot::new(SetClosestHomeAsWalkTarget::new(0.5))),
        Box::new(OneShot::new(InsideBrownianWalk::new(0.5))),
        Box::new(Timed::new(JumpOnBed::new(0.5))),
    ]
}

fn random_block(script: &mut LegacyRandom) -> RestBlock {
    match script.next_int_bounded(6) {
        0 => RestBlock::Air,
        1 => RestBlock::Stone,
        2 | 3 => RestBlock::Door(script.next_boolean()),
        _ => RestBlock::Bed(script.next_int_bounded(3) == 0),
    }
}

fn near(script: &mut LegacyRandom, [x, _, z]: [i32; 3], spread: i32) -> [i32; 3] {
    let x = x + around(script, spread);
    let y = script.next_int_bounded(2);
    [x, y, z + around(script, spread)]
}

fn path(script: &mut LegacyRandom, at: [i32; 3]) -> (Vec<[i32; 3]>, usize) {
    let count = 2 + script.next_int_bounded(3);
    let nodes: Vec<[i32; 3]> = (0..count)
        .map(|_| {
            let [x, _, z] = near(script, at, 2);
            [x, 0, z]
        })
        .collect();
    let index = script.next_int_bounded(count + 1) as usize;
    (nodes, index)
}

fn townie_mut(town: &mut Town, id: i32) -> &mut Townie {
    if id == town.body.id {
        &mut town.body
    } else {
        town.neighbours
            .iter_mut()
            .find(|neighbour| neighbour.id == id)
            .expect("a scripted townie")
    }
}

fn plant_path(script: &mut LegacyRandom, town: &mut Town, id: i32, erase: bool) {
    if erase {
        townie_mut(town, id).mind.memories.erase(MemoryKind::Path);
        town.rest.paths.remove(&id);
        return;
    }
    let at = townie_mut(town, id).block();
    let planted = path(script, at);
    town.rest.paths.insert(id, planted);
    townie_mut(town, id).mind.memories.set(PATH, ());
}

fn change(script: &mut LegacyRandom, town: &mut Town) {
    match script.next_int_bounded(18) {
        0 | 1 => {
            let y = if script.next_int_bounded(3) == 0 {
                BED_HEIGHT
            } else {
                0.0
            };
            let x = f64::from(around(script, SPAN)) + 0.5 + f64::from(around(script, 1)) * 0.25;
            let z = f64::from(around(script, SPAN)) + 0.5 + f64::from(around(script, 1)) * 0.25;
            town.body.position = [x, y, z];
        }
        2 | 3 => {
            let x = around(script, SPAN);
            let y = script.next_int_bounded(2);
            let pos = [x, y, around(script, SPAN)];
            let block = random_block(script);
            town.set_rest_block(pos, block);
        }
        4 => {
            if script.next_int_bounded(4) == 0 {
                town.body.mind.memories.erase(MemoryKind::Home);
            } else {
                let [x, _, z] = near(script, town.body.block(), 1);
                let dimension = if script.next_int_bounded(8) == 0 {
                    NETHER
                } else {
                    OVERWORLD
                };
                town.body.mind.memories.set(
                    HOME,
                    GlobalPos {
                        dimension: dimension.to_owned(),
                        pos: [x, 0, z],
                    },
                );
            }
        }
        5 => {
            let activity = if script.next_boolean() {
                Activity::Rest
            } else {
                Activity::Idle
            };
            town.body.mind.set_default_activity(activity);
            town.body.mind.use_default_activity();
        }
        6 => {
            town.body.baby = script.next_boolean();
            town.rest.passenger = script.next_int_bounded(6) == 0;
        }
        7 => {
            if !town.pois.is_empty() && script.next_int_bounded(3) == 0 {
                let index = script.next_int_bounded(town.pois.len() as i32) as usize;
                town.pois.remove(index);
            } else {
                let x = around(script, FIELD);
                let pos = [x, 0, around(script, FIELD)];
                let occupied = script.next_int_bounded(3) == 0;
                town.add_poi(pos, HOME_KIND, occupied);
            }
        }
        8 | 9 => {
            let erase = script.next_int_bounded(4) == 0;
            let id = town.body.id;
            plant_path(script, town, id, erase);
        }
        10 => {
            let index = script.next_int_bounded(NEIGHBOURS as i32) as usize;
            let [x, _, z] = near(script, town.body.block(), 2);
            town.neighbours[index].position = [f64::from(x) + 0.5, 0.0, f64::from(z) + 0.5];
            let erase = script.next_int_bounded(3) == 0;
            let id = town.neighbours[index].id;
            plant_path(script, town, id, erase);
        }
        11 => {
            let mut nearby: Vec<i32> = Vec::new();
            for neighbour in &town.neighbours {
                if script.next_int_bounded(4) != 0 {
                    nearby.push(neighbour.id);
                }
            }
            if script.next_boolean() {
                let at = script.next_int_bounded(nearby.len() as i32 + 1) as usize;
                nearby.insert(at, PIG);
            }
            if nearby.is_empty() && script.next_boolean() {
                town.body.mind.memories.erase(MemoryKind::Mobs);
            } else {
                town.body
                    .mind
                    .memories
                    .set(NEAREST_LIVING_ENTITIES, Entities(nearby));
            }
        }
        12 => {
            if script.next_int_bounded(3) == 0 {
                town.body.mind.memories.erase(MemoryKind::NearestBed);
            } else {
                let bed = near(script, town.body.block(), 2);
                town.body.mind.memories.set(NEAREST_BED, bed);
            }
        }
        13 => town.body.mind.memories.erase(MemoryKind::WalkTarget),
        14 => {
            if script.next_boolean() {
                town.body.mind.memories.erase(MemoryKind::LastWoken);
            } else {
                let woken = town.time - i64::from(script.next_int_bounded(150));
                town.body.mind.memories.set(LAST_WOKEN, woken);
            }
        }
        15 => {
            let dimension = if script.next_int_bounded(8) == 0 {
                NETHER
            } else {
                OVERWORLD
            };
            let pos = near(script, town.body.block(), 3);
            town.body.mind.memories.set(
                DOORS_TO_CLOSE,
                Positions(vec![GlobalPos {
                    dimension: dimension.to_owned(),
                    pos,
                }]),
            );
        }
        16 => town.body.sleeping = script.next_int_bounded(3) == 0,
        _ => {}
    }
}

fn walk(town: &Town) -> String {
    town.body
        .mind
        .memories
        .get(WALK_TARGET)
        .map_or("-".to_owned(), |walk| {
            let PositionTracker::Block([x, y, z]) = walk.target else {
                panic!("rest behaviours only walk to blocks");
            };
            format!(
                "{x},{y},{z}@{}/{}",
                walk.speed.to_bits() as i32,
                walk.close_enough
            )
        })
}

fn doors(town: &Town) -> String {
    let Some(doors) = town
        .body
        .mind
        .memories
        .get(DOORS_TO_CLOSE)
        .filter(|doors| !doors.0.is_empty())
    else {
        return "-".to_owned();
    };
    let mut listed: Vec<String> = doors
        .0
        .iter()
        .map(|at| {
            let [x, y, z] = at.pos;
            format!(
                "{}{x},{y},{z}",
                if at.dimension == OVERWORLD { "" } else { "N:" }
            )
        })
        .collect();
    listed.sort();
    listed.join(";")
}

fn field(town: &Town) -> String {
    let mut line = String::new();
    for x in -SPAN..=SPAN {
        for z in -SPAN..=SPAN {
            for y in 0..=1 {
                line.push(match town.rest.block([x, y, z]) {
                    RestBlock::Door(open) => {
                        if open {
                            'O'
                        } else {
                            'D'
                        }
                    }
                    RestBlock::Bed(occupied) => {
                        if occupied {
                            'B'
                        } else {
                            'b'
                        }
                    }
                    RestBlock::Air => '.',
                    RestBlock::Stone => '#',
                });
            }
        }
    }
    line
}

fn sorted_paths(event: String) -> String {
    if !event.starts_with("paths ") {
        return event;
    }
    let fields: Vec<&str> = event.split(' ').collect();
    let mut targets = fields[2..fields.len() - 2].to_vec();
    targets.sort();
    format!(
        "{} {} {} -> {}",
        fields[0],
        fields[1],
        targets.join(" "),
        fields[fields.len() - 1]
    )
}

fn ours(seed: i64, kinds: &HashMap<u16, town::KindFacts>) -> Vec<String> {
    let mut script = LegacyRandom::new(seed);
    let mut town = Town {
        body: Townie::new(7, seed + 10, &MEMORIES),
        neighbours: (0..NEIGHBOURS)
            .map(|index| {
                Townie::new(
                    20 + index as i32,
                    seed + 20 + index as i64 * 2,
                    &[MemoryKind::Path],
                )
            })
            .collect(),
        pois: Vec::new(),
        beds: HashMap::new(),
        kinds: kinds.clone(),
        level_random: LegacyRandom::new(seed + 2),
        time: 0,
        farm: town::farm::Farm::default(),
        rest: town::rest::Rest::default(),
        social: town::social::Social::default(),
    };
    town.rest.shuffle = LegacyRandom::new(seed + 5);
    let mut behaviors = behaviors();
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut script, &mut town);
        town.time += 1;
        let time = town.time;
        for behavior in &mut behaviors {
            if behavior.status() == Status::Stopped {
                behavior.try_start(&mut town, time);
            }
        }
        let mut running = String::new();
        for behavior in &mut behaviors {
            if behavior.status() == Status::Running {
                behavior.tick_or_stop(&mut town, time);
            }
            running.push(if behavior.status() == Status::Running {
                'R'
            } else {
                '.'
            });
        }
        let memories = &town.body.mind.memories;
        let slept = memories.get_copy(LAST_SLEPT).unwrap_or(-1);
        let woken = memories.get_copy(LAST_WOKEN).unwrap_or(-1);
        let cant_reach = memories
            .get_copy(CANT_REACH_WALK_TARGET_SINCE)
            .unwrap_or(-1);
        let mut events: Vec<String> = std::mem::take(&mut town.body.log)
            .into_iter()
            .map(sorted_paths)
            .collect();
        events.sort();
        let sleeping = if town.body.sleeping { "S" } else { "-" };
        let y = town.body.position[1].to_bits() as i64;
        lines.push(format!(
            "{seed} {tick} {running} {} {slept} {woken} {cant_reach} {} {sleeping} {y} {} | {}",
            walk(&town),
            doors(&town),
            field(&town),
            events.join(";")
        ));
    }
    lines
}

#[test]
fn villager_rest_matches_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/VillagerRestParity.java",
        &args,
        &[],
    );
    let kinds = Town::read_kinds(&vanilla);
    let vanilla: Vec<String> = vanilla
        .into_iter()
        .filter(|line| !line.starts_with("kind "))
        .collect();
    let lines: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed, &kinds)).collect();
    for marker in [
        "sleep ",
        " true",
        "wake",
        "jump",
        "paths ",
        "setBlock ",
        "/0 ",
        "/1 ",
    ] {
        assert!(
            lines.iter().any(|line| line.contains(marker)),
            "the scene never produced {marker}"
        );
    }
    compare_lines(&vanilla, &lines);
}
