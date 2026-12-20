use std::fmt::Write;

use calcite_data::{BlockState, entity_type_id, registry};
use calcite_items::{ItemStack, Patch, Value};
use calcite_loot::loot_table;
use calcite_loot::{
    BlockSource, EntityFacts, EntityParams, ExplorationRequest, FoundMap, LootParams, roll,
};
use calcite_parity::{compare_lines, run_java};
use calcite_world::RandomSequences;

const WORLD_SEED: i64 = 1_234_567;
const ROLLS: usize = 150;
const NEXT_BOUND: i32 = 1_000_000;
const CONTEXTS: [(f32, bool, bool); 7] = [
    (0.0, true, false),
    (0.0, false, false),
    (0.0, false, true),
    (1.0, true, true),
    (3.0, true, false),
    (6.0, false, true),
    (-2.0, true, false),
];

struct Shell {
    biome: u32,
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
        Some(BlockState::AIR)
    }

    fn loaded_biome(&self, _pos: [i32; 3]) -> Option<u32> {
        Some(self.biome)
    }

    fn exploration_map(&self, _request: &ExplorationRequest) -> Option<FoundMap> {
        None
    }
}

fn biome(name: &str) -> u32 {
    let biomes = calcite_data::synchronized_registries()
        .iter()
        .find(|synced| synced.name == "minecraft:worldgen/biome")
        .expect("biomes are synchronized");
    biomes
        .entries
        .iter()
        .position(|entry| *entry == name)
        .expect("a vanilla biome") as u32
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
    calcite_loot::decode::load_vanilla();
    let rod_id = registry("minecraft:item")
        .and_then(|items| items.id_of("minecraft:fishing_rod"))
        .expect("vanilla has rods") as u32;
    let rod = ItemStack::new(rod_id, 1, Patch::default());
    let table = loot_table("minecraft:gameplay/fishing").expect("the fishing table is ported");
    let hook = entity_type_id("minecraft:fishing_bobber").expect("vanilla has bobbers") as u32;
    let mut sequences = RandomSequences::load(None).value;
    let mut lines = Vec::new();
    for (c, &(luck, open_water, jungle)) in CONTEXTS.iter().enumerate() {
        let shell = Shell {
            biome: biome(if jungle {
                "minecraft:jungle"
            } else {
                "minecraft:plains"
            }),
        };
        let entity = EntityParams {
            this: EntityFacts {
                kind: hook,
                open_water: Some(open_water),
                ..EntityFacts::default()
            },
            luck,
            ..EntityParams::default()
        };
        let params = LootParams {
            state: None,
            origin: [10.5, 62.0, -20.5],
            tool: Some(&rod),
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
        for attempt in 0..ROLLS {
            let mut random = sequences.get("minecraft:gameplay/fishing", WORLD_SEED);
            let stacks: Vec<String> = roll(&table, &params, &mut random)
                .expect("no fishing table throws")
                .iter()
                .map(hex)
                .collect();
            let next = random.next_int_bounded(NEXT_BOUND);
            lines.push(format!("{c}/{attempt}={}|{next}", stacks.join(",")));
        }
    }
    lines
}

#[test]
fn fishing_loot_rolls_like_vanilla() {
    calcite_parity::install_reference();
    calcite_registries::install_vanilla();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/FishingParity.java",
        &[],
        &[],
    );
    compare_lines(&vanilla, &ours());
}
