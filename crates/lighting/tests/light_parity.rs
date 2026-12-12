mod support;

use std::fs;
use std::path::Path;

use calcite_lighting::NodeSet;
use calcite_lighting::pos::block_node;
use calcite_parity::{compare_lines, run_java};
use support::script::run_script;
use support::terrain::Terrain;

const SET_LINE: usize = 40;

fn print_set(out: &mut Vec<String>, label: &str, set: &NodeSet) {
    let nodes: Vec<i64> = set.iter().collect();
    for (index, line) in nodes.chunks(SET_LINE).enumerate() {
        let joined = line
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        if line.len() == SET_LINE {
            out.push(format!("{label} {}={joined}", (index + 1) * SET_LINE));
        } else {
            out.push(format!("{label} {}={joined}", nodes.len()));
        }
    }
    if nodes.len().is_multiple_of(SET_LINE) {
        out.push(format!("{label} {}=", nodes.len()));
    }
}

fn node_set_order(out: &mut Vec<String>) {
    let mut set = NodeSet::new(512);
    for i in 0..2000 {
        set.insert(if i == 700 {
            0
        } else {
            block_node(i * 37 % 101 - 50, i * 13 % 300 - 64, i * 53 % 211 - 105)
        });
    }
    print_set(out, "set grown", &set);
    set.clear();
    set.trim(512);
    for i in 0..300 {
        set.insert(block_node(i * 7 % 33 - 16, i % 17, i * 11 % 29 - 14));
    }
    print_set(out, "set trimmed", &set);
}

#[test]
fn light_matches_vanilla() {
    calcite_parity::install_reference();
    let manifest = env!("CARGO_MANIFEST_DIR");
    let script = fs::read_to_string(Path::new(manifest).join("tests/light_scripts.txt"))
        .expect("the light scripts exist");
    let mut out = Vec::new();
    node_set_order(&mut out);
    let mut terrain = Terrain::default();
    run_script(&script, &mut terrain, &mut out);
    let vanilla = run_java(manifest, "tests/LightParity.java", &[], script.as_bytes());
    let differing: Vec<_> = vanilla
        .iter()
        .zip(&out)
        .filter(|(expected, actual)| expected != actual)
        .collect();
    for (expected, actual) in differing.iter().take(30) {
        println!("vanilla: {expected}\nours:    {actual}");
    }
    println!("{} of {} lines differ", differing.len(), vanilla.len());
    compare_lines(&vanilla, &out);
}
