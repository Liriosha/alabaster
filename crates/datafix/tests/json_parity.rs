use std::fs;
use std::path::Path;

use calcite_parity::Helper;
use serde_json::Value;

const INPUTS: [(&str, &str); 4] = [
    ("stats_1_12.json", "STATS"),
    ("stats_1_16.json", "STATS"),
    ("advancements_1_12.json", "ADVANCEMENTS"),
    ("advancements_1_16.json", "ADVANCEMENTS"),
];

fn ours(name: &str, kind: &str, text: &str) -> String {
    let fixed = match kind {
        "STATS" => calcite_datafix::upgrade_stats_text(text),
        _ => calcite_datafix::upgrade_advancements_text(text),
    };
    fixed.unwrap_or_else(|| panic!("{name} needs no upgrade"))
}

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("{text} is not JSON: {error}"))
}

#[test]
fn json_files_match_vanilla() {
    let inputs = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/inputs");
    let jobs: String = INPUTS
        .iter()
        .map(|(name, kind)| format!("json\t{name}\t{}\t{kind}\n", inputs.join(name).display()))
        .collect();
    let vanilla = Helper {
        manifest_dir: env!("CARGO_MANIFEST_DIR"),
        source: "tests/DatafixParity.java",
        args: &[],
        input: jobs.as_bytes(),
        reads: &[&inputs],
        writes: &[],
    }
    .run();
    let mut failures = Vec::new();
    for (index, (name, kind)) in INPUTS.iter().enumerate() {
        assert_eq!(
            vanilla[index * 2],
            format!("# {name}"),
            "vanilla printed documents out of order"
        );
        let text = fs::read_to_string(inputs.join(name)).expect("the input is readable");
        let (want, got) = (
            parsed(&vanilla[index * 2 + 1]),
            parsed(&ours(name, kind, &text)),
        );
        if want != got {
            failures.push(format!("{name}\n  vanilla: {want}\n  ours:    {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
