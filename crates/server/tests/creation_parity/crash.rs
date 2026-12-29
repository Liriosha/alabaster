use std::fs;
use std::io::Write;
use std::path::Path;
use std::thread;

use calcite_nbt::{Tag, write_named};
use calcite_parity::scratch_dir;
use flate2::Compression;
use flate2::write::GzEncoder;

use super::{BASE_PROPERTIES, Slot, compound, launch, startup};

const PACK: &str = "world/datapacks/crash";
const PACK_META: &str = r#"{"pack":{"description":"A dimension whose igloo holds a bee nest under fire","min_format":121,"max_format":121}}"#;
const DIMENSION: &str = r#"{"type":"minecraft:overworld","generator":{"type":"minecraft:flat","settings":{"biome":"minecraft:snowy_plains","lakes":false,"features":false,"layers":[{"block":"minecraft:stone","height":120}],"structure_overrides":["crash:igloo"]}}}"#;
const STRUCTURE_SET: &str = r#"{"structures":[{"structure":"minecraft:igloo","weight":1}],"placement":{"type":"minecraft:concentric_rings","distance":0,"spread":1,"count":1,"preferred_biomes":[],"salt":0}}"#;
const FILES: [(&str, &str); 3] = [
    ("pack.mcmeta", PACK_META),
    ("data/crash/dimension/hive.json", DIMENSION),
    (
        "data/crash/worldgen/structure_set/igloo.json",
        STRUCTURE_SET,
    ),
];
const IGLOO_TOP: &str = "data/minecraft/structure/igloo/top.nbt";
const FORCELOAD: &str = "execute in crash:hive run forceload add 56 8\n";
const THREADS: [&[&str]; 2] = [&["[Server thread/"], &["[Worker-Main/"]];

fn ints(values: [i32; 3]) -> Tag {
    Tag::List(values.into_iter().map(Tag::Int).collect())
}

fn igloo_top() -> Vec<u8> {
    let bee = compound(vec![
        (
            "entity_data",
            Tag::Compound(compound(vec![(
                "id",
                Tag::String("minecraft:bee".to_owned()),
            )])),
        ),
        ("ticks_in_hive", Tag::Int(0)),
        ("min_ticks_in_hive", Tag::Int(0)),
    ]);
    let hive = compound(vec![
        ("id", Tag::String("minecraft:beehive".to_owned())),
        ("bees", Tag::List(vec![Tag::Compound(bee)])),
    ]);
    let name = |block: &str| Tag::Compound(compound(vec![("id", Tag::String(block.to_owned()))]));
    let blocks = vec![
        Tag::Compound(compound(vec![
            ("pos", ints([0, 0, 0])),
            ("state", Tag::Int(0)),
            ("nbt", Tag::Compound(hive)),
        ])),
        Tag::Compound(compound(vec![
            ("pos", ints([0, 1, 0])),
            ("state", Tag::Int(1)),
        ])),
    ];
    let template = compound(vec![
        ("DataVersion", Tag::Int(calcite_world::DATA_VERSION)),
        ("size", ints([1, 2, 1])),
        (
            "palette",
            Tag::List(vec![name("minecraft:bee_nest"), name("minecraft:fire")]),
        ),
        ("blocks", Tag::List(blocks)),
        ("entities", Tag::List(Vec::new())),
    ]);
    let mut written = Vec::new();
    write_named(&template, &mut written);
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&written).expect("gzip writes to memory");
    encoder.finish().expect("gzip finishes")
}

fn with_hive_dimension(dir: &Path) {
    let pack = dir.join(PACK);
    let write = |path: &str, bytes: &[u8]| {
        let file = pack.join(path);
        fs::create_dir_all(file.parent().expect("pack files live in folders"))
            .expect("the scratch dir is writable");
        fs::write(file, bytes).expect("the scratch dir is writable");
    };
    for (path, text) in FILES {
        write(path, text.as_bytes());
    }
    write(IGLOO_TOP, &igloo_top());
}

#[test]
fn hive_under_fire_crashes_generation() {
    let _slot = Slot::take();
    let dirs = [
        scratch_dir("creation-hive-crash-vanilla"),
        scratch_dir("creation-hive-crash-ours"),
    ];
    for dir in &dirs {
        launch::prepare(
            dir,
            &format!("{BASE_PROPERTIES}level-type=flat\nlevel-seed=3\n"),
        );
        with_hive_dimension(dir);
    }
    thread::scope(|scope| {
        scope.spawn(|| {
            launch::start_and_type(
                launch::vanilla(&dirs[0], &["nogui"]),
                &dirs[0],
                "vanilla",
                true,
                FORCELOAD,
            )
        });
        scope.spawn(|| {
            launch::start_and_type(
                launch::ours(&dirs[1], &["nogui"]),
                &dirs[1],
                "our server",
                true,
                FORCELOAD,
            )
        });
    });
    let failures = startup::compare_after_ready(&dirs[0], &dirs[1], &THREADS);
    assert!(
        failures.is_empty(),
        "hive-crash: {} differences\n{}",
        failures.len(),
        failures.join("\n")
    );
}
