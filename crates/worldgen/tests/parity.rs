#[path = "support/density.rs"]
mod density;

use calcite_parity::run_java;
use calcite_worldgen::seeding::Seeding;
use density::{FIXED, Output, SEEDS, compare, script};

const SETTINGS: [&str; 7] = [
    "overworld",
    "nether",
    "end",
    "caves",
    "floating_islands",
    "amplified",
    "large_biomes",
];
const SKIPPED_NOISES: [&str; 2] = [
    "minecraft:nether/temperature",
    "minecraft:nether/vegetation",
];

fn noises(out: &mut Output) {
    let mut names: Vec<(&str, u16)> = calcite_worldgen::definition::noises()
        .iter()
        .enumerate()
        .map(|(index, noise)| (noise.name, index as u16))
        .filter(|(name, _)| !SKIPPED_NOISES.contains(name))
        .collect();
    names.sort();
    for seed in [0, 42] {
        for legacy in [false, true] {
            let seeding = Seeding::new(seed, legacy);
            for &(name, index) in &names {
                let noise = seeding.noise(index);
                for [x, y, z] in FIXED {
                    let value = noise.get(
                        f64::from(x) * 0.75 + 0.125,
                        f64::from(y) * 0.5 - 0.3,
                        f64::from(z) * 1.25 + 0.0625,
                    );
                    out.float(&format!("noise {seed} {legacy} {name} {x},{y},{z}"), value);
                }
            }
        }
    }
}

#[test]
fn density_functions_match_vanilla() {
    calcite_parity::install_reference();
    let mut out = Output::default();
    for seed in SEEDS {
        for settings_name in SETTINGS {
            script(&mut out, seed, settings_name);
        }
    }
    noises(&mut out);
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/WorldgenParity.java",
        &[],
        &[],
    );
    compare(&vanilla, &out.0);
}
