mod support;

use std::fs;
use std::path::Path;

use calcite_parity::{compare_lines, run_java};
use support::script::Script;

#[test]
fn physics_matches_vanilla() {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let script = fs::read_to_string(Path::new(manifest).join("tests/physics_scripts.txt"))
        .expect("the physics scripts exist");
    let mut ours = Vec::new();
    let mut runner = Script::default();
    for (index, line) in script.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        runner.run(line.trim(), index + 1, &mut ours);
    }
    let vanilla = run_java(manifest, "tests/PhysicsParity.java", &[], script.as_bytes());
    let differing: Vec<_> = vanilla
        .iter()
        .zip(&ours)
        .filter(|(expected, actual)| expected != actual)
        .collect();
    for (expected, actual) in differing.iter().take(30) {
        println!("vanilla: {expected}\nours:    {actual}");
    }
    println!("{} of {} lines differ", differing.len(), vanilla.len());
    compare_lines(&vanilla, &ours);
}
