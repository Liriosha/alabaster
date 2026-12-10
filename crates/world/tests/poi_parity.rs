use std::fs;
use std::path::Path;

use calcite_parity::{Helper, compare_lines, scratch_dir};
use calcite_random::{LegacyRandom, RandomSource};
use calcite_world::{ChunkStorage, Occupancy, PoiManager};

const SEEDS: [i64; 4] = [1, 42, -7, 90_210];
const STEPS: i32 = 1500;
const TYPES: [u16; 5] = [0, 8, 13, 14, 18];
const OCCUPANCIES: [(Occupancy, &str); 3] = [
    (Occupancy::HasSpace, "HAS_SPACE"),
    (Occupancy::IsOccupied, "IS_OCCUPIED"),
    (Occupancy::Any, "ANY"),
];
const MIN_SECTION: i32 = -4;
const MAX_SECTION: i32 = 19;
const REGION_SPAN: i32 = 32;

struct Script {
    random: LegacyRandom,
    placed: Vec<[i32; 3]>,
    lines: Vec<String>,
}

fn type_for([x, y, z]: [i32; 3]) -> u16 {
    TYPES[(x >> 4)
        .wrapping_mul(7)
        .wrapping_add((y >> 4).wrapping_mul(3))
        .wrapping_add((z >> 4).wrapping_mul(5))
        .rem_euclid(TYPES.len() as i32) as usize]
}

fn show([x, y, z]: [i32; 3]) -> String {
    format!("{x},{y},{z}")
}

fn shown(pos: Option<[i32; 3]>) -> String {
    pos.map_or("none".to_owned(), show)
}

impl Script {
    fn pos(&mut self) -> [i32; 3] {
        let x = self.random.next_int_bounded(96) - 48;
        let y = self.random.next_int_bounded(64) - 16;
        let z = self.random.next_int_bounded(96) - 48;
        [x, y, z]
    }

    fn kind(&mut self) -> u16 {
        TYPES[self.random.next_int_bounded(TYPES.len() as i32) as usize]
    }

    fn occupancy(&mut self) -> (Occupancy, &'static str) {
        OCCUPANCIES[self.random.next_int_bounded(3) as usize]
    }

    fn query(&mut self) -> (u16, [i32; 3], i32) {
        let kind = self.kind();
        let center = self.pos();
        let radius = self.random.next_int_bounded(48);
        (kind, center, radius)
    }

    fn step(&mut self, manager: &mut PoiManager, index: i32) {
        let op = self.random.next_int_bounded(10);
        if op < 4 || self.placed.is_empty() {
            let pos = self.pos();
            let kind = type_for(pos);
            let added = manager.add(pos, kind);
            if added {
                self.placed.push(pos);
            }
            self.lines
                .push(format!("{index} add {} {kind} {added}", show(pos)));
        } else if op == 4 {
            let pos = self
                .placed
                .remove(self.random.next_int_bounded(self.placed.len() as i32) as usize);
            manager.remove(pos);
            self.lines.push(format!("{index} remove {}", show(pos)));
        } else if op == 5 {
            let (kind, center, radius) = self.query();
            let taken = manager.take(&|held| held == kind, |_, _| true, center, radius);
            self.lines.push(format!(
                "{index} take {kind} {} {radius} {}",
                show(center),
                shown(taken)
            ));
        } else if op == 6 {
            let pos = self.placed[self.random.next_int_bounded(self.placed.len() as i32) as usize];
            let released = match manager.record_at(pos) {
                Some(_) => manager.release(pos).to_string(),
                None => "missing".to_owned(),
            };
            self.lines
                .push(format!("{index} release {} {released}", show(pos)));
        } else if op == 7 {
            let (kind, center, radius) = self.query();
            let (occupancy, name) = self.occupancy();
            let closest =
                manager.find_closest(&|held| held == kind, |_| true, center, radius, occupancy);
            self.lines.push(format!(
                "{index} closest {kind} {} {radius} {name} {}",
                show(center),
                shown(closest)
            ));
        } else if op == 8 {
            let (kind, center, radius) = self.query();
            let (occupancy, name) = self.occupancy();
            let mut line = format!("{index} range {kind} {} {radius} {name}", show(center));
            for record in manager.in_range(&|held| held == kind, center, radius, occupancy) {
                line.push_str(&format!(" {}/{}", show(record.pos), record.free_tickets));
            }
            self.lines.push(line);
        } else {
            let (kind, center, radius) = self.query();
            let (occupancy, name) = self.occupancy();
            let picked = manager.random(
                &|held| held == kind,
                |_| true,
                occupancy,
                center,
                radius,
                &mut self.random,
            );
            self.lines.push(format!(
                "{index} random {kind} {} {radius} {name} {}",
                show(center),
                shown(picked)
            ));
        }
    }
}

