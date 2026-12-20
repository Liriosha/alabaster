use std::fmt::Write;

use calcite_data::BlockState;
use calcite_items::{ItemStack, Value};
use calcite_loot::loot_tables;
use std::cell::Cell;

use calcite_loot::{BlockSource, EntityParams, ExplorationRequest, FoundMap, LootParams, fill};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};

const FOLDERS: [&str; 10] = [
    "chests/",
    "barrels/",
    "dispensers/",
    "pots/",
    "spawners/",
    "archaeology/",
    "equipment/",
    "gameplay/",
    "charged_creeper/",
    "brush/",
];
const SEEDS: [i64; 5] = [1, 42, -7, 123_456_789, -8_935_476_845_738_935];
const LUCKS: [f32; 2] = [0.0, 1.5];
const SIZES: [usize; 2] = [27, 9];
const FILLED: [usize; 3] = [0, 5, 13];
const NEXT_BOUND: i32 = 1_000_000;
const EXPLORED: [&str; 5] = [
    "minecraft:chests/abandoned_camp_common_chest",
    "minecraft:chests/abandoned_camp_secret_chest",
    "minecraft:chests/shipwreck_map",
    "minecraft:chests/underwater_ruin_big",
    "minecraft:chests/underwater_ruin_small",
];
const ORIGINS: [[f64; 3]; 2] = [[12.5, 64.5, -40.5], [-300.5, 70.5, 1000.5]];
const CHUNK: i32 = 16;
const MISSING_EVERY: i32 = 3;

#[derive(Default)]
struct Shell {
    explore: bool,
    next_id: Cell<i32>,
}

impl BlockSource for Shell {
    fn weather(&self) -> (bool, bool) {
        (false, false)
    }

    fn score(&self, _holder: &str, _objective: &str) -> Option<i32> {
        None
    }

    fn stored_number(&self, _access: &calcite_loot::StoredNumber) -> Option<calcite_nbt::Tag> {
        None
    }

    fn clock_ticks(&self, _clock: u32) -> Option<i64> {
        None
    }

    fn loaded_state(&self, _pos: [i32; 3]) -> Option<BlockState> {
        None
    }

    fn loaded_biome(&self, _pos: [i32; 3]) -> Option<u32> {
        None
    }

    fn exploration_map(&self, request: &ExplorationRequest) -> Option<FoundMap> {
        let [x, _, z] = request.origin.map(|axis| axis.floor() as i32);
        let radius = request.search_radius;
        if !self.explore
            || (x + request.destination.len() as i32 + radius).rem_euclid(MISSING_EVERY) == 0
        {
            return None;
        }
        let map_id = self.next_id.replace(self.next_id.get() + 1);
        let offset = if request.skip_existing_chunks { 7 } else { 3 };
        Some(FoundMap {
            map_id,
            target: [x + radius * CHUNK + offset, 0, z - radius * CHUNK / 2],
        })
    }
}

fn hex(stack: &ItemStack) -> String {
    let mut stack = stack.clone();
    let mut found = Vec::new();
    for component in ["minecraft:enchantments", "minecraft:stored_enchantments"] {
        let Some(Value::Map(entries)) = stack.component(component).cloned() else {
            continue;
        };
        if entries.is_empty() {
            continue;
        }
        let mut pairs: Vec<(u32, i32)> = entries
            .iter()
            .filter_map(|entry| match entry {
                (Value::Reference(id), Value::Int(level)) => Some((*id, *level)),
                _ => None,
            })
            .collect();
        pairs.sort_unstable();
        found.extend(pairs.iter().map(|(id, level)| format!("{id}:{level}")));
        stack.set_component(component, Value::Map(Vec::new()));
    }
    let mut bytes = Vec::new();
    ItemStack::write_optional(Some(&stack).filter(|stack| !stack.is_empty()), &mut bytes);
    let mut text = bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    });
    write!(text, "[{}]", found.join(";")).unwrap();
    text
}

