#[path = "support/density.rs"]
mod density;
#[path = "support/pack_source.rs"]
mod pack_source;

use density::{Output, SEEDS, compare, script};
use pack_source::PackSource;
use std::path::Path;

use calcite_parity::Helper;
use calcite_registries::{WORLD_REGISTRIES, load, plain_text};

const PACK: &str = "tests/packs/custom_density";
const SETTINGS: [&str; 3] = ["sharp:unary", "sharp:powers", "sharp:shapes"];

#[test]
fn custom_density_functions_match_vanilla() {
    calcite_parity::install_reference();
    let pack = format!("{}/{PACK}", env!("CARGO_MANIFEST_DIR"));
    match load(&PackSource::new(&pack), &WORLD_REGISTRIES, plain_text) {
        Ok(registries) => calcite_worldgen::tables::install(&registries),
        Err(errors) => panic!(
            "the test pack loads: {:?}",
            errors
                .iter()
                .map(|error| error.exception.join(" / "))
                .collect::<Vec<_>>()
        ),
    }
    let mut out = Output::default();
    for seed in SEEDS {
        for settings_name in SETTINGS {
            script(&mut out, seed, settings_name);
        }
    }
    let mut args = vec![pack.as_str()];
    args.extend(SETTINGS);
    let vanilla = Helper {
        manifest_dir: env!("CARGO_MANIFEST_DIR"),
        source: "tests/WorldgenParity.java",
        args: &args,
        input: &[],
        reads: &[Path::new(&pack)],
        writes: &[],
    }
    .run();
    compare(&vanilla, &out.0);
}
