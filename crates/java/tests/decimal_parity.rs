use calcite_java::format_decimal;
use calcite_parity::{compare_lines, run_java};

const MAX_FRACTION_DIGITS: usize = 15;
const RANDOM_CASES: usize = 40_000;
const LARGEST: f64 = 1e16;
const EDGES: [f64; 17] = [
    0.0,
    -0.0,
    0.5,
    -0.5,
    1e-20,
    -1e-20,
    5e-16,
    1.5e-15,
    2.5e-15,
    0.1,
    0.30000000000000004,
    9007199254740992.0,
    123456789.12345679,
    -1e300,
    4.35e-6,
    848.3250122070312,
    1326856817404763.8,
];

struct Mixer(u64);

impl Mixer {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

fn cases() -> Vec<String> {
    let mut mixer = Mixer(26);
    let mut lines: Vec<String> = EDGES
        .iter()
        .map(|value| format!("d {:x}", value.to_bits()))
        .collect();
    for index in 0..RANDOM_CASES {
        let bits = mixer.next();
        lines.push(match index % 4 {
            0 => format!("d {bits:x}"),
            1 => format!("f {:x}", bits as u32),
            2 => {
                let scale = 10f64.powi((bits % 24) as i32 - 6);
                format!(
                    "d {:x}",
                    (((bits >> 8) % 100_000_000) as f64 / scale).to_bits()
                )
            }
            _ => format!(
                "d {:x}",
                ((bits >> 11) as f64 / (1u64 << (bits % 64)) as f64).to_bits()
            ),
        });
    }
    lines.retain(|line| value_of(line).abs() < LARGEST);
    lines
}

fn value_of(line: &str) -> f64 {
    let (kind, hex) = line.split_once(' ').expect("a case has a kind and bits");
    if kind == "f" {
        f64::from(f32::from_bits(
            u32::from_str_radix(hex, 16).expect("float bits are hex"),
        ))
    } else {
        f64::from_bits(u64::from_str_radix(hex, 16).expect("double bits are hex"))
    }
}

#[test]
fn macro_numbers_format_like_decimal_format() {
    let lines = cases();
    let input = lines.join("\n") + "\n";
    let ours: Vec<String> = lines
        .iter()
        .map(|line| {
            format!(
                "{line}={}",
                format_decimal(value_of(line), MAX_FRACTION_DIGITS)
            )
        })
        .collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/DecimalParity.java",
        &[],
        input.as_bytes(),
    );
    compare_lines(&vanilla, &ours);
}