fn ours() -> Vec<String> {
    calcite_registries::install_vanilla();
    calcite_loot::decode::load_vanilla();
    let all = loot_tables();
    let mut tables: Vec<_> = all
        .iter()
        .filter(|table| {
            FOLDERS.iter().any(|folder| {
                table
                    .name
                    .trim_start_matches("minecraft:")
                    .starts_with(folder)
            })
        })
        .collect();
    tables.sort_by_key(|table| &table.name);
    let shell = Shell::default();
    let mut lines = Vec::new();
    for table in tables {
        for (s, &seed) in SEEDS.iter().enumerate() {
            for (l, &luck) in LUCKS.iter().enumerate() {
                for c in 0..SIZES.len() * 2 {
                    let size = SIZES[c / 2];
                    let empty: Vec<usize> = (0..size)
                        .filter(|slot| c % 2 == 0 || !FILLED.contains(slot))
                        .collect();
                    let entity = EntityParams {
                        luck,
                        ..EntityParams::default()
                    };
                    let params = LootParams {
                        state: None,
                        origin: [0.5, 64.5, 0.5],
                        tool: None,
                        breaker: false,
                        block_entity: None,
                        explosion_radius: None,
                        entity: Some(&entity),
                        level: &shell,
                        dynamic: &[],
                        container: None,
                        additional_cost: false,
                        enchantment: None,
                    };
                    let mut random = LegacyRandom::new(seed);
                    let filled: Vec<String> = fill(table, &params, &mut random, empty)
                        .expect("no chest table throws")
                        .stacks
                        .iter()
                        .map(|(slot, stack)| format!("{slot}:{}", hex(stack)))
                        .collect();
                    lines.push(format!(
                        "{}/{s}/{l}/{c}={}|{}",
                        table.name,
                        filled.join(","),
                        random.next_int_bounded(NEXT_BOUND)
                    ));
                }
            }
        }
    }
    lines.extend(explored());
    lines
}

fn explored() -> Vec<String> {
    let entity = EntityParams::default();
    let mut lines = Vec::new();
    for name in EXPLORED {
        let all = loot_tables();
        let table = all
            .iter()
            .find(|table| &*table.name == name)
            .expect("vanilla has the explorer map tables");
        for (s, &seed) in SEEDS.iter().enumerate() {
            for (o, &origin) in ORIGINS.iter().enumerate() {
                for c in 0..SIZES.len() * 2 {
                    let size = SIZES[c / 2];
                    let empty: Vec<usize> = (0..size)
                        .filter(|slot| c % 2 == 0 || !FILLED.contains(slot))
                        .collect();
                    let shell = Shell {
                        explore: true,
                        next_id: Cell::new(0),
                    };
                    let params = LootParams {
                        state: None,
                        origin,
                        tool: None,
                        breaker: false,
                        block_entity: None,
                        explosion_radius: None,
                        entity: Some(&entity),
                        level: &shell,
                        dynamic: &[],
                        container: None,
                        additional_cost: false,
                        enchantment: None,
                    };
                    let mut random = LegacyRandom::new(seed);
                    let filled: Vec<String> = fill(table, &params, &mut random, empty)
                        .expect("no chest table throws")
                        .stacks
                        .iter()
                        .map(|(slot, stack)| format!("{slot}:{}", hex(stack)))
                        .collect();
                    lines.push(format!(
                        "explore/{name}/{s}/{o}/{c}={}|{}",
                        filled.join(","),
                        random.next_int_bounded(NEXT_BOUND)
                    ));
                }
            }
        }
    }
    lines
}

#[test]
fn chests_fill_like_vanilla() {
    calcite_parity::install_reference();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/ChestParity.java",
        &[],
        &[],
    );
    let ours = ours();
    assert!(
        vanilla.len() > 1_000,
        "vanilla printed only {} fills",
        vanilla.len()
    );
    println!("{} fills", ours.len());
    compare_lines(&vanilla, &ours);
}
