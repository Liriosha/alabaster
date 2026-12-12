use calcite_anvil::Compression;
use calcite_parity::run_java;
use calcite_random::{LegacyRandom, RandomSource};

const BLOCK: usize = 1 << 16;

fn random_bytes(random: &mut LegacyRandom, length: usize) -> Vec<u8> {
    (0..length)
        .map(|_| random.next_int_bounded(256) as u8)
        .collect()
}

fn structured(random: &mut LegacyRandom, length: usize, far: usize) -> Vec<u8> {
    let mut data = Vec::with_capacity(length);
    while data.len() < length {
        match random.next_int_bounded(3) {
            0 => {
                let count = 1 + random.next_int_bounded(40) as usize;
                data.extend(random_bytes(random, count));
            }
            1 if data.len() > 4 => {
                let reach = data.len().min(far);
                let distance = 1 + random.next_int_bounded(reach as i32) as usize;
                let count = 4 + random.next_int_bounded(300) as usize;
                let from = data.len() - distance;
                for index in 0..count {
                    let byte = data[from + index];
                    data.push(byte);
                }
            }
            _ => {
                let byte = random.next_int_bounded(4) as u8;
                let count = 1 + random.next_int_bounded(500) as usize;
                data.extend(std::iter::repeat_n(byte, count));
            }
        }
    }
    data.truncate(length);
    data
}

fn inputs() -> Vec<Vec<u8>> {
    let mut random = LegacyRandom::new(26);
    let mut inputs = vec![
        Vec::new(),
        vec![7; 5],
        vec![1; 12],
        vec![1; 13],
        vec![0; 100],
        b"abcdabcdabcdabcdabcd".to_vec(),
    ];
    inputs.push(random_bytes(&mut random, 1000));
    inputs.push(random_bytes(&mut random, BLOCK + 300));
    for (length, far) in [
        (200, 64),
        (5000, 4000),
        (BLOCK, 65_535),
        (BLOCK + 1, 65_535),
        (BLOCK - 1, 40_000),
        (300_000, 65_535),
    ] {
        inputs.push(structured(&mut random, length, far));
    }
    let mut long_runs = random_bytes(&mut random, 700);
    let copy = long_runs[..650].to_vec();
    long_runs.extend(copy);
    long_runs.extend(std::iter::repeat_n(9, 2000));
    inputs.push(long_runs);
    let mut far_matches = structured(&mut random, 40_000, 200);
    let copy = far_matches[..20_000].to_vec();
    far_matches.extend(copy);
    inputs.push(far_matches);
    let mut mixed = structured(&mut random, BLOCK, 65_535);
    mixed.extend(random_bytes(&mut random, BLOCK));
    mixed.extend(structured(&mut random, 1000, 500));
    inputs.push(mixed);
    inputs
}

#[test]
fn lz4_blocks_match_the_bundled_launch() {
    let inputs = inputs();
    let mut stdin = (inputs.len() as i32).to_be_bytes().to_vec();
    for data in &inputs {
        stdin.extend_from_slice(&(data.len() as i32).to_be_bytes());
        stdin.extend_from_slice(data);
    }
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/Lz4Parity.java",
        &[],
        &stdin,
    );
    assert_eq!(
        vanilla.first().map(String::as_str),
        Some("compressor LZ4JavaSafeCompressor")
    );
    assert_eq!(vanilla.len(), inputs.len() + 1);
    for (index, (data, line)) in inputs.iter().zip(&vanilla[1..]).enumerate() {
        let mut ours = Vec::new();
        Compression::Lz4
            .compress(data, &mut ours)
            .expect("lz4 writes to memory");
        let hex: String = ours.iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(
            line,
            &format!("block {index} {hex}"),
            "input {index} of {} bytes",
            data.len()
        );
    }
}
