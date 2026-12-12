use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use calcite_vanilla::Vanilla;

mod climate;
mod java;
mod json;
mod numbers;
mod traits;

fn main() {
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let vanilla = Vanilla::for_build_script(&manifest_dir);
    let mut out = String::new();
    let climate_dir = vanilla.reports().join("biome_parameters/minecraft");
    climate::generate(&climate_dir, &mut out);
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    fs::write(out_dir.join("worldgen.rs"), out).expect("cannot write worldgen.rs");
    traits::generate(&manifest_dir, &vanilla, &out_dir);
    let transforms =
        ["transforms.bin", "block_classes.txt", "state_shapes.bin"].map(|name| out_dir.join(name));
    java::run(
        &manifest_dir,
        &vanilla,
        "build/BlockTransforms.java",
        &out_dir,
        &[&transforms[0], &transforms[1], &transforms[2]],
    );
    println!("cargo::rerun-if-changed={}", climate_dir.display());
    println!("cargo::rerun-if-changed=build");
}

fn registry_files(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut files = Vec::new();
    collect(dir, dir, &mut files);
    files.sort();
    files
}

fn collect(root: &Path, dir: &Path, files: &mut Vec<(String, PathBuf)>) {
    let entries =
        fs::read_dir(dir).unwrap_or_else(|error| panic!("cannot list {}: {error}", dir.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|error| panic!("cannot list {}: {error}", dir.display()))
            .path();
        if path.is_dir() {
            collect(root, &path, files);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            let relative = path
                .strip_prefix(root)
                .expect("files are under their root")
                .with_extension("");
            let name = relative
                .components()
                .map(|part| part.as_os_str().to_str().expect("file names are text"))
                .collect::<Vec<_>>()
                .join("/");
            files.push((format!("minecraft:{name}"), path));
        }
    }
}
