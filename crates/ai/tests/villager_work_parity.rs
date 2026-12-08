use crate::town;

use std::collections::HashMap;

use calcite_ai::brain::keys::{
    JOB_SITE, LAST_WORKED_AT_POI, LOOK_TARGET, SECONDARY_JOB_SITE, WALK_TARGET,
};
use calcite_ai::brain::mobs::villager::{HarvestFarmland, UseBonemeal, WorkAtPoi};
use calcite_ai::brain::{
    Behavior, GlobalPos, MemoryKind, PositionTracker, Positions, Status, Timed,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use town::farm::{AIR, Block, Farm, ITEM_NAMES, SLOTS};
use town::{FARMER, NETHER, NONE, OVERWORLD, Town, Townie, around};

const SEEDS: [i64; 6] = [12, 99, -321, 2048, 55, 6006];
const TICKS: i32 = 1500;
const SPAN: i32 = 3;
const STOCK: [u32; 5] = [0, 1, 2, 3, 4];
const MEMORIES: [MemoryKind; 5] = [
    MemoryKind::JobSite,
    MemoryKind::LookTarget,
    MemoryKind::WalkTarget,
    MemoryKind::SecondaryJobSite,
    MemoryKind::LastWorkedAtPoi,
];

fn random_block(script: &mut LegacyRandom) -> Block {
    match script.next_int_bounded(5) {
        0 => Block::Air,
        1 => Block::Farmland,
        2 => Block::Stone,
        _ => Block::Crop(script.next_int_bounded(8)),
    }
}

fn fill(farm: &mut Farm) {
    for x in -SPAN..=SPAN {
        for z in -SPAN..=SPAN {
            for y in -2..=2 {
                let block = match y {
                    -2 => Block::Stone,
                    -1 => Block::Farmland,
                    _ => Block::Air,
                };
                farm.blocks.insert([x, y, z], block);
            }
        }
    }
}

fn change(script: &mut LegacyRandom, town: &mut Town) {
    match script.next_int_bounded(14) {
        0 | 1 => {
            let x = around(script, SPAN - 1);
            let z = around(script, SPAN - 1);
            let dx = f64::from(around(script, 1)) * 0.25;
            let dz = f64::from(around(script, 1)) * 0.25;
            town.body.position = [f64::from(x) + 0.5 + dx, 0.0, f64::from(z) + 0.5 + dz];
        }
        2..=4 => {
            let x = around(script, SPAN);
            let y = script.next_int_bounded(3) - 1;
            let z = around(script, SPAN);
            let block = random_block(script);
            town.farm.blocks.insert([x, y, z], block);
        }
        5 => {
            let slot = script.next_int_bounded(SLOTS as i32) as usize;
            let item = STOCK[script.next_int_bounded(STOCK.len() as i32) as usize];
            town.farm.inventory[slot] = if item == AIR {
                (AIR, 0)
            } else {
                (item, 1 + script.next_int_bounded(3))
            };
        }
        6 => {
            let [x, _, z] = town.body.block();
            let dx = around(script, 1);
            let dz = around(script, 1);
            let dimension = if script.next_int_bounded(8) == 0 {
                NETHER
            } else {
                OVERWORLD
            };
            town.body.mind.memories.set(
                JOB_SITE,
                GlobalPos {
                    dimension: dimension.to_owned(),
                    pos: [x + dx, 0, z + dz],
                },
            );
        }
        7 => {
            let kind = if script.next_boolean() {
                MemoryKind::LookTarget
            } else {
                MemoryKind::WalkTarget
            };
            town.body.mind.memories.erase(kind);
        }
        8 => {
            let site = GlobalPos {
                dimension: OVERWORLD.to_owned(),
                pos: town.body.block(),
            };
            town.body
                .mind
                .memories
                .set(SECONDARY_JOB_SITE, Positions(vec![site]));
        }
        9 => town.body.mind.memories.erase(MemoryKind::SecondaryJobSite),
        10 => {
            town.body.profession = if script.next_int_bounded(4) == 0 {
                NONE
            } else {
                FARMER
            }
        }
        11 => town.farm.griefing = script.next_int_bounded(5) != 0,
        12 => town.farm.restocks = script.next_boolean(),
        _ => {}
    }
}

fn block_of(tracker: PositionTracker) -> String {
    let PositionTracker::Block([x, y, z]) = tracker else {
        panic!("work behaviours only track blocks");
    };
    format!("{x},{y},{z}")
}

fn inventory(farm: &Farm) -> String {
    farm.inventory
        .iter()
        .map(|&(item, count)| {
            if item == AIR || count <= 0 {
                "-,".to_owned()
            } else {
                format!("{}x{count},", ITEM_NAMES[item as usize])
            }
        })
        .collect()
}

fn crops(farm: &Farm) -> String {
    let mut line = String::new();
    for x in -SPAN..=SPAN {
        for z in -SPAN..=SPAN {
            for y in -1..=1 {
                line.push_str(&match farm.block([x, y, z]) {
                    Block::Crop(age) => age.to_string(),
                    Block::Air => ".".to_owned(),
                    Block::Farmland => "f".to_owned(),
                    Block::Stone => "#".to_owned(),
                });
            }
        }
    }
    line
}

fn ours(seed: i64) -> Vec<String> {
    let mut script = LegacyRandom::new(seed);
    let mut body = Townie::new(7, seed + 10, &MEMORIES);
    body.profession = FARMER;
    let mut town = Town {
        body,
        neighbours: Vec::new(),
        pois: Vec::new(),
        beds: HashMap::new(),
        kinds: HashMap::new(),
        level_random: LegacyRandom::new(seed + 2),
        time: 0,
        farm: Farm::default(),
        rest: town::rest::Rest::default(),
        social: town::social::Social::default(),
    };
    fill(&mut town.farm);
    let mut behaviors: Vec<Box<dyn Behavior<Town>>> = vec![
        Box::new(Timed::new(WorkAtPoi::new())),
        Box::new(Timed::new(WorkAtPoi::at_composter())),
        Box::new(Timed::new(HarvestFarmland::default())),
        Box::new(Timed::new(UseBonemeal::default())),
    ];
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut script, &mut town);
        town.time += 1;
        town.farm.tick_count += 1;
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
        let walk = memories.get(WALK_TARGET).map_or("-".to_owned(), |walk| {
            format!(
                "{}@{}/{}",
                block_of(walk.target),
                walk.speed.to_bits() as i32,
                walk.close_enough
            )
        });
        let look = memories
            .get_copy(LOOK_TARGET)
            .map_or("-".to_owned(), block_of);
        let worked = memories.get_copy(LAST_WORKED_AT_POI).unwrap_or(-1);
        lines.push(format!(
            "{seed} {tick} {running} {walk} {look} {worked} {} {} | {}",
            inventory(&town.farm),
            crops(&town.farm),
            town.body.log.join(";")
        ));
        town.body.log.clear();
    }
    lines
}

#[test]
fn villager_work_matches_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/VillagerWorkParity.java",
        &args,
        &[],
    );
    let lines: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    for marker in [
        "work sound",
        "workstation",
        "restock",
        "destroyBlock",
        "setBlock",
        "levelEvent 1505",
        "hold mainhand bone_meal",
    ] {
        assert!(
            lines.iter().any(|line| line.contains(marker)),
            "the scene never produced {marker}"
        );
    }
    compare_lines(&vanilla, &lines);
}
