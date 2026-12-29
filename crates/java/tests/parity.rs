use calcite_java::ShortOpenHashSet;
use calcite_parity::{compare_lines, run_java};

const SIZES: [u64; 13] = [1, 2, 3, 23, 24, 25, 48, 49, 97, 300, 1000, 4096, 6000];

#[test]
fn short_set_iterates_like_fastutil() {
    let ours: Vec<String> = SIZES
        .iter()
        .map(|&size| {
            let mut seed = size;
            let mut set = ShortOpenHashSet::default();
            for _ in 0..size {
                seed = seed
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                set.insert(((seed >> 33) % 4096) as i16);
            }
            let keys: Vec<String> = set.iter().map(|key| key.to_string()).collect();
            format!("set {size}={}", keys.join(","))
        })
        .collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/ShortSetParity.java",
        &[],
        &[],
    );
    compare_lines(&vanilla, &ours);
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key([i32; 3]);

impl calcite_java::JavaHash for Key {
    fn java_hash(&self) -> i32 {
        let [x, y, z] = self.0;
        (y + z * 31) * 31 + x
    }
}

fn hash_set_line(name: &str, keys: Vec<Key>) -> String {
    let mut set = calcite_java::GrowingHashSet::default();
    for key in keys {
        set.insert(key);
    }
    let keys: Vec<String> = set
        .into_ordered()
        .iter()
        .map(|Key([x, y, z])| format!("{x},{y},{z}"))
        .collect();
    format!("{name}={}", keys.join(";"))
}

#[test]
fn growing_set_iterates_like_java_hash_set() {
    let mut ours = Vec::new();
    for size in [1u64, 9, 13, 50, 100, 700, 3000, 12000] {
        let mut seed = size;
        let mut keys = Vec::new();
        for _ in 0..size {
            let mut axes = [0; 3];
            for axis in &mut axes {
                seed = seed
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                *axis = ((seed >> 33) % 25) as i32 - 12;
            }
            keys.push(Key(axes));
        }
        ours.push(hash_set_line(&format!("random {size}"), keys));
    }
    for width in 1..=12 {
        let keys = (0..width)
            .flat_map(|k| (-5..=5).map(move |z| Key([2 * k - z, 2 * k, z])))
            .collect();
        ours.push(hash_set_line(&format!("bucket {width}"), keys));
    }
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/HashSetParity.java",
        &[],
        &[],
    );
    compare_lines(&vanilla, &ours);
}

#[test]
fn sine_table_matches_mth() {
    let vanilla = run_java(env!("CARGO_MANIFEST_DIR"), "tests/MthParity.java", &[], &[]);
    let ours: Vec<String> = vanilla
        .iter()
        .map(|line| {
            let (label, _) = line.split_once('=').expect("line has a value");
            let (name, bits) = label.split_once(' ').expect("label has an input");
            let radians = f64::from_bits(bits.parse::<i64>().expect("input is bits") as u64);
            let value = if name == "sin" {
                calcite_java::mth::sin(radians)
            } else {
                calcite_java::mth::cos(radians)
            };
            format!("{label}={}", value.to_bits() as i32)
        })
        .collect();
    compare_lines(&vanilla, &ours);
}
