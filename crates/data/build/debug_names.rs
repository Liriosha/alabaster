use std::env;
use std::fmt::Write;
use std::path::Path;

use crate::extractor::Extraction;
use crate::read_json;

pub const EXTRACTION: Extraction = Extraction {
    source: "build/DebugNames.java",
    outputs: &["debug_names.json"],
};

pub fn generate(out: &mut String) {
    let out_dir = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let extracted = Path::new(&out_dir).join(EXTRACTION.outputs[0]);
    let json = read_json(&extracted);
    for (part, name) in [
        ("first", "DEBUG_NAMES_FIRST"),
        ("second", "DEBUG_NAMES_SECOND"),
    ] {
        let words: Vec<String> = json[part]
            .as_array()
            .expect("an extracted debug name part is a list")
            .iter()
            .map(|word| {
                format!(
                    "{:?}",
                    word.as_str().expect("a debug name part is a string")
                )
            })
            .collect();
        writeln!(
            out,
            "pub static {name}: [&str; {}] = [{}];",
            words.len(),
            words.join(",")
        )
        .unwrap();
    }
}
