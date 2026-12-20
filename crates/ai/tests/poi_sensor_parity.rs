use std::collections::HashSet;

use calcite_ai::brain::keys::{NEAREST_BED, SECONDARY_JOB_SITE};
use calcite_ai::brain::poi_sensors::{
    BedSeer, NearestBedSensor, SecondaryPoiSeer, SecondaryPoiSensor,
};
use calcite_ai::brain::{BrainBody, BrainView, MemoryKind, Mind, Sensor};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};

const SEEDS: [i64; 6] = [5, 81, -404, 1313, 27, 9000];
const TICKS: i32 = 1500;
const HOME: i32 = 0;
const SPREAD: i32 = 30;

struct Poi {
    pos: [i32; 3],
    kind: i32,
}

struct Sleeper {
    mind: Mind,
    level_random: LegacyRandom,
    path_script: LegacyRandom,
    time: i64,
    baby: bool,
    farmer: bool,
    block: [i32; 3],
    pois: Vec<Poi>,
    farmland: Vec<[i32; 3]>,
    placed: HashSet<[i32; 3]>,
    log: Vec<String>,
}

impl BrainView for Sleeper {
    fn mind(&self) -> &Mind {
        &self.mind
    }

    fn mind_mut(&mut self) -> &mut Mind {
        &mut self.mind
    }

    fn level_random(&mut self) -> &mut LegacyRandom {
        &mut self.level_random
    }

    fn game_time(&self) -> i64 {
        self.time
    }
}

fn chunk(axis: i32) -> i32 {
    axis >> 4
}

impl BrainBody for Sleeper {
    fn position(&self) -> [f64; 3] {
        self.block.map(f64::from)
    }

    fn block_position(&self) -> [i32; 3] {
        self.block
    }

    fn baby(&self) -> bool {
        self.baby
    }

    fn dimension(&self) -> String {
        String::new()
    }
}

impl BedSeer for Sleeper {
    fn homes_in_range(&mut self, radius: i32) -> Vec<([i32; 3], i32)> {
        let [cx, _, cz] = self.block;
        let reach = radius.div_euclid(16) + 1;
        let mut found = Vec::new();
        for z in chunk(cz) - reach..=chunk(cz) + reach {
            for x in chunk(cx) - reach..=chunk(cx) + reach {
                let mut in_chunk: Vec<&Poi> = self
                    .pois
                    .iter()
                    .filter(|poi| chunk(poi.pos[0]) == x && chunk(poi.pos[2]) == z)
                    .collect();
                in_chunk.sort_by_key(|poi| chunk(poi.pos[1]));
                for poi in in_chunk.into_iter().filter(|poi| poi.kind == HOME) {
                    let [dx, dy, dz] = [0, 1, 2].map(|axis| poi.pos[axis] - self.block[axis]);
                    let square = dx.abs() <= radius && dz.abs() <= radius;
                    if square && dx * dx + dy * dy + dz * dz <= radius * radius {
                        found.push((poi.pos, 1));
                    }
                }
            }
        }
        found
    }

    fn path_to_any(&mut self, targets: &[[i32; 3]], reach: i32) -> Option<([i32; 3], bool)> {
        let mut targets = targets.to_vec();
        targets.sort();
        let listed: Vec<String> = targets
            .iter()
            .map(|[x, y, z]| format!("{x},{y},{z}"))
            .collect();
        let outcome = self.path_script.next_int_bounded(4);
        let mut line = format!("path {reach}");
        for target in &listed {
            line.push(' ');
            line.push_str(target);
        }
        self.log.push(format!("{line} -> {outcome}"));
        if outcome == 0 {
            return None;
        }
        let target = targets[self.path_script.next_int_bounded(targets.len() as i32) as usize];
        Some((target, outcome != 1))
    }

    fn poi_at(&mut self, pos: [i32; 3]) -> bool {
        self.pois.iter().any(|poi| poi.pos == pos)
    }
}

impl SecondaryPoiSeer for Sleeper {
    fn secondary_poi_at(&self, pos: [i32; 3]) -> bool {
        self.farmer && self.placed.contains(&pos)
    }
}

