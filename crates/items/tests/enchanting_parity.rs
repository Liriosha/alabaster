use calcite_data::entry_id;
use calcite_items::enchanting::{enchantment_cost, select_enchantments};
use calcite_items::{ItemStack, Patch, registry_tag};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};

const MANIFEST_DIR: &str = env!("CARGO_MANIFEST_DIR");
const PROGRAM: &str = "tests/EnchantingParity.java";
const ENCHANTMENTS: &str = "minecraft:enchantment";
const IN_ENCHANTING_TABLE: &str = "minecraft:in_enchanting_table";
const NEXT_BOUND: i32 = 1000;

fn stack(name: &str) -> ItemStack {
    let item = entry_id("minecraft:item", name).unwrap_or_else(|| panic!("{name} is an item"));
    ItemStack::new(item, 1, Patch::default())
}

fn enchantment_name(id: u32) -> &'static str {
    calcite_data::synchronized_registries()
        .iter()
        .find(|synced| synced.name == ENCHANTMENTS)
        .and_then(|synced| synced.entries.get(id as usize).copied())
        .expect("chosen enchantments are registered")
}

fn number<T: std::str::FromStr>(text: &str) -> T {
    text.parse()
        .unwrap_or_else(|_| panic!("{text} is a number"))
}

fn ours(line: &str, table: &[u32]) -> String {
    let (inputs, _) = line.split_once(" = ").expect("every line shows its inputs");
    let fields: Vec<&str> = inputs.split(' ').collect();
    let stack = stack(fields[1]);
    let mut random = LegacyRandom::new(number(fields[2]));
    let shown = match fields[0] {
        "cost" => {
            enchantment_cost(&mut random, number(fields[3]), number(fields[4]), &stack).to_string()
        }
        _ => select_enchantments(&mut random, &stack, number(fields[3]), table)
            .into_iter()
            .map(|(enchantment, level)| format!("{}:{level}", enchantment_name(enchantment)))
            .collect::<Vec<_>>()
            .join(","),
    };
    format!("{inputs} = {shown} {}", random.next_int_bounded(NEXT_BOUND))
}

#[test]
fn enchanting_table_rolls_match_vanilla() {
    calcite_parity::install_reference();
    calcite_registries::install_vanilla();
    let vanilla = run_java(MANIFEST_DIR, PROGRAM, &[], &[]);
    assert!(
        vanilla.iter().any(|line| line.contains(',')),
        "some rolls choose several enchantments"
    );
    let table = registry_tag(ENCHANTMENTS, IN_ENCHANTING_TABLE)
        .expect("vanilla has the enchanting table tag");
    let ours: Vec<String> = vanilla.iter().map(|line| ours(line, &table)).collect();
    compare_lines(&vanilla, &ours);
}
