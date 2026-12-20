use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use calcite_vanilla::Vanilla;

mod block_states;
mod java;
mod tables;

#[path = "../src/layout/parse.rs"]
#[allow(dead_code)]
mod parse;
#[path = "../src/layout/ty.rs"]
#[allow(dead_code)]
mod ty;

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let vanilla = Vanilla::for_build_script(&manifest);
    let datafix = vanilla.resources().join("net/minecraft/util/datafix");
    let out = PathBuf::from(env::var("OUT_DIR").expect("out dir"));
    let current = world_version(&vanilla.resources().join("version.json"));
    write(
        &out.join("flat_tables.rs"),
        &format!(
            "pub const CURRENT: i32 = {current};

{}",
            tables::generate(&datafix)
        ),
    );
    write(
        &out.join("block_state_data.txt"),
        &block_states::generate(&datafix),
    );
    let schemas = manifest.join("data/schemas.txt");
    println!("cargo:rerun-if-changed={}", schemas.display());
    let text = fs::read_to_string(&schemas)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", schemas.display()));
    if let Err(error) = parse::parse(&text) {
        panic!("data/schemas.txt: {error}");
    }
    println!("cargo:rerun-if-changed=build");
}

fn write(path: &Path, contents: &str) {
    fs::write(path, contents)
        .unwrap_or_else(|error| panic!("cannot write {}: {error}", path.display()));
}

fn world_version(path: &Path) -> i32 {
    println!("cargo:rerun-if-changed={}", path.display());
    let text = fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    let start = text
        .find("\"world_version\"")
        .expect("world_version in version.json");
    let digits: String = text[start..]
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().expect("world_version number")
}