fn around(script: &mut LegacyRandom, spread: i32) -> i32 {
    script.next_int_bounded(spread * 2 + 1) - spread
}

fn poi_pos(script: &mut LegacyRandom) -> [i32; 3] {
    let x = around(script, SPREAD);
    let y = script.next_int_bounded(3) - 1;
    [x, y, around(script, SPREAD)]
}

fn change(script: &mut LegacyRandom, body: &mut Sleeper) {
    match script.next_int_bounded(12) {
        0 => body.baby = script.next_int_bounded(4) != 0,
        1 => {
            let x = (body.block[0] + around(script, 6)).clamp(-20, 20);
            let z = (body.block[2] + around(script, 6)).clamp(-20, 20);
            let y = script.next_int_bounded(2);
            body.block = [x, y, z];
        }
        2 | 3 => {
            let pos = poi_pos(script);
            body.pois.push(Poi { pos, kind: HOME });
        }
        4 => {
            let pos = poi_pos(script);
            body.pois.push(Poi { pos, kind: 1 });
        }
        5 => {
            if !body.pois.is_empty() {
                let index = script.next_int_bounded(body.pois.len() as i32) as usize;
                body.pois.remove(index);
            }
        }
        6 => {
            let [x, y, z] = body.block;
            let dx = around(script, 5);
            let dy = script.next_int_bounded(5) - 2;
            let dz = around(script, 5);
            body.farmland.push([x + dx, y + dy, z + dz]);
            body.placed.insert([x + dx, y + dy, z + dz]);
        }
        7 => {
            if !body.farmland.is_empty() {
                let index = script.next_int_bounded(body.farmland.len() as i32) as usize;
                let removed = body.farmland.remove(index);
                body.placed.remove(&removed);
            }
        }
        8 => body.farmer = script.next_int_bounded(3) != 0,
        _ => {}
    }
}

fn memories(mind: &Mind) -> String {
    let bed = mind
        .memories
        .get_copy(NEAREST_BED)
        .map_or("-".to_owned(), |[x, y, z]| format!("{x},{y},{z}"));
    let sites = match mind.memories.get(SECONDARY_JOB_SITE) {
        Some(sites) => sites
            .0
            .iter()
            .map(|site| format!("{},{},{};", site.pos[0], site.pos[1], site.pos[2]))
            .collect(),
        None => "-".to_owned(),
    };
    format!("{bed} {sites}")
}

fn ours(seed: i64) -> Vec<String> {
    let mut script = LegacyRandom::new(seed);
    let mut mind = Mind::default();
    mind.memories.register(MemoryKind::NearestBed);
    mind.memories.register(MemoryKind::SecondaryJobSite);
    let mut body = Sleeper {
        mind,
        level_random: LegacyRandom::new(seed + 2),
        path_script: LegacyRandom::new(seed + 3),
        time: 0,
        baby: true,
        farmer: true,
        block: [0, 0, 0],
        pois: Vec::new(),
        farmland: Vec::new(),
        placed: HashSet::new(),
        log: Vec::new(),
    };
    let mut beds = NearestBedSensor::default();
    let mut sites = SecondaryPoiSensor;
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut script, &mut body);
        body.time += 1;
        if script.next_int_bounded(3) == 0 {
            body.mind.memories.erase(MemoryKind::NearestBed);
        }
        Sensor::<Sleeper>::sense(&mut beds, &mut body);
        Sensor::<Sleeper>::sense(&mut sites, &mut body);
        lines.push(format!(
            "{seed} {tick} {} | {}",
            memories(&body.mind),
            body.log.join(";")
        ));
        body.log.clear();
    }
    lines
}

#[test]
fn poi_sensors_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/PoiSensorParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    assert!(
        ours.iter().any(|line| line.contains("-> 3")),
        "no path ever reached a bed"
    );
    assert!(
        ours.iter()
            .any(|line| line.contains(';') && !line.contains(" - ")),
        "no secondary job site was ever seen"
    );
    compare_lines(&vanilla, &ours);
}
