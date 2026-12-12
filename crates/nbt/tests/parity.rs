use std::fs;
use std::io::Read;
use std::path::Path;

use calcite_nbt::{Accounter, Compound, Tag, read_named, write_named};
use calcite_parity::run_java;
use calcite_random::{LegacyRandom, RandomSource};
use calcite_vanilla::Vanilla;
use flate2::read::GzDecoder;

const UNLIMITED: i64 = i64::MAX;
const DEFAULT_QUOTA: i64 = 2_097_152;

struct Case {
    quota: i64,
    bytes: Vec<u8>,
    original: Option<Compound>,
}

fn random_string(random: &mut LegacyRandom) -> String {
    let length = random.next_int_bounded(12);
    (0..length)
        .map(|_| match random.next_int_bounded(6) {
            0 => '\0',
            1 => 'é',
            2 => '中',
            3 => '😀',
            _ => char::from(b'a' + random.next_int_bounded(26) as u8),
        })
        .collect()
}

fn random_tag_of_kind(random: &mut LegacyRandom, kind: i32, depth: u32) -> Tag {
    let count = |random: &mut LegacyRandom| random.next_int_bounded(20);
    match kind {
        0 => Tag::Byte(random.next_int() as i8),
        1 => Tag::Short(random.next_int() as i16),
        2 => Tag::Int(random.next_int()),
        3 => Tag::Long(random.next_long()),
        4 => Tag::Float(f32::from_bits(random.next_int() as u32)),
        5 => Tag::Double(f64::from_bits(random.next_long() as u64)),
        6 => Tag::String(random_string(random)),
        7 => Tag::ByteArray(
            (0..count(random))
                .map(|_| random.next_int() as i8)
                .collect(),
        ),
        8 => Tag::IntArray((0..count(random)).map(|_| random.next_int()).collect()),
        9 => Tag::LongArray((0..count(random)).map(|_| random.next_long()).collect()),
        10 => Tag::List(random_list(random, depth + 1)),
        _ => Tag::Compound(random_compound(random, depth + 1)),
    }
}

fn random_kind(random: &mut LegacyRandom, depth: u32) -> i32 {
    random.next_int_bounded(if depth >= 4 { 10 } else { 12 })
}

fn random_list(random: &mut LegacyRandom, depth: u32) -> Vec<Tag> {
    let length = random.next_int_bounded(6);
    match random.next_int_bounded(3) {
        0 => {
            let kind = random_kind(random, depth);
            (0..length)
                .map(|_| random_tag_of_kind(random, kind, depth))
                .collect()
        }
        1 => (0..length)
            .map(|_| {
                let kind = random_kind(random, depth);
                random_tag_of_kind(random, kind, depth)
            })
            .collect(),
        _ => (0..length)
            .map(|_| {
                let kind = random_kind(random, depth);
                let mut wrapper = Compound::new();
                wrapper.insert(String::new(), random_tag_of_kind(random, kind, depth));
                Tag::Compound(wrapper)
            })
            .collect(),
    }
}

fn random_compound(random: &mut LegacyRandom, depth: u32) -> Compound {
    let mut compound = Compound::new();
    for _ in 0..random.next_int_bounded(6) {
        let key = random_string(random);
        let kind = random_kind(random, depth);
        compound.insert(key, random_tag_of_kind(random, kind, depth));
    }
    compound
}

fn encoded(compound: &Compound) -> Vec<u8> {
    let mut bytes = Vec::new();
    write_named(compound, &mut bytes);
    bytes
}

fn root_with(entry: &[u8]) -> Vec<u8> {
    let mut bytes = vec![10, 0, 0];
    bytes.extend_from_slice(entry);
    bytes.push(0);
    bytes
}

fn string_entry(value: &[u8]) -> Vec<u8> {
    let mut entry = vec![8, 0, 1, b's', 0, value.len() as u8];
    entry.extend_from_slice(value);
    entry
}

fn nested_lists(levels: usize) -> Vec<u8> {
    let mut entry = vec![9, 0, 1, b'l'];
    for _ in 1..levels {
        entry.extend_from_slice(&[9, 0, 0, 0, 1]);
    }
    entry.extend_from_slice(&[0, 0, 0, 0, 0]);
    root_with(&entry)
}

fn byte_array_root(length: usize) -> Vec<u8> {
    let mut entry = vec![7, 0, 1, b'a'];
    entry.extend_from_slice(&(length as i32).to_be_bytes());
    entry.resize(entry.len() + length, 0);
    root_with(&entry)
}

fn crafted(quota: i64, bytes: Vec<u8>) -> Case {
    Case {
        quota,
        bytes,
        original: None,
    }
}

