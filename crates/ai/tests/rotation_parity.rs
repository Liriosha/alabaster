use calcite_ai::{degrees_difference, rotate_if_necessary, rotate_towards, rotlerp};
use calcite_parity::{compare_lines, float_bits, run_java};

const SEED: &str = "20261104";
const COUNT: &str = "50000";

fn ours(line: &str) -> String {
    let (label, _) = line.split_once('=').expect("a line has a value");
    let mut parts = label.split(' ');
    let name = parts.next().expect("a line starts with its function");
    let mut input = || {
        f32::from_bits(
            parts
                .next()
                .expect("three inputs")
                .parse::<i32>()
                .expect("float bits") as u32,
        )
    };
    let (from, to, max) = (input(), input(), input());
    let result = match name {
        "difference" => degrees_difference(from, to),
        "towards" => rotate_towards(from, to, max),
        "necessary" => rotate_if_necessary(from, to, max),
        "rotlerp" => rotlerp(from, to, max),
        other => panic!("unknown function {other}"),
    };
    format!("{label}={}", float_bits(result))
}

#[test]
fn rotations_match_vanilla() {
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/RotationParity.java",
        &[SEED, COUNT],
        &[],
    );
    let ours: Vec<String> = vanilla.iter().map(|line| ours(line)).collect();
    compare_lines(&vanilla, &ours);
}
