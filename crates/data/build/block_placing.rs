use std::env;
use std::fmt::Write;
use std::path::Path;

use serde_json::Value;

use crate::extractor::Extraction;
use crate::read_json;

pub const EXTRACTION: Extraction = Extraction {
    source: "build/BlockPlacing.java",
    outputs: &["block_placing.json"],
};

pub fn generate(state_count: usize, out: &mut String) {
    let out_dir = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let extracted = Path::new(&out_dir).join(EXTRACTION.outputs[0]);
    let placing = read_json(&extracted);
    let list = |key: &str| -> &Vec<Value> {
        placing[key]
            .as_array()
            .unwrap_or_else(|| panic!("extracted {key} are a list"))
    };
    let number = |value: &Value| {
        value
            .as_u64()
            .expect("extracted placing values are numbers")
    };
    let states = list("states");
    assert_eq!(
        states.len(),
        state_count,
        "the placing extractor and blocks.json disagree on the state count"
    );
    let flags: Vec<String> = states
        .iter()
        .map(|state| {
            let fields: Vec<u64> = state
                .as_array()
                .expect("a placing state is a list")
                .iter()
                .map(number)
                .collect();
            let [flags, _] = fields[..] else {
                panic!("a placing state is [flags, block]");
            };
            flags.to_string()
        })
        .collect();
    writeln!(
        out,
        "pub static STATE_PLACING: [u8; {}] = [{}];",
        flags.len(),
        flags.join(",")
    )
    .unwrap();
}