fn cases() -> Vec<Case> {
    let mut random = LegacyRandom::new(20_261_102);
    let mut cases: Vec<Case> = (0..300)
        .map(|_| {
            let original = random_compound(&mut random, 0);
            Case {
                quota: UNLIMITED,
                bytes: encoded(&original),
                original: Some(original),
            }
        })
        .collect();
    let mut long_string = Compound::new();
    long_string.insert("s".to_owned(), Tag::String("x".repeat(70_000)));
    cases.push(crafted(UNLIMITED, encoded(&long_string)));
    let sample = cases
        .iter()
        .map(|case| case.bytes.clone())
        .max_by_key(Vec::len)
        .expect("cases exist");
    for cut in [1, 2, 5, sample.len() / 2, sample.len() - 1] {
        cases.push(crafted(UNLIMITED, sample[..sample.len() - cut].to_vec()));
    }
    let overhead = 138;
    cases.extend([
        crafted(UNLIMITED, vec![]),
        crafted(UNLIMITED, vec![0]),
        crafted(UNLIMITED, vec![3, 0, 0, 0, 0, 0, 1]),
        crafted(UNLIMITED, root_with(&[13, 0, 1, b'a', 0, 0, 0, 0])),
        crafted(UNLIMITED, root_with(&[9, 0, 1, b'l', 0, 0, 0, 0, 1])),
        crafted(UNLIMITED, root_with(&[9, 0, 1, b'l', 99, 0, 0, 0, 0])),
        crafted(
            UNLIMITED,
            root_with(&[9, 0, 1, b'l', 1, 0xFF, 0xFF, 0xFF, 0xFF]),
        ),
        crafted(
            UNLIMITED,
            root_with(&[7, 0, 1, b'b', 0xFF, 0xFF, 0xFF, 0xFF]),
        ),
        crafted(
            UNLIMITED,
            root_with(&[3, 0, 1, b'k', 0, 0, 0, 1, 3, 0, 1, b'k', 0, 0, 0, 2]),
        ),
        crafted(UNLIMITED, root_with(&string_entry(&[0x80]))),
        crafted(
            UNLIMITED,
            root_with(&string_entry(&[0xF0, 0x80, 0x80, 0x80])),
        ),
        crafted(UNLIMITED, root_with(&string_entry(&[b'a', 0xC3]))),
        crafted(UNLIMITED, root_with(&string_entry(&[0xC0, 0x80]))),
        crafted(UNLIMITED, root_with(&string_entry(&[b'a', 0x00, b'b']))),
        crafted(UNLIMITED, root_with(&string_entry(&[0xED, 0xA0, 0x80]))),
        crafted(
            UNLIMITED,
            root_with(&string_entry(&[0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80])),
        ),
        crafted(UNLIMITED, nested_lists(511)),
        crafted(UNLIMITED, nested_lists(512)),
        crafted(
            DEFAULT_QUOTA,
            byte_array_root(DEFAULT_QUOTA as usize - overhead),
        ),
        crafted(
            DEFAULT_QUOTA,
            byte_array_root(DEFAULT_QUOTA as usize - overhead + 1),
        ),
    ]);
    cases
}

fn decode_hex(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).expect("Java printed hex"))
        .collect()
}

fn read_unlimited(bytes: &[u8]) -> Compound {
    read_named(bytes, &mut Accounter::unlimited()).expect("vanilla's own output must parse")
}

#[test]
fn reading_and_writing_match_vanilla() {
    let cases = cases();
    let mut input = (cases.len() as i32).to_be_bytes().to_vec();
    for case in &cases {
        input.extend_from_slice(&case.quota.to_be_bytes());
        input.extend_from_slice(&(case.bytes.len() as i32).to_be_bytes());
        input.extend_from_slice(&case.bytes);
    }
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/NbtParity.java",
        &["cases"],
        &input,
    );
    assert_eq!(vanilla.len(), cases.len());
    for (index, (case, line)) in cases.iter().zip(&vanilla).enumerate() {
        let mut accounter = Accounter::new(case.quota as u64);
        let ours = read_named(&case.bytes, &mut accounter);
        let (head, hex) = match line.rsplit_once(' ') {
            Some((head, hex)) if line.contains("accepted") => (head, Some(hex)),
            _ => (line.as_str(), None),
        };
        match (&ours, hex) {
            (Ok(compound), Some(hex)) => {
                assert_eq!(
                    head,
                    format!("case {index} accepted usage={}", accounter.usage())
                );
                assert!(
                    read_unlimited(&decode_hex(hex)) == *compound,
                    "case {index}: vanilla read a different tree"
                );
                if let Some(original) = &case.original {
                    assert!(
                        compound == original,
                        "case {index}: our round trip changed the tree"
                    );
                }
            }
            (Err(_), None) => assert_eq!(head, format!("case {index} rejected")),
            _ => panic!("case {index}: vanilla says '{head}', we say {ours:?}"),
        }
    }
}

fn nbt_files(root: &Path, dir: &Path, files: &mut Vec<String>) {
    for entry in fs::read_dir(dir).expect("structure folder is readable") {
        let path = entry.expect("structure folder is readable").path();
        if path.is_dir() {
            nbt_files(root, &path, files);
        } else if path.extension().is_some_and(|extension| extension == "nbt") {
            let relative = path.strip_prefix(root).expect("file is under root");
            files.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
}

#[test]
fn vanilla_structure_files_read_the_same() {
    let root = Vanilla::locate(Path::new(env!("CARGO_MANIFEST_DIR")))
        .resources()
        .join("data/minecraft/structure");
    let mut files = Vec::new();
    nbt_files(&root, &root, &mut files);
    files.sort();
    let root_text = root.to_string_lossy().into_owned();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/NbtParity.java",
        &["files", &root_text],
        &[],
    );
    assert_eq!(vanilla.len(), files.len());
    for (file, line) in files.iter().zip(&vanilla) {
        let compressed = fs::read(root.join(file)).expect("structure file is readable");
        let mut data = Vec::new();
        GzDecoder::new(compressed.as_slice())
            .read_to_end(&mut data)
            .expect("structure file is gzip");
        let mut accounter = Accounter::unlimited();
        let ours =
            read_named(&data, &mut accounter).unwrap_or_else(|error| panic!("{file}: {error}"));
        let (head, hex) = line.rsplit_once(' ').expect("line has hex");
        assert_eq!(head, format!("file {file} usage={}", accounter.usage()));
        assert!(
            read_unlimited(&decode_hex(hex)) == ours,
            "{file}: vanilla read a different tree"
        );
        assert!(
            read_unlimited(&encoded(&ours)) == ours,
            "{file}: our round trip changed the tree"
        );
    }
    assert!(
        files.len() > 1000,
        "expected the vanilla structures, found {}",
        files.len()
    );
}
