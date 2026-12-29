use std::env;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

use calcite_vanilla::Vanilla;
use flate2::Compression;
use flate2::write::ZlibEncoder;

const EXTRACTOR: &str = "build/CharacterNames.java";
const EXTRACTED: &str = "character_names.txt";
const OUTPUT: &str = "character_names.zlib";

fn main() {
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let vanilla = Vanilla::for_build_script(&manifest_dir);
    let source = manifest_dir.join(EXTRACTOR);
    let extracted = out_dir.join(EXTRACTED);
    let status = Command::new(vanilla.java())
        .arg(&source)
        .arg(&extracted)
        .current_dir(&out_dir)
        .status()
        .unwrap_or_else(|error| panic!("cannot start java for {EXTRACTOR}: {error}"));
    assert!(status.success(), "{EXTRACTOR} failed with {status}");
    let names = fs::read(&extracted).expect("the extractor wrote its output");
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder
        .write_all(&names)
        .expect("compressing into memory cannot fail");
    fs::write(
        out_dir.join(OUTPUT),
        encoder
            .finish()
            .expect("compressing into memory cannot fail"),
    )
    .expect("OUT_DIR is writable");
    println!("cargo::rerun-if-changed={}", source.display());
}
