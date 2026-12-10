use crate::town;

use std::collections::HashMap;

use calcite_ai::brain::keys::{
    HOME, JOB_SITE, LOOK_TARGET, MEETING_POINT, NEAREST_LIVING_ENTITIES, POTENTIAL_JOB_SITE,
    WALK_TARGET,
};
use calcite_ai::brain::mobs::villager::{
    AcquirePoi, AssignProfessionFromJobSite, GoToPotentialJobSite, PoiCheck, PoiCompetitorScan,
    PoiKinds, ResetProfession, ValidateNearbyPoi, YieldJobSite,
};
use calcite_ai::brain::{
    Activity, Behavior, Entities, GlobalPos, MemoryKind, Mind, OneShot, PositionTracker, Status,
    Timed,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use town::{
    BLAST_FURNACE, COMPOSTER, HOME as HOME_KIND, MEETING, NETHER, OVERWORLD, PROFESSIONS, Town,
    Townie, around,
};

const SEEDS: [i64; 6] = [5, 81, -404, 1313, 27, 9000];
const TICKS: i32 = 1500;
const NEIGHBOURS: usize = 3;
const PIG: i32 = 40;
const USED_KINDS: [u16; 4] = [HOME_KIND, MEETING, COMPOSTER, BLAST_FURNACE];
const ACTIVITIES: [Activity; 5] = [
    Activity::Idle,
    Activity::Work,
    Activity::Play,
    Activity::Rest,
    Activity::Meet,
];
const FULL: [MemoryKind; 7] = [
    MemoryKind::JobSite,
    MemoryKind::PotentialJobSite,
    MemoryKind::Home,
    MemoryKind::MeetingPoint,
    MemoryKind::Mobs,
    MemoryKind::WalkTarget,
    MemoryKind::LookTarget,
];
const PARTIAL: [MemoryKind; 4] = [
    MemoryKind::JobSite,
    MemoryKind::PotentialJobSite,
    MemoryKind::WalkTarget,
    MemoryKind::LookTarget,
];

type Behaviors = Vec<Box<dyn Behavior<Town>>>;

fn behaviors() -> Behaviors {
    let acquirable = PoiKinds(vec![COMPOSTER, BLAST_FURNACE]);
    vec![
        Box::new(OneShot::new(ValidateNearbyPoi::new(
            PoiKinds(vec![COMPOSTER]),
            JOB_SITE,
        ))),
        Box::new(OneShot::new(ValidateNearbyPoi::new(
            acquirable.clone(),
            POTENTIAL_JOB_SITE,
        ))),
        Box::new(OneShot::new(PoiCompetitorScan)),
        Box::new(OneShot::new(AcquirePoi::validating(
            acquirable,
            JOB_SITE,
            POTENTIAL_JOB_SITE,
            true,
            None,
            PoiCheck::Any,
        ))),
        Box::new(Timed::lasting(GoToPotentialJobSite::new(0.5), 1200, 1200)),
        Box::new(OneShot::new(YieldJobSite::new(0.5))),
        Box::new(OneShot::new(AcquirePoi::new(
            PoiKinds(vec![HOME_KIND]),
            HOME,
            false,
            Some(14),
            PoiCheck::FreeBed,
        ))),
        Box::new(OneShot::new(AcquirePoi::new(
            PoiKinds(vec![MEETING]),
            MEETING_POINT,
            true,
            Some(14),
            PoiCheck::Any,
        ))),
        Box::new(OneShot::new(AssignProfessionFromJobSite)),
        Box::new(OneShot::new(ResetProfession)),
    ]
}

fn plantable(script: &mut LegacyRandom, town: &Town) -> GlobalPos {
    let nether = script.next_int_bounded(6) == 0;
    let pos = if !town.pois.is_empty() && script.next_int_bounded(4) != 0 {
        town.pois[script.next_int_bounded(town.pois.len() as i32) as usize].pos
    } else {
        let [x, y, z] = town.body.block();
        let dx = around(script, 3);
        [x + dx, y, z + around(script, 3)]
    };
    GlobalPos {
        dimension: if nether { NETHER } else { OVERWORLD }.to_owned(),
        pos,
    }
}

fn add_poi(script: &mut LegacyRandom, town: &mut Town) {
    let kind = USED_KINDS[script.next_int_bounded(USED_KINDS.len() as i32) as usize];
    let x = around(script, 30);
    let y = script.next_int_bounded(3) - 1;
    let pos = [x, y, around(script, 30)];
    town.add_poi(pos, kind, script.next_int_bounded(4) == 0);
    if kind == HOME_KIND && script.next_int_bounded(5) != 0 {
        town.beds.insert(pos, script.next_int_bounded(3) == 0);
    }
}

fn plant_neighbour(script: &mut LegacyRandom, town: &mut Town, index: usize) {
    match script.next_int_bounded(6) {
        0 => {
            let at = plantable(script, town);
            town.neighbours[index].mind.memories.set(JOB_SITE, at);
        }
        1 => town.neighbours[index]
            .mind
            .memories
            .erase(MemoryKind::JobSite),
        2 => {
            let at = plantable(script, town);
            town.neighbours[index]
                .mind
                .memories
                .set(POTENTIAL_JOB_SITE, at);
        }
        3 => town.neighbours[index]
            .mind
            .memories
            .erase(MemoryKind::PotentialJobSite),
        4 => {
            town.neighbours[index].profession = script.next_int_bounded(PROFESSIONS) as u32;
            town.neighbours[index].xp = script.next_int_bounded(3) * 5;
        }
        _ => town.neighbours[index].alive = script.next_int_bounded(5) != 0,
    }
}

fn plant_body(script: &mut LegacyRandom, town: &mut Town) {
    match script.next_int_bounded(5) {
        0 => {
            let at = plantable(script, town);
            town.body.mind.memories.set(JOB_SITE, at);
        }
        1 => town.body.mind.memories.erase(MemoryKind::JobSite),
        2 => {
            let at = plantable(script, town);
            town.body.mind.memories.set(POTENTIAL_JOB_SITE, at);
        }
        3 => town.body.mind.memories.erase(MemoryKind::PotentialJobSite),
        _ => {
            let kind = if script.next_boolean() {
                MemoryKind::Home
            } else {
                MemoryKind::MeetingPoint
            };
            town.body.mind.memories.erase(kind);
        }
    }
}

fn set_nearby(script: &mut LegacyRandom, town: &mut Town) {
    let mut nearby = Vec::new();
    for neighbour in &town.neighbours {
        if script.next_int_bounded(4) != 0 {
            nearby.push(neighbour.id);
        }
    }
    if script.next_boolean() {
        let at = script.next_int_bounded(nearby.len() as i32 + 1) as usize;
        nearby.insert(at, PIG);
    }
    if script.next_int_bounded(5) == 0 {
        nearby.insert(0, town.body.id);
    }
    town.body
        .mind
        .memories
        .set(NEAREST_LIVING_ENTITIES, Entities(nearby));
}

fn change(script: &mut LegacyRandom, town: &mut Town) {
    match script.next_int_bounded(20) {
        0 => {
            let [bx, _, bz] = town.body.block();
            let x = (bx + around(script, 6)).clamp(-20, 20);
            let z = (bz + around(script, 6)).clamp(-20, 20);
            let y = script.next_int_bounded(2);
            town.body.position = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
        }
        1 | 2 => add_poi(script, town),
        3 => {
            if !town.pois.is_empty() {
                let index = script.next_int_bounded(town.pois.len() as i32) as usize;
                town.pois.remove(index);
            }
        }
        4 => {
            if !town.pois.is_empty() {
                let pos = town.pois[script.next_int_bounded(town.pois.len() as i32) as usize].pos;
                if town.beds.contains_key(&pos) {
                    let occupied = script.next_boolean();
                    town.beds.insert(pos, occupied);
                }
            }
        }
        5 => town.body.baby = script.next_int_bounded(4) == 0,
        6 => town.body.sleeping = script.next_int_bounded(3) == 0,
        7 => {
            town.body.profession = script.next_int_bounded(PROFESSIONS) as u32;
            town.body.xp = if script.next_int_bounded(3) == 0 {
                5
            } else {
                0
            };
            town.body.tier = if script.next_int_bounded(3) == 0 {
                2
            } else {
                1
            };
        }
        8 => {
            let index = script.next_int_bounded(NEIGHBOURS as i32) as usize;
            let [x, y, z] = town.body.block();
            let dx = around(script, 4);
            let dz = around(script, 4);
            town.neighbours[index].position = [
                f64::from(x + dx) + 0.5,
                f64::from(y),
                f64::from(z + dz) + 0.5,
            ];
            town.neighbours[index].sleeping = script.next_int_bounded(3) == 0;
        }
        9 | 10 => {
            let index = script.next_int_bounded(NEIGHBOURS as i32) as usize;
            plant_neighbour(script, town, index);
        }
        11 | 12 => plant_body(script, town),
        13 => {
            let activity = ACTIVITIES[script.next_int_bounded(ACTIVITIES.len() as i32) as usize];
            town.body.mind.set_default_activity(activity);
            town.body.mind.use_default_activity();
        }
        14 => set_nearby(script, town),
        15 => {
            if let Some(pos) = town
                .body
                .mind
                .memories
                .get(POTENTIAL_JOB_SITE)
                .map(|at| at.pos)
            {
                let shift = f64::from(around(script, 2)) * 0.5;
                town.body.position = [
                    f64::from(pos[0]) + 0.5 + shift,
                    f64::from(pos[1]),
                    f64::from(pos[2]) + 0.5,
                ];
            }
        }
        16 => {
            let index = script.next_int_bounded(NEIGHBOURS as i32) as usize;
            if !town.pois.is_empty() {
                let pos = town.pois[script.next_int_bounded(town.pois.len() as i32) as usize].pos;
                town.neighbours[index].position = [
                    f64::from(pos[0]) + 0.5,
                    f64::from(pos[1]) + 0.3,
                    f64::from(pos[2]) + 0.5,
                ];
                town.neighbours[index].sleeping = script.next_boolean();
            }
        }
        _ => {}
    }
}

fn global(at: Option<&GlobalPos>) -> String {
    at.map_or("-".to_owned(), |at| {
        let [x, y, z] = at.pos;
        let prefix = if at.dimension == OVERWORLD { "" } else { "N:" };
        format!("{prefix}{x},{y},{z}")
    })
}

fn block(tracker: PositionTracker) -> String {
    let PositionTracker::Block([x, y, z]) = tracker else {
        panic!("villager poi behaviours only track blocks");
    };
    format!("{x},{y},{z}")
}

fn memories(mind: &Mind, full: bool) -> String {
    let memories = &mind.memories;
    let walk = memories.get(WALK_TARGET).map_or("-".to_owned(), |walk| {
        format!(
            "{}@{}/{}",
            block(walk.target),
            walk.speed.to_bits() as i32,
            walk.close_enough
        )
    });
    let look = memories.get_copy(LOOK_TARGET).map_or("-".to_owned(), block);
    let mut line = format!(
        "{} {} {walk} {look}",
        global(memories.get(JOB_SITE)),
        global(memories.get(POTENTIAL_JOB_SITE))
    );
    if full {
        line.push_str(&format!(
            " {} {}",
            global(memories.get(HOME)),
            global(memories.get(MEETING_POINT))
        ));
    }
    line
}

fn pois(town: &Town) -> String {
    town.pois
        .iter()
        .map(|poi| format!("{},{},{}:{}", poi.pos[0], poi.pos[1], poi.pos[2], poi.free))
        .collect::<Vec<_>>()
        .join(" ")
}

fn ours(seed: i64, kinds: &HashMap<u16, town::KindFacts>) -> Vec<String> {
    let mut script = LegacyRandom::new(seed);
    let mut town = Town {
        body: Townie::new(7, seed + 10, &FULL),
        neighbours: (0..NEIGHBOURS)
            .map(|index| Townie::new(20 + index as i32, seed + 20 + index as i64 * 2, &PARTIAL))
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
        let mut line = format!(
            "{seed} {tick} {running} {} p{}",
            memories(&town.body.mind, true),
            town.body.profession
        );
        for neighbour in &mut town.neighbours {
            line.push_str(&format!(
                " | {} {}",
                memories(&neighbour.mind, false),
                neighbour.log.join(";")
            ));
            neighbour.log.clear();
        }
        line.push_str(&format!(" | {} | {}", pois(&town), town.body.log.join(";")));
        town.body.log.clear();
        lines.push(line);
    }
    lines
}

#[test]
fn villager_poi_behaviours_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/VillagerPoiParity.java",
        &args,
        &[],
    );
    let kinds = Town::read_kinds(&vanilla);
    let mut lines: Vec<String> = vanilla
        .iter()
        .filter(|line| line.starts_with("kind "))
        .cloned()
        .collect();
    lines.extend(SEEDS.iter().flat_map(|&seed| ours(seed, &kinds)));
    for marker in [
        "event 14",
        "profession",
        "paths",
        "path ",
        "-> 2",
        "refresh",
        "N:",
    ] {
        assert!(
            lines.iter().any(|line| line.contains(marker)),
            "the scene never produced {marker}"
        );
    }
    compare_lines(&vanilla, &lines);
}
