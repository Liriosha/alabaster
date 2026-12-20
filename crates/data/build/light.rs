use std::env;
use std::fmt::Write;
use std::path::Path;

use serde_json::Value;

use crate::extractor::Extraction;
use crate::read_json;

pub const EXTRACTION: Extraction = Extraction {
    source: "build/LightProperties.java",
    outputs: &["light_properties.json"],
};
const AXES: usize = 3;
const FACES: usize = 6;

pub fn generate(state_count: usize, out: &mut String) {
    let out_dir = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let extracted = Path::new(&out_dir).join(EXTRACTION.outputs[0]);
    let light = read_json(&extracted);
    let states = list(&light["states"], "extracted light states");
    assert_eq!(
        states.len(),
        state_count,
        "the light extractor and blocks.json disagree on the state count"
    );
    let shapes = list(&light["shapes"], "extracted light shapes");
    assert!(shapes.len() < 1 << 16, "light shape ids must fit 16 bits");
    let packed: Vec<String> = states
        .iter()
        .map(|state| {
            let fields = numbers(state, "a light state");
            let [emission, dampening, flags, shape] = fields[..] else {
                panic!("a light state is [emission, dampening, flags, shape]");
            };
            assert!(
                emission < 16 && dampening < 16 && flags < 8,
                "light levels are nibbles"
            );
            (emission | dampening << 4 | flags << 8 | shape << 16).to_string()
        })
        .collect();
    let rows: Vec<String> = shapes
        .iter()
        .map(|faces| {
            let faces = numbers(faces, "light faces");
            assert_eq!(faces.len(), FACES, "a light shape has a face per direction");
            format!("{faces:?}")
        })
        .collect();
    let axes = list(&light["axes"], "extracted light axes");
    assert_eq!(axes.len(), AXES, "occlusion comes per axis");
    let mut matrices = Vec::new();
    let mut counts = Vec::new();
    for axis in axes {
        let count = axis["count"].as_u64().expect("a face count is a number");
        let words: Vec<String> = list(&axis["occludes"], "an occlusion matrix")
            .iter()
            .map(|word| {
                format!(
                    "{:#x}",
                    word.as_i64().expect("matrix words are longs") as u64
                )
            })
            .collect();
        assert_eq!(
            words.len() as u64,
            count * count.div_ceil(64),
            "the occlusion matrix is square"
        );
        counts.push(count.to_string());
        matrices.push(format!("&[{}]", words.join(",")));
    }
    writeln!(
        out,
        "pub static STATE_LIGHT: [u32; {}] = [{}];",
        packed.len(),
        packed.join(",")
    )
    .unwrap();
    writeln!(
        out,
        "pub static LIGHT_SHAPES: [[u16; {FACES}]; {}] = [{}];",
        rows.len(),
        rows.join(",")
    )
    .unwrap();
    writeln!(
        out,
        "pub static FACE_COUNTS: [usize; {AXES}] = [{}];",
        counts.join(",")
    )
    .unwrap();
    writeln!(
        out,
        "pub static FACE_OCCLUSION: [&[u64]; {AXES}] = [{}];",
        matrices.join(",")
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
