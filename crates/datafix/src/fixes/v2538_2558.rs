use calcite_java::JavaHashMap;
use calcite_nbt::{Compound, Tag};

use crate::fix::FixFn;
use crate::id::namespaced;
use crate::layout::Ty;
use crate::read::reread;
use crate::tables::{LEGACY_BIOMES, STRUCTURE_DEFAULTS};
use crate::tag::{
    boolean, compound, get, list_of, number_bool, number_int, number_long, remove, set, string,
    text,
};

const OLD_SETTINGS_KEYS: [&str; 7] = [
    "RandomSeed",
    "generatorName",
    "generatorOptions",
    "generatorVersion",
    "legacy_custom_options",
    "MapFeatures",
    "BonusChest",
];

#[derive(Clone, Copy)]
struct Placement {
    spacing: i32,
    separation: i32,
    salt: i32,
}

pub fn register(out: &mut Vec<(u32, FixFn)>) {
    out.push((25380, |cx| {
        cx.each(Ty::Level, |level| {
            let mut settings = get(level, "WorldGenSettings")
                .cloned()
                .unwrap_or_else(|| Tag::Compound(Compound::new()));
            for key in OLD_SETTINGS_KEYS {
                if let Some(value) = remove(level, key) {
                    set(&mut settings, key, value);
                }
            }
            set(level, "WorldGenSettings", settings);
        });
    }));
    out.push((25500, |cx| {
        cx.each(Ty::WorldGenSettings, |settings| {
            let fixed = world_gen_settings(settings);
            *settings = fixed;
        });
    }));
    out.push((25510, |cx| {
        let output = cx.output();
        cx.each(Ty::WorldGenSettings, |settings| {
            reread(output, Ty::WorldGenSettings, settings)
        });
    }));
    out.push((25520, |cx| {
        cx.rename(Ty::Biome, |id| {
            (namespaced(id) == "minecraft:nether").then_some("minecraft:nether_wastes")
        })
    }));
    out.push((25530, |cx| {
        cx.rename(Ty::Biome, |id| {
            let id = namespaced(id);
            LEGACY_BIOMES
                .iter()
                .find(|(old, _)| *old == id)
                .map(|(_, new)| *new)
        });
    }));
    out.push((25580, |cx| {
        cx.each(Ty::WorldGenSettings, |settings| {
            if matches!(get(settings, "dimensions"), Some(Tag::Compound(dimensions)) if dimensions.is_empty()) {
                let seed = number_long(get(settings, "seed"), 0);
                let levels = vanilla_levels(seed, default_overworld(seed), false);
                set(settings, "dimensions", levels);
            }
        });
    }));
}

fn noise(seed: i64, settings: Tag, biome_source: Tag) -> Tag {
    compound([
        ("type", string("minecraft:noise")),
        ("biome_source", biome_source),
        ("seed", Tag::Long(seed)),
        ("settings", settings),
    ])
}

fn vanilla_biome_source(seed: i64, legacy_biome_init_layer: bool, large_biomes: bool) -> Tag {
    let mut source = compound([
        ("type", string("minecraft:vanilla_layered")),
        ("seed", Tag::Long(seed)),
        ("large_biomes", boolean(large_biomes)),
    ]);
    if legacy_biome_init_layer {
        set(&mut source, "legacy_biome_init_layer", boolean(true));
    }
    source
}

fn default_overworld(seed: i64) -> Tag {
    noise(
        seed,
        string("minecraft:overworld"),
        vanilla_biome_source(seed, false, false),
    )
}

fn vanilla_levels(seed: i64, overworld: Tag, caves: bool) -> Tag {
    let overworld_type = if caves {
        "minecraft:overworld_caves"
    } else {
        "minecraft:overworld"
    };
    let nether_source = compound([
        ("type", string("minecraft:multi_noise")),
        ("seed", Tag::Long(seed)),
        ("preset", string("minecraft:nether")),
    ]);
    let end_source = compound([
        ("type", string("minecraft:the_end")),
        ("seed", Tag::Long(seed)),
    ]);
    compound([
        (
            "minecraft:overworld",
            compound([("type", string(overworld_type)), ("generator", overworld)]),
        ),
        (
            "minecraft:the_nether",
            compound([
                ("type", string("minecraft:the_nether")),
                (
                    "generator",
                    noise(seed, string("minecraft:nether"), nether_source),
                ),
            ]),
        ),
        (
            "minecraft:the_end",
            compound([
                ("type", string("minecraft:the_end")),
                (
                    "generator",
                    noise(seed, string("minecraft:end"), end_source),
                ),
            ]),
        ),
    ])
}

