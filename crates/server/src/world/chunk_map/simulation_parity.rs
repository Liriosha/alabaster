use calcite_parity::{compare_lines, run_java};

use super::{ChunkMap, ChunkPos, KINDS, RULES, Ticket, TicketKind};

const MANIFEST_DIR: &str = env!("CARGO_MANIFEST_DIR");
const STEPS: usize = 700;
const DUMP_EVERY: usize = 7;
const RUN_EVERY: u32 = 3;
const SPREAD: i32 = 40;
const KIND_NAMES: [&str; 3] = ["player_simulation", "forced", "portal"];
const KIND_LEVELS: [[u8; 2]; 3] = [[21, 27], [31, 31], [30, 30]];

struct Draws(u64);

impl Draws {
    fn next(&mut self, bound: u32) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as u32) % bound
    }
}

fn kinds() -> [TicketKind; 3] {
    [
        KINDS.player_simulation,
        KINDS.forced,
        RULES
            .ticket_named("minecraft:portal")
            .expect("vanilla has portal tickets"),
    ]
}

fn dump(map: &ChunkMap) -> String {
    let mut line = "order".to_owned();
    for ((x, z), level) in map.simulation.chunks() {
        line.push_str(&format!(" {x},{z}:{level}"));
    }
    line
}

#[test]
fn simulation_chunk_order_matches_vanilla() {
    let kinds = kinds();
    let mut draws = Draws(0x5EED);
    let mut map = ChunkMap::new(10, 10, true);
    let mut held: Vec<(usize, u8, ChunkPos)> = Vec::new();
    let mut script = String::new();
    let mut ours = Vec::new();
    for step in 0..STEPS {
        let shrinking = step > STEPS / 2 && step < STEPS * 3 / 4;
        let removes = !held.is_empty() && draws.next(10) < if shrinking { 8 } else { 3 };
        if removes {
            let (kind, level, pos) = held.swap_remove(draws.next(held.len() as u32) as usize);
            script.push_str(&format!(
                "remove {} {level} {} {}\n",
                KIND_NAMES[kind], pos.0, pos.1
            ));
            map.remove_now(pos, Ticket::new(kinds[kind], level));
        } else {
            let kind = draws.next(3) as usize;
            let level = KIND_LEVELS[kind][draws.next(2) as usize];
            let pos = if draws.next(8) == 0 {
                (0, 0)
            } else {
                (
                    draws.next(SPREAD as u32) as i32 - SPREAD / 2,
                    draws.next(SPREAD as u32) as i32 - SPREAD / 2,
                )
            };
            script.push_str(&format!(
                "add {} {level} {} {}\n",
                KIND_NAMES[kind], pos.0, pos.1
            ));
            if map.add_now(pos, Ticket::new(kinds[kind], level)) {
                held.push((kind, level, pos));
            }
        }
        if draws.next(RUN_EVERY) == 0 {
            script.push_str("run\n");
            map.run_simulation();
        }
        if step % DUMP_EVERY == 0 {
            script.push_str("run\ndump\n");
            map.run_simulation();
            ours.push(dump(&map));
        }
    }
    for (kind, level, pos) in held {
        script.push_str(&format!(
            "remove {} {level} {} {}\n",
            KIND_NAMES[kind], pos.0, pos.1
        ));
        map.remove_now(pos, Ticket::new(kinds[kind], level));
    }
    script.push_str("run\ndump\n");
    map.run_simulation();
    ours.push(dump(&map));
    let vanilla = run_java(
        MANIFEST_DIR,
        "tests/SimulationOrderParity.java",
        &[],
        script.as_bytes(),
    );
    compare_lines(&vanilla, &ours);
}
