use calcite_data::{env_ids, timelines};
use calcite_parity::{compare_lines, float_bits, run_java};
use calcite_world::{effective_difficulty, sample_attribute_track, special_multiplier};

const SEED: &str = "20261105";
const COUNT: &str = "20000";
const MOON: &str = "minecraft:moon";
const LABELS: [&str; 2] = ["moon ", "difficulty "];

fn ours(line: &str) -> String {
    let (label, _) = line.split_once('=').expect("a line has a value");
    let words: Vec<&str> = label.split(' ').collect();
    match words[0] {
        "moon" => {
            let timeline = timelines()
                .iter()
                .find(|timeline| timeline.name == MOON)
                .expect("vanilla has the moon timeline");
            let ticks = words[1].parse().expect("ticks");
            let track = timeline
                .tracks
                .iter()
                .find(|track| track.attribute == env_ids::MOON_PHASE)
                .expect("the moon has phases");
            let phase = sample_attribute_track(track, timeline.period_ticks, ticks).moon_phase();
            format!("{label}={phase}")
        }
        "difficulty" => {
            let difficulty = words[1].parse().expect("difficulty");
            let total = words[2].parse().expect("total time");
            let local = words[3].parse().expect("local time");
            let brightness = f32::from_bits(words[4].parse::<i32>().expect("float bits") as u32);
            let effective = effective_difficulty(difficulty, total, local, brightness);
            format!(
                "{label}={} {}",
                float_bits(effective),
                float_bits(special_multiplier(effective))
            )
        }
        other => panic!("unknown line {other} in {line}"),
    }
}

#[test]
fn local_difficulty_matches_vanilla() {
    let mut vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/DifficultyParity.java",
        &[SEED, COUNT],
        &[],
    );
    vanilla.retain(|line| LABELS.iter().any(|label| line.starts_with(label)));
    let ours: Vec<String> = vanilla.iter().map(|line| ours(line)).collect();
    compare_lines(&vanilla, &ours);
}
