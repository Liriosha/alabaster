use std::env;
use std::fmt::Write;
use std::path::Path;

use serde_json::Value;

use crate::extractor::Extraction;
use crate::read_json;

pub const EXTRACTION: Extraction = Extraction {
    source: "build/MapRules.java",
    outputs: &["map_rules.json"],
};

pub fn generate(state_count: usize, out: &mut String) {
    let out_dir = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let extracted = Path::new(&out_dir).join(EXTRACTION.outputs[0]);
    let rules = read_json(&extracted);
    let colors = numbers(&rules["states"], "map colors");
    assert_eq!(
        colors.len(),
        state_count,
        "the map extractor and blocks.json disagree on the state count"
    );
    assert!(
        colors.iter().all(|color| *color < 64),
        "map color ids fit six bits"
    );
    let water = rules["water"]
        .as_u64()
        .expect("the water map color is a number");
    let decorations: Vec<String> = list(&rules["decorations"], "decoration types")
        .iter()
        .map(|flags| {
            let flags = list(flags, "decoration flags");
            let flag = |index: usize| {
                flags[index]
                    .as_bool()
                    .expect("decoration flags are booleans")
            };
            format!(
                "MapDecorationKind {{ show_on_item_frame: {}, track_count: {} }}",
                flag(0),
                flag(1)
            )
        })
        .collect();
    let banners: Vec<String> = list(&rules["banners"], "banner decorations")
        .iter()
        .map(|banner| {
            let banner = list(banner, "a banner decoration");
            let name = banner[0].as_str().expect("a dye color has a name");
            let decoration = banner[1]
                .as_u64()
                .expect("a decoration type id is a number");
            format!("({name:?}, {decoration})")
        })
        .collect();
    let banner_blocks: Vec<String> = list(&rules["banner_blocks"], "banner blocks")
        .iter()
        .map(|block| format!("{:?}", numbers(block, "a banner block")))
        .map(|pair| pair.replacen('[', "(", 1).replacen(']', ")", 1))
        .collect();
    writeln!(
        out,
        "pub static STATE_MAP_COLORS: [u8; {}] = {colors:?};",
        colors.len()
    )
    .unwrap();
    writeln!(out, "pub const WATER_MAP_COLOR: u8 = {water};").unwrap();
    writeln!(
        out,
        "pub static MAP_DECORATION_KINDS: [MapDecorationKind; {}] = [{}];",
        decorations.len(),
        decorations.join(",")
    )
    .unwrap();
    writeln!(
        out,
        "pub static BANNER_DECORATIONS: [(&str, u32); {}] = [{}];",
        banners.len(),
        banners.join(",")
    )
    .unwrap();
    writeln!(
        out,
        "pub static BANNER_BLOCK_COLORS: [(u64, u64); {}] = [{}];",
        banner_blocks.len(),
        banner_blocks.join(",")
    )
    .unwrap();
}

fn list<'a>(value: &'a Value, what: &str) -> &'a Vec<Value> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("{what} are a list"))
}

fn numbers(value: &Value, what: &str) -> Vec<u64> {
    list(value, what)
        .iter()
        .map(|field| {
            field
                .as_u64()
                .unwrap_or_else(|| panic!("{what} holds numbers"))
        })
        .collect()
}
