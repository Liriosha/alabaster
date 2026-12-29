use std::env;
use std::fmt::Write;
use std::path::Path;

use serde_json::Value;

use crate::extractor::Extraction;
use crate::read_json;

pub const EXTRACTION: Extraction = Extraction {
    source: "build/GameEvents.java",
    outputs: &["game_events.json"],
};
const FREQUENCIES: usize = 15;

pub fn generate(out: &mut String) {
    let out_dir = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let extracted = Path::new(&out_dir).join(EXTRACTION.outputs[0]);
    let json = read_json(&extracted);
    let events: Vec<String> = list(&json["events"])
        .iter()
        .map(|event| {
            let [radius, frequency] = &list(event)[..] else {
                panic!("an extracted game event is [notification radius, vibration frequency]");
            };
            format!("({}, {})", number(radius), number(frequency))
        })
        .collect();
    let resonances: Vec<String> = list(&json["resonances"])
        .iter()
        .map(|id| number(id).to_string())
        .collect();
    assert_eq!(
        resonances.len(),
        FREQUENCIES,
        "every vibration frequency has a resonance event"
    );
    writeln!(
        out,
        "pub static GAME_EVENTS: [(i32, i32); {}] = [{}];",
        events.len(),
        events.join(",")
    )
    .unwrap();
    writeln!(
        out,
        "pub static RESONANCE_EVENTS: [u16; {FREQUENCIES}] = [{}];",
        resonances.join(",")
    )
    .unwrap();
}

fn list(value: &Value) -> &Vec<Value> {
    value
        .as_array()
        .expect("extracted game event data are lists")
}

fn number(value: &Value) -> i64 {
    value.as_i64().expect("an extracted number")
}
