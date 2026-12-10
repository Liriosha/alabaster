use std::sync::RwLock;

use calcite_data::{DimensionType, HolderSet, TimelineSet, entry_id};
use calcite_nbt::{Compound, Tag};

use crate::codecs::dimension_type::{
    DIMENSION_TYPE, HEIGHT_FIELD, LOGICAL_HEIGHT_FIELD, MIN_Y_FIELD,
};
use crate::encode::encode;
use crate::fast_environment::attribute_map;
use crate::load::LoadedRegistry;
use crate::value::Value;

const INLINE: &str = "inline/";
const BLOCKS: &str = "minecraft:block";

fn timeline_set(value: &Value) -> TimelineSet {
    match value {
        Value::TagSet(tag) => TimelineSet::Tag(tag.clone().leak()),
        direct => {
            let names: Vec<&'static str> = direct
                .items()
                .iter()
                .map(|timeline| &*timeline.text().to_owned().leak())
                .collect();
            TimelineSet::Direct(names.leak())
        }
    }
}

fn infiniburn(value: &Value) -> HolderSet {
    match value {
        Value::TagSet(tag) => HolderSet::Tag(tag.clone().leak()),
        direct => {
            let ids: Vec<u32> = direct
                .items()
                .iter()
                .filter_map(|block| entry_id(BLOCKS, block.text()))
                .collect();
            HolderSet::Direct(ids.leak())
        }
    }
}

fn dimension(id: &str, value: &Value) -> DimensionType {
    DimensionType {
        name: id.to_owned().leak(),
        min_y: value.at(MIN_Y_FIELD).int(),
        height: value.at(HEIGHT_FIELD).int(),
        logical_height: value.at(LOGICAL_HEIGHT_FIELD).int(),
        coordinate_scale: value.at(4).double(),
        has_skylight: value.at(1).boolean(),
        has_ceiling: value.at(2).boolean(),
        has_ender_dragon_fight: value.at(3).boolean(),
        ambient_light: value.at(9).float(),
        default_clock: value
            .field(15)
            .map(|clock| &*clock.text().to_owned().leak()),
        has_fixed_time: value.at(0).boolean(),
        attributes: attribute_map(value.at(13)),
        infiniburn: infiniburn(value.at(8)),
        timeline_set: timeline_set(value.at(14)),
        resolved_timelines: RwLock::new(&[]),
    }
}

pub fn dimension_types<'v>(
    registry: &LoadedRegistry,
    stems: impl Iterator<Item = &'v Value>,
) -> (Vec<DimensionType>, Vec<(Compound, usize)>) {
    let mut types: Vec<DimensionType> = registry
        .entries
        .iter()
        .map(|entry| dimension(&entry.id, &entry.value))
        .collect();
    let mut inline: Vec<(Compound, usize)> = Vec::new();
    for stem in stems {
        let Value::Inline(direct) = stem.at(0) else {
            continue;
        };
        let Tag::Compound(compound) = encode(&DIMENSION_TYPE, direct) else {
            panic!("a dimension type encodes to a compound");
        };
        if inline.iter().any(|(known, _)| *known == compound) {
            continue;
        }
        let name = format!("{INLINE}{}", inline.len());
        inline.push((compound, types.len()));
        types.push(dimension(&name, direct));
    }
    (types, inline)
}
