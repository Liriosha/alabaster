use calcite_nbt::{Compound, Tag};

use super::data::{CELL_COLUMN_COUNT, NO_VALUE, Packed};

const MIN_SECTION: &str = "min_section";
const MAX_SECTION: &str = "max_section";
const HEIGHTS: &str = "heights";

impl Packed {
    pub fn from_tag(tag: &Tag) -> Option<Packed> {
        let Tag::Compound(saved) = tag else {
            return None;
        };
        let min_section = saved.get(MIN_SECTION)?.int_value()?;
        let max_section = saved.get(MAX_SECTION)?.int_value()?;
        let heights = match saved.get(HEIGHTS).and_then(floats) {
            Some(heights) => Some(<[f32; CELL_COLUMN_COUNT]>::try_from(heights).ok()?),
            None => None,
        };
        Some(Packed {
            min_section,
            max_section,
            heights,
        })
    }

    pub fn resaved(tag: &Tag) -> Option<Tag> {
        let packed = Packed::from_tag(tag)?;
        let heights = packed
            .heights
            .filter(|heights| heights.iter().any(|&height| height != NO_VALUE));
        Some(Packed { heights, ..packed }.to_tag())
    }

    pub fn to_tag(&self) -> Tag {
        let mut saved = Compound::new();
        saved.insert(MIN_SECTION.to_owned(), Tag::Int(self.min_section));
        saved.insert(MAX_SECTION.to_owned(), Tag::Int(self.max_section));
        if let Some(heights) = &self.heights {
            saved.insert(
                HEIGHTS.to_owned(),
                Tag::List(heights.iter().map(|&height| Tag::Float(height)).collect()),
            );
        }
        Tag::Compound(saved)
    }
}

fn floats(tag: &Tag) -> Option<Vec<f32>> {
    match tag {
        Tag::List(list) => list.iter().map(Tag::float_value).collect(),
        Tag::ByteArray(bytes) => Some(bytes.iter().map(|&byte| f32::from(byte)).collect()),
        Tag::IntArray(ints) => Some(ints.iter().map(|&int| int as f32).collect()),
        Tag::LongArray(longs) => Some(longs.iter().map(|&long| long as f32).collect()),
        _ => None,
    }
}