fn world_gen_settings(input: &Tag) -> Tag {
    let seed = number_long(get(input, "RandomSeed"), 0);
    let name = text(get(input, "generatorName")).map(str::to_lowercase);
    let options = get(input, "generatorOptions");
    let legacy_custom_options = match text(get(input, "legacy_custom_options")) {
        Some(options) => Some(options.to_owned()),
        None if name.as_deref() == Some("customized") => text(options).map(str::to_owned),
        None => None,
    };
    let mut caves = false;
    let generator = match name.as_deref() {
        None | Some("customized") => default_overworld(seed),
        Some("flat") => {
            let layers = options
                .and_then(|options| get(options, "layers"))
                .cloned()
                .unwrap_or_else(default_flat_layers);
            let biome = text(options.and_then(|options| get(options, "biome")))
                .unwrap_or("minecraft:plains");
            let settings = compound([
                ("structures", Tag::Compound(flat_structures(options))),
                ("layers", layers),
                ("biome", string(biome)),
            ]);
            compound([("type", string("minecraft:flat")), ("settings", settings)])
        }
        Some("debug_all_block_states") => compound([("type", string("minecraft:debug"))]),
        Some("buffet") => {
            let kind = options
                .and_then(|options| get(options, "chunk_generator"))
                .and_then(|generator| text(get(generator, "type")));
            let settings = match kind {
                Some("minecraft:caves") => {
                    caves = true;
                    "minecraft:caves"
                }
                Some("minecraft:floating_islands") => "minecraft:floating_islands",
                _ => "minecraft:overworld",
            };
            let source = options
                .and_then(|options| get(options, "biome_source"))
                .cloned()
                .unwrap_or_else(|| compound([("type", string("minecraft:fixed"))]));
            noise(seed, string(settings), fixed_biome_source(source))
        }
        Some(name) => {
            let normal = name == "default";
            let legacy_biome_init_layer = name == "default_1_1"
                || normal && number_int(get(input, "generatorVersion"), 0) == 0;
            let settings = if name == "amplified" {
                "minecraft:amplified"
            } else {
                "minecraft:overworld"
            };
            noise(
                seed,
                string(settings),
                vanilla_biome_source(seed, legacy_biome_init_layer, name == "largebiomes"),
            )
        }
    };
    let mut fixed = compound([
        ("seed", Tag::Long(seed)),
        (
            "generate_features",
            boolean(number_bool(get(input, "MapFeatures"), true)),
        ),
        (
            "bonus_chest",
            boolean(number_bool(get(input, "BonusChest"), false)),
        ),
        ("dimensions", vanilla_levels(seed, generator, caves)),
    ]);
    if let Some(options) = legacy_custom_options {
        set(&mut fixed, "legacy_custom_options", string(&options));
    }
    fixed
}

fn default_flat_layers() -> Tag {
    let layer = |height: i32, block: &str| {
        compound([("height", Tag::Int(height)), ("block", string(block))])
    };
    Tag::List(vec![
        layer(1, "minecraft:bedrock"),
        layer(2, "minecraft:dirt"),
        layer(1, "minecraft:grass_block"),
    ])
}

fn fixed_biome_source(mut source: Tag) -> Tag {
    if text(get(&source, "type")) != Some("minecraft:fixed") {
        return source;
    }
    let biomes = list_of(get(&source, "options").and_then(|options| get(options, "biomes")));
    let biome = biomes
        .first()
        .and_then(|first| text(Some(first)))
        .unwrap_or("minecraft:ocean")
        .to_owned();
    remove(&mut source, "options");
    set(&mut source, "biome", string(&biome));
    source
}

