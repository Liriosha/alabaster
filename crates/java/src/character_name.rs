use std::collections::HashMap;
use std::io::Read;
use std::sync::LazyLock;

use flate2::read::ZlibDecoder;

use crate::number::parse_hex_int;

const COMPRESSED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/character_names.zlib"));
const MAX_CODE_POINT: u32 = 0x10_FFFF;
const SPACE: char = ' ';
const NAME_PREFIX: &str = "name ";
const RANGE_PREFIX: &str = "range ";

#[derive(Default)]
struct Names {
    by_name: HashMap<&'static str, u32>,
    by_code_point: HashMap<u32, &'static str>,
    derived: Vec<(u32, u32, &'static str)>,
}

static TABLE: LazyLock<Names> = LazyLock::new(|| {
    let mut text = String::new();
    ZlibDecoder::new(COMPRESSED)
        .read_to_string(&mut text)
        .expect("the build script wrote valid zlib text");
    let text: &'static str = text.leak();
    let mut names = Names::default();
    for line in text.lines() {
        if let Some((code_point, name)) = line
            .strip_prefix(NAME_PREFIX)
            .and_then(|rest| rest.split_once(SPACE))
            && let Ok(code_point) = u32::from_str_radix(code_point, 16)
        {
            names.by_name.insert(name, code_point);
            names.by_code_point.insert(code_point, name);
        } else if let Some(rest) = line.strip_prefix(RANGE_PREFIX)
            && let Some((first, rest)) = rest.split_once(SPACE)
            && let Some((last, block)) = rest.split_once(SPACE)
            && let (Ok(first), Ok(last)) = (
                u32::from_str_radix(first, 16),
                u32::from_str_radix(last, 16),
            )
        {
            names.derived.push((first, last, block));
        }
    }
    names
});

pub fn code_point_of(name: &str) -> Option<u32> {
    let name = name.trim_matches(|c: char| c <= SPACE).to_uppercase();
    if let Some(&code_point) = TABLE.by_name.get(name.as_str()) {
        return Some(code_point);
    }
    let offset = name.rfind(SPACE)?;
    let code_point = u32::try_from(parse_hex_int(&name[offset + 1..])?)
        .ok()
        .filter(|&code_point| code_point <= MAX_CODE_POINT)?;
    (character_name(code_point)? == name).then_some(code_point)
}

fn character_name(code_point: u32) -> Option<String> {
    if let Some(name) = TABLE.by_code_point.get(&code_point) {
        return Some((*name).to_owned());
    }
    let index = TABLE
        .derived
        .partition_point(|&(_, last, _)| last < code_point);
    let &(_, _, block) = TABLE
        .derived
        .get(index)
        .filter(|&&(first, _, _)| first <= code_point)?;
    Some(format!("{block}{SPACE}{code_point:X}"))
}
