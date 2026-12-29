use std::env;
use std::fmt::Write;
use std::path::Path;

use crate::extractor::Extraction;
use crate::read_json;

pub const EXTRACTION: Extraction = Extraction {
    source: "build/BlockPhysics.java",
    outputs: &["block_physics.json"],
};

pub fn generate(state_count: usize, out: &mut String) {
    let out_dir = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let extracted = Path::new(&out_dir).join(EXTRACTION.outputs[0]);
    let physics = read_json(&extracted);
    let states = physics["states"]
        .as_array()
        .expect("extracted states are a list");
    assert_eq!(
        states.len(),
        state_count,
        "the extractor and blocks.json disagree on the state count"
    );
    let mut factors: Vec<[u32; 3]> = Vec::new();
    let state_table: Vec<String> = states
        .iter()
        .map(|state| {
            let fields: Vec<u64> = state
                .as_array()
                .expect("an extracted state is a list")
                .iter()
                .map(|field| field.as_u64().expect("state fields are numbers"))
                .collect();
            let [flags, _, friction, speed, jump] = fields[..] else {
                panic!("an extracted state is [flags, block, friction, speed, jump]");
            };
            let triple = [friction as u32, speed as u32, jump as u32];
            let index = factors
                .iter()
                .position(|known| *known == triple)
                .unwrap_or_else(|| {
                    factors.push(triple);
                    factors.len() - 1
                });
            format!("({flags},{index})")
        })
        .collect();
    let factor_table: Vec<String> = factors
        .iter()
        .map(|[friction, speed, jump]| {
            format!("[f32::from_bits({friction:#x}),f32::from_bits({speed:#x}),f32::from_bits({jump:#x})]")
        })
        .collect();
    writeln!(
        out,
        "pub static BLOCK_FACTORS: [[f32; 3]; {}] = [{}];",
        factor_table.len(),
        factor_table.join(",")
    )
    .unwrap();
    writeln!(
        out,
        "pub static STATE_PHYSICS: [(u16, u16); {}] = [{}];",
        state_table.len(),
        state_table.join(",")
    )
    .unwrap();
}