fn default_placement(id: &str) -> Placement {
    let &(_, spacing, separation, salt) = STRUCTURE_DEFAULTS
        .iter()
        .find(|(known, ..)| *known == id)
        .expect("a default structure placement");
    Placement {
        spacing,
        separation,
        salt,
    }
}

fn parse_int(value: &str, default: i32, min: i32) -> i32 {
    value.parse().unwrap_or(default).max(min)
}

fn set_spacing(placements: &mut JavaHashMap<String, Placement>, id: &str, value: &str, min: i32) {
    let placement = placements
        .get(id)
        .copied()
        .unwrap_or_else(|| default_placement(id));
    let spacing = parse_int(value, placement.spacing, min);
    placements.insert(
        id.to_owned(),
        Placement {
            spacing,
            ..placement
        },
    );
}

fn flat_structures(options: Option<&Tag>) -> Compound {
    let mut distance = 32;
    let mut spread = 3;
    let mut count = 128;
    let mut stronghold = false;
    let mut placements: JavaHashMap<String, Placement> = JavaHashMap::default();
    if options.is_none() {
        stronghold = true;
        placements.insert(
            "minecraft:village".to_owned(),
            default_placement("minecraft:village"),
        );
    }
    if let Some(Tag::Compound(structures)) = options.and_then(|options| get(options, "structures"))
    {
        for (structure, settings) in java_order(structures) {
            let Tag::Compound(settings) = settings else {
                continue;
            };
            for (option, value) in java_order(settings) {
                let value = text(Some(value)).unwrap_or("");
                if structure == "stronghold" {
                    stronghold = true;
                    match option.as_str() {
                        "distance" => distance = parse_int(value, distance, 1),
                        "spread" => spread = parse_int(value, spread, 1),
                        "count" => count = parse_int(value, count, 1),
                        _ => {}
                    }
                    continue;
                }
                match (option.as_str(), structure.as_str()) {
                    ("distance", "village") => {
                        set_spacing(&mut placements, "minecraft:village", value, 9)
                    }
                    ("distance", "biome_1") => {
                        for id in [
                            "minecraft:desert_pyramid",
                            "minecraft:igloo",
                            "minecraft:jungle_pyramid",
                            "minecraft:swamp_hut",
                            "minecraft:pillager_outpost",
                        ] {
                            set_spacing(&mut placements, id, value, 9);
                        }
                    }
                    ("distance", "endcity") => {
                        set_spacing(&mut placements, "minecraft:endcity", value, 1)
                    }
                    ("distance", "mansion") => {
                        set_spacing(&mut placements, "minecraft:mansion", value, 1)
                    }
                    ("separation", "oceanmonument") => {
                        let placement = placements
                            .get("minecraft:monument")
                            .copied()
                            .unwrap_or_else(|| default_placement("minecraft:monument"));
                        let spacing = parse_int(value, placement.separation, 1);
                        placements.insert(
                            "minecraft:monument".to_owned(),
                            Placement {
                                spacing,
                                ..placement
                            },
                        );
                    }
                    ("spacing", "oceanmonument") => {
                        set_spacing(&mut placements, "minecraft:monument", value, 1)
                    }
                    _ => {}
                }
            }
        }
    }
    let placed: Compound = placements
        .iter()
        .map(|(id, placement)| {
            let fields = compound([
                ("spacing", Tag::Int(placement.spacing)),
                ("separation", Tag::Int(placement.separation)),
                ("salt", Tag::Int(placement.salt)),
            ]);
            (id.clone(), fields)
        })
        .collect();
    let mut out = Compound::new();
    out.insert("structures".to_owned(), Tag::Compound(placed));
    if stronghold {
        out.insert(
            "stronghold".to_owned(),
            compound([
                ("distance", Tag::Int(distance)),
                ("spread", Tag::Int(spread)),
                ("count", Tag::Int(count)),
            ]),
        );
    }
    out
}

fn java_order(compound: &Compound) -> Vec<(String, &Tag)> {
    let mut map: JavaHashMap<String, &Tag> = JavaHashMap::default();
    for (key, value) in compound.iter() {
        map.insert(key.to_owned(), value);
    }
    map.iter()
        .map(|(key, value)| (key.clone(), *value))
        .collect()
}
