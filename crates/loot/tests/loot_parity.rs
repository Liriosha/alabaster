use std::fmt::Write;

use calcite_data::{Block, BlockState, registry};
use calcite_items::{ItemStack, Patch, Value, component_id};
use calcite_loot::{BlockSource, ExplorationRequest, FoundMap, LootParams, roll};
use calcite_parity::{compare_lines, run_java};
use calcite_world::RandomSequences;

const WORLD_SEED: i64 = 1_234_567;
const LOADED_BELOW: i32 = 100;
const STATES_PER_BLOCK: usize = 3;
const ROLLS: usize = 2;
const NEXT_BOUND: i32 = 1_000_000;
const TOOLS: [(&str, &str, i32); 8] = [
    ("minecraft:air", "", 0),
    ("minecraft:diamond_pickaxe", "", 0),
    ("minecraft:diamond_pickaxe", "minecraft:fortune", 3),
    ("minecraft:diamond_pickaxe", "minecraft:silk_touch", 1),
    ("minecraft:shears", "", 0),
    ("minecraft:shears", "minecraft:fortune", 1),
    ("minecraft:golden_hoe", "minecraft:fortune", 2),
    ("minecraft:stick", "minecraft:fortune", 7),
];
const CONTEXTS: [(usize, Option<f32>, bool, bool, f64); 10] = [
    (0, None, true, true, 64.5),
    (1, None, true, true, 64.5),
    (2, None, true, true, 64.5),
    (3, None, true, false, 64.5),
    (4, None, true, true, 64.5),
    (5, Some(3.5), false, true, 64.5),
    (6, Some(1.0), true, false, 64.5),
    (7, Some(6.0), false, true, 99.5),
    (0, Some(3.5), false, false, 64.5),
    (2, None, false, true, 64.5),
];

struct Shell {
    partner: BlockState,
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

    fn loaded_state(&self, pos: [i32; 3]) -> Option<BlockState> {
        (pos[1] < LOADED_BELOW).then_some(self.partner)
    }

    fn loaded_biome(&self, _pos: [i32; 3]) -> Option<u32> {
        None
    }

    fn exploration_map(&self, _request: &ExplorationRequest) -> Option<FoundMap> {
        None
    }
}

fn partner(state: BlockState) -> BlockState {
    let Some(half) = state.block().property("half") else {
        return BlockState::AIR;
    };
    let value = state.value(half).expect("the state has its own property");
    state
        .with(half, (value + 1) % half.values().len())
        .expect("a cycled value exists")
}

fn tool((item, enchantment, level): (&str, &str, i32)) -> ItemStack {
    let id = registry("minecraft:item")
        .and_then(|items| items.id_of(item))
        .expect("the tool is an item") as u32;
    let count = if item == "minecraft:air" { 0 } else { 1 };
    let mut stack = ItemStack::new(id, count, Patch::default());
    if !enchantment.is_empty() {
        let enchantments = calcite_data::synchronized_registries()
            .iter()
            .find(|synced| synced.name == "minecraft:enchantment")
            .expect("enchantments are synchronized");
        let id = enchantments
            .entries
            .iter()
            .position(|entry| *entry == enchantment)
            .expect("the enchantment exists") as u32;
        let component = component_id("minecraft:enchantments").expect("vanilla has enchantments");
        let value = Value::Map(vec![(Value::Reference(id), Value::Int(level))]);
        stack.apply_components(&Patch(vec![(component, Some(value))]));
    }
    stack
}

fn hex(stack: &ItemStack) -> String {
    let mut bytes = Vec::new();
    ItemStack::write_optional(Some(stack).filter(|stack| !stack.is_empty()), &mut bytes);
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    })
}

fn ours() -> Vec<String> {
    calcite_loot::decode::load_vanilla();
    let tools: Vec<ItemStack> = TOOLS.into_iter().map(tool).collect();
    let mut sequences = RandomSequences::load(None).value;
    let mut lines = Vec::new();
    for id in 0.. {
        let Some(block) = Block::from_id(id) else {
            break;
        };
        let Some(table) = calcite_loot::block_loot_table(block) else {
            continue;
        };
        let sequence = table
            .random_sequence
            .as_deref()
            .expect("block tables have a random sequence");
        let count = usize::from(block.state_count());
        let mut picked = Vec::new();
        for i in 0..STATES_PER_BLOCK {
            let index = i * (count - 1) / (STATES_PER_BLOCK - 1).max(1);
            if !picked.contains(&index) {
                picked.push(index);
            }
        }
        for index in picked {
            let state = BlockState::from_id(block.first_state().id() + index as u16)
                .expect("a picked state exists");
            for (c, &(tool, explosion, breaker, has_partner, y)) in CONTEXTS.iter().enumerate() {
                let shell = Shell {
                    partner: if has_partner {
                        partner(state)
                    } else {
                        BlockState::AIR
                    },
                };
                let params = LootParams {
                    state: Some(state),
                    origin: [10.5, y, -20.5],
                    tool: Some(&tools[tool]),
                    breaker,
                    block_entity: None,
                    explosion_radius: explosion,
                    entity: None,
                    level: &shell,
                    dynamic: &[],
                    container: None,
                    additional_cost: false,
                    enchantment: None,
                };
                for attempt in 0..ROLLS {
                    let mut random = sequences.get(sequence, WORLD_SEED);
                    let stacks: Vec<String> = roll(&table, &params, &mut random)
                        .expect("no loot table throws")
                        .iter()
                        .map(hex)
                        .collect();
                    let next = random.next_int_bounded(NEXT_BOUND);
                    lines.push(format!(
                        "{}/{index}/{c}/{attempt}={}|{next}",
                        block.name(),
                        stacks.join(",")
                    ));
                }
            }
        }
    }
    lines
}

#[test]
fn block_loot_tables_roll_like_vanilla() {
    calcite_parity::install_reference();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/LootParity.java",
        &[],
        &[],
    );
    let ours = ours();
    assert!(
        vanilla.len() > 50_000,
        "vanilla printed only {} rolls",
        vanilla.len()
    );
    println!(
        "{} rolls, {} with drops",
        ours.len(),
        ours.iter().filter(|line| !line.contains("=|")).count()
    );
    compare_lines(&vanilla, &ours);
}
