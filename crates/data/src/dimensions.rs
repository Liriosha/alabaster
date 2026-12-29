use std::sync::{OnceLock, RwLock};

use calcite_nbt::Compound;

use crate::environment::AttributeEntry;
use crate::items::HolderSet;
use crate::registries::synchronized_entries;
use crate::tags::TagSet;

const TIMELINES: &str = "minecraft:timeline";

pub enum TimelineSet {
    Tag(&'static str),
    Direct(&'static [&'static str]),
}

pub struct DimensionType {
    pub name: &'static str,
    pub min_y: i32,
    pub height: i32,
    pub logical_height: i32,
    pub coordinate_scale: f64,
    pub has_skylight: bool,
    pub has_ceiling: bool,
    pub has_ender_dragon_fight: bool,
    pub ambient_light: f32,
    pub default_clock: Option<&'static str>,
    pub has_fixed_time: bool,
    pub attributes: Vec<AttributeEntry>,
    pub infiniburn: HolderSet,
    pub timeline_set: TimelineSet,
    pub resolved_timelines: RwLock<&'static [&'static str]>,
}

static DIMENSION_TYPES: OnceLock<Vec<DimensionType>> = OnceLock::new();
static INLINE_TYPES: OnceLock<Vec<(Compound, usize)>> = OnceLock::new();

pub fn install_dimension_types(
    types: Vec<DimensionType>,
    inline: Vec<(Compound, usize)>,
    tags: &TagSet,
) {
    if DIMENSION_TYPES.set(types).is_err() || INLINE_TYPES.set(inline).is_err() {
        panic!("the dimension types are installed once per process");
    }
    refresh_dimension_tags(tags);
}

fn dimension_types() -> &'static [DimensionType] {
    DIMENSION_TYPES
        .get()
        .expect("the world registries are loaded before dimension types are read")
}

pub(crate) fn refresh_dimension_tags(tags: &TagSet) {
    let Some(types) = DIMENSION_TYPES.get() else {
        return;
    };
    let names = synchronized_entries(TIMELINES).unwrap_or_default();
    for dimension in types {
        let resolved: &'static [&'static str] = match dimension.timeline_set {
            TimelineSet::Direct(timelines) => timelines,
            TimelineSet::Tag(tag) => {
                let members = tags.get(TIMELINES, tag).unwrap_or_default();
                let found: Vec<&'static str> = members
                    .iter()
                    .filter_map(|&id| names.get(id as usize).copied())
                    .collect();
                found.leak()
            }
        };
        *dimension
            .resolved_timelines
            .write()
            .expect("the timeline lock is never poisoned") = resolved;
    }
}

impl DimensionType {
    pub fn named(name: &str) -> Option<(usize, &'static DimensionType)> {
        dimension_types()
            .iter()
            .enumerate()
            .find(|(_, dimension)| dimension.name == name)
    }

    pub fn inline(compound: &Compound) -> Option<&'static DimensionType> {
        let inline = INLINE_TYPES.get()?;
        inline
            .iter()
            .find(|(known, _)| known == compound)
            .map(|(_, index)| &dimension_types()[*index])
    }

    pub fn timelines(&self) -> &'static [&'static str] {
        *self
            .resolved_timelines
            .read()
            .expect("the timeline lock is never poisoned")
    }

    pub fn section_count(&self) -> usize {
        (self.height / 16) as usize
    }

    pub fn min_section(&self) -> i32 {
        self.min_y >> 4
    }

    pub fn teleportation_scale(&self, destination: &DimensionType) -> f64 {
        self.coordinate_scale / destination.coordinate_scale
    }
}