fn ours(seed: i64, folder: &Path) -> Vec<String> {
    let mut script = Script {
        random: LegacyRandom::new(seed),
        placed: Vec::new(),
        lines: Vec::new(),
    };
    let mut manager = PoiManager::new(folder.to_path_buf(), MIN_SECTION, MAX_SECTION);
    for index in 0..STEPS {
        script.step(&mut manager, index);
    }
    assert!(manager.flush_all().is_empty(), "ours saves");
    manager.close().expect("ours closes");
    script.lines.push("reopen".to_owned());
    let mut manager = PoiManager::new(folder.to_path_buf(), MIN_SECTION, MAX_SECTION);
    for index in STEPS..STEPS * 2 {
        script.step(&mut manager, index);
    }
    assert!(manager.flush_all().is_empty(), "ours saves");
    manager.close().expect("ours closes");
    script.lines
}

fn compare_folders(vanilla: &Path, ours: &Path) {
    let mut vanilla_storage = ChunkStorage::new(vanilla.to_path_buf());
    let mut our_storage = ChunkStorage::new(ours.to_path_buf());
    let mut chunks = 0;
    for region_x in -2..2 {
        for region_z in -2..2 {
            for x in region_x * REGION_SPAN..(region_x + 1) * REGION_SPAN {
                for z in region_z * REGION_SPAN..(region_z + 1) * REGION_SPAN {
                    let expected = vanilla_storage
                        .read(x, z)
                        .expect("vanilla's poi file reads");
                    let actual = our_storage.read(x, z).expect("our poi file reads");
                    assert!(
                        expected == actual,
                        "poi chunk {x} {z} differs
vanilla: {expected:?}
ours:    {actual:?}"
                    );
                    chunks += usize::from(expected.is_some());
                }
            }
        }
    }
    assert!(chunks > 0, "the script saved some chunks");
}

#[test]
fn poi_manager_matches_vanilla() {
    let root = scratch_dir("poi-parity");
    let mut args = vec![STEPS.to_string()];
    let mut folders = Vec::new();
    for seed in SEEDS {
        let vanilla_folder = root.join(format!("vanilla-{seed}"));
        let our_folder = root.join(format!("ours-{seed}"));
        fs::create_dir_all(&vanilla_folder).expect("scratch is writable");
        fs::create_dir_all(&our_folder).expect("scratch is writable");
        args.push(seed.to_string());
        args.push(vanilla_folder.to_string_lossy().into_owned());
        folders.push((seed, vanilla_folder, our_folder));
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let written: Vec<&Path> = folders
        .iter()
        .map(|(_, vanilla_folder, _)| vanilla_folder.as_path())
        .collect();
    let vanilla = Helper {
        manifest_dir: env!("CARGO_MANIFEST_DIR"),
        source: "tests/PoiParity.java",
        args: &args,
        input: &[],
        reads: &[],
        writes: &written,
    }
    .run();
    let mut lines = Vec::new();
    for (seed, vanilla_folder, our_folder) in folders {
        lines.push(format!("seed {seed}"));
        lines.extend(ours(seed, &our_folder));
        compare_folders(&vanilla_folder, &our_folder);
    }
    compare_lines(&vanilla, &lines);
}
